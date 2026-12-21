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

using System.Security.Claims;
using System.Text.Encodings.Web;
using Microsoft.AspNetCore.Authentication;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Options;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Server.Accounts;

namespace PasswordKeeper.Server.Security;

/// <summary>
/// The names of the authorization policies.
/// </summary>
public static class Policies
{
    /// <summary>
    /// Only the admin.
    /// </summary>
    public const string Admin = "admin";

    /// <summary>
    /// Those who can have password data, which the admin can't.
    /// </summary>
    public const string Vault = "vault";
}

/// <summary>
/// Signs the request in with the access token of a session.
/// </summary>
/// <remarks>
/// The session, user and role are read from the database each time, so revoking or changing them works at once.
/// </remarks>
public sealed class SessionAuthenticationHandler(
    IOptionsMonitor<AuthenticationSchemeOptions> options,
    ILoggerFactory logger,
    UrlEncoder encoder,
    PasswordKeeperContext context)
    : AuthenticationHandler<AuthenticationSchemeOptions>(options, logger, encoder)
{
    public const string SchemeName = "Bearer";

    private const string SessionIdClaim = "session_id";

    /// <summary>
    /// Gets the ID of the signed-in user.
    /// </summary>
    public static Guid GetUserId(ClaimsPrincipal user) => Guid.Parse(user.FindFirstValue(ClaimTypes.NameIdentifier)!);

    /// <summary>
    /// Gets the ID of the session of the request.
    /// </summary>
    public static Guid GetSessionId(ClaimsPrincipal user) => Guid.Parse(user.FindFirstValue(SessionIdClaim)!);

    protected override async Task<AuthenticateResult> HandleAuthenticateAsync()
    {
        const string prefix = SchemeName + " ";
        var header = Request.Headers.Authorization.ToString();
        if (!header.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
        {
            return AuthenticateResult.NoResult();
        }

        var hash = SecretToken.Hash(header[prefix.Length..].Trim());
        var now = TimeProvider.GetUtcNow().UtcDateTime;
        var session = await context.Sessions
            .Where(row => row.AccessTokenHash == hash && row.RevokedAt == null && row.AccessExpiresAt > now
                && row.User.Status == UserStatus.Active)
            .Select(row => new { row.Id, row.UserId, row.User.Role.RoleName })
            .SingleOrDefaultAsync(Context.RequestAborted);
        if (session is null)
        {
            return AuthenticateResult.Fail("The access token is not valid.");
        }

        var identity = new ClaimsIdentity(
            [
                new Claim(ClaimTypes.NameIdentifier, session.UserId.ToString()),
                new Claim(ClaimTypes.Role, session.RoleName),
                new Claim(SessionIdClaim, session.Id.ToString()),
            ],
            SchemeName);
        return AuthenticateResult.Success(new AuthenticationTicket(new ClaimsPrincipal(identity), SchemeName));
    }
}
