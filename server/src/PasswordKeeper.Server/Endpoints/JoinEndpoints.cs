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
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// Creating the admin account, and accepting an invitation.
/// </summary>
public static class JoinEndpoints
{
    public static void MapJoinEndpoints(this IEndpointRouteBuilder api)
    {
        var anonymous = api.MapGroup("").AllowAnonymous().LimitByAddress();
        anonymous.MapGet("/setup", GetSetupStateAsync);
        anonymous.MapPost("/setup/admin", CreateAdminAsync);
        anonymous.MapPost("/invitations/open", OpenInvitationAsync);
        anonymous.MapPost("/invitations/accept", AcceptInvitationAsync);
    }

    private static async Task<SetupState> GetSetupStateAsync(
        PasswordKeeperContext context, CancellationToken cancellationToken) =>
        new(!await context.Users.AnyAsync(user => user.RoleId == Roles.AdminId, cancellationToken));

    /// <summary>
    /// Creates the admin account, once, with the code from the log of the server.
    /// </summary>
    private static async Task<Results<Ok<SignedIn>, ProblemHttpResult>> CreateAdminAsync(
        SetupRequest request, PasswordKeeperContext context, SessionService sessions, SetupCode setupCode,
        TimeProvider time, CancellationToken cancellationToken)
    {
        if (await context.Users.AnyAsync(user => user.RoleId == Roles.AdminId, cancellationToken))
        {
            return ApiProblem.AlreadySetUp();
        }

        if (!setupCode.Matches(request.Code))
        {
            return ApiProblem.WrongSetupCode();
        }

        if (!AccountData.HasRightKeys(true, request.Password.WrappedUserKey, request.Recovery.WrappedUserKey))
        {
            return ApiProblem.WrongKeys();
        }

        var now = time.GetUtcNow().UtcDateTime;
        var credential = new UserCredential();
        credential.SetPassword(request.Password, now);
        credential.SetRecovery(request.Recovery, now);
        var admin = new User
        {
            Id = Guid.CreateVersion7(),
            UserName = UserNames.Normalize(request.UserName),
            DisplayName = request.DisplayName,
            Role = await context.Roles.SingleAsync(role => role.Id == Roles.AdminId, cancellationToken),
            Status = UserStatus.Active,
            UserCredential = credential,
        };
        context.Users.Add(admin);
        var tokens = sessions.Add(admin.Id, request.DeviceName);
        context.AddAuditEvent(AuditEvents.AdminCreated, admin.Id, admin.Id);
        // The database allows only one admin, also if two requests come at the same time
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.Ok(new SignedIn(admin.ToInfo(), tokens, null))
            : ApiProblem.AlreadySetUp();
    }

    /// <summary>
    /// Tells who the invitation is for. The app needs the user ID for encrypting the keys.
    /// </summary>
    private static async Task<Results<Ok<InvitationInfo>, ProblemHttpResult>> OpenInvitationAsync(
        OpenInvitationRequest request, PasswordKeeperContext context, TimeProvider time,
        CancellationToken cancellationToken)
    {
        var info = await FindValid(context, request.Token, time)
            .Select(row => new InvitationInfo(row.UserId, row.User.UserName, row.User.DisplayName, row.GrantsAdmin))
            .SingleOrDefaultAsync(cancellationToken);
        return info is null ? ApiProblem.InvalidInvitation() : TypedResults.Ok(info);
    }

    private static async Task<Results<Ok<SignedIn>, ProblemHttpResult>> AcceptInvitationAsync(
        AcceptInvitationRequest request, PasswordKeeperContext context, SessionService sessions, TimeProvider time,
        CancellationToken cancellationToken)
    {
        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        var invitation = await FindValid(context, request.Token, time)
            .Include(row => row.User.Role)
            .SingleOrDefaultAsync(cancellationToken);
        if (invitation is null)
        {
            return ApiProblem.InvalidInvitation();
        }

        if (!AccountData.HasRightKeys(invitation.GrantsAdmin,
            request.Keys, request.Password.WrappedUserKey, request.Recovery.WrappedUserKey))
        {
            return ApiProblem.WrongKeys();
        }

        // Only one of two simultaneous requests gets past this
        var now = time.GetUtcNow().UtcDateTime;
        var claimed = await FindValid(context, request.Token, time)
            .ExecuteUpdateAsync(set => set.SetProperty(row => row.UsedAt, now), cancellationToken);
        if (claimed != 1)
        {
            return ApiProblem.InvalidInvitation();
        }

        var user = invitation.User;
        if (invitation.GrantsAdmin)
        {
            await ReplaceAdminAsync(context, user, cancellationToken);
        }

        user.Status = UserStatus.Active;
        user.UpdatedAt = now;
        var credential = new UserCredential { UserId = user.Id };
        credential.SetPassword(request.Password, now);
        credential.SetRecovery(request.Recovery, now);
        context.UserCredentials.Add(credential);
        if (request.Keys is { } keys)
        {
            context.UserKeys.Add(new UserKey
            {
                UserId = user.Id,
                KeyVersion = keys.Version,
                KemPublicKey = keys.KemPublicKey,
                SigningPublicKey = keys.SigningPublicKey,
                WrappedPrivateKeys = keys.WrappedPrivateKeys,
                Signature = keys.Signature,
            });
        }

        var tokens = sessions.Add(user.Id, request.DeviceName);
        context.AddAuditEvent(AuditEvents.InvitationAccepted, user.Id, user.Id);
        await context.SaveChangesAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.Ok(new SignedIn(
            user.ToInfo(), tokens, await context.GetVaultKeysAsync(user.Id, cancellationToken)));
    }

    /// <summary>
    /// Deletes the earlier admin, who never has any data, and gives the role to the new one.
    /// </summary>
    private static async Task ReplaceAdminAsync(
        PasswordKeeperContext context, User user, CancellationToken cancellationToken)
    {
        var oldAdminId = await context.Users
            .Where(row => row.RoleId == Roles.AdminId)
            .Select(row => row.Id)
            .SingleAsync(cancellationToken);
        await context.Users.Where(row => row.Id == oldAdminId).ExecuteDeleteAsync(cancellationToken);
        user.Role = await context.Roles.SingleAsync(role => role.Id == Roles.AdminId, cancellationToken);
        context.AddAuditEvent(AuditEvents.AdminTransferred, user.Id, user.Id, new { PreviousAdminId = oldAdminId });
    }

    private static IQueryable<Invitation> FindValid(PasswordKeeperContext context, string token, TimeProvider time)
    {
        var hash = SecretToken.Hash(token.Trim());
        var now = time.GetUtcNow().UtcDateTime;
        return context.Invitations.Where(row => row.TokenHash == hash && row.UsedAt == null && row.ExpiresAt > now
            && row.User.Status == UserStatus.Invited);
    }
}
