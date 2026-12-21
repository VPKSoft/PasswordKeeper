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
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// Checks that are done before the endpoints.
/// </summary>
public static class RequestChecks
{
    /// <summary>
    /// Limits how many requests one address can send without signing in.
    /// </summary>
    public static RouteGroupBuilder LimitByAddress(this RouteGroupBuilder group) =>
        group.AddEndpointFilter(async (invocation, next) =>
        {
            var limiter = invocation.HttpContext.RequestServices.GetRequiredService<SignInLimiter>();
            return limiter.TryEnter(invocation.HttpContext.Connection.RemoteIpAddress)
                ? await next(invocation)
                : ApiProblem.TooManyAttempts();
        });

    /// <summary>
    /// Refuses unencrypted requests, except those to the same computer.
    /// </summary>
    /// <remarks>
    /// The request has already been sent, but this shows a wrong setup before it is taken into use.
    /// </remarks>
    public static void UseHttpsRequirement(this IApplicationBuilder app) => app.Use(async (http, next) =>
    {
        if (http.Request.IsHttps || IsLocal(http.Request.Host.Host))
        {
            await next(http);
            return;
        }

        await ApiProblem.HttpsRequired().ExecuteAsync(http);
    });

    private static bool IsLocal(string host) =>
        string.Equals(host, "localhost", StringComparison.OrdinalIgnoreCase)
        || (IPAddress.TryParse(host.Trim('[', ']'), out var address) && IPAddress.IsLoopback(address));
}
