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
/// Changing who can use a shared directory.
/// </summary>
/// <remarks>
/// The server can't check the signatures or the encrypted keys. It makes sure that the access stays complete, and the app
/// of each user checks the rest.
/// </remarks>
public static class SharingEndpoints
{
    public static void MapSharingEndpoints(this IEndpointRouteBuilder api)
    {
        api.MapGet("/recipients", GetRecipientsAsync).RequireAuthorization(Policies.Vault);
        api.MapPut("/directories/{id:guid}/access", ChangeAccessAsync)
            .RequireAuthorization(Policies.Vault)
            .WithMetadata(new RequestSizeLimitAttribute(SharingSizes.MaxRequest));
    }

    private static Task<Recipients> GetRecipientsAsync(
        HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken) =>
        context.GetRecipientsAsync(SessionAuthenticationHandler.GetUserId(http.User), cancellationToken);

    private static async Task<Results<NoContent, ProblemHttpResult>> ChangeAccessAsync(
        Guid id, ChangeDirectoryAccessRequest request, HttpContext http, PasswordKeeperContext context,
        TimeProvider time, CancellationToken cancellationToken)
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

        // Growing the revision locks the directory until the end. Saving entries waits for the same lock, so nothing can
        // be saved with the old key after this
        var locked = await context.VaultDirectories
            .Where(row => row.Id == id && row.OwnerUserId == null && row.AccessRevision == request.AccessRevision)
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

        var directory = await context.VaultDirectories
            .Include(row => row.DirectoryPermissions)
            .AsSplitQuery()
            .SingleAsync(row => row.Id == id, cancellationToken);
        if (request.KeyVersion != directory.CurrentKeyVersion + (request.NewKey is null ? 0 : 1))
        {
            return ApiProblem.KeysChanged();
        }

        var recipients = await FindRecipientsAsync(context, request, cancellationToken);
        if (recipients is null)
        {
            return ApiProblem.RecipientNotFound();
        }

        if (request.NewKey is { } newKey)
        {
            if (newKey.Revision != directory.Revision + 1)
            {
                return ApiProblem.RevisionConflict();
            }

            directory.CurrentKeyVersion = request.KeyVersion;
            directory.NeedsNewKey = false;
            directory.Revision = newKey.Revision;
            directory.EncryptedProperties = newKey.Properties;
            directory.Signature = newKey.Signature;
            directory.SignedByKeyId = signingKey.Id;
            directory.UpdatedAt = time.GetUtcNow().UtcDateTime;
            directory.DirectoryKeyVersions.Add(
                new DirectoryKeyVersion { KeyVersion = request.KeyVersion, CreatedByKeyId = signingKey.Id });
        }

        foreach (var permission in request.Permissions)
        {
            var row = directory.DirectoryPermissions.SingleOrDefault(row =>
                row.DirectoryKeyVersion == request.KeyVersion
                && row.UserId == permission.UserId && row.GroupId == permission.GroupId);
            if (row is null)
            {
                row = new DirectoryPermission
                {
                    DirectoryKeyVersion = request.KeyVersion,
                    UserId = permission.UserId,
                    GroupId = permission.GroupId,
                    GroupKeyVersion = permission.GroupKeyVersion,
                };
                directory.DirectoryPermissions.Add(row);
            }
            else if (!Permissions.IsHigher(permission.Permission, row.Permission)
                || row.GroupKeyVersion != permission.GroupKeyVersion)
            {
                return ApiProblem.NewKeyNeeded();
            }

            row.Permission = permission.Permission;
            row.Signature = permission.Signature;
            row.SignedByKeyId = signingKey.Id;
        }

        foreach (var key in request.Keys)
        {
            context.DirectoryKeyShares.Add(new DirectoryKeyShare
            {
                DirectoryId = id,
                KeyVersion = key.KeyVersion,
                UserKeyId = key.UserId is null ? null : recipients[(key.UserId.Value, key.RecipientKeyVersion)],
                GroupKeyId = key.GroupId is null ? null : recipients[(key.GroupId.Value, key.RecipientKeyVersion)],
                WrappedDirectoryKey = key.WrappedKey,
                Signature = key.Signature,
                SignedByKeyId = signingKey.Id,
            });
        }

        context.AddDirectoryEvent(AuditEvents.DirectoryAccessChanged, userId, id, new
        {
            request.KeyVersion,
            IsNewKey = request.NewKey is not null,
            Permissions = request.Permissions.Select(row => new { row.UserId, row.GroupId, row.Permission }),
        });
        if (await context.TrySaveAsync(cancellationToken) is not null)
        {
            // The same recipient twice, or a key that has already been given
            return ApiProblem.RevisionConflict();
        }

        if (request.NewKey is not null)
        {
            await RemoveUnusedKeysAsync(context, id, cancellationToken);
        }

        if (!await IsCompleteAsync(context, id, userId, cancellationToken))
        {
            return ApiProblem.IncompleteAccess();
        }

        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();

