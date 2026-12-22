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

using System.Linq.Expressions;
using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Endpoints;

namespace PasswordKeeper.Server.Vaults;

/// <summary>
/// How much old data is kept, and for how long. The settings are in the <c>VaultHistory</c> section.
/// </summary>
public sealed class VaultHistory
{
    /// <summary>
    /// How many earlier versions of an entry are kept.
    /// </summary>
    public int Revisions { get; set; } = 20;

    /// <summary>
    /// How many days a deleted entry can be restored.
    /// </summary>
    public int DeletedDays { get; set; } = 30;
}

/// <summary>
/// Queries shared by the endpoints of the vault.
/// </summary>
public static class VaultData
{
    /// <summary>
    /// About how many bytes of entries are sent at a time.
    /// </summary>
    public const int PageSize = 2 * 1024 * 1024;

    // For the other values of an entry, so that a page can't have too many small ones
    private const int EntryOverhead = 512;

    /// <summary>
    /// Converts an entry with its content, also a deleted one.
    /// </summary>
    public static Expression<Func<Entry, SealedEntry>> ToSealed { get; } = row => new SealedEntry(
        row.Id, row.DirectoryId, row.Revision, row.DirectoryKeyVersion, row.WrappedEntryKey, row.EncryptedContent,
        row.Signature, new Signer(row.SignedByKey.UserId, row.SignedByKey.KeyVersion),
        row.CreatedAt, row.UpdatedAt, row.DeletedAt);

    /// <summary>
    /// Converts an entry for synchronizing, which leaves out the content of a deleted one.
    /// </summary>
    public static Expression<Func<Entry, SealedEntry>> ToSynchronized { get; } = row => new SealedEntry(
        row.Id, row.DirectoryId, row.Revision, row.DirectoryKeyVersion,
        row.DeletedAt == null ? row.WrappedEntryKey : null, row.DeletedAt == null ? row.EncryptedContent : null,
        row.Signature, new Signer(row.SignedByKey.UserId, row.SignedByKey.KeyVersion),
        row.CreatedAt, row.UpdatedAt, row.DeletedAt);

    /// <summary>
    /// The directories where the user has at least the given permission, also through a group. Every query for directories
    /// or entries must start from here.
    /// </summary>
    public static IQueryable<VaultDirectory> GetDirectories(
        this PasswordKeeperContext context, Guid userId, string permission = Permissions.Read)
    {
        var allowed = Permissions.AtLeast(permission);
        var groupIds = context.GetGroups(userId).Select(row => row.Id);
        return context.VaultDirectories.Where(row => row.OwnerUserId == userId
            || row.DirectoryPermissions.Any(item => item.DirectoryKeyVersion == row.CurrentKeyVersion
                && allowed.Contains(item.Permission)
                && (item.UserId == userId || (item.GroupId != null && groupIds.Contains(item.GroupId.Value)))));
    }

    /// <summary>
    /// Checks a permission to a directory. Returns the reason if the user doesn't have it.
    /// </summary>
    public static async Task<ProblemHttpResult?> CheckPermissionAsync(
        this PasswordKeeperContext context, Guid userId, Guid directoryId, string permission,
        CancellationToken cancellationToken)
    {
        if (await context.GetDirectories(userId, permission).AnyAsync(row => row.Id == directoryId, cancellationToken))
        {
            return null;
        }

        return await context.GetDirectories(userId).AnyAsync(row => row.Id == directoryId, cancellationToken)
            ? ApiProblem.PermissionNeeded()
            : ApiProblem.DirectoryNotFound();
    }

    /// <summary>
    /// The user's latest key, which must sign everything new.
    /// </summary>
    public static async Task<(Guid Id, int Version)> GetSigningKeyAsync(
        this PasswordKeeperContext context, Guid userId, CancellationToken cancellationToken)
    {
        var key = await context.UserKeys
            .Where(row => row.UserId == userId)
            .OrderByDescending(row => row.KeyVersion)
            .Select(row => new { row.Id, row.KeyVersion })
            .FirstAsync(cancellationToken);
        return (key.Id, key.KeyVersion);
    }

    /// <summary>
    /// Counts how many entries from the start of the query fit in the given size. The first one always does.
    /// </summary>
    public static async Task<(int Count, int Size)> MeasurePageAsync(
        this IQueryable<Entry> entries, int size, CancellationToken cancellationToken)
    {
        var lengths = await entries
            .Select(row => row.EncryptedContent.Length)
            .Take((size / EntryOverhead) + 1)
            .ToListAsync(cancellationToken);
        var total = 0;
        var count = 0;
        foreach (var length in lengths)
        {
            if (count > 0 && total + length + EntryOverhead > size)
            {
                break;
            }

            total += length + EntryOverhead;
            count++;
        }

        return (count, total);
    }

    /// <summary>
    /// Erases the contents and the earlier versions of the entries that were deleted before the given time.
    /// </summary>
    /// <remarks>
    /// The rows stay, so that a device that hasn't been used for a long time also learns about the deletion.
    /// </remarks>
    public static async Task EraseDeletedAsync(
        this PasswordKeeperContext context, DateTime before, CancellationToken cancellationToken)
    {
        await context.EntryRevisions
            .Where(row => row.Entry.DeletedAt < before)
            .ExecuteDeleteAsync(cancellationToken);
        await context.Entries
            .Where(row => row.DeletedAt < before && row.EncryptedContent.Length > 0)
            .ExecuteUpdateAsync(row => row
                .SetProperty(entry => entry.EncryptedContent, Array.Empty<byte>())
                .SetProperty(entry => entry.WrappedEntryKey, Array.Empty<byte>()), cancellationToken);
    }
}
