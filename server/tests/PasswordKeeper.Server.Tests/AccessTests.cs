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
using System.Net.Http.Json;
using Microsoft.AspNetCore.Routing;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests who can use each endpoint.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class AccessTests(TestServer server)
{
    private const string Everyone = "everyone";
    private const string SignedIn = "signed in";
    private const string Vault = "vault";
    private const string Admin = "admin";

    /// <summary>
    /// Every endpoint and who may use it. A new endpoint must be added here, or the test fails.
    /// </summary>
    private static readonly Dictionary<string, string> Expected = new()
    {
        ["GET /health/live"] = Everyone,
        ["GET /health/ready"] = Everyone,
        ["GET /api/setup"] = Everyone,
        ["POST /api/setup/admin"] = Everyone,
        ["POST /api/invitations/open"] = Everyone,
        ["POST /api/invitations/accept"] = Everyone,
        ["POST /api/auth/prelogin"] = Everyone,
        ["POST /api/auth/login"] = Everyone,
        ["POST /api/auth/refresh"] = Everyone,
        ["POST /api/auth/recover/open"] = Everyone,
        ["POST /api/auth/recover"] = Everyone,
        ["POST /api/auth/logout"] = SignedIn,
        ["POST /api/auth/password"] = SignedIn,
        ["GET /api/me"] = SignedIn,
        ["GET /api/me/keys"] = Vault,
        ["GET /api/me/sessions"] = SignedIn,
        ["DELETE /api/me/sessions/{id:guid}"] = SignedIn,
        ["GET /api/admin/users"] = Admin,
        ["POST /api/admin/users"] = Admin,
        ["PATCH /api/admin/users/{id:guid}"] = Admin,
        ["DELETE /api/admin/users/{id:guid}"] = Admin,
        ["POST /api/admin/users/{id:guid}/invitation"] = Admin,
        ["POST /api/admin/transfer"] = Admin,
        ["GET /api/admin/audit-log"] = Admin,
        ["GET /api/me/settings"] = Vault,
        ["PUT /api/me/settings"] = Vault,
        ["POST /api/directories"] = Vault,
        ["PUT /api/directories/{id:guid}"] = Vault,
        ["DELETE /api/directories/{id:guid}"] = Vault,
        ["GET /api/directories/{id:guid}/deleted"] = Vault,
        ["POST /api/sync"] = Vault,
        ["POST /api/entries"] = Vault,
        ["GET /api/entries/{id:guid}/revisions"] = Vault,
        ["GET /api/recipients"] = Vault,
        ["PUT /api/directories/{id:guid}/access"] = Vault,
        ["POST /api/groups"] = Vault,
        ["PUT /api/groups/{id:guid}/access"] = Vault,
        ["GET /api/admin/groups"] = Admin,
        ["POST /api/admin/groups"] = Admin,
        ["PATCH /api/admin/groups/{id:guid}"] = Admin,
        ["DELETE /api/admin/groups/{id:guid}"] = Admin,
        ["PUT /api/admin/groups/{id:guid}/members/{userId:guid}"] = Admin,
        ["DELETE /api/admin/groups/{id:guid}/members/{userId:guid}"] = Admin,
    };

    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private List<string> GetEndpoints() =>
        [.. server.Services.GetRequiredService<EndpointDataSource>().Endpoints
            .OfType<RouteEndpoint>()
            .SelectMany(endpoint =>
                (endpoint.Metadata.GetMetadata<HttpMethodMetadata>()?.HttpMethods ?? ["GET"])
                    .Select(method => $"{method} {endpoint.RoutePattern.RawText!.TrimEnd('/')}"))];

    private static async Task<HttpResponseMessage> SendAsync(HttpClient client, string endpoint)
    {
        var parts = endpoint.Split(' ');
        using var request = new HttpRequestMessage(
            new HttpMethod(parts[0]), parts[1]
                .Replace("{id:guid}", Guid.NewGuid().ToString())
                .Replace("{userId:guid}", Guid.NewGuid().ToString()));
        if (parts[0] is "POST" or "PUT" or "PATCH")
        {
            // Not valid for any endpoint with a body, so nothing is changed by those that let it through
            request.Content = JsonContent.Create(new { unknown = 1 });
        }

        return await client.SendAsync(request, Cancellation);
    }

    [Fact]
    public void Every_endpoint_is_in_the_list() =>
        Assert.Equal(Expected.Keys.Order(), GetEndpoints().Order());

    [Theory]
    [InlineData(null)]
    [InlineData(Roles.Member)]
    [InlineData(Roles.Manager)]
    [InlineData(Roles.Admin)]
    public async Task Endpoints_are_open_only_to_the_right_roles(string? role)
    {
        var admin = await server.ResetAsync();
        foreach (var (endpoint, audience) in Expected)
        {
            // A new user each time, as signing out ends the session
            var client = role switch
            {
                null => server.CreateClient(),
                Roles.Admin => server.CreateClient(admin),
                _ => server.CreateClient(await server.AddUserAsync(admin, $"user{Guid.NewGuid():N}", role)),
            };

            var status = (await SendAsync(client, endpoint)).StatusCode;

            var isAllowed = audience switch
            {
                Everyone => true,
                SignedIn => role is not null,
                Vault => role is Roles.Member or Roles.Manager,
                _ => role == Roles.Admin,
            };
            if (isAllowed)
            {
                Assert.False(status is HttpStatusCode.Unauthorized or HttpStatusCode.Forbidden, $"{endpoint}: {status}");
            }
            else
            {
                Assert.True(status == (role is null ? HttpStatusCode.Unauthorized : HttpStatusCode.Forbidden),
                    $"{endpoint}: {status}");
            }

            if (role == Roles.Admin && endpoint == "POST /api/auth/logout")
            {
                admin = await server.ResetAsync();
            }
        }
    }

    private static async Task<(CreateDirectoryRequest Directory, SavedEntry Entry)> SaveDataAsync(HttpClient client)
    {
        var directory = TestVault.CreateDirectory();
        var entry = TestVault.CreateEntry(directory.Id);
        (await client.PostAsJsonAsync("/api/directories", directory, Cancellation)).EnsureSuccessStatusCode();
        (await client.PostAsJsonAsync("/api/entries", new ChangeEntriesRequest([entry], []), Cancellation))
            .EnsureSuccessStatusCode();
        return (directory, entry);
    }

    [Fact]
    public async Task Admin_gets_no_encrypted_data_from_any_endpoint()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "member", Roles.Manager);
        var client = server.CreateClient(admin);
        var (directory, entry) = await SaveDataAsync(server.CreateClient(member));
        var group = new CreateGroupRequest(
            Guid.CreateVersion7(), "Group", 1,
            new NewGroupKey(TestAccount.Random(SharingSizes.KemPublicKey), TestAccount.Random(DataSizes.Signature)),
            TestAccount.Random(DataSizes.Signature),
            new NewGroupKeyShare(member.SignedIn!.User.Id, 1, TestAccount.Random(DataSizes.SharedKey),
                TestAccount.Random(DataSizes.Signature)));
        (await server.CreateClient(member).PostAsJsonAsync("/api/groups", group, Cancellation)).EnsureSuccessStatusCode();
        await using var context = TestDatabase.CreateContext();
        var credential = await context.UserCredentials.SingleAsync(row => row.User.UserName == "member", Cancellation);
        byte[][] secrets =
        [
            member.Password.AuthKey, member.Password.WrappedUserKey!,
            member.Recovery.AuthKey, member.Recovery.WrappedUserKey!,
            member.Keys!.WrappedPrivateKeys, credential.AuthKeyHash, credential.RecoveryAuthKeyHash!,
            directory.Properties, directory.WrappedKey, entry.Content, entry.WrappedKey,
            group.Share.WrappedKey,
        ];

        var responses = new List<string>
        {
            // What the admin gets when signing in
            await (await client.PostAsJsonAsync("/api/auth/login", admin.ToLogin(), Cancellation))
                .Content.ReadAsStringAsync(Cancellation),
        };
        foreach (var endpoint in Expected.Keys.Where(endpoint => endpoint.StartsWith("GET ", StringComparison.Ordinal)))
        {
            responses.Add(await (await SendAsync(client, endpoint)).Content.ReadAsStringAsync(Cancellation));
        }

        // Also with the right IDs
        foreach (var response in new[]
        {
            await client.PostAsJsonAsync("/api/sync", new SyncRequest([]), Cancellation),
            await client.GetAsync("/api/recipients", Cancellation),
            await client.GetAsync($"/api/entries/{entry.Id}/revisions", Cancellation),
            await client.GetAsync($"/api/directories/{directory.Id}/deleted", Cancellation),
        })
        {
            Assert.Equal(HttpStatusCode.Forbidden, response.StatusCode);
            responses.Add(await response.Content.ReadAsStringAsync(Cancellation));
        }

        // Makes sure that the lists of the users and the groups were really included
        Assert.Contains(responses, response => response.Contains(member.SignedIn.User.Id.ToString()));
        Assert.Contains(responses, response => response.Contains(group.Id.ToString()));
        foreach (var secret in secrets)
        {
            Assert.DoesNotContain(responses, response =>
                response.Contains(Convert.ToBase64String(secret))
                || response.Contains(Convert.ToHexString(secret), StringComparison.OrdinalIgnoreCase));
        }
    }

    [Fact]
    public async Task Logs_and_audit_events_contain_no_keys_or_tokens()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "member");
        var client = server.CreateClient(member);
        var (directory, entry) = await SaveDataAsync(client);
        await client.PostAsJsonAsync("/api/auth/login", member.ToLogin(), Cancellation);
        await client.PostAsJsonAsync("/api/auth/login", member.ToLogin() with { AuthKey = admin.Password.AuthKey }, Cancellation);
        var refreshed = await TestServer.PostAsync<Tokens>(
            client, "/api/auth/refresh", new RefreshRequest(member.SignedIn!.Tokens.RefreshToken));

        await using var context = TestDatabase.CreateContext();
        var texts = server.Log
            .Concat(await context.AuditLogs.Select(row => row.Details).ToListAsync(Cancellation))
            .ToList();

        Assert.NotEmpty(server.Log);
        string[] secrets =
        [
            Convert.ToBase64String(member.Password.AuthKey), Convert.ToBase64String(admin.Password.AuthKey),
            Convert.ToBase64String(member.Password.WrappedUserKey!), Convert.ToBase64String(member.Keys!.WrappedPrivateKeys),
            Convert.ToHexString(member.Password.AuthKey),
            member.SignedIn.Tokens.AccessToken, member.SignedIn.Tokens.RefreshToken,
            refreshed.AccessToken, refreshed.RefreshToken,
            Convert.ToBase64String(entry.Content), Convert.ToBase64String(entry.WrappedKey),
            Convert.ToHexString(entry.Content), Convert.ToBase64String(directory.WrappedKey),
        ];
        foreach (var secret in secrets)
        {
            Assert.DoesNotContain(texts, text => text.Contains(secret, StringComparison.OrdinalIgnoreCase));
        }
    }

    [Theory]
    [InlineData("http://passwords.example.com", HttpStatusCode.BadRequest)]
    [InlineData("https://passwords.example.com", HttpStatusCode.OK)]
    [InlineData("http://localhost", HttpStatusCode.OK)]
    [InlineData("http://127.0.0.1:8080", HttpStatusCode.OK)]
    public async Task Unencrypted_connections_work_only_on_the_same_computer(string address, HttpStatusCode expected)
    {
        using var client = server.CreateClient();
        client.BaseAddress = new Uri(address);

        var response = await client.GetAsync("/api/setup", Cancellation);

        Assert.Equal(expected, response.StatusCode);
    }
}