        Task<ProblemHttpResult?> CheckAsync() =>
            context.CheckPermissionAsync(userId, id, Permissions.Manage, cancellationToken);
    }

    /// <summary>
    /// Finds the IDs of the recipients' keys. Returns null if any of the recipients can't be given access.
    /// </summary>
    private static async Task<Dictionary<(Guid RecipientId, int KeyVersion), Guid>?> FindRecipientsAsync(
        PasswordKeeperContext context, ChangeDirectoryAccessRequest request, CancellationToken cancellationToken)
    {
        if (request.Permissions.Any(row =>
                row.UserId is null == row.GroupId is null || row.GroupId is null != row.GroupKeyVersion is null)
            || request.Keys.Any(row => row.UserId is null == row.GroupId is null))
        {
            return null;
        }

        var ids = request.Permissions.Select(row => row.UserId ?? row.GroupId!.Value)
            .Concat(request.Keys.Select(row => row.UserId ?? row.GroupId!.Value))
            .ToHashSet();
        // Also a disabled user keeps the permission, but gets no key before being enabled again
        var userKeys = await context.UserKeys
            .Where(row => ids.Contains(row.UserId) && row.User.RoleId != Roles.AdminId)
            .Select(row => new { row.Id, RecipientId = row.UserId, row.KeyVersion })
            .ToListAsync(cancellationToken);
        var groupKeys = await context.GroupKeys
            .Where(row => ids.Contains(row.GroupId) && row.Group.DeletedAt == null
                && row.KeyVersion == row.Group.CurrentKeyVersion)
            .Select(row => new { row.Id, RecipientId = row.GroupId, row.KeyVersion })
            .ToListAsync(cancellationToken);
        var found = userKeys.Concat(groupKeys).ToDictionary(row => (row.RecipientId, row.KeyVersion), row => row.Id);
        var userIds = userKeys.Select(row => row.RecipientId).ToHashSet();
        var hasAll = request.Permissions.All(row => row.UserId is { } userId
                ? userIds.Contains(userId)
                : found.ContainsKey((row.GroupId!.Value, row.GroupKeyVersion!.Value)))
            && request.Keys.All(row => row.UserId is { } userId
                ? userIds.Contains(userId) && found.ContainsKey((userId, row.RecipientKeyVersion))
                : !userIds.Contains(row.GroupId!.Value)
                    && found.ContainsKey((row.GroupId.Value, row.RecipientKeyVersion)));
        return hasAll ? found : null;
    }

    /// <summary>
    /// Removes the keys of those who have no access any more, and those encrypted for an earlier key of a group.
    /// </summary>
    private static Task RemoveUnusedKeysAsync(
        PasswordKeeperContext context, Guid directoryId, CancellationToken cancellationToken)
    {
        var permissions = context.DirectoryPermissions.Where(row =>
            row.DirectoryId == directoryId && row.DirectoryKeyVersion == row.Directory.CurrentKeyVersion);
        return context.DirectoryKeyShares
            .Where(row => row.DirectoryId == directoryId
                && !permissions.Any(permission =>
                    (row.UserKeyId != null && permission.UserId == row.UserKey!.UserId)
                    || (row.GroupKeyId != null && permission.GroupId == row.GroupKey!.GroupId
                        && permission.GroupKeyVersion == row.GroupKey.KeyVersion)))
            .ExecuteDeleteAsync(cancellationToken);
    }

    /// <summary>
    /// Checks that the user can still manage the directory, and that everyone with a permission has got all versions of
    /// the key. Nobody else may have any.
    /// </summary>
    private static async Task<bool> IsCompleteAsync(
        PasswordKeeperContext context, Guid directoryId, Guid userId, CancellationToken cancellationToken)
    {
        var directory = context.VaultDirectories.Where(row => row.Id == directoryId);
        var version = await directory.Select(row => row.CurrentKeyVersion).SingleAsync(cancellationToken);
        var permissions = await context.DirectoryPermissions
            .Where(row => row.DirectoryId == directoryId && row.DirectoryKeyVersion == version)
            .Select(row => new
            {
                RecipientId = row.UserId ?? row.GroupId!.Value,
                NeedsKeys = row.UserId == null || row.User!.Status == UserStatus.Active,
            })
            .ToListAsync(cancellationToken);
        var keys = await context.DirectoryKeyShares
            .Where(row => row.DirectoryId == directoryId)
            .Select(row => new
            {
                RecipientId = row.UserKey == null ? row.GroupKey!.GroupId : row.UserKey.UserId,
                row.KeyVersion,
            })
            .Distinct()
            .ToListAsync(cancellationToken);
        var counts = keys.CountBy(row => row.RecipientId).ToDictionary();
        return keys.All(row => row.KeyVersion >= 1 && row.KeyVersion <= version)
            && counts.Keys.All(id => permissions.Any(row => row.RecipientId == id))
            && permissions.All(row => !row.NeedsKeys || counts.GetValueOrDefault(row.RecipientId) == version)
            && await context.GetDirectories(userId, Permissions.Manage)
                .AnyAsync(row => row.Id == directoryId, cancellationToken);
    }
}
