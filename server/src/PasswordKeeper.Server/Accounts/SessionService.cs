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

using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// Creates, renews and ends the sessions of users.
/// </summary>
public sealed class SessionService(PasswordKeeperContext context, TimeProvider time)
{
    private static readonly TimeSpan AccessLifetime = TimeSpan.FromMinutes(15);
    private static readonly TimeSpan RefreshLifetime = TimeSpan.FromDays(30);

    private DateTime Now => time.GetUtcNow().UtcDateTime;

    /// <summary>
    /// Adds a session for a user. The caller saves the changes.
    /// </summary>
    public Tokens Add(Guid userId, string deviceName)
    {
        var tokens = CreateTokens();
        context.Sessions.Add(new Session
        {
            UserId = userId,
            DeviceName = deviceName,
            AccessTokenHash = SecretToken.Hash(tokens.AccessToken),
            RefreshTokenHash = SecretToken.Hash(tokens.RefreshToken),
            AccessExpiresAt = tokens.AccessExpiresAt,
            RefreshExpiresAt = tokens.RefreshExpiresAt,
        });
        return tokens;
    }

    /// <summary>
    /// Replaces both tokens of a session. Returns null if the refresh token isn't valid.
    /// </summary>
    public async Task<Tokens?> RefreshAsync(string refreshToken, CancellationToken cancellationToken)
    {
        var hash = SecretToken.Hash(refreshToken);
        var tokens = CreateTokens();
        var now = Now;
        var accessHash = SecretToken.Hash(tokens.AccessToken);
        var refreshHash = SecretToken.Hash(tokens.RefreshToken);

        // One statement, so that two simultaneous requests can't both use the same token
        var updated = await context.Sessions
            .Where(row => row.RefreshTokenHash == hash && row.RevokedAt == null && row.RefreshExpiresAt > now
                && row.User.Status == UserStatus.Active)
            .ExecuteUpdateAsync(set => set
                .SetProperty(row => row.PreviousRefreshTokenHash, hash)
                .SetProperty(row => row.AccessTokenHash, accessHash)
                .SetProperty(row => row.RefreshTokenHash, refreshHash)
                .SetProperty(row => row.AccessExpiresAt, tokens.AccessExpiresAt)
                .SetProperty(row => row.RefreshExpiresAt, tokens.RefreshExpiresAt), cancellationToken);
        if (updated == 1)
        {
            return tokens;
        }

        // An old token means that two devices have used the same session, and one of them may not be the user's
        var reused = await context.Sessions.SingleOrDefaultAsync(
            row => row.PreviousRefreshTokenHash == hash && row.RevokedAt == null, cancellationToken);
        if (reused is not null)
        {
            reused.RevokedAt = now;
            context.AddAuditEvent(AuditEvents.RefreshTokenReused, null, reused.UserId, new { reused.DeviceName });
            await context.SaveChangesAsync(cancellationToken);
        }

        return null;
    }

    /// <summary>
    /// Ends the sessions of a user, except possibly one. Takes effect at once.
    /// </summary>
    public Task RevokeAllAsync(Guid userId, Guid? exceptSessionId, CancellationToken cancellationToken)
    {
        var now = Now;
        return context.Sessions
            .Where(row => row.UserId == userId && row.RevokedAt == null && row.Id != exceptSessionId)
            .ExecuteUpdateAsync(set => set.SetProperty(row => row.RevokedAt, now), cancellationToken);
    }

    private Tokens CreateTokens() => new(
        SecretToken.Create(), Now + AccessLifetime, SecretToken.Create(), Now + RefreshLifetime);
}
