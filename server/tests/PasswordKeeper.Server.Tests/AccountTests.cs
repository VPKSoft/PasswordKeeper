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
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests creating, using and managing accounts.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class AccountTests(TestServer server)
{
    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private static Task<HttpResponseMessage> PostAsync(HttpClient client, string path, object body) =>
        client.PostAsJsonAsync(path, body, Cancellation);

    private static async Task AssertProblemAsync(HttpResponseMessage response, HttpStatusCode status, string code)
    {
        var text = await response.Content.ReadAsStringAsync(Cancellation);
        Assert.True(response.StatusCode == status, $"{response.StatusCode}: {text}");
        Assert.Equal(code, JsonDocument.Parse(text).RootElement.GetProperty("code").GetString());
    }

    private static async Task<bool> IsSignedInAsync(HttpClient client) =>
        (await client.GetAsync("/api/me", Cancellation)).StatusCode == HttpStatusCode.OK;

    [Fact]
    public async Task Admin_is_created_once_with_the_code_from_the_log()
    {
        await TestServer.DeleteUsersAsync();
        using var client = server.CreateClient();
        var account = TestAccount.Create("Boss", isAdmin: true);

        Assert.True((await client.GetFromJsonAsync<SetupState>("/api/setup", Cancellation))!.Required);
        await AssertProblemAsync(await PostAsync(client, "/api/setup/admin", account.ToSetup("WRONG-CODE")),
            HttpStatusCode.Forbidden, "wrong_setup_code");
        var responses = await Task.WhenAll(Enumerable.Range(0, 5).Select(number => PostAsync(client, "/api/setup/admin",
            TestAccount.Create($"Boss{number}", isAdmin: true).ToSetup(server.SetupCode.ToLowerInvariant()))));

        Assert.Single(responses, response => response.StatusCode == HttpStatusCode.OK);
        Assert.Equal(4, responses.Count(response => response.StatusCode == HttpStatusCode.Conflict));
        Assert.False((await client.GetFromJsonAsync<SetupState>("/api/setup", Cancellation))!.Required);
    }

    [Fact]
    public async Task Invited_user_can_join_and_sign_in()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient();
        var invitation = await TestServer.PostAsync<CreatedInvitation>(server.CreateClient(admin), "/api/admin/users",
            new CreateUserRequest("Matti", "Matti Meikäläinen", Roles.Manager));
        var account = TestAccount.Create("matti", isAdmin: false);

        var info = await TestServer.PostAsync<InvitationInfo>(
            client, "/api/invitations/open", new OpenInvitationRequest(invitation.Token));
        var joined = await TestServer.PostAsync<SignedIn>(
            client, "/api/invitations/accept", account.ToAccept(invitation.Token));
        var kdf = await TestServer.PostAsync<KdfSettings>(client, "/api/auth/prelogin", new PreloginRequest("MATTI"));
        var signedIn = await TestServer.PostAsync<SignedIn>(client, "/api/auth/login", account.ToLogin());

        Assert.Equal(new InvitationInfo(invitation.UserId, "matti", "Matti Meikäläinen", false), info);
        Assert.Equal(new UserInfo(invitation.UserId, "matti", "Matti Meikäläinen", Roles.Manager), joined.User);
        Assert.Equal(account.Password.Kdf.Salt, kdf.Salt);
        Assert.Equal(joined.User, signedIn.User);
        Assert.Equal(account.Password.WrappedUserKey, signedIn.Vault!.WrappedUserKey);
        Assert.Equal(account.Keys!.WrappedPrivateKeys, Assert.Single(signedIn.Vault.Keys).WrappedPrivateKeys);
        Assert.Equal(account.Keys.KemPublicKey, signedIn.Vault.Keys[0].KemPublicKey);
    }

    [Fact]
    public async Task Invitation_works_only_once()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient();
        var invitation = await TestServer.PostAsync<CreatedInvitation>(
            server.CreateClient(admin), "/api/admin/users", new CreateUserRequest("matti", "Matti", Roles.Member));

        var responses = await Task.WhenAll(Enumerable.Range(0, 5).Select(_ => PostAsync(client,
            "/api/invitations/accept", TestAccount.Create("matti", isAdmin: false).ToAccept(invitation.Token))));

        Assert.Single(responses, response => response.StatusCode == HttpStatusCode.OK);
        Assert.Equal(4, responses.Count(response => response.StatusCode == HttpStatusCode.NotFound));
    }

    [Fact]
    public async Task Old_and_replaced_invitations_do_not_work()
    {
        var admin = await server.ResetAsync();
        using var adminClient = server.CreateClient(admin);
        using var client = server.CreateClient();
        var first = await TestServer.PostAsync<CreatedInvitation>(
            adminClient, "/api/admin/users", new CreateUserRequest("matti", "Matti", Roles.Member));
        var second = await TestServer.PostAsync<CreatedInvitation>(
            adminClient, $"/api/admin/users/{first.UserId}/invitation", new { });

        await AssertProblemAsync(await PostAsync(client, "/api/invitations/open", new OpenInvitationRequest(first.Token)),
            HttpStatusCode.NotFound, "invalid_invitation");
        await TestServer.PostAsync<InvitationInfo>(client, "/api/invitations/open", new OpenInvitationRequest(second.Token));

        await using var context = TestDatabase.CreateContext();
        await context.Invitations.ExecuteUpdateAsync(
            set => set.SetProperty(row => row.ExpiresAt, DateTime.UtcNow.AddSeconds(-1)), Cancellation);
        await AssertProblemAsync(await PostAsync(client, "/api/invitations/open", new OpenInvitationRequest(second.Token)),
            HttpStatusCode.NotFound, "invalid_invitation");
    }

    [Fact]
    public async Task Sign_in_does_not_tell_if_the_user_exists()
    {
        var admin = await server.ResetAsync();
        await server.AddUserAsync(admin, "matti");
        using var client = server.CreateClient();
        var wrongKey = TestAccount.Random(32);

        var known = await PostAsync(client, "/api/auth/login", new LoginRequest("matti", wrongKey, "Device"));
        var unknown = await PostAsync(client, "/api/auth/login", new LoginRequest("nobody", wrongKey, "Device"));

        await AssertProblemAsync(known, HttpStatusCode.Unauthorized, "sign_in_failed");
        await AssertProblemAsync(unknown, HttpStatusCode.Unauthorized, "sign_in_failed");
    }

    [Fact]
    public async Task Prelogin_gives_unknown_users_the_same_settings_also_after_a_restart()
    {
        await using var restarted = new TestServer();

        var first = await TestServer.PostAsync<KdfSettings>(
            server.CreateClient(), "/api/auth/prelogin", new PreloginRequest("nobody"));
        var second = await TestServer.PostAsync<KdfSettings>(
            restarted.CreateClient(), "/api/auth/prelogin", new PreloginRequest(" Nobody "));
        var other = await TestServer.PostAsync<KdfSettings>(
            restarted.CreateClient(), "/api/auth/prelogin", new PreloginRequest("somebody"));

        Assert.Equal(first.Salt, second.Salt);
        Assert.NotEqual(first.Salt, other.Salt);
        Assert.Equal((256 * 1024, 3, 4), (first.MemoryKib, first.Iterations, first.Parallelism));
    }

    [Fact]
    public async Task Refreshing_replaces_the_tokens_and_reuse_ends_the_session()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient(admin);
        var oldRefresh = new RefreshRequest(admin.SignedIn!.Tokens.RefreshToken);

        var tokens = await TestServer.PostAsync<Tokens>(client, "/api/auth/refresh", oldRefresh);

        Assert.False(await IsSignedInAsync(client));
        client.DefaultRequestHeaders.Authorization = new("Bearer", tokens.AccessToken);
        Assert.True(await IsSignedInAsync(client));

        await AssertProblemAsync(await PostAsync(client, "/api/auth/refresh", oldRefresh),
            HttpStatusCode.Unauthorized, "session_ended");
        Assert.False(await IsSignedInAsync(client));
        await AssertProblemAsync(await PostAsync(client, "/api/auth/refresh", new RefreshRequest(tokens.RefreshToken)),
            HttpStatusCode.Unauthorized, "session_ended");
    }

    [Fact]
    public async Task Tokens_expire()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient(admin);
        await using var context = TestDatabase.CreateContext();
        var session = await context.Sessions.SingleAsync(Cancellation);
        Assert.InRange(session.AccessExpiresAt, DateTime.UtcNow.AddMinutes(14), DateTime.UtcNow.AddMinutes(16));
        Assert.InRange(session.RefreshExpiresAt, DateTime.UtcNow.AddDays(29), DateTime.UtcNow.AddDays(31));

        session.AccessExpiresAt = DateTime.UtcNow.AddSeconds(-1);
        session.RefreshExpiresAt = DateTime.UtcNow.AddSeconds(-1);
        await context.SaveChangesAsync(Cancellation);

        Assert.False(await IsSignedInAsync(client));
        await AssertProblemAsync(
            await PostAsync(client, "/api/auth/refresh", new RefreshRequest(admin.SignedIn!.Tokens.RefreshToken)),
            HttpStatusCode.Unauthorized, "session_ended");
    }

    [Fact]
    public async Task Signing_out_and_revoking_end_only_the_right_sessions()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var adminClient = server.CreateClient(admin);
        using var first = server.CreateClient(member);
        member.SignedIn = await TestServer.PostAsync<SignedIn>(first, "/api/auth/login", member.ToLogin());
        using var second = server.CreateClient(member);

        var sessions = await second.GetFromJsonAsync<List<SessionInfo>>("/api/me/sessions", Cancellation);
        var other = Assert.Single(sessions!, session => !session.IsCurrent);
        Assert.Equal(2, sessions!.Count);

        // Someone else's session looks like it doesn't exist
        await AssertProblemAsync(await adminClient.DeleteAsync($"/api/me/sessions/{other.Id}", Cancellation),
            HttpStatusCode.NotFound, "session_not_found");
        Assert.True(await IsSignedInAsync(first));

        await second.DeleteAsync($"/api/me/sessions/{other.Id}", Cancellation);
        Assert.False(await IsSignedInAsync(first));
        Assert.True(await IsSignedInAsync(second));

        await second.PostAsync("/api/auth/logout", null, Cancellation);
        Assert.False(await IsSignedInAsync(second));
        Assert.True(await IsSignedInAsync(adminClient));
    }

    [Fact]
    public async Task Changing_the_password_signs_out_other_devices()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var other = server.CreateClient(member);
        var oldLogin = member.ToLogin();
        member.SignedIn = await TestServer.PostAsync<SignedIn>(other, "/api/auth/login", oldLogin);
        using var client = server.CreateClient(member);
        var newPassword = TestAccount.CreatePassword(isAdmin: false);

        await AssertProblemAsync(await PostAsync(client, "/api/auth/password",
            new ChangePasswordRequest(TestAccount.Random(32), newPassword)), HttpStatusCode.Unauthorized, "sign_in_failed");
        await AssertProblemAsync(await PostAsync(client, "/api/auth/password",
            new ChangePasswordRequest(member.Password.AuthKey, newPassword with { WrappedUserKey = null })),
            HttpStatusCode.BadRequest, "wrong_keys");
        Assert.True(await IsSignedInAsync(other));

        var changed = await PostAsync(client, "/api/auth/password",
            new ChangePasswordRequest(member.Password.AuthKey, newPassword));

        Assert.Equal(HttpStatusCode.NoContent, changed.StatusCode);
        Assert.True(await IsSignedInAsync(client));
        Assert.False(await IsSignedInAsync(other));
        await AssertProblemAsync(await PostAsync(client, "/api/auth/login", oldLogin),
            HttpStatusCode.Unauthorized, "sign_in_failed");
        member.Password = newPassword;
        await TestServer.PostAsync<SignedIn>(client, "/api/auth/login", member.ToLogin());
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public async Task Account_can_be_recovered(bool isAdmin)
    {
        var admin = await server.ResetAsync();
        var account = isAdmin ? admin : await server.AddUserAsync(admin, "matti");
        using var oldDevice = server.CreateClient(account);
        using var client = server.CreateClient();
        var oldKey = account.Recovery.AuthKey;
        var request = new RecoverRequest(account.UserName, oldKey,
            TestAccount.CreatePassword(isAdmin), TestAccount.CreateRecovery(isAdmin), "New device");

        await AssertProblemAsync(await PostAsync(client, "/api/auth/recover/open",
            new OpenRecoveryRequest(account.UserName, account.Password.AuthKey)),
            HttpStatusCode.Unauthorized, "sign_in_failed");
        var info = await TestServer.PostAsync<RecoveryInfo>(
            client, "/api/auth/recover/open", new OpenRecoveryRequest(account.UserName, oldKey));
        var recovered = await TestServer.PostAsync<SignedIn>(client, "/api/auth/recover", request);

        Assert.Equal(account.SignedIn!.User.Id, info.UserId);
        Assert.Equal(account.Recovery.WrappedUserKey, info.RecoveryWrappedUserKey);
        Assert.Equal(request.Password.WrappedUserKey, recovered.Vault?.WrappedUserKey);
        Assert.False(await IsSignedInAsync(oldDevice));
        // The used recovery key has been replaced
        await AssertProblemAsync(await PostAsync(client, "/api/auth/recover", request),
            HttpStatusCode.Unauthorized, "sign_in_failed");
        account.Password = request.Password;
        await TestServer.PostAsync<SignedIn>(client, "/api/auth/login", account.ToLogin());
    }

    [Fact]
    public async Task Disabling_a_user_works_at_once()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var adminClient = server.CreateClient(admin);
        using var client = server.CreateClient(member);
        var path = $"/api/admin/users/{member.SignedIn!.User.Id}";

        await adminClient.PatchAsJsonAsync(path, new { enabled = false }, Cancellation);

        Assert.False(await IsSignedInAsync(client));
        await AssertProblemAsync(await PostAsync(client, "/api/auth/login", member.ToLogin()),
            HttpStatusCode.Forbidden, "account_disabled");
        await AssertProblemAsync(
            await PostAsync(client, "/api/auth/refresh", new RefreshRequest(member.SignedIn.Tokens.RefreshToken)),
            HttpStatusCode.Unauthorized, "session_ended");

        await adminClient.PatchAsJsonAsync(path, new { enabled = true }, Cancellation);

        Assert.False(await IsSignedInAsync(client));
        await TestServer.PostAsync<SignedIn>(client, "/api/auth/login", member.ToLogin());
    }

    [Fact]
    public async Task Invitation_of_a_disabled_user_does_not_work()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient(admin);
        var invitation = await TestServer.PostAsync<CreatedInvitation>(
            client, "/api/admin/users", new CreateUserRequest("matti", "Matti", Roles.Member));
        var path = $"/api/admin/users/{invitation.UserId}";

        await client.PatchAsJsonAsync(path, new { enabled = false }, Cancellation);
        await AssertProblemAsync(
            await PostAsync(client, "/api/invitations/open", new OpenInvitationRequest(invitation.Token)),
            HttpStatusCode.NotFound, "invalid_invitation");

        await client.PatchAsJsonAsync(path, new { enabled = true }, Cancellation);
        await TestServer.PostAsync<InvitationInfo>(
            client, "/api/invitations/open", new OpenInvitationRequest(invitation.Token));
    }

    [Fact]
    public async Task Role_and_name_can_be_changed()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var adminClient = server.CreateClient(admin);
        using var client = server.CreateClient(member);

        await adminClient.PatchAsJsonAsync($"/api/admin/users/{member.SignedIn!.User.Id}",
            new { role = Roles.Manager, displayName = "Matti M." }, Cancellation);

        var me = await client.GetFromJsonAsync<UserInfo>("/api/me", Cancellation);
        Assert.Equal(new UserInfo(member.SignedIn.User.Id, "matti", "Matti M.", Roles.Manager), me);
    }

    [Fact]
    public async Task Admin_can_not_be_changed_or_deleted_or_added()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var client = server.CreateClient(admin);
        var path = $"/api/admin/users/{admin.SignedIn!.User.Id}";

        await AssertProblemAsync(await client.PatchAsJsonAsync(path, new { enabled = false }, Cancellation),
            HttpStatusCode.Conflict, "admin_cannot_change");
        await AssertProblemAsync(await client.DeleteAsync(path, Cancellation),
            HttpStatusCode.Conflict, "admin_cannot_change");
        var promoted = await client.PatchAsJsonAsync(
            $"/api/admin/users/{member.SignedIn!.User.Id}", new { role = Roles.Admin }, Cancellation);
        var invited = await PostAsync(client, "/api/admin/users", new CreateUserRequest("second", "Second", Roles.Admin));

        Assert.Equal(HttpStatusCode.BadRequest, promoted.StatusCode);
        Assert.Equal(HttpStatusCode.BadRequest, invited.StatusCode);
    }

    [Fact]
    public async Task Admin_role_can_be_transferred()
    {
        var admin = await server.ResetAsync();
        await server.AddUserAsync(admin, "matti");
        using var oldClient = server.CreateClient(admin);
        using var client = server.CreateClient();
        var next = TestAccount.Create("next", isAdmin: true);

        await AssertProblemAsync(await PostAsync(oldClient, "/api/admin/transfer",
            new TransferAdminRequest(TestAccount.Random(32), "next", "Next")),
            HttpStatusCode.Unauthorized, "sign_in_failed");
        var invitation = await TestServer.PostAsync<CreatedInvitation>(oldClient, "/api/admin/transfer",
            new TransferAdminRequest(admin.Password.AuthKey, "next", "Next"));
        Assert.True(await IsSignedInAsync(oldClient));
        // An admin can't have a vault
        await AssertProblemAsync(await PostAsync(client, "/api/invitations/accept",
            TestAccount.Create("next", isAdmin: false).ToAccept(invitation.Token)),
            HttpStatusCode.BadRequest, "wrong_keys");

        next.SignedIn = await TestServer.PostAsync<SignedIn>(
            client, "/api/invitations/accept", next.ToAccept(invitation.Token));

        Assert.Equal(Roles.Admin, next.SignedIn.User.Role);
        Assert.Null(next.SignedIn.Vault);
        Assert.False(await IsSignedInAsync(oldClient));
        var users = await server.CreateClient(next)
            .GetFromJsonAsync<List<AdminUserInfo>>("/api/admin/users", Cancellation);
        Assert.Equal(["matti", "next"], users!.Select(user => user.UserName));
    }

    [Fact]
    public async Task User_can_be_deleted_unless_others_use_their_signatures()
    {
        var admin = await server.ResetAsync();
        var first = await server.AddUserAsync(admin, "first");
        var second = await server.AddUserAsync(admin, "second");
        using var client = server.CreateClient(admin);
        await using (var context = TestDatabase.CreateContext())
        {
            var keyId = await context.UserKeys.Where(row => row.User.UserName == "first")
                .Select(row => row.Id).SingleAsync(Cancellation);
            context.UserGroups.Add(new UserGroup
            {
                GroupName = "Group",
                GroupKeys = [new GroupKey { KeyVersion = 1, KemPublicKey = [1], SignedByKeyId = keyId, Signature = [1] }],
            });
            await context.SaveChangesAsync(Cancellation);
        }

        await AssertProblemAsync(
            await client.DeleteAsync($"/api/admin/users/{first.SignedIn!.User.Id}", Cancellation),
            HttpStatusCode.Conflict, "signatures_in_use");
        var deleted = await client.DeleteAsync($"/api/admin/users/{second.SignedIn!.User.Id}", Cancellation);

        Assert.Equal(HttpStatusCode.NoContent, deleted.StatusCode);
        Assert.False(await IsSignedInAsync(server.CreateClient(second)));
        Assert.True(await IsSignedInAsync(server.CreateClient(first)));
    }

    [Fact]
    public async Task User_names_are_unique_regardless_of_case()
    {
        var admin = await server.ResetAsync();
        await server.AddUserAsync(admin, "matti");

        var response = await PostAsync(
            server.CreateClient(admin), "/api/admin/users", new CreateUserRequest("MATTI", "Other", Roles.Member));

        await AssertProblemAsync(response, HttpStatusCode.Conflict, "user_name_taken");
    }

    [Fact]
    public async Task Invalid_values_are_refused()
    {
        var admin = await server.ResetAsync();
        using var client = server.CreateClient(admin);
        var password = TestAccount.CreatePassword(isAdmin: true);
        object[] invalidPasswords =
        [
            // Weaker or heavier than the app accepts, or of a wrong size
            password with { Kdf = password.Kdf with { MemoryKib = 1024 } },
            password with { Kdf = password.Kdf with { Iterations = 1 } },
            password with { Kdf = password.Kdf with { Parallelism = 1000 } },
            password with { Kdf = password.Kdf with { Salt = new byte[8] } },
            password with { AuthKey = new byte[31] },
            password with { WrappedUserKey = new byte[112] },
        ];

        foreach (var invalid in invalidPasswords)
        {
            var response = await PostAsync(client, "/api/auth/password",
                new { currentAuthKey = admin.Password.AuthKey, password = invalid });
            Assert.Equal(HttpStatusCode.BadRequest, response.StatusCode);
            Assert.Contains("errors", await response.Content.ReadAsStringAsync(Cancellation));
        }

        foreach (var userName in new[] { "", " ", "a b", "mаtti" /* Cyrillic a */, "<script>", new string('a', 65) })
        {
            var response = await PostAsync(
                client, "/api/admin/users", new CreateUserRequest(userName, "Name", Roles.Member));
            Assert.True(response.StatusCode == HttpStatusCode.BadRequest, $"\"{userName}\": {response.StatusCode}");
        }

        Assert.Equal(HttpStatusCode.BadRequest,
            (await client.GetAsync("/api/admin/audit-log?limit=1000000", Cancellation)).StatusCode);
    }

    [Fact]
    public async Task Audit_log_tells_who_did_what_and_can_be_paged()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "matti");
        using var client = server.CreateClient(admin);
        await PostAsync(client, "/api/auth/login", member.ToLogin() with { AuthKey = TestAccount.Random(32) });

        var events = await client.GetFromJsonAsync<List<AuditEvent>>("/api/admin/audit-log?limit=4", Cancellation);
        var next = await client.GetFromJsonAsync<List<AuditEvent>>(
            $"/api/admin/audit-log?limit=1&before={events![1].Id}", Cancellation);

        Assert.Equal(
            [AuditEvents.SignInFailed, AuditEvents.InvitationAccepted, AuditEvents.UserInvited, AuditEvents.AdminCreated],
            events.Select(row => row.EventType));
        Assert.Equal((null, member.SignedIn!.User.Id), (events[0].ActorUserId, events[0].TargetId));
        Assert.Equal((admin.SignedIn!.User.Id, member.SignedIn.User.Id), (events[2].ActorUserId, events[2].TargetId));
        Assert.Equal(events[2].Id, Assert.Single(next!).Id);
    }

    [Fact]
    public async Task Attempts_are_limited()
    {
        var admin = await server.ResetAsync();
        await using var limited = server.WithWebHostBuilder(builder => builder
            .UseSetting("SignInLimits:PerAddress", "8")
            .UseSetting("SignInLimits:PerUser", "3"));
        using var client = limited.CreateClient();
        var wrong = admin.ToLogin() with { AuthKey = TestAccount.Random(32) };

        for (var attempt = 0; attempt < 3; attempt++)
        {
            await AssertProblemAsync(await PostAsync(client, "/api/auth/login", wrong),
                HttpStatusCode.Unauthorized, "sign_in_failed");
        }

        // Too many for this user, even with the right key, but another user can still try
        await AssertProblemAsync(await PostAsync(client, "/api/auth/login", admin.ToLogin()),
            HttpStatusCode.TooManyRequests, "too_many_attempts");
        await AssertProblemAsync(await PostAsync(client, "/api/auth/login", wrong with { UserName = "other" }),
            HttpStatusCode.Unauthorized, "sign_in_failed");

        // Too many from this address
        for (var attempt = 0; attempt < 3; attempt++)
        {
            await client.GetAsync("/api/setup", Cancellation);
        }

        Assert.Equal(HttpStatusCode.TooManyRequests, (await client.GetAsync("/api/setup", Cancellation)).StatusCode);
    }
}
