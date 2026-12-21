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
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// The signed-in user's own account.
/// </summary>
public static class MeEndpoints
{
    public static void MapMeEndpoints(this IEndpointRouteBuilder api)
    {
        var me = api.MapGroup("/me");
        me.MapGet("", GetMeAsync);
        me.MapGet("/keys", GetKeysAsync).RequireAuthorization(Policies.Vault);
        me.MapGet("/sessions", GetSessionsAsync);
        me.MapDelete("/sessions/{id:guid}", RevokeSessionAsync);
    }

    private static async Task<UserInfo> GetMeAsync(
        HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        return await context.Users
            .Where(row => row.Id == userId)
            .Select(row => new UserInfo(row.Id, row.UserName, row.DisplayName, row.Role.RoleName))
            .SingleAsync(cancellationToken);
    }

    private static async Task<Results<Ok<VaultKeys>, NotFound>> GetKeysAsync(
        HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken) =>
        await context.GetVaultKeysAsync(SessionAuthenticationHandler.GetUserId(http.User), cancellationToken) is { } keys
            ? TypedResults.Ok(keys)
            : TypedResults.NotFound();

    private static async Task<List<SessionInfo>> GetSessionsAsync(
        HttpContext http, PasswordKeeperContext context, TimeProvider time, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var currentId = SessionAuthenticationHandler.GetSessionId(http.User);
        var now = time.GetUtcNow().UtcDateTime;
        return await context.Sessions
            .Where(row => row.UserId == userId && row.RevokedAt == null && row.RefreshExpiresAt > now)
            .OrderByDescending(row => row.CreatedAt)
            .Select(row => new SessionInfo(
                row.Id, row.DeviceName, row.CreatedAt, row.RefreshExpiresAt, row.Id == currentId))
            .ToListAsync(cancellationToken);
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> RevokeSessionAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, TimeProvider time, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var session = await context.Sessions.SingleOrDefaultAsync(
            row => row.Id == id && row.UserId == userId && row.RevokedAt == null, cancellationToken);
        if (session is null)
        {
            return ApiProblem.SessionNotFound();
        }

        session.RevokedAt = time.GetUtcNow().UtcDateTime;
        context.AddAuditEvent(AuditEvents.SessionRevoked, userId, userId, new { session.DeviceName });
        await context.SaveChangesAsync(cancellationToken);
        return TypedResults.NoContent();
    }
}
