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

using System.Net;
using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// Signing in and out, changing the password and recovering an account.
/// </summary>
public static class AuthEndpoints
{
    public static void MapAuthEndpoints(this IEndpointRouteBuilder api)
    {
        var anonymous = api.MapGroup("/auth").AllowAnonymous().LimitByAddress();
        anonymous.MapPost("/prelogin", PreloginAsync);
        anonymous.MapPost("/login", LoginAsync);
        anonymous.MapPost("/refresh", RefreshAsync);
        anonymous.MapPost("/recover/open", OpenRecoveryAsync);
        anonymous.MapPost("/recover", RecoverAsync);

        var signedIn = api.MapGroup("/auth");
        signedIn.MapPost("/logout", LogoutAsync);
        signedIn.MapPost("/password", ChangePasswordAsync);
    }

    /// <summary>
    /// Gives the settings for deriving the sign-in key from the password.
    /// </summary>
    private static async Task<KdfSettings> PreloginAsync(
        PreloginRequest request, PasswordKeeperContext context, PreloginDecoy decoy, CancellationToken cancellationToken)
    {
        var userName = UserNames.Normalize(request.UserName);
        // Always calculated, so that the time doesn't tell if the user exists
        var unknown = await decoy.GetAsync(context, userName, cancellationToken);
        var known = await context.UserCredentials
            .Where(row => row.User.UserName == userName)
            .Select(row => new KdfSettings(row.KdfSalt, row.KdfMemoryKib, row.KdfIterations, row.KdfParallelism))
            .SingleOrDefaultAsync(cancellationToken);
        return known ?? unknown;
    }

    private static async Task<Results<Ok<SignedIn>, ProblemHttpResult>> LoginAsync(
        LoginRequest request, HttpContext http, PasswordKeeperContext context, SessionService sessions,
        SignInLimiter limiter, CancellationToken cancellationToken)
    {
        var address = http.Connection.RemoteIpAddress;
        var (user, problem) = await CheckKeyAsync(
            request.UserName, request.AuthKey, false, address, context, limiter, cancellationToken);
        if (user is null)
        {
            return problem!;
        }

        var tokens = sessions.Add(user.Id, request.DeviceName);
        context.AddAuditEvent(AuditEvents.SignedIn, user.Id, user.Id,
            new { request.DeviceName, Address = address?.ToString() });
        await context.SaveChangesAsync(cancellationToken);
        return TypedResults.Ok(new SignedIn(
            user.ToInfo(), tokens, await context.GetVaultKeysAsync(user.Id, cancellationToken)));
    }

    private static async Task<Results<Ok<Tokens>, ProblemHttpResult>> RefreshAsync(
        RefreshRequest request, SessionService sessions, CancellationToken cancellationToken) =>
        await sessions.RefreshAsync(request.RefreshToken, cancellationToken) is { } tokens
            ? TypedResults.Ok(tokens)
            : ApiProblem.SessionEnded();

