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

using System.ComponentModel.DataAnnotations;

namespace PasswordKeeper.Server.Vaults;

/// <summary>
/// The sizes of the encrypted data. The app pads the contents, and the encryption adds 81 bytes.
/// </summary>
public static class DataSizes
{
    public const int WrappedKey = 113;
    public const int SharedKey = 1169;
    public const int Signature = 64;
    public const int MinContent = 256 + 81;
    public const int MaxEntry = (1024 * 1024) + 81;
    public const int MaxProperties = (64 * 1024) + 81;
    public const int MaxSettings = (256 * 1024) + 81;

    /// <summary>
    /// How many entries can be saved, and how many deleted, in one request.
    /// </summary>
    public const int MaxChanges = 100;

    /// <summary>
    /// The largest request that changes entries.
    /// </summary>
    public const int MaxChangesRequest = 2 * 1024 * 1024;
}

/// <summary>
/// A directory of the user. The app chooses the ID, as it is encrypted with the content.
/// </summary>
/// <param name="PermissionSignature">Only for a shared directory: the signature of the creator's own permission.</param>
public sealed record CreateDirectoryRequest(
    Guid Id,
    [property: Required, Length(DataSizes.MinContent, DataSizes.MaxProperties)] byte[] Properties,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature,
    [property: Required, Length(DataSizes.SharedKey, DataSizes.SharedKey)] byte[] WrappedKey,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] WrappedKeySignature,
    int SignedByKeyVersion,
    [property: Length(DataSizes.Signature, DataSizes.Signature)] byte[]? PermissionSignature = null);

public sealed record UpdateDirectoryRequest(
    [property: Range(2, long.MaxValue)] long Revision,
    int KeyVersion,
    [property: Required, Length(DataSizes.MinContent, DataSizes.MaxProperties)] byte[] Properties,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature,
    int SignedByKeyVersion);

/// <summary>
/// Changes that are all saved, or none of them.
/// </summary>
public sealed record ChangeEntriesRequest(
    [property: Required, MaxLength(DataSizes.MaxChanges)] IReadOnlyList<SavedEntry> Saved,
    [property: Required, MaxLength(DataSizes.MaxChanges)] IReadOnlyList<DeletedEntry> Deleted);

/// <summary>
/// A new entry, whose revision is 1, or the next revision of an entry. The latter also restores a deleted entry.
/// </summary>
/// <param name="IsRenewal">
/// The same content, encrypted again with the new key of the directory. The version it replaces isn't kept.
/// </param>
public sealed record SavedEntry(
    Guid Id,
    Guid DirectoryId,
    [property: Range(1, long.MaxValue)] long Revision,
    int KeyVersion,
    [property: Required, Length(DataSizes.WrappedKey, DataSizes.WrappedKey)] byte[] WrappedKey,
    [property: Required, Length(DataSizes.MinContent, DataSizes.MaxEntry)] byte[] Content,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature,
    int SignedByKeyVersion,
    bool IsRenewal = false);

/// <summary>
/// An entry to delete. The revision is the latest one the user has seen.
/// </summary>
public sealed record DeletedEntry(Guid Id, Guid DirectoryId, long Revision);

/// <summary>
/// The directories the app already has, the change number it has reached in each, and the tag of the access it has.
/// </summary>
public sealed record SyncRequest(
    [property: Required] IReadOnlyList<KnownDirectory> Directories, string? AccessTag = null);

public sealed record KnownDirectory(Guid Id, long ChangeNumber);

/// <summary>
/// All directories of the user, and the entries that have changed. The entries of a directory that isn't here are gone.
/// </summary>
/// <param name="Access">Who can use the shared directories, or null if it hasn't changed.</param>
public sealed record SyncResult(
    IReadOnlyList<SyncedDirectory> Directories,
    IReadOnlyList<SealedEntry> Entries,
    bool HasMore,
    string AccessTag,
    AccessState? Access);

/// <summary>
/// A directory. The change number is the one to continue from the next time.
/// </summary>
public sealed record SyncedDirectory(
    Guid Id,
    bool IsPersonal,
    long ChangeNumber,
    long Revision,
    int KeyVersion,
    byte[] Properties,
    byte[] Signature,
    Signer SignedBy,
    IReadOnlyList<SharedKey> Keys);

/// <summary>
/// A version of a key, encrypted for a version of the user's own key, or of the key of a group.
/// </summary>
public sealed record SharedKey(
    int Version, int RecipientKeyVersion, byte[] WrappedKey, byte[] Signature, Signer SignedBy, Guid? GroupId);

/// <summary>
/// Whose key signed something.
/// </summary>
public sealed record Signer(Guid UserId, int KeyVersion);

/// <summary>
/// An encrypted entry. When synchronizing, a deleted one has no content.
/// </summary>
public sealed record SealedEntry(
    Guid Id,
    Guid DirectoryId,
    long Revision,
    int KeyVersion,
    byte[]? WrappedKey,
    byte[]? Content,
    byte[] Signature,
    Signer SignedBy,
    DateTime CreatedAt,
    DateTime SavedAt,
    DateTime? DeletedAt);

/// <summary>
/// The encrypted settings of a user. Before the first save, the revision is 0 and there is no content.
/// </summary>
public sealed record SealedSettings(long Revision, byte[]? Content);

public sealed record SaveSettingsRequest(
    [property: Range(1, long.MaxValue)] long Revision,
    [property: Required, Length(DataSizes.MinContent, DataSizes.MaxSettings)] byte[] Content);
