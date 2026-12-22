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

using System.Data;
using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.AspNetCore.Mvc;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Options;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// Synchronizing and changing the entries.
/// </summary>
public static class EntryEndpoints
{
    public static void MapEntryEndpoints(this IEndpointRouteBuilder api)
    {
        api.MapPost("/sync", SyncAsync).RequireAuthorization(Policies.Vault);

        var entries = api.MapGroup("/entries").RequireAuthorization(Policies.Vault);
        entries.MapPost("", ChangeEntriesAsync)
            .WithMetadata(new RequestSizeLimitAttribute(DataSizes.MaxChangesRequest));
        entries.MapGet("/{id:guid}/revisions", GetRevisionsAsync);
    }

    /// <summary>
    /// Gets the directories, and the entries that have changed since the last time.
    /// </summary>
    private static async Task<SyncResult> SyncAsync(
        SyncRequest request, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        // Everything is read as it was at the same moment
        await using var transaction = await context.Database.BeginTransactionAsync(
            IsolationLevel.RepeatableRead, cancellationToken);
        var groupIds = context.GetGroups(userId).Select(row => row.Id);
        var directories = await context.GetDirectories(userId)
            .OrderBy(row => row.Id)
            .Select(row => new SyncedDirectory(
                row.Id, row.OwnerUserId != null, row.ChangeNumber, row.Revision, row.CurrentKeyVersion,
                row.EncryptedProperties, row.Signature,
                new Signer(row.SignedByKey.UserId, row.SignedByKey.KeyVersion),
                row.DirectoryKeyShares
                    .Where(share => share.UserKey!.UserId == userId
                        || (groupIds.Contains(share.GroupKey!.GroupId)
                            && share.GroupKey.GroupKeyShares.Any(key => key.UserKey.UserId == userId)))
                    .OrderBy(share => share.KeyVersion)
                    .Select(share => new SharedKey(
                        share.KeyVersion,
                        share.UserKey == null ? share.GroupKey!.KeyVersion : share.UserKey.KeyVersion,
                        share.WrappedDirectoryKey, share.Signature,
                        new Signer(share.SignedByKey.UserId, share.SignedByKey.KeyVersion),
                        share.GroupKey == null ? null : share.GroupKey.GroupId))
                    .ToList()))
            .ToListAsync(cancellationToken);

        var known = request.Directories
            .GroupBy(directory => directory.Id)
            .ToDictionary(group => group.Key, group => group.Min(directory => directory.ChangeNumber));
        var entries = new List<SealedEntry>();
        var left = VaultData.PageSize;
        var hasMore = false;
        for (var i = 0; i < directories.Count; i++)
        {
            var directory = directories[i];
            var reached = known.GetValueOrDefault(directory.Id);
            if (reached >= directory.ChangeNumber)
            {
                continue;
            }

            if (left > 0)
            {
                var since = reached;
                var changed = context.Entries
                    .Where(row => row.DirectoryId == directory.Id && row.ChangeNumber > since)
                    .OrderBy(row => row.ChangeNumber);
                var (count, size) = await changed.MeasurePageAsync(left, cancellationToken);
                left -= size;
                entries.AddRange(
                    await changed.Take(count).Select(VaultData.ToSynchronized).ToListAsync(cancellationToken));
                reached = await changed.Take(count).MaxAsync(row => row.ChangeNumber, cancellationToken);
            }

            if (reached < directory.ChangeNumber)
            {
                directories[i] = directory with { ChangeNumber = reached };
                hasMore = true;
                left = 0;
            }
        }

        var access = await context.GetAccessAsync(userId, cancellationToken);
        var tag = access.GetTag();
        return new SyncResult(directories, entries, hasMore, tag, tag == request.AccessTag ? null : access);
    }

    /// <summary>
    /// Saves and deletes entries. A new, changed or restored entry gets the next revision, so a change made to an old
    /// one is noticed.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> ChangeEntriesAsync(
        ChangeEntriesRequest request, HttpContext http, PasswordKeeperContext context, TimeProvider time,
        IOptions<VaultHistory> history, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var signingKey = await context.GetSigningKeyAsync(userId, cancellationToken);
        if (request.Saved.Any(entry => entry.SignedByKeyVersion != signingKey.Version))
        {
            return ApiProblem.KeysChanged();
        }

        await using var transaction = await context.Database.BeginTransactionAsync(cancellationToken);

        // Reserving the change numbers also locks the directories until the end. They are locked in the same order each
        // time, as two requests could otherwise wait for each other
        var changeCounts = request.Saved.Select(entry => entry.DirectoryId)
            .Concat(request.Deleted.Select(entry => entry.DirectoryId))
            .CountBy(directoryId => directoryId)
            .OrderBy(item => item.Key);
        var directories = new Dictionary<Guid, LockedDirectory>();
        foreach (var (directoryId, count) in changeCounts)
        {
            // The permission is checked again after locking, as it may have been removed while waiting
            if (await CheckAsync() is { } problem)
            {
                return problem;
            }

            var directory = context.VaultDirectories.Where(row => row.Id == directoryId);
            await directory.ExecuteUpdateAsync(
                row => row.SetProperty(item => item.ChangeNumber, item => item.ChangeNumber + count), cancellationToken);
            if (await CheckAsync() is { } newProblem)
            {
                return newProblem;
            }

            Task<ProblemHttpResult?> CheckAsync() =>
                context.CheckPermissionAsync(userId, directoryId, Permissions.Write, cancellationToken);

            var state = await directory
                .Select(row => new { row.CurrentKeyVersion, row.ChangeNumber })
                .SingleAsync(cancellationToken);
            directories.Add(directoryId, new LockedDirectory(state.CurrentKeyVersion, state.ChangeNumber - count));
        }

