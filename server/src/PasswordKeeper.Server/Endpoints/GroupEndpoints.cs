/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.AspNetCore.Mvc;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// The user groups. The admin can create one and choose its members, but only the app of a manager of the group can give
/// them its key.
/// </summary>
public static class GroupEndpoints
{
    public static void MapGroupEndpoints(this IEndpointRouteBuilder api)
    {
        var groups = api.MapGroup("/groups").RequireAuthorization(Policies.Vault);
        groups.MapPost("", CreateAsync);
        groups.MapPut("/{id:guid}/access", ChangeAccessAsync)
            .WithMetadata(new RequestSizeLimitAttribute(SharingSizes.MaxRequest));

        var admin = api.MapGroup("/admin/groups").RequireAuthorization(Policies.Admin);
        admin.MapGet("", GetGroupsAsync);
        admin.MapPost("", CreateEmptyAsync);
        admin.MapPatch("/{id:guid}", RenameAsync);
        admin.MapDelete("/{id:guid}", DeleteAsync);
        admin.MapPut("/{id:guid}/members/{userId:guid}", AddMemberAsync);
        admin.MapDelete("/{id:guid}/members/{userId:guid}", RemoveMemberAsync);
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> CreateAsync(
        CreateGroupRequest request, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        if (!http.User.IsInRole(Roles.Manager))
        {
            return ApiProblem.ManagerNeeded();
        }

        var signingKey = await context.GetSigningKeyAsync(userId, cancellationToken);
        if (request.SignedByKeyVersion != signingKey.Version || request.Share.RecipientKeyVersion != signingKey.Version)
        {
            return ApiProblem.KeysChanged();
        }

        if (request.Share.UserId != userId)
        {
            return ApiProblem.IncompleteAccess();
        }

        context.UserGroups.Add(new UserGroup
        {
            Id = request.Id,
            GroupName = request.Name.Trim(),
            CurrentKeyVersion = 1,
            GroupMembers = [new GroupMember { UserId = userId, IsManager = true }],
            GroupMemberships =
            [
                new GroupMembership
                {
                    KeyVersion = 1,
                    UserId = userId,
                    IsManager = true,
                    SignedByKeyId = signingKey.Id,
                    Signature = request.MembershipSignature,
                },
            ],
            GroupKeys =
            [
                new GroupKey
                {
                    Id = Guid.CreateVersion7(),
                    KeyVersion = 1,
                    KemPublicKey = request.Key.KemPublicKey,
                    Signature = request.Key.Signature,
                    SignedByKeyId = signingKey.Id,
                    GroupKeyShares =
                    [
                        new GroupKeyShare
                        {
                            UserKeyId = signingKey.Id,
                            WrappedPrivateKey = request.Share.WrappedKey,
                            Signature = request.Share.Signature,
                            SignedByKeyId = signingKey.Id,
                        },
                    ],
                },
            ],
        });
        context.AddGroupEvent(AuditEvents.GroupCreated, userId, request.Id, new { Name = request.Name.Trim() });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.NoContent()
            : ApiProblem.GroupNameTaken();
    }

    /// <summary>
    /// Adds, approves and removes members. Removing needs a new key, after which the directories of the group need one too.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> ChangeAccessAsync(
        Guid id, ChangeGroupAccessRequest request, HttpContext http, PasswordKeeperContext context,
        CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var signingKey = await context.GetSigningKeyAsync(userId, cancellationToken);
        if (request.SignedByKeyVersion != signingKey.Version)
        {
            return ApiProblem.KeysChanged();
        }

        if (await CheckAsync() is { } problem)
        {
            return problem;
        }

        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        // Locks the group until the end
        var locked = await context.UserGroups
            .Where(row => row.Id == id && row.AccessRevision == request.AccessRevision)
            .ExecuteUpdateAsync(
                row => row.SetProperty(item => item.AccessRevision, item => item.AccessRevision + 1), cancellationToken);
        if (locked == 0)
        {
            return ApiProblem.RevisionConflict();
        }

        if (await CheckAsync() is { } newProblem)
        {
            return newProblem;
        }

        var group = await context.UserGroups
            .Include(row => row.GroupMembers)
            .Include(row => row.GroupMemberships)
            .AsSplitQuery()
            .SingleAsync(row => row.Id == id, cancellationToken);
        if (request.KeyVersion != group.CurrentKeyVersion + (request.NewKey is null ? 0 : 1))
        {
            return ApiProblem.KeysChanged();
        }

        var userIds = request.Members.Select(row => row.UserId).Concat(request.Keys.Select(row => row.UserId)).ToHashSet();
        var userKeys = await context.UserKeys
            .Where(row => userIds.Contains(row.UserId) && row.User.RoleId != Roles.AdminId)
            .ToDictionaryAsync(row => (row.UserId, row.KeyVersion), row => row.Id, cancellationToken);
        if (!userIds.IsSubsetOf(userKeys.Keys.Select(key => key.UserId))
            || !request.Keys.All(row => userKeys.ContainsKey((row.UserId, row.RecipientKeyVersion))))
        {
            return ApiProblem.RecipientNotFound();
        }

        Guid groupKeyId;
        if (request.NewKey is { } newKey)
        {
            // Those who were approved earlier but are left out are removed. Those still waiting keep waiting
            var removed = group.GroupMemberships
                .Where(row => row.KeyVersion == group.CurrentKeyVersion)
                .Select(row => row.UserId)
                .Except(request.Members.Select(row => row.UserId))
                .ToHashSet();
            context.GroupMembers.RemoveRange(group.GroupMembers.Where(row => removed.Contains(row.UserId)));
            groupKeyId = Guid.CreateVersion7();
            context.GroupKeys.Add(new GroupKey
            {
                Id = groupKeyId,
                GroupId = id,
                KeyVersion = request.KeyVersion,
                KemPublicKey = newKey.KemPublicKey,
                Signature = newKey.Signature,
                SignedByKeyId = signingKey.Id,
            });
            group.CurrentKeyVersion = request.KeyVersion;
            group.NeedsNewKey = false;
        }
        else
        {
            groupKeyId = await context.GroupKeys
                .Where(row => row.GroupId == id && row.KeyVersion == request.KeyVersion)
                .Select(row => row.Id)
                .SingleAsync(cancellationToken);
        }

        foreach (var member in request.Members)
        {
            var membership = group.GroupMemberships.SingleOrDefault(
                row => row.KeyVersion == request.KeyVersion && row.UserId == member.UserId);
            if (membership is null)
            {
                membership = new GroupMembership { KeyVersion = request.KeyVersion, UserId = member.UserId };
                group.GroupMemberships.Add(membership);
            }
            else if (membership.IsManager || !member.IsManager)
            {
                return ApiProblem.NewKeyNeeded();
            }

            membership.IsManager = member.IsManager;
            membership.Signature = member.Signature;
            membership.SignedByKeyId = signingKey.Id;

            if (group.GroupMembers.SingleOrDefault(row => row.UserId == member.UserId) is { } existing)
            {
                existing.IsManager = member.IsManager;
            }
            else if (request.NewKey is null || group.CurrentKeyVersion == 1)
            {
                group.GroupMembers.Add(new GroupMember { UserId = member.UserId, IsManager = member.IsManager });
            }
            else
            {
                // The admin has just removed this one
                return ApiProblem.RevisionConflict();
            }
        }

        foreach (var key in request.Keys)
        {
            context.GroupKeyShares.Add(new GroupKeyShare
            {
                GroupKeyId = groupKeyId,
                UserKeyId = userKeys[(key.UserId, key.RecipientKeyVersion)],
                WrappedPrivateKey = key.WrappedKey,
                Signature = key.Signature,
                SignedByKeyId = signingKey.Id,
            });
        }

        context.AddGroupEvent(AuditEvents.GroupAccessChanged, userId, id, new
        {
            request.KeyVersion,
            IsNewKey = request.NewKey is not null,
            Members = request.Members.Select(row => new { row.UserId, row.IsManager }),
        });
        if (await context.TrySaveAsync(cancellationToken) is not null)
        {
            return ApiProblem.RevisionConflict();
        }

        if (!await IsCompleteAsync(context, id, groupKeyId, userId, cancellationToken))
        {
            return ApiProblem.IncompleteAccess();
        }

        if (request.NewKey is not null)
        {
            await context.RequireNewKeysForGroupAsync(id, cancellationToken);
        }

        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();

        async Task<ProblemHttpResult?> CheckAsync() =>
            await context.CanManageGroupAsync(id, userId, cancellationToken) ? null
            : await context.UserGroups.AnyAsync(
                row => row.Id == id && row.DeletedAt == null
                    && row.GroupMembers.Any(member => member.UserId == userId), cancellationToken)
                ? ApiProblem.ManagerNeeded()
                : ApiProblem.GroupNotFound();
    }

