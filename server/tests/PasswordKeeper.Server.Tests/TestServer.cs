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

using System.Collections.Concurrent;
using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Security.Cryptography;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// The tests that use the test database. They run one at a time, as there can be only one admin.
/// </summary>
[CollectionDefinition(Name)]
public class DatabaseCollection : ICollectionFixture<TestServer>
{
    public const string Name = "Database";
}

/// <summary>
/// A server that uses the test database.
/// </summary>
public sealed class TestServer : WebApplicationFactory<Program>
{
    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private readonly string _keyFolder = Directory.CreateTempSubdirectory("password-keeper-test-").FullName;

    public TestServer() => ClientOptions.BaseAddress = new Uri("https://localhost");

    /// <summary>
    /// Everything the server has written to its log.
    /// </summary>
    public ConcurrentQueue<string> Log { get; } = new();

    protected override void ConfigureWebHost(IWebHostBuilder builder)
    {
        builder.UseEnvironment("Production")
            .UseSetting("ConnectionStrings:PasswordKeeper", TestDatabase.ConnectionString)
            .UseSetting("ServerKey:Folder", _keyFolder)
            .UseSetting("SignInLimits:PerAddress", "100000")
            .UseSetting("SignInLimits:PerUser", "100000")
            .UseSetting("Logging:LogLevel:Default", "Trace")
            .ConfigureLogging(logging => logging.ClearProviders().AddProvider(new QueueLoggerProvider(Log)));
    }

    /// <summary>
    /// Deletes all users and creates the admin.
    /// </summary>
    public async Task<TestAccount> ResetAsync()
    {
        await DeleteUsersAsync();
        var account = TestAccount.Create("admin", isAdmin: true);
        account.SignedIn = await PostAsync<SignedIn>(CreateClient(), "/api/setup/admin", account.ToSetup(SetupCode));
        return account;
    }

    /// <summary>
    /// The code the app needs for connecting.
    /// </summary>
    public string ServerCode => Services.GetRequiredService<ServerKey>().Code;

    public override async ValueTask DisposeAsync()
    {
        await base.DisposeAsync();
        Directory.Delete(_keyFolder, recursive: true);
    }

    /// <summary>
    /// The code for creating the admin.
    /// </summary>
    public string SetupCode => Services.GetRequiredService<SetupCode>().Value;

    /// <summary>
    /// Deletes everything but the audit log, which the server's database user can't delete.
    /// </summary>
    public static async Task DeleteUsersAsync()
    {
        await using var context = TestDatabase.CreateContext();
        await context.UserGroups.ExecuteDeleteAsync(Cancellation);
        await context.VaultDirectories.ExecuteDeleteAsync(Cancellation);
        await context.Users.ExecuteDeleteAsync(Cancellation);
    }

    /// <summary>
    /// Creates a client that is signed in as a user.
    /// </summary>
    public HttpClient CreateClient(TestAccount account)
    {
        var client = CreateClient();
        client.DefaultRequestHeaders.Authorization =
            new AuthenticationHeaderValue("Bearer", account.SignedIn!.Tokens.AccessToken);
        return client;
    }

    /// <summary>
    /// Invites a user and accepts the invitation.
    /// </summary>
    public async Task<TestAccount> AddUserAsync(TestAccount admin, string userName, string role = Roles.Member)
    {
        var invitation = await PostAsync<CreatedInvitation>(
            CreateClient(admin), "/api/admin/users", new CreateUserRequest(userName, userName, role));
        var account = TestAccount.Create(userName, isAdmin: false);
        account.SignedIn = await PostAsync<SignedIn>(
            CreateClient(), "/api/invitations/accept", account.ToAccept(invitation.Token));
        return account;
    }

    /// <summary>
    /// Sends a request that must succeed.
    /// </summary>
    public static async Task<T> PostAsync<T>(HttpClient client, string path, object body)
    {
        var response = await client.PostAsJsonAsync(path, body, Cancellation);
        Assert.True(response.IsSuccessStatusCode,
            $"{path}: {response.StatusCode} {await response.Content.ReadAsStringAsync(Cancellation)}");
        return (await response.Content.ReadFromJsonAsync<T>(Cancellation))!;
    }

    /// <summary>
    /// Checks that a request failed for the right reason.
    /// </summary>
    public static async Task AssertProblemAsync(HttpResponseMessage response, HttpStatusCode status, string code)
    {
        var text = await response.Content.ReadAsStringAsync(Cancellation);
        Assert.True(response.StatusCode == status, $"{response.StatusCode}: {text}");
        Assert.Equal(code, JsonDocument.Parse(text).RootElement.GetProperty("code").GetString());
    }

    private sealed class QueueLoggerProvider(ConcurrentQueue<string> log) : ILoggerProvider, ILogger
    {
        public ILogger CreateLogger(string categoryName) => this;

        public IDisposable? BeginScope<TState>(TState state) where TState : notnull => null;

        public bool IsEnabled(LogLevel logLevel) => true;

        public void Log<TState>(LogLevel logLevel, EventId eventId, TState state, Exception? exception,
            Func<TState, Exception?, string> formatter) => log.Enqueue($"{formatter(state, exception)} {exception}");

        public void Dispose()
        {
        }
    }
}

/// <summary>
/// A user with random keys of the right sizes. Only the app can tell if they are real keys.
/// </summary>
public sealed class TestAccount
{
    private const string DeviceName = "Test device";

    public required string UserName { get; init; }

    public required NewPassword Password { get; set; }

    public required NewRecovery Recovery { get; set; }

    public required UserKeys? Keys { get; init; }

    public SignedIn? SignedIn { get; set; }

    public static TestAccount Create(string userName, bool isAdmin) => new()
    {
        UserName = userName,
        Password = CreatePassword(isAdmin),
        Recovery = CreateRecovery(isAdmin),
        Keys = isAdmin ? null : new UserKeys(1, Random(1216), Random(32), Random(145), Random(64)),
    };

    public static NewPassword CreatePassword(bool isAdmin) =>
        new(new KdfSettings(Random(32), 256 * 1024, 3, 4), Random(32), isAdmin ? null : Random(113));

    public static NewRecovery CreateRecovery(bool isAdmin) => new(Random(32), isAdmin ? null : Random(113));

    public static byte[] Random(int length) => RandomNumberGenerator.GetBytes(length);

    public SetupRequest ToSetup(string code) => new(code, UserName, UserName, Password, Recovery, DeviceName);

    public AcceptInvitationRequest ToAccept(string token) => new(token, Password, Recovery, Keys, DeviceName);

    public LoginRequest ToLogin() => new(UserName, Password.AuthKey, DeviceName);
}