        var ids = request.Saved.Select(entry => entry.Id).Concat(request.Deleted.Select(entry => entry.Id)).ToList();
        var entries = await context.Entries
            .Where(row => ids.Contains(row.Id))
            .ToDictionaryAsync(row => row.Id, cancellationToken);
        var now = time.GetUtcNow().UtcDateTime;
        foreach (var saved in request.Saved)
        {
            var directory = directories[saved.DirectoryId];
            if (saved.KeyVersion != directory.KeyVersion)
            {
                return ApiProblem.KeysChanged();
            }

            if (entries.TryGetValue(saved.Id, out var entry))
            {
                if (entry.DirectoryId != saved.DirectoryId || entry.Revision != saved.Revision - 1)
                {
                    return ApiProblem.RevisionConflict();
                }

                if (!saved.IsRenewal)
                {
                    KeepRevision(context, entry);
                    entry.UpdatedAt = now;
                }
                else if (entry.DirectoryKeyVersion == directory.KeyVersion || entry.DeletedAt is not null)
                {
                    // Someone else has already done it, or the entry isn't in use
                    return ApiProblem.RevisionConflict();
                }
            }
            else if (saved.Revision == 1 && !saved.IsRenewal)
            {
                entry = new Entry { Id = saved.Id, DirectoryId = saved.DirectoryId, CreatedAt = now, UpdatedAt = now };
                entries.Add(entry.Id, entry);
                context.Entries.Add(entry);
            }
            else
            {
                return ApiProblem.RevisionConflict();
            }

            entry.Revision = saved.Revision;
            entry.DirectoryKeyVersion = saved.KeyVersion;
            entry.WrappedEntryKey = saved.WrappedKey;
            entry.EncryptedContent = saved.Content;
            entry.Signature = saved.Signature;
            entry.SignedByKeyId = signingKey.Id;
            entry.DeletedAt = null;
            entry.ChangeNumber = directory.TakeChangeNumber();
        }

        foreach (var deleted in request.Deleted)
        {
            if (!entries.TryGetValue(deleted.Id, out var entry) || entry.DirectoryId != deleted.DirectoryId
                || entry.Revision != deleted.Revision || entry.DeletedAt is not null)
            {
                return ApiProblem.RevisionConflict();
            }

            entry.DeletedAt = now;
            entry.ChangeNumber = directories[deleted.DirectoryId].TakeChangeNumber();
        }

        if (await context.TrySaveAsync(cancellationToken) is not null)
        {
            // Someone else has just used the same ID
            return ApiProblem.RevisionConflict();
        }

        var revisions = history.Value.Revisions;
        await context.EntryRevisions
            .Where(row => ids.Contains(row.EntryId) && row.Revision < row.Entry.Revision - revisions)
            .ExecuteDeleteAsync(cancellationToken);
        await transaction.CommitAsync(cancellationToken);
        return TypedResults.NoContent();
    }

    private static void KeepRevision(PasswordKeeperContext context, Entry entry)
    {
        // Nothing is left of an entry that was deleted a long time ago
        if (entry.EncryptedContent.Length > 0)
        {
            context.EntryRevisions.Add(new EntryRevision
            {
                EntryId = entry.Id,
                Revision = entry.Revision,
                DirectoryKeyVersion = entry.DirectoryKeyVersion,
                WrappedEntryKey = entry.WrappedEntryKey,
                EncryptedContent = entry.EncryptedContent,
                Signature = entry.Signature,
                SignedByKeyId = entry.SignedByKeyId,
                CreatedAt = entry.UpdatedAt,
            });
        }
    }

    /// <summary>
    /// Gets the earlier versions of an entry, the latest first.
    /// </summary>
    private static async Task<Results<Ok<List<SealedEntry>>, ProblemHttpResult>> GetRevisionsAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var entry = context.GetDirectories(userId).SelectMany(row => row.Entries).Where(row => row.Id == id);
        if (!await entry.AnyAsync(cancellationToken))
        {
            return ApiProblem.EntryNotFound();
        }

        return TypedResults.Ok(await entry
            .SelectMany(row => row.EntryRevisions)
            .OrderByDescending(row => row.Revision)
            .Select(row => new SealedEntry(
                row.EntryId, row.Entry.DirectoryId, row.Revision, row.DirectoryKeyVersion,
                row.WrappedEntryKey, row.EncryptedContent, row.Signature,
                new Signer(row.SignedByKey.UserId, row.SignedByKey.KeyVersion),
                row.Entry.CreatedAt, row.CreatedAt, null))
            .ToListAsync(cancellationToken));
    }

    /// <summary>
    /// A directory whose entries are being changed, and the last change number that has been used.
    /// </summary>
    private sealed class LockedDirectory(int keyVersion, long changeNumber)
    {
        public int KeyVersion => keyVersion;

        public long TakeChangeNumber() => ++changeNumber;
    }
}