    /// <summary>
    /// Checks that the user can still manage the group, and that its key is with exactly the active members.
    /// </summary>
    private static async Task<bool> IsCompleteAsync(
        PasswordKeeperContext context, Guid groupId, Guid groupKeyId, Guid userId, CancellationToken cancellationToken)
    {
        var members = await context.GroupMemberships
            .Where(row => row.GroupId == groupId && row.KeyVersion == row.Group.CurrentKeyVersion)
            .Select(row => new { row.UserId, IsActive = row.User.Status == UserStatus.Active })
            .ToListAsync(cancellationToken);
        var holders = await context.GroupKeyShares
            .Where(row => row.GroupKeyId == groupKeyId)
            .Select(row => row.UserKey.UserId)
            .ToHashSetAsync(cancellationToken);
        return members.All(row => !row.IsActive || holders.Contains(row.UserId))
            && holders.IsSubsetOf(members.Select(row => row.UserId))
            && await context.CanManageGroupAsync(groupId, userId, cancellationToken);
    }

    private static Task<List<AdminGroupInfo>> GetGroupsAsync(
        PasswordKeeperContext context, CancellationToken cancellationToken) =>
        context.UserGroups
            .Where(row => row.DeletedAt == null)
            .OrderBy(row => row.GroupName)
            .Select(row => new AdminGroupInfo(
                row.Id, row.GroupName, row.CurrentKeyVersion > 0, row.CreatedAt,
                row.GroupMembers
                    .OrderBy(member => member.User.UserName)
                    .Select(member => new AdminGroupMember(
                        member.UserId, member.IsManager,
                        !row.GroupMemberships.Any(signed =>
                            signed.UserId == member.UserId && signed.KeyVersion == row.CurrentKeyVersion)))
                    .ToList()))
            .ToListAsync(cancellationToken);

