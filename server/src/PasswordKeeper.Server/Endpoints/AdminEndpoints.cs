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

using System.ComponentModel.DataAnnotations;
using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// Managing the users. Nothing here returns keys or password data, not even encrypted.
/// </summary>
public static class AdminEndpoints
{
    private static readonly TimeSpan InvitationLifetime = TimeSpan.FromDays(7);

    public static void MapAdminEndpoints(this IEndpointRouteBuilder api)
    {
        var admin = api.MapGroup("/admin").RequireAuthorization(Policies.Admin);
        admin.MapGet("/users", GetUsersAsync);
        admin.MapPost("/users", InviteUserAsync);
        admin.MapPatch("/users/{id:guid}", UpdateUserAsync);
        admin.MapDelete("/users/{id:guid}", DeleteUserAsync);
        admin.MapPost("/users/{id:guid}/invitation", RenewInvitationAsync);
        admin.MapPost("/transfer", TransferAsync);
        admin.MapGet("/audit-log", GetAuditLogAsync);
    }

    private static Task<List<AdminUserInfo>> GetUsersAsync(
        PasswordKeeperContext context, CancellationToken cancellationToken) =>
        context.Users
            .OrderBy(row => row.UserName)
            .Select(row => new AdminUserInfo(
                row.Id, row.UserName, row.DisplayName, row.Role.RoleName, row.Status, row.CreatedAt))
            .ToListAsync(cancellationToken);

