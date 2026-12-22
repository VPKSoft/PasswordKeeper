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
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests what the server lets each user do in shared directories and in groups.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class SharingTests(TestServer server)
{
    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private sealed record Person(Guid Id, HttpClient Client);

    private async Task<Person> AddAsync(TestAccount admin, string userName, string role = Roles.Member)
    {
        var account = await server.AddUserAsync(admin, userName, role);
        return new Person(account.SignedIn!.User.Id, server.CreateClient(account));
    }

    private static async Task AssertOkAsync(Task<HttpResponseMessage> request)
    {
        var response = await request;
        Assert.True(response.IsSuccessStatusCode,
            $"{response.StatusCode}: {await response.Content.ReadAsStringAsync(Cancellation)}");
    }

    private static async Task AssertProblemAsync(
        Task<HttpResponseMessage> request, HttpStatusCode status, string code) =>
        await TestServer.AssertProblemAsync(await request, status, code);

    private static Task<SyncResult> SyncAsync(Person person, string? tag = null) =>
        TestServer.PostAsync<SyncResult>(person.Client, "/api/sync", new SyncRequest([], tag));

    private static Task<HttpResponseMessage> SaveAsync(Person person, params SavedEntry[] entries) =>
        person.Client.PostAsJsonAsync("/api/entries", new ChangeEntriesRequest(entries, []), Cancellation);

    private static async Task<Guid> CreateSharedAsync(Person person)
    {
        var directory = TestVault.CreateDirectory() with { PermissionSignature = Signature() };
        await AssertOkAsync(person.Client.PostAsJsonAsync("/api/directories", directory, Cancellation));
        return directory.Id;
    }

    private static byte[] Signature() => TestAccount.Random(DataSizes.Signature);

    private static NewPermission Give(Person person, string permission) =>
        new(person.Id, null, null, permission, Signature());

    private static NewPermission GiveGroup(Guid groupId, int version, string permission) =>
        new(null, groupId, version, permission, Signature());

    private static NewSharedKey KeyFor(Person person, int version) =>
        new(version, person.Id, null, 1, TestAccount.Random(DataSizes.SharedKey), Signature());

    private static NewSharedKey KeyForGroup(Guid groupId, int groupVersion, int version) =>
        new(version, null, groupId, groupVersion, TestAccount.Random(DataSizes.SharedKey), Signature());

    private static async Task<long> GetRevisionAsync(Guid directoryId)
    {
        await using var context = TestDatabase.CreateContext();
        return await context.VaultDirectories
            .Where(row => row.Id == directoryId).Select(row => row.AccessRevision).SingleAsync(Cancellation);
    }

    private static async Task<HttpResponseMessage> ChangeAsync(
        Person person, Guid directoryId, int version, NewDirectoryKey? newKey, NewPermission[] permissions,
        params NewSharedKey[] keys) =>
        await person.Client.PutAsJsonAsync(
            $"/api/directories/{directoryId}/access",
            new ChangeDirectoryAccessRequest(
                await GetRevisionAsync(directoryId), version, 1, newKey, permissions, keys),
            Cancellation);

    private static NewDirectoryKey NewKey(long revision) =>
        new(revision, TestAccount.Random(DataSizes.MinContent), Signature());

    private static async Task<Guid> CreateGroupAsync(Person person, string name)
    {
        var request = new CreateGroupRequest(
            Guid.CreateVersion7(), name, 1, NewGroupKey(), Signature(), GroupKeyFor(person));
        await AssertOkAsync(person.Client.PostAsJsonAsync("/api/groups", request, Cancellation));
        return request.Id;
    }

    private static NewGroupKey NewGroupKey() => new(TestAccount.Random(SharingSizes.KemPublicKey), Signature());

    private static NewGroupKeyShare GroupKeyFor(Person person) =>
        new(person.Id, 1, TestAccount.Random(DataSizes.SharedKey), Signature());

    private static async Task<HttpResponseMessage> ChangeGroupAsync(
        Person person, Guid groupId, int version, bool isNewKey, params (Person Person, bool IsManager)[] members)
    {
        await using var context = TestDatabase.CreateContext();
        var revision = await context.UserGroups
            .Where(row => row.Id == groupId).Select(row => row.AccessRevision).SingleAsync(Cancellation);
        return await person.Client.PutAsJsonAsync(
            $"/api/groups/{groupId}/access",
            new ChangeGroupAccessRequest(
                revision, version, 1, isNewKey ? NewGroupKey() : null,
                [.. members.Select(member => new NewMembership(member.Person.Id, member.IsManager, Signature()))],
                [.. members.Select(member => GroupKeyFor(member.Person))]),
            Cancellation);
    }

    [Theory]
    [InlineData(null)]
    [InlineData(Permissions.Read)]
    [InlineData(Permissions.Write)]
    [InlineData(Permissions.Manage)]
    public async Task Permission_decides_what_a_user_can_do(string? permission)
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var directoryId = await CreateSharedAsync(owner);
        var entry = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(owner, entry));
        if (permission is not null)
        {
            await AssertOkAsync(ChangeAsync(owner, directoryId, 1, null, [Give(user, permission)], KeyFor(user, 1)));
        }

        async Task CheckAsync(string needed, Task<HttpResponseMessage> request)
        {
            if (permission is null)
            {
                Assert.Equal(HttpStatusCode.NotFound, (await request).StatusCode);
            }
            else if (Permissions.AtLeast(needed).Contains(permission))
            {
                await AssertOkAsync(request);
            }
            else
            {
                await AssertProblemAsync(request, HttpStatusCode.Forbidden, "permission_needed");
            }
        }

        var synced = await SyncAsync(user);
        Assert.Equal(permission is null ? 0 : 1, synced.Directories.Count);
        Assert.Equal(permission is null ? 0 : 1, synced.Entries.Count);
        Assert.Equal(permission is null ? 0 : 1, synced.Access!.Directories.Count);
        await CheckAsync(Permissions.Read, user.Client.GetAsync($"/api/entries/{entry.Id}/revisions", Cancellation));
        await CheckAsync(
            Permissions.Read, user.Client.GetAsync($"/api/directories/{directoryId}/deleted", Cancellation));
        await CheckAsync(Permissions.Write, SaveAsync(user, TestVault.CreateEntry(directoryId)));
        await CheckAsync(Permissions.Write, user.Client.PostAsJsonAsync(
            "/api/entries", new ChangeEntriesRequest([], [new DeletedEntry(entry.Id, directoryId, 1)]), Cancellation));
        await CheckAsync(Permissions.Manage, user.Client.PutAsJsonAsync(
            $"/api/directories/{directoryId}", TestVault.CreateUpdate(2), Cancellation));
        await CheckAsync(Permissions.Manage, ChangeAsync(user, directoryId, 1, null, []));
        await CheckAsync(Permissions.Manage, user.Client.DeleteAsync($"/api/directories/{directoryId}", Cancellation));
    }

    [Fact]
    public async Task Only_a_manager_can_create_shared_directories_and_groups()
    {
        var admin = await server.ResetAsync();
        var member = await AddAsync(admin, "member");

        await AssertProblemAsync(
            member.Client.PostAsJsonAsync(
                "/api/directories", TestVault.CreateDirectory() with { PermissionSignature = Signature() }, Cancellation),
            HttpStatusCode.Forbidden, "manager_needed");
        await AssertProblemAsync(
            member.Client.PostAsJsonAsync(
                "/api/groups",
                new CreateGroupRequest(
                    Guid.CreateVersion7(), "Group", 1, NewGroupKey(), Signature(), GroupKeyFor(member)),
                Cancellation),
            HttpStatusCode.Forbidden, "manager_needed");
    }

    [Fact]
    public async Task Removing_a_user_needs_a_new_key_and_ends_the_access()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var other = await AddAsync(admin, "other");
        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 1, null, [Give(user, Permissions.Write), Give(other, Permissions.Read)],
            KeyFor(user, 1), KeyFor(other, 1)));
        // Lowering and giving the same again aren't possible with the same key, but raising is
        foreach (var permission in new[] { Permissions.Read, Permissions.Write })
        {
            await AssertProblemAsync(
                ChangeAsync(owner, directoryId, 1, null, [Give(user, permission)]),
                HttpStatusCode.Conflict, "new_key_needed");
        }

        await AssertOkAsync(ChangeAsync(owner, directoryId, 1, null, [Give(other, Permissions.Write)]));
        var entry = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(user, entry));
        NewPermission[] remaining = [Give(owner, Permissions.Manage), Give(other, Permissions.Write)];

        // The version must be the next one, and everyone who remains must get the key
        await AssertProblemAsync(
            ChangeAsync(owner, directoryId, 1, NewKey(2), remaining, KeyFor(owner, 1)),
            HttpStatusCode.Conflict, "keys_changed");
        await AssertProblemAsync(
            ChangeAsync(owner, directoryId, 2, NewKey(3), remaining, KeyFor(owner, 2), KeyFor(other, 2)),
            HttpStatusCode.Conflict, "revision_conflict");
        await AssertProblemAsync(
            ChangeAsync(owner, directoryId, 2, NewKey(2), remaining, KeyFor(owner, 2)),
            HttpStatusCode.BadRequest, "incomplete_access");
        await AssertProblemAsync(
            ChangeAsync(
                owner, directoryId, 2, NewKey(2), remaining, KeyFor(owner, 2), KeyFor(other, 2), KeyFor(other, 3)),
            HttpStatusCode.BadRequest, "incomplete_access");
        await AssertProblemAsync(
            ChangeAsync(
                owner, directoryId, 2, NewKey(2), [Give(other, Permissions.Write)], KeyFor(owner, 2), KeyFor(other, 2)),
            HttpStatusCode.BadRequest, "incomplete_access");
        await AssertOkAsync(
            ChangeAsync(owner, directoryId, 2, NewKey(2), remaining, KeyFor(owner, 2), KeyFor(other, 2)));

        Assert.Empty((await SyncAsync(user)).Directories);
        await AssertProblemAsync(
            SaveAsync(user, TestVault.CreateEntry(directoryId)), HttpStatusCode.NotFound, "directory_not_found");
        // Nothing new is accepted with the key the removed user knows
        await AssertProblemAsync(
            SaveAsync(other, TestVault.CreateEntry(directoryId)), HttpStatusCode.Conflict, "keys_changed");
        await AssertOkAsync(SaveAsync(other, TestVault.CreateEntry(directoryId) with { KeyVersion = 2 }));
        await using var context = TestDatabase.CreateContext();
        Assert.False(await context.DirectoryKeyShares.AnyAsync(row => row.UserKey!.UserId == user.Id, Cancellation));

        // The others still get the earlier permissions, which tell that the user was allowed to save the old entry
        var synced = await SyncAsync(other);
        var access = Assert.Single(synced.Access!.Directories);
        Assert.Equal([1, 2], access.KeyVersions.Select(row => row.KeyVersion));
        Assert.Contains(access.Permissions, row => row.UserId == user.Id && row.KeyVersion == 1);
        Assert.DoesNotContain(access.Permissions, row => row.UserId == user.Id && row.KeyVersion == 2);
        Assert.Contains(synced.Access.Users, row => row.Id == user.Id && row.Keys.Count == 1);
        Assert.Equal([1, 2], Assert.Single(synced.Directories).Keys.Select(key => key.Version));
    }

    [Fact]
    public async Task Access_cannot_be_given_to_the_wrong_recipients()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var directoryId = await CreateSharedAsync(owner);
        var adminPerson = new Person(admin.SignedIn!.User.Id, server.CreateClient(admin));
        var unknown = new Person(Guid.NewGuid(), user.Client);

        foreach (var permission in new[]
        {
            Give(adminPerson, Permissions.Read),
            Give(unknown, Permissions.Read),
            GiveGroup(unknown.Id, 1, Permissions.Read),
            Give(user, Permissions.Read) with { GroupId = user.Id },
            Give(user, Permissions.Read) with { UserId = null },
            Give(user, Permissions.Read) with { GroupKeyVersion = 1 },
        })
        {
            await AssertProblemAsync(
                ChangeAsync(owner, directoryId, 1, null, [permission]), HttpStatusCode.NotFound, "recipient_not_found");
        }

        // A key without a permission, and a permission without a key
        await AssertProblemAsync(
            ChangeAsync(owner, directoryId, 1, null, [], KeyFor(user, 1)),
            HttpStatusCode.BadRequest, "incomplete_access");
        await AssertProblemAsync(
            ChangeAsync(owner, directoryId, 1, null, [Give(user, Permissions.Read)]),
            HttpStatusCode.BadRequest, "incomplete_access");
        Assert.Equal(HttpStatusCode.BadRequest, (await ChangeAsync(
            owner, directoryId, 1, null, [Give(user, "owner")], KeyFor(user, 1))).StatusCode);
        Assert.Empty((await SyncAsync(user)).Directories);

        // A personal directory can't be shared
        var personal = TestVault.CreateDirectory();
        await AssertOkAsync(owner.Client.PostAsJsonAsync("/api/directories", personal, Cancellation));
        await AssertProblemAsync(
            ChangeAsync(owner, personal.Id, 1, null, [Give(user, Permissions.Read)], KeyFor(user, 1)),
            HttpStatusCode.Conflict, "revision_conflict");
    }

    [Fact]
    public async Task Simultaneous_changes_never_leave_an_entry_with_the_old_key()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(
            ChangeAsync(owner, directoryId, 1, null, [Give(user, Permissions.Write)], KeyFor(user, 1)));

        var saving = Enumerable.Range(0, 20)
            .Select(_ => SaveAsync(user, TestVault.CreateEntry(directoryId)))
            .ToList();
        var changes = await Task.WhenAll(Enumerable.Range(0, 3).Select(_ => ChangeAsync(
            owner, directoryId, 2, NewKey(2), [Give(owner, Permissions.Manage)], KeyFor(owner, 2))));
        var changeNumber = Assert.Single((await SyncAsync(owner)).Directories).ChangeNumber;
        var saved = (await Task.WhenAll(saving)).Count(response => response.IsSuccessStatusCode);

        Assert.Single(changes, response => response.IsSuccessStatusCode);
        // Everything that was accepted was already there when the change was done
        Assert.Equal(changeNumber, saved);
        Assert.Equal(saved, (await SyncAsync(owner)).Entries.Count);
    }

    [Fact]
    public async Task Entries_are_encrypted_again_only_after_a_new_key()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var directoryId = await CreateSharedAsync(owner);
        var entry = TestVault.CreateEntry(directoryId);
        var deleted = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(owner, entry, deleted));
        await AssertOkAsync(owner.Client.PostAsJsonAsync(
            "/api/entries", new ChangeEntriesRequest([], [new DeletedEntry(deleted.Id, directoryId, 1)]), Cancellation));
        var before = (await SyncAsync(owner)).Entries.Single(row => row.Id == entry.Id);
        var renewed = TestVault.CreateEntry(directoryId) with { Id = entry.Id, Revision = 2, IsRenewal = true };

        await AssertProblemAsync(SaveAsync(owner, renewed), HttpStatusCode.Conflict, "revision_conflict");
        await AssertOkAsync(
            ChangeAsync(owner, directoryId, 2, NewKey(2), [Give(owner, Permissions.Manage)], KeyFor(owner, 2)));
        await AssertProblemAsync(SaveAsync(owner, renewed), HttpStatusCode.Conflict, "keys_changed");
        renewed = renewed with { KeyVersion = 2 };
        await AssertProblemAsync(
            SaveAsync(owner, renewed with { Id = deleted.Id }), HttpStatusCode.Conflict, "revision_conflict");
        await AssertOkAsync(SaveAsync(owner, renewed));
        await AssertProblemAsync(
            SaveAsync(owner, renewed with { Revision = 3 }), HttpStatusCode.Conflict, "revision_conflict");

        var after = (await SyncAsync(owner)).Entries.Single(row => row.Id == entry.Id);
        Assert.Equal((2, 2, before.SavedAt), (after.Revision, after.KeyVersion, after.SavedAt));
        Assert.Empty((await owner.Client.GetFromJsonAsync<List<SealedEntry>>(
            $"/api/entries/{entry.Id}/revisions", Cancellation))!);
    }

    [Fact]
    public async Task Access_is_sent_only_when_it_has_changed()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var directoryId = await CreateSharedAsync(owner);
        var first = await SyncAsync(owner);
        Assert.NotNull(first.Access);

        await AssertOkAsync(SaveAsync(owner, TestVault.CreateEntry(directoryId)));
        Assert.Null((await SyncAsync(owner, first.AccessTag)).Access);
        await AssertOkAsync(ChangeAsync(owner, directoryId, 1, null, [Give(user, Permissions.Read)], KeyFor(user, 1)));
        var second = await SyncAsync(owner, first.AccessTag);
        Assert.NotEqual(first.AccessTag, second.AccessTag);
        Assert.Equal(2, Assert.Single(second.Access!.Directories).HeldKeys.Count);
    }

    [Fact]
    public async Task Members_of_a_group_can_use_its_directories()
    {
        var admin = await server.ResetAsync();
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var outsider = await AddAsync(admin, "outsider");
        var groupId = await CreateGroupAsync(owner, "Family");
        await AssertOkAsync(ChangeGroupAsync(owner, groupId, 1, false, (user, false)));
        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 1, null, [GiveGroup(groupId, 1, Permissions.Write)], KeyForGroup(groupId, 1, 1)));

        var synced = await SyncAsync(user);
        var key = Assert.Single(Assert.Single(synced.Directories).Keys);
        Assert.Equal((groupId, 1), (key.GroupId, key.RecipientKeyVersion));
        var group = Assert.Single(synced.Access!.Groups);
        // Only the user's own copy of the group's key
        Assert.NotNull(Assert.Single(group.Keys).Share);
        Assert.Equal(2, group.Keys[0].HeldBy.Count);
        await AssertOkAsync(SaveAsync(user, TestVault.CreateEntry(directoryId)));
        Assert.Empty((await SyncAsync(outsider)).Access!.Groups);
        await AssertProblemAsync(
            ChangeGroupAsync(user, groupId, 1, false, (outsider, false)), HttpStatusCode.Forbidden, "manager_needed");
        await AssertProblemAsync(
            ChangeGroupAsync(outsider, groupId, 1, false, (outsider, true)), HttpStatusCode.NotFound, "group_not_found");
        var recipients = await outsider.Client.GetFromJsonAsync<Recipients>("/api/recipients", Cancellation);
        Assert.Null(Assert.Single(Assert.Single(recipients!.Groups).Keys).Share);
        Assert.Equal(3, recipients.Users.Count);
        Assert.DoesNotContain(recipients.Users, row => row.Id == admin.SignedIn!.User.Id);

        // Removing needs a new key for the group, and then for the directory
        await AssertProblemAsync(
            ChangeGroupAsync(owner, groupId, 1, false, (owner, false)), HttpStatusCode.Conflict, "new_key_needed");
        await AssertProblemAsync(
            ChangeGroupAsync(owner, groupId, 2, true, (owner, false)), HttpStatusCode.BadRequest, "incomplete_access");
        await AssertOkAsync(ChangeGroupAsync(owner, groupId, 2, true, (owner, true)));
        Assert.Empty((await SyncAsync(user)).Directories);
        var access = (await SyncAsync(owner)).Access!;
        Assert.True(Assert.Single(access.Directories).NeedsNewKey);
        // The group's earlier key can't be used any more
        await AssertProblemAsync(
            ChangeAsync(
                owner, directoryId, 2, NewKey(2),
                [Give(owner, Permissions.Manage), GiveGroup(groupId, 1, Permissions.Write)],
                KeyFor(owner, 2), KeyForGroup(groupId, 1, 2)),
            HttpStatusCode.NotFound, "recipient_not_found");
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 2, NewKey(2),
            [Give(owner, Permissions.Manage), GiveGroup(groupId, 2, Permissions.Write)],
            KeyFor(owner, 2), KeyForGroup(groupId, 2, 1), KeyForGroup(groupId, 2, 2)));
        Assert.False(Assert.Single((await SyncAsync(owner)).Access!.Directories).NeedsNewKey);
    }

    [Fact]
    public async Task Member_added_by_the_admin_waits_for_a_manager_of_the_group()
    {
        var admin = await server.ResetAsync();
        var adminClient = server.CreateClient(admin);
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var user = await AddAsync(admin, "user");
        var late = await AddAsync(admin, "late");
        var created = await TestServer.PostAsync<AdminGroupInfo>(
            adminClient, "/api/admin/groups", new GroupNameRequest("Family"));
        Task<HttpResponseMessage> AddMemberAsync(Person person, bool isManager) => adminClient.PutAsJsonAsync(
            $"/api/admin/groups/{created.Id}/members/{person.Id}", new AddMemberRequest(isManager), Cancellation);
        await AssertOkAsync(AddMemberAsync(owner, true));
        await AssertOkAsync(AddMemberAsync(user, false));
        await AssertProblemAsync(AddMemberAsync(user, true), HttpStatusCode.Conflict, "already_member");

        // The first key is created by a manager, who approves the others
        await AssertProblemAsync(
            ChangeGroupAsync(user, created.Id, 1, true, (user, true)), HttpStatusCode.Forbidden, "manager_needed");
        await AssertOkAsync(ChangeGroupAsync(owner, created.Id, 1, true, (owner, true), (user, false)));
        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 1, null, [GiveGroup(created.Id, 1, Permissions.Manage)], KeyForGroup(created.Id, 1, 1)));
        Assert.Single((await SyncAsync(user)).Directories);

        // Even as a manager, the new one can't do anything before being approved
        await AssertOkAsync(AddMemberAsync(late, true));
        Assert.Empty((await SyncAsync(late)).Directories);
        await AssertProblemAsync(
            ChangeGroupAsync(late, created.Id, 1, false, (late, true)), HttpStatusCode.Forbidden, "manager_needed");
        Assert.True((await adminClient.GetFromJsonAsync<List<AdminGroupInfo>>("/api/admin/groups", Cancellation))!
            .Single().Members.Single(row => row.UserId == late.Id).IsWaiting);
        await AssertOkAsync(ChangeGroupAsync(owner, created.Id, 1, false, (late, false)));
        Assert.Single((await SyncAsync(late)).Directories);

        // Removing works at once, and the managers are asked for a new key
        var member = $"/api/admin/groups/{created.Id}/members/{late.Id}";
        await AssertOkAsync(adminClient.DeleteAsync(member, Cancellation));
        await AssertProblemAsync(
            adminClient.DeleteAsync(member, Cancellation), HttpStatusCode.NotFound, "user_not_found");
        Assert.Empty((await SyncAsync(late)).Directories);
        Assert.True(Assert.Single((await SyncAsync(owner)).Access!.Groups).NeedsNewKey);
        await AssertProblemAsync(
            ChangeGroupAsync(owner, created.Id, 2, true, (owner, true), (user, false), (late, false)),
            HttpStatusCode.Conflict, "revision_conflict");
        await AssertOkAsync(ChangeGroupAsync(owner, created.Id, 2, true, (owner, true), (user, false)));
        Assert.False(Assert.Single((await SyncAsync(owner)).Access!.Groups).NeedsNewKey);
    }

    [Fact]
    public async Task Disabled_user_makes_a_new_key_needed_and_keeps_the_permission()
    {
        var admin = await server.ResetAsync();
        var adminClient = server.CreateClient(admin);
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var account = await server.AddUserAsync(admin, "user");
        var user = new Person(account.SignedIn!.User.Id, server.CreateClient(account));
        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(ChangeAsync(owner, directoryId, 1, null, [Give(user, Permissions.Read)], KeyFor(user, 1)));
        Task SetEnabledAsync(bool isEnabled) => AssertOkAsync(adminClient.PatchAsJsonAsync(
            $"/api/admin/users/{user.Id}", new UpdateUserRequest(null, null, isEnabled), Cancellation));

        await SetEnabledAsync(false);
        var access = (await SyncAsync(owner)).Access!;
        Assert.True(Assert.Single(access.Directories).NeedsNewKey);
        Assert.False(access.Users.Single(row => row.Id == user.Id).IsActive);
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 2, NewKey(2), [Give(owner, Permissions.Manage), Give(user, Permissions.Read)],
            KeyFor(owner, 2)));

        // After being enabled the user only needs the new key
        await SetEnabledAsync(true);
        await AssertOkAsync(ChangeAsync(owner, directoryId, 2, null, [], KeyFor(user, 2)));
        user = user with
        {
            Client = server.CreateClient(new TestAccount
            {
                UserName = account.UserName,
                Password = account.Password,
                Recovery = account.Recovery,
                Keys = account.Keys,
                SignedIn = await TestServer.PostAsync<SignedIn>(
                    server.CreateClient(), "/api/auth/login", account.ToLogin()),
            }),
        };
        Assert.Equal([1, 2], Assert.Single((await SyncAsync(user)).Directories).Keys.Select(key => key.Version));

        // Someone who has signed nothing can be deleted
        await AssertOkAsync(adminClient.DeleteAsync($"/api/admin/users/{user.Id}", Cancellation));
        Assert.True(Assert.Single((await SyncAsync(owner)).Access!.Directories).NeedsNewKey);
        await AssertProblemAsync(
            adminClient.DeleteAsync($"/api/admin/users/{owner.Id}", Cancellation),
            HttpStatusCode.Conflict, "signatures_in_use");
    }

    [Fact]
    public async Task Admin_can_rename_and_delete_groups()
    {
        var admin = await server.ResetAsync();
        var adminClient = server.CreateClient(admin);
        var owner = await AddAsync(admin, "owner", Roles.Manager);
        var groupId = await CreateGroupAsync(owner, "Family");
        var path = $"/api/admin/groups/{groupId}";
        await AssertProblemAsync(
            adminClient.PostAsJsonAsync("/api/admin/groups", new GroupNameRequest("Family"), Cancellation),
            HttpStatusCode.Conflict, "group_name_taken");
        await AssertOkAsync(adminClient.PatchAsJsonAsync(path, new GroupNameRequest("Work"), Cancellation));
        await AssertProblemAsync(
            adminClient.PutAsJsonAsync(
                $"{path}/members/{admin.SignedIn!.User.Id}", new AddMemberRequest(true), Cancellation),
            HttpStatusCode.NotFound, "user_not_found");

        var directoryId = await CreateSharedAsync(owner);
        await AssertOkAsync(ChangeAsync(
            owner, directoryId, 1, null, [GiveGroup(groupId, 1, Permissions.Read)], KeyForGroup(groupId, 1, 1)));
        await AssertProblemAsync(adminClient.DeleteAsync(path, Cancellation), HttpStatusCode.Conflict, "group_in_use");
        await AssertOkAsync(
            ChangeAsync(owner, directoryId, 2, NewKey(2), [Give(owner, Permissions.Manage)], KeyFor(owner, 2)));
        await AssertOkAsync(adminClient.DeleteAsync(path, Cancellation));
        await AssertProblemAsync(
            adminClient.DeleteAsync(path, Cancellation), HttpStatusCode.NotFound, "group_not_found");

        // The name is free again, and what the group once allowed is still known
        Assert.NotEqual(groupId, await CreateGroupAsync(owner, "Work"));
        Assert.Contains((await SyncAsync(owner)).Access!.Groups, row => row.Id == groupId && row.IsDeleted);
        Assert.Single((await adminClient.GetFromJsonAsync<List<AdminGroupInfo>>("/api/admin/groups", Cancellation))!);
    }
}