    /// <summary>
    /// Creates a group without a key. The app of a manager the admin adds to it creates the key.
    /// </summary>
    private static async Task<Results<Ok<AdminGroupInfo>, ProblemHttpResult>> CreateEmptyAsync(
        GroupNameRequest request, HttpContext http, PasswordKeeperContext context, TimeProvider time,
        CancellationToken cancellationToken)
    {
        var group = new UserGroup
        {
            Id = Guid.CreateVersion7(),
            GroupName = request.Name.Trim(),
            CreatedAt = time.GetUtcNow().UtcDateTime,
        };
        context.UserGroups.Add(group);
        context.AddGroupEvent(AuditEvents.GroupCreated, SessionAuthenticationHandler.GetUserId(http.User), group.Id,
            new { Name = group.GroupName });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.Ok(new AdminGroupInfo(group.Id, group.GroupName, false, group.CreatedAt, []))
            : ApiProblem.GroupNameTaken();
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> RenameAsync(
        Guid id, GroupNameRequest request, HttpContext http, PasswordKeeperContext context,
        CancellationToken cancellationToken)
    {
        var group = await FindAsync(context, id, cancellationToken);
        if (group is null)
        {
            return ApiProblem.GroupNotFound();
        }

        group.GroupName = request.Name.Trim();
        context.AddGroupEvent(AuditEvents.GroupRenamed, SessionAuthenticationHandler.GetUserId(http.User), id,
            new { Name = group.GroupName });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.NoContent()
            : ApiProblem.GroupNameTaken();
    }

    /// <summary>
    /// Deletes a group no directory uses. The row and the signatures stay, as its members may have saved entries that are
    /// still in use.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> DeleteAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, TimeProvider time, CancellationToken cancellationToken)
    {
        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        var now = time.GetUtcNow().UtcDateTime;
        var found = await context.UserGroups
            .Where(row => row.Id == id && row.DeletedAt == null)
            .ExecuteUpdateAsync(row => row
                .SetProperty(item => item.DeletedAt, now)
                .SetProperty(item => item.AccessRevision, item => item.AccessRevision + 1), cancellationToken);
        if (found == 0)
        {
            return ApiProblem.GroupNotFound();
        }

        if (await context.DirectoryPermissions.AnyAsync(
            row => row.GroupId == id && row.DirectoryKeyVersion == row.Directory.CurrentKeyVersion, cancellationToken))
        {
            return ApiProblem.GroupInUse();
        }

        await context.GroupMembers.Where(row => row.GroupId == id).ExecuteDeleteAsync(cancellationToken);
        context.AddGroupEvent(AuditEvents.GroupDeleted, SessionAuthenticationHandler.GetUserId(http.User), id);
        await context.SaveChangesAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    /// <summary>
    /// Adds a user to a group. They wait there until the app of a manager of the group gives them its key.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> AddMemberAsync(
        Guid id, Guid userId, AddMemberRequest request, HttpContext http, PasswordKeeperContext context,
        CancellationToken cancellationToken)
    {
        if (await FindAsync(context, id, cancellationToken) is not { } group)
        {
            return ApiProblem.GroupNotFound();
        }

        if (!await context.Users.AnyAsync(row => row.Id == userId && row.RoleId != Roles.AdminId, cancellationToken))
        {
            return ApiProblem.UserNotFound();
        }

        context.GroupMembers.Add(new GroupMember { GroupId = id, UserId = userId, IsManager = request.IsManager });
        group.AccessRevision++;
        context.AddGroupEvent(AuditEvents.GroupMemberAdded, SessionAuthenticationHandler.GetUserId(http.User), id,
            new { UserId = userId, request.IsManager });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.NoContent()
            : ApiProblem.AlreadyMember();
    }

    /// <summary>
    /// Removes a user from a group at once. The apps of the managers then change the keys the user has had.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> RemoveMemberAsync(
        Guid id, Guid userId, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        if (await FindAsync(context, id, cancellationToken) is null)
        {
            return ApiProblem.GroupNotFound();
        }

        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        // Also locks the group. Someone who was still waiting never had the key
        var group = context.UserGroups.Where(row => row.Id == id);
        await group.ExecuteUpdateAsync(
            row => row.SetProperty(item => item.AccessRevision, item => item.AccessRevision + 1), cancellationToken);
        await group
            .Where(row => row.GroupMemberships.Any(
                member => member.UserId == userId && member.KeyVersion == row.CurrentKeyVersion))
            .RequireNewKeysAsync(cancellationToken);
        var count = await context.GroupMembers
            .Where(row => row.GroupId == id && row.UserId == userId)
            .ExecuteDeleteAsync(cancellationToken);
        if (count == 0)
        {
            return ApiProblem.UserNotFound();
        }

        context.AddGroupEvent(AuditEvents.GroupMemberRemoved, SessionAuthenticationHandler.GetUserId(http.User), id,
            new { UserId = userId });
        await context.SaveChangesAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    private static Task<UserGroup?> FindAsync(
        PasswordKeeperContext context, Guid id, CancellationToken cancellationToken) =>
        context.UserGroups.SingleOrDefaultAsync(row => row.Id == id && row.DeletedAt == null, cancellationToken);
}
