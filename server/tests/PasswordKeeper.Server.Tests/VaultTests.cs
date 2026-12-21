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
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests the directories, the entries and the settings of the users.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class VaultTests(TestServer server)
{
    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private async Task<HttpClient> AddMemberAsync(string userName = "member", TestAccount? admin = null) =>
        server.CreateClient(await server.AddUserAsync(admin ?? await server.ResetAsync(), userName));

    private static async Task AssertOkAsync(Task<HttpResponseMessage> request)
    {
        var response = await request;
        Assert.True(response.IsSuccessStatusCode,
            $"{response.StatusCode}: {await response.Content.ReadAsStringAsync(Cancellation)}");
    }

    private static async Task AssertProblemAsync(
        Task<HttpResponseMessage> request, string code, HttpStatusCode status = HttpStatusCode.Conflict) =>
        await TestServer.AssertProblemAsync(await request, status, code);

    private static async Task<Guid> CreateDirectoryAsync(HttpClient client)
    {
        var directory = TestVault.CreateDirectory();
        await AssertOkAsync(client.PostAsJsonAsync("/api/directories", directory, Cancellation));
        return directory.Id;
    }

    private static Task<HttpResponseMessage> SaveAsync(HttpClient client, params SavedEntry[] entries) =>
        client.PostAsJsonAsync("/api/entries", new ChangeEntriesRequest(entries, []), Cancellation);

    private static Task<HttpResponseMessage> DeleteAsync(HttpClient client, SavedEntry entry) =>
        client.PostAsJsonAsync(
            "/api/entries",
            new ChangeEntriesRequest([], [new DeletedEntry(entry.Id, entry.DirectoryId, entry.Revision)]),
            Cancellation);

    private static SavedEntry Next(SavedEntry entry) =>
        TestVault.CreateEntry(entry.DirectoryId) with { Id = entry.Id, Revision = entry.Revision + 1 };

    private static Task<SyncResult> SyncAsync(HttpClient client, params KnownDirectory[] known) =>
        TestServer.PostAsync<SyncResult>(client, "/api/sync", new SyncRequest(known));

    private static KnownDirectory[] GetKnown(SyncResult result) =>
        [.. result.Directories.Select(directory => new KnownDirectory(directory.Id, directory.ChangeNumber))];

    [Fact]
    public async Task Changes_are_synchronized_to_another_device()
    {
        var client = await AddMemberAsync();
        var directory = TestVault.CreateDirectory();
        await AssertOkAsync(client.PostAsJsonAsync("/api/directories", directory, Cancellation));
        SavedEntry[] entries = [.. Enumerable.Range(0, 3).Select(_ => TestVault.CreateEntry(directory.Id))];
        await AssertOkAsync(SaveAsync(client, entries));

        // Everything on the first time
        var first = await SyncAsync(client);
        var synced = Assert.Single(first.Directories);
        Assert.True(synced.IsPersonal);
        Assert.Equal(directory.Properties, synced.Properties);
        Assert.Equal(directory.Signature, synced.Signature);
        var key = Assert.Single(synced.Keys);
        Assert.Equal((1, 1), (key.Version, key.RecipientKeyVersion));
        Assert.Equal(directory.WrappedKey, key.WrappedKey);
        Assert.Equal(directory.WrappedKeySignature, key.Signature);
        Assert.Equal(synced.SignedBy, key.SignedBy);
        Assert.False(first.HasMore);
        Assert.Equal(entries.Select(entry => entry.Id), first.Entries.Select(entry => entry.Id));
        foreach (var (saved, sealedEntry) in entries.Zip(first.Entries))
        {
            Assert.Equal((1, 1), (sealedEntry.Revision, sealedEntry.KeyVersion));
            Assert.Equal(saved.Content, sealedEntry.Content);
            Assert.Equal(saved.WrappedKey, sealedEntry.WrappedKey);
            Assert.Equal(saved.Signature, sealedEntry.Signature);
            Assert.Equal(synced.SignedBy, sealedEntry.SignedBy);
        }

        // Only what has changed after that. A deleted entry has no content
        var changed = Next(entries[1]);
        await AssertOkAsync(SaveAsync(client, changed));
        await AssertOkAsync(DeleteAsync(client, entries[0]));
        var second = await SyncAsync(client, GetKnown(first));
        Assert.Equal([changed.Id, entries[0].Id], second.Entries.Select(entry => entry.Id));
        Assert.Equal((2, null), (second.Entries[0].Revision, second.Entries[0].DeletedAt));
        Assert.Equal(changed.Content, second.Entries[0].Content);
        Assert.NotNull(second.Entries[1].DeletedAt);
        Assert.Null(second.Entries[1].Content);
        Assert.Null(second.Entries[1].WrappedKey);

        var third = await SyncAsync(client, GetKnown(second));
        Assert.Empty(third.Entries);
        Assert.Single(third.Directories);
    }

    [Fact]
    public async Task Large_vaults_are_synchronized_in_parts()
    {
        var client = await AddMemberAsync();
        var saved = new List<Guid>();
        for (var i = 0; i < 2; i++)
        {
            var directoryId = await CreateDirectoryAsync(client);
            var large = TestVault.CreateEntry(directoryId, DataSizes.MaxEntry);
            await AssertOkAsync(SaveAsync(client, large));
            saved.Add(large.Id);
            for (var j = 0; j < 3; j++)
            {
                SavedEntry[] entries =
                    [.. Enumerable.Range(0, 50).Select(_ => TestVault.CreateEntry(directoryId, 10_000))];
                await AssertOkAsync(SaveAsync(client, entries));
                saved.AddRange(entries.Select(entry => entry.Id));
            }
        }

        var received = new List<Guid>();
        var parts = 0;
        KnownDirectory[] known = [];
        SyncResult result;
        do
        {
            result = await SyncAsync(client, known);
            Assert.NotEmpty(result.Entries);
            Assert.InRange(result.Entries.Sum(entry => entry.Content!.Length), 0, VaultData.PageSize);
            Assert.Equal(2, result.Directories.Count);
            received.AddRange(result.Entries.Select(entry => entry.Id));
            known = GetKnown(result);
            parts++;
        }
        while (result.HasMore);

        Assert.InRange(parts, 3, 5);
        // Each exactly once
        Assert.Equal(saved.Order(), received.Order());
        Assert.Empty((await SyncAsync(client, known)).Entries);
    }

    [Fact]
    public async Task Simultaneous_changes_all_reach_a_device_that_synchronizes_at_the_same_time()
    {
        var client = await AddMemberAsync();
        Guid[] directories = [await CreateDirectoryAsync(client), await CreateDirectoryAsync(client)];
        var received = new List<Guid>();
        KnownDirectory[] known = [];

        async Task ReceiveAsync()
        {
            var result = await SyncAsync(client, known);
            received.AddRange(result.Entries.Select(entry => entry.Id));
            known = GetKnown(result);
        }

        // Both directories in each request and in a different order, which could make the requests wait for each other
        var batches = Enumerable.Range(0, 40)
            .Select(i => Enumerable.Range(i, 6).Select(j => TestVault.CreateEntry(directories[j % 2])).ToArray())
            .ToList();
        var saving = Task.WhenAll(batches.Select(batch => AssertOkAsync(SaveAsync(client, batch))));
        while (!saving.IsCompleted)
        {
            await ReceiveAsync();
        }

        await saving;
        await ReceiveAsync();
        Assert.Equal(batches.SelectMany(batch => batch).Select(entry => entry.Id).Order(), received.Order());
    }

    [Fact]
    public async Task Only_one_of_simultaneous_changes_to_the_same_entry_is_saved()
    {
        var client = await AddMemberAsync();
        var entry = TestVault.CreateEntry(await CreateDirectoryAsync(client));
        await AssertOkAsync(SaveAsync(client, entry));

        var responses = await Task.WhenAll(Enumerable.Range(0, 8).Select(_ => SaveAsync(client, Next(entry))));

        Assert.Single(responses, response => response.IsSuccessStatusCode);
        foreach (var response in responses.Where(response => !response.IsSuccessStatusCode))
        {
            await TestServer.AssertProblemAsync(response, HttpStatusCode.Conflict, "revision_conflict");
        }
    }

    [Fact]
    public async Task Changes_are_saved_all_or_none()
    {
        var client = await AddMemberAsync();
        var directoryId = await CreateDirectoryAsync(client);
        var entry = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(client, entry));
        var before = await SyncAsync(client);
        var valid = TestVault.CreateEntry(directoryId);
        var otherId = Guid.NewGuid();

        await AssertProblemAsync(SaveAsync(client, valid, entry), "revision_conflict");
        await AssertProblemAsync(SaveAsync(client, valid, Next(entry) with { Revision = 3 }), "revision_conflict");
        await AssertProblemAsync(SaveAsync(client, valid, valid), "revision_conflict");
        await AssertProblemAsync(
            SaveAsync(client, valid, TestVault.CreateEntry(directoryId) with { Revision = 2 }), "revision_conflict");
        await AssertProblemAsync(SaveAsync(client, valid, Next(entry) with { KeyVersion = 2 }), "keys_changed");
        await AssertProblemAsync(SaveAsync(client, valid, Next(entry) with { SignedByKeyVersion = 2 }), "keys_changed");
        await AssertProblemAsync(
            SaveAsync(client, valid, TestVault.CreateEntry(otherId)), "directory_not_found", HttpStatusCode.NotFound);
        await AssertProblemAsync(DeleteAsync(client, Next(entry)), "revision_conflict");
        await AssertProblemAsync(DeleteAsync(client, valid), "revision_conflict");

        var after = await SyncAsync(client);
        Assert.Equal(before.Directories[0].ChangeNumber, after.Directories[0].ChangeNumber);
        Assert.Equal(entry.Id, Assert.Single(after.Entries).Id);
    }

    [Fact]
    public async Task Moving_an_entry_makes_a_new_one_in_the_other_directory()
    {
        var client = await AddMemberAsync();
        var entry = TestVault.CreateEntry(await CreateDirectoryAsync(client));
        var otherId = await CreateDirectoryAsync(client);
        await AssertOkAsync(SaveAsync(client, entry));

        // The directory is encrypted with the entry, so the entry itself can't change it
        await AssertProblemAsync(SaveAsync(client, Next(entry) with { DirectoryId = otherId }), "revision_conflict");
        var moved = TestVault.CreateEntry(otherId);
        await AssertOkAsync(client.PostAsJsonAsync(
            "/api/entries",
            new ChangeEntriesRequest([moved], [new DeletedEntry(entry.Id, entry.DirectoryId, 1)]),
            Cancellation));

        var current = (await SyncAsync(client)).Entries.Where(row => row.DeletedAt is null);
        Assert.Equal(moved.Id, Assert.Single(current).Id);
    }

    [Fact]
    public async Task Malformed_data_is_refused()
    {
        var client = await AddMemberAsync();
        var directory = TestVault.CreateDirectory();
        await AssertOkAsync(client.PostAsJsonAsync("/api/directories", directory, Cancellation));
        var entry = TestVault.CreateEntry(directory.Id);

        foreach (var wrong in new[]
        {
            entry with { Content = TestAccount.Random(DataSizes.MinContent - 1) },
            entry with { Content = TestAccount.Random(DataSizes.MaxEntry + 1) },
            entry with { WrappedKey = TestAccount.Random(112) },
            entry with { Signature = TestAccount.Random(65) },
            entry with { Revision = 0 },
        })
        {
            Assert.Equal(HttpStatusCode.BadRequest, (await SaveAsync(client, wrong)).StatusCode);
        }

        SavedEntry[] tooMany = [.. Enumerable.Range(0, 101).Select(_ => TestVault.CreateEntry(directory.Id))];
        Assert.Equal(HttpStatusCode.BadRequest, (await SaveAsync(client, tooMany)).StatusCode);
        await AssertOkAsync(SaveAsync(client, tooMany[1..]));
        await AssertProblemAsync(client.PostAsJsonAsync("/api/directories", directory, Cancellation), "revision_conflict");
        await AssertProblemAsync(
            client.PostAsJsonAsync(
                "/api/directories", TestVault.CreateDirectory() with { SignedByKeyVersion = 2 }, Cancellation),
            "keys_changed");
    }

    [Fact]
    public async Task Other_users_cannot_use_a_personal_directory()
    {
        var admin = await server.ResetAsync();
        var owner = await AddMemberAsync("owner", admin);
        var other = await AddMemberAsync("other", admin);
        var directoryId = await CreateDirectoryAsync(owner);
        var ownDirectoryId = await CreateDirectoryAsync(other);
        var entry = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(owner, entry));

        const HttpStatusCode missing = HttpStatusCode.NotFound;
        await AssertProblemAsync(SaveAsync(other, Next(entry)), "directory_not_found", missing);
        await AssertProblemAsync(SaveAsync(other, TestVault.CreateEntry(directoryId)), "directory_not_found", missing);
        await AssertProblemAsync(DeleteAsync(other, entry), "directory_not_found", missing);
        // The ID of someone else's entry together with an own directory
        await AssertProblemAsync(SaveAsync(other, Next(entry) with { DirectoryId = ownDirectoryId }), "revision_conflict");
        await AssertProblemAsync(DeleteAsync(other, entry with { DirectoryId = ownDirectoryId }), "revision_conflict");
        await AssertProblemAsync(
            other.GetAsync($"/api/entries/{entry.Id}/revisions", Cancellation), "entry_not_found", missing);
        await AssertProblemAsync(
            other.GetAsync($"/api/directories/{directoryId}/deleted", Cancellation), "directory_not_found", missing);
        await AssertProblemAsync(
            other.PutAsJsonAsync($"/api/directories/{directoryId}", TestVault.CreateUpdate(2), Cancellation),
            "directory_not_found", missing);
        await AssertProblemAsync(
            other.DeleteAsync($"/api/directories/{directoryId}", Cancellation), "directory_not_found", missing);
        var synced = await SyncAsync(other, new KnownDirectory(directoryId, 0));
        Assert.Equal(ownDirectoryId, Assert.Single(synced.Directories).Id);
        Assert.Empty(synced.Entries);

        var unchanged = Assert.Single((await SyncAsync(owner)).Entries);
        Assert.Equal((1, entry.Id), (unchanged.Revision, unchanged.Id));
        Assert.Equal(entry.Content, unchanged.Content);
    }

    [Fact]
    public async Task Latest_twenty_earlier_versions_are_kept()
    {
        var client = await AddMemberAsync();
        var entry = TestVault.CreateEntry(await CreateDirectoryAsync(client));
        var versions = new List<SavedEntry> { entry };
        await AssertOkAsync(SaveAsync(client, entry));
        for (var i = 0; i < 24; i++)
        {
            versions.Add(Next(versions[^1]));
            await AssertOkAsync(SaveAsync(client, versions[^1]));
        }

        var kept = await client.GetFromJsonAsync<List<SealedEntry>>($"/api/entries/{entry.Id}/revisions", Cancellation);

        Assert.Equal(Enumerable.Range(5, 20).Reverse().Select(i => (long)i), kept!.Select(row => row.Revision));
        foreach (var row in kept!)
        {
            Assert.Equal(versions[(int)row.Revision - 1].Content, row.Content);
            Assert.Equal(versions[(int)row.Revision - 1].Signature, row.Signature);
        }
    }

    [Fact]
    public async Task Deleted_entry_can_be_restored_until_it_is_erased()
    {
        var client = await AddMemberAsync();
        var directoryId = await CreateDirectoryAsync(client);
        var entry = TestVault.CreateEntry(directoryId);
        await AssertOkAsync(SaveAsync(client, entry));
        await AssertOkAsync(DeleteAsync(client, entry));
        await AssertProblemAsync(DeleteAsync(client, entry), "revision_conflict");
        Task<List<SealedEntry>?> GetDeletedAsync() =>
            client.GetFromJsonAsync<List<SealedEntry>>($"/api/directories/{directoryId}/deleted", Cancellation);

        var deleted = Assert.Single((await GetDeletedAsync())!);
        Assert.Equal(entry.Content, deleted.Content);
        Assert.NotNull(deleted.DeletedAt);
        var restored = Next(entry);
        await AssertOkAsync(SaveAsync(client, restored));
        Assert.Empty((await GetDeletedAsync())!);
        Assert.Null(Assert.Single((await SyncAsync(client)).Entries).DeletedAt);

        // Erased only when old enough
        await AssertOkAsync(DeleteAsync(client, restored));
        await using var context = TestDatabase.CreateContext();
        await context.EraseDeletedAsync(DateTime.UtcNow.AddMinutes(-5), Cancellation);
        Assert.Single((await GetDeletedAsync())!);
        await context.EraseDeletedAsync(DateTime.UtcNow.AddMinutes(5), Cancellation);
        Assert.Empty((await GetDeletedAsync())!);
        Assert.False(await context.EntryRevisions.AnyAsync(row => row.EntryId == entry.Id, Cancellation));
        // Other devices still learn about the deletion
        Assert.NotNull(Assert.Single((await SyncAsync(client)).Entries).DeletedAt);

        await AssertOkAsync(SaveAsync(client, Next(restored)));
        Assert.Empty((await client.GetFromJsonAsync<List<SealedEntry>>(
            $"/api/entries/{entry.Id}/revisions", Cancellation))!);
    }

    [Fact]
    public async Task Directory_can_be_changed_and_deleted()
    {
        var client = await AddMemberAsync();
        var directoryId = await CreateDirectoryAsync(client);
        await AssertOkAsync(SaveAsync(client, TestVault.CreateEntry(directoryId)));
        var path = $"/api/directories/{directoryId}";
        var update = TestVault.CreateUpdate(2);

        await AssertProblemAsync(
            client.PutAsJsonAsync(path, update with { Revision = 3 }, Cancellation), "revision_conflict");
        await AssertProblemAsync(client.PutAsJsonAsync(path, update with { KeyVersion = 2 }, Cancellation), "keys_changed");
        await AssertOkAsync(client.PutAsJsonAsync(path, update, Cancellation));
        await AssertProblemAsync(client.PutAsJsonAsync(path, update, Cancellation), "revision_conflict");
        var directory = Assert.Single((await SyncAsync(client)).Directories);
        Assert.Equal(2, directory.Revision);
        Assert.Equal(update.Properties, directory.Properties);
        Assert.Equal(update.Signature, directory.Signature);

        await AssertOkAsync(client.DeleteAsync(path, Cancellation));
        await AssertProblemAsync(
            client.DeleteAsync(path, Cancellation), "directory_not_found", HttpStatusCode.NotFound);
        var result = await SyncAsync(client, new KnownDirectory(directoryId, 0));
        Assert.Empty(result.Directories);
        Assert.Empty(result.Entries);
    }

    [Fact]
    public async Task Settings_are_saved_one_revision_at_a_time()
    {
        var client = await AddMemberAsync();
        const string path = "/api/me/settings";
        Task<HttpResponseMessage> PutAsync(long revision, byte[] content) =>
            client.PutAsJsonAsync(path, new SaveSettingsRequest(revision, content), Cancellation);

        var settings = await client.GetFromJsonAsync<SealedSettings>(path, Cancellation);
        Assert.Equal(new SealedSettings(0, null), settings);
        var content = TestAccount.Random(DataSizes.MinContent);
        await AssertProblemAsync(PutAsync(2, content), "revision_conflict");
        await AssertOkAsync(PutAsync(1, content));
        await AssertProblemAsync(PutAsync(1, content), "revision_conflict");
        content = TestAccount.Random(DataSizes.MinContent);
        await AssertOkAsync(PutAsync(2, content));

        settings = await client.GetFromJsonAsync<SealedSettings>(path, Cancellation);
        Assert.Equal(2, settings!.Revision);
        Assert.Equal(content, settings.Content);
    }

    [Fact]
    public async Task User_with_personal_data_can_be_deleted()
    {
        var admin = await server.ResetAsync();
        var member = await server.AddUserAsync(admin, "member");
        var client = server.CreateClient(member);
        var entry = TestVault.CreateEntry(await CreateDirectoryAsync(client));
        await AssertOkAsync(SaveAsync(client, entry));
        await AssertOkAsync(SaveAsync(client, Next(entry)));

        await AssertOkAsync(
            server.CreateClient(admin).DeleteAsync($"/api/admin/users/{member.SignedIn!.User.Id}", Cancellation));

        await using var context = TestDatabase.CreateContext();
        Assert.False(await context.Entries.AnyAsync(row => row.Id == entry.Id, Cancellation));
        Assert.False(await context.VaultDirectories.AnyAsync(row => row.Id == entry.DirectoryId, Cancellation));
    }
}

/// <summary>
/// Random data of the right sizes, as only the app can tell if it is real.
/// </summary>
public static class TestVault
{
    public static CreateDirectoryRequest CreateDirectory() => new(
        Guid.CreateVersion7(), TestAccount.Random(DataSizes.MinContent), TestAccount.Random(DataSizes.Signature),
        TestAccount.Random(DataSizes.SharedKey), TestAccount.Random(DataSizes.Signature), 1);

    public static UpdateDirectoryRequest CreateUpdate(long revision) => new(
        revision, 1, TestAccount.Random(DataSizes.MinContent), TestAccount.Random(DataSizes.Signature), 1);

    public static SavedEntry CreateEntry(Guid directoryId, int size = DataSizes.MinContent) => new(
        Guid.CreateVersion7(), directoryId, 1, 1, TestAccount.Random(DataSizes.WrappedKey), TestAccount.Random(size),
        TestAccount.Random(DataSizes.Signature), 1);
}