    /// <summary>
    /// Creates a user and an invitation, whose token is shown only this once. The admin gives it to the user.
    /// </summary>
    private static async Task<Results<Ok<CreatedInvitation>, ProblemHttpResult>> InviteUserAsync(
        CreateUserRequest request, HttpContext http, PasswordKeeperContext context, TimeProvider time,
        CancellationToken cancellationToken)
    {
        var user = AddInvitedUser(context, request.UserName, request.DisplayName, Roles.GetAssignableId(request.Role));
        var created = AddInvitation(context, user.Id, false, time);
        context.AddAuditEvent(AuditEvents.UserInvited, SessionAuthenticationHandler.GetUserId(http.User), user.Id,
            new { user.UserName, request.Role });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.Ok(created)
            : ApiProblem.UserNameTaken();
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> UpdateUserAsync(
        Guid id, UpdateUserRequest request, HttpContext http, PasswordKeeperContext context, SessionService sessions,
        TimeProvider time, CancellationToken cancellationToken)
    {
        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        var user = await context.Users.SingleOrDefaultAsync(row => row.Id == id, cancellationToken);
        if (user is null)
        {
            return ApiProblem.UserNotFound();
        }

        if (user.RoleId == Roles.AdminId)
        {
            return ApiProblem.AdminCannotChange();
        }

        user.DisplayName = request.DisplayName ?? user.DisplayName;
        user.RoleId = request.Role is null ? user.RoleId : Roles.GetAssignableId(request.Role);
        if (request.Enabled is { } enabled)
        {
            // Enabling a user who has never accepted the invitation returns to waiting for it
            var hasAccepted = await context.UserCredentials.AnyAsync(row => row.UserId == id, cancellationToken);
            user.Status = !enabled ? UserStatus.Disabled : hasAccepted ? UserStatus.Active : UserStatus.Invited;
            if (!enabled)
            {
                await sessions.RevokeAllAsync(id, null, cancellationToken);
                await context.RequireNewKeysForUserAsync(id, cancellationToken);
            }
        }

        user.UpdatedAt = time.GetUtcNow().UtcDateTime;
        context.AddAuditEvent(AuditEvents.UserUpdated, SessionAuthenticationHandler.GetUserId(http.User), id, request);
        await context.SaveChangesAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    /// <summary>
    /// Deletes a user and their personal data. Refused if others still use something the user has signed.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> DeleteUserAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var user = await context.Users.SingleOrDefaultAsync(row => row.Id == id, cancellationToken);
        if (user is null)
        {
            return ApiProblem.UserNotFound();
        }

        if (user.RoleId == Roles.AdminId)
        {
            return ApiProblem.AdminCannotChange();
        }

        // The personal directories go first, as the user's keys can't be deleted before what they have signed. Anything
        // the user has signed in other directories is still there, and keeps the user from being deleted
        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        await context.RequireNewKeysForUserAsync(id, cancellationToken);
        await context.VaultDirectories.Where(row => row.OwnerUserId == id).ExecuteDeleteAsync(cancellationToken);
        context.Users.Remove(user);
        context.AddAuditEvent(AuditEvents.UserDeleted, SessionAuthenticationHandler.GetUserId(http.User), id,
            new { user.UserName });
        if (await context.TrySaveAsync(cancellationToken) is not null)
        {
            return ApiProblem.SignaturesInUse();
        }

        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    /// <summary>
    /// Creates a new invitation for a user who hasn't accepted the earlier one, which stops working.
    /// </summary>
    private static async Task<Results<Ok<CreatedInvitation>, ProblemHttpResult>> RenewInvitationAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, TimeProvider time, CancellationToken cancellationToken)
    {
        var user = await context.Users
            .Include(row => row.Invitations)
            .SingleOrDefaultAsync(row => row.Id == id, cancellationToken);
        if (user is null)
        {
            return ApiProblem.UserNotFound();
        }

        if (user.Status != UserStatus.Invited)
        {
            return ApiProblem.NotInvited();
        }

        var grantsAdmin = user.Invitations.Any(row => row.GrantsAdmin);
        context.Invitations.RemoveRange(user.Invitations);
        var created = AddInvitation(context, id, grantsAdmin, time);
        context.AddAuditEvent(AuditEvents.InvitationRenewed, SessionAuthenticationHandler.GetUserId(http.User), id);
        await context.SaveChangesAsync(cancellationToken);
        return TypedResults.Ok(created);
    }

    /// <summary>
    /// Invites a new admin, who replaces the current one by accepting. Needs the sign-in key again, as it can't be undone.
    /// </summary>
    private static async Task<Results<Ok<CreatedInvitation>, ProblemHttpResult>> TransferAsync(
        TransferAdminRequest request, HttpContext http, PasswordKeeperContext context, SignInLimiter limiter,
        TimeProvider time, CancellationToken cancellationToken)
    {
        var adminId = SessionAuthenticationHandler.GetUserId(http.User);
        if (!limiter.TryEnter(http.Connection.RemoteIpAddress, adminId.ToString()))
        {
            return ApiProblem.TooManyAttempts();
        }

        var hash = await context.UserCredentials
            .Where(row => row.UserId == adminId)
            .Select(row => row.AuthKeyHash)
            .SingleAsync(cancellationToken);
        if (!SecretToken.Matches(request.CurrentAuthKey, hash))
        {
            return ApiProblem.SignInFailed();
        }

        // Gets the admin role only by accepting, as there can be only one admin at a time
        var user = AddInvitedUser(context, request.UserName, request.DisplayName, Roles.MemberId);
        var created = AddInvitation(context, user.Id, true, time);
        context.AddAuditEvent(AuditEvents.AdminTransferStarted, adminId, user.Id, new { user.UserName });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.Ok(created)
            : ApiProblem.UserNameTaken();
    }

    /// <summary>
    /// Gets the latest events, or those before a given one.
    /// </summary>
    private static Task<List<AuditEvent>> GetAuditLogAsync(
        PasswordKeeperContext context, CancellationToken cancellationToken, long? before = null,
        [Range(1, 200)] int limit = 100) =>
        context.AuditLogs
            .Where(row => before == null || row.Id < before)
            .OrderByDescending(row => row.Id)
            .Take(limit)
            .Select(row => new AuditEvent(
                row.Id, row.OccurredAt, row.ActorUserId, row.EventType, row.TargetType, row.TargetId, row.Details))
            .ToListAsync(cancellationToken);

    private static User AddInvitedUser(PasswordKeeperContext context, string userName, string displayName, short roleId)
    {
        var user = new User
        {
            Id = Guid.CreateVersion7(),
            UserName = UserNames.Normalize(userName),
            DisplayName = displayName,
            RoleId = roleId,
            Status = UserStatus.Invited,
        };
        context.Users.Add(user);
        return user;
    }

    private static CreatedInvitation AddInvitation(
        PasswordKeeperContext context, Guid userId, bool grantsAdmin, TimeProvider time)
    {
        var token = SecretToken.Create();
        var expiresAt = time.GetUtcNow().UtcDateTime + InvitationLifetime;
        context.Invitations.Add(new Invitation
        {
            UserId = userId,
            TokenHash = SecretToken.Hash(token),
            ExpiresAt = expiresAt,
            GrantsAdmin = grantsAdmin,
        });
        return new CreatedInvitation(userId, token, expiresAt);
    }
}