    private static async Task<NoContent> LogoutAsync(
        HttpContext http, PasswordKeeperContext context, TimeProvider time, CancellationToken cancellationToken)
    {
        var sessionId = SessionAuthenticationHandler.GetSessionId(http.User);
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var session = await context.Sessions.SingleAsync(row => row.Id == sessionId, cancellationToken);
        session.RevokedAt = time.GetUtcNow().UtcDateTime;
        context.AddAuditEvent(AuditEvents.SignedOut, userId, userId);
        await context.SaveChangesAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    /// <summary>
    /// Changes the password and signs out the other devices.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> ChangePasswordAsync(
        ChangePasswordRequest request, HttpContext http, PasswordKeeperContext context, SessionService sessions,
        SignInLimiter limiter, TimeProvider time, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        if (!limiter.TryEnter(http.Connection.RemoteIpAddress, userId.ToString()))
        {
            return ApiProblem.TooManyAttempts();
        }

        if (!AccountData.HasRightKeys(http.User.IsInRole(Roles.Admin), request.Password.WrappedUserKey))
        {
            return ApiProblem.WrongKeys();
        }

        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        var credential = await context.UserCredentials.SingleAsync(row => row.UserId == userId, cancellationToken);
        if (!SecretToken.Matches(request.CurrentAuthKey, credential.AuthKeyHash))
        {
            return ApiProblem.SignInFailed();
        }

        credential.SetPassword(request.Password, time.GetUtcNow().UtcDateTime);
        context.AddAuditEvent(AuditEvents.PasswordChanged, userId, userId);
        await context.SaveChangesAsync(cancellationToken);
        await sessions.RevokeAllAsync(userId, SessionAuthenticationHandler.GetSessionId(http.User), cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    /// <summary>
    /// Gives the user key encrypted with the recovery key, so that the app can encrypt it with a new password.
    /// </summary>
    private static async Task<Results<Ok<RecoveryInfo>, ProblemHttpResult>> OpenRecoveryAsync(
        OpenRecoveryRequest request, HttpContext http, PasswordKeeperContext context, SignInLimiter limiter,
        CancellationToken cancellationToken)
    {
        var (user, problem) = await CheckKeyAsync(request.UserName, request.RecoveryAuthKey, true,
            http.Connection.RemoteIpAddress, context, limiter, cancellationToken);
        return user is null
            ? problem!
            : TypedResults.Ok(new RecoveryInfo(
                user.Id, user.Role.RoleName, user.UserCredential!.RecoveryWrappedUserKey));
    }

    /// <summary>
    /// Sets a new password and recovery key, and signs out all other devices.
    /// </summary>
    private static async Task<Results<Ok<SignedIn>, ProblemHttpResult>> RecoverAsync(
        RecoverRequest request, HttpContext http, PasswordKeeperContext context, SessionService sessions,
        SignInLimiter limiter, TimeProvider time, CancellationToken cancellationToken)
    {
        var address = http.Connection.RemoteIpAddress;
        var (user, problem) = await CheckKeyAsync(
            request.UserName, request.RecoveryAuthKey, true, address, context, limiter, cancellationToken);
        if (user is null)
        {
            return problem!;
        }

        if (!AccountData.HasRightKeys(
            user.RoleId == Roles.AdminId, request.Password.WrappedUserKey, request.Recovery.WrappedUserKey))
        {
            return ApiProblem.WrongKeys();
        }

        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);
        var now = time.GetUtcNow().UtcDateTime;
        var credential = user.UserCredential!;
        credential.SetPassword(request.Password, now);
        credential.SetRecovery(request.Recovery, now);
        await sessions.RevokeAllAsync(user.Id, null, cancellationToken);
        var tokens = sessions.Add(user.Id, request.DeviceName);
        context.AddAuditEvent(AuditEvents.Recovered, user.Id, user.Id,
            new { request.DeviceName, Address = address?.ToString() });
        await context.SaveChangesAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.Ok(new SignedIn(
            user.ToInfo(), tokens, await context.GetVaultKeysAsync(user.Id, cancellationToken)));
    }

    /// <summary>
    /// Finds the user who signs in with the password or the recovery key, or tells why it isn't possible.
    /// </summary>
    private static async Task<(User? User, ProblemHttpResult? Problem)> CheckKeyAsync(
        string requestedName, byte[] authKey, bool isRecovery, IPAddress? address, PasswordKeeperContext context,
        SignInLimiter limiter, CancellationToken cancellationToken)
    {
        var userName = UserNames.Normalize(requestedName);
        if (!limiter.TryEnter(address, userName))
        {
            return (null, ApiProblem.TooManyAttempts());
        }

        var user = await context.Users
            .Include(row => row.Role)
            .Include(row => row.UserCredential)
            .SingleOrDefaultAsync(row => row.UserName == userName, cancellationToken);
        var storedHash = isRecovery ? user?.UserCredential?.RecoveryAuthKeyHash : user?.UserCredential?.AuthKeyHash;
        if (!SecretToken.Matches(authKey, storedHash))
        {
            context.AddAuditEvent(AuditEvents.SignInFailed, null, user?.Id,
                new { IsRecovery = isRecovery, Address = address?.ToString() });
            await context.SaveChangesAsync(cancellationToken);
            return (null, ApiProblem.SignInFailed());
        }

        // Told only to someone who has the right key
        return user!.Status == UserStatus.Active ? (user, null) : (null, ApiProblem.AccountDisabled());
    }
}
