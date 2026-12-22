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
/// What a user or a group may do in a directory, as in the database. Each includes the ones before it.
/// </summary>
public static class Permissions
{
    public const string Read = "read";
    public const string Write = "write";
    public const string Manage = "manage";

    private static readonly string[] Ordered = [Read, Write, Manage];

    /// <summary>
    /// The given permission and the higher ones.
    /// </summary>
    public static string[] AtLeast(string permission) => Ordered[Array.IndexOf(Ordered, permission)..];

    public static bool IsHigher(string permission, string than) =>
        Array.IndexOf(Ordered, permission) > Array.IndexOf(Ordered, than);
}

/// <summary>
/// The sizes of the data about sharing.
/// </summary>
public static class SharingSizes
{
    public const int KemPublicKey = 1216;
    public const int MaxGroupName = 100;
    public const int MaxRecipients = 500;
    public const int MaxKeys = 5000;

    /// <summary>
    /// The largest request that changes who has access.
    /// </summary>
    public const int MaxRequest = 10 * 1024 * 1024;
}

/// <summary>
/// Changes who can use a shared directory.
/// </summary>
/// <remarks>
/// Without a new key, permissions can only be added or raised. Removing or lowering one needs a new key, and then the
/// request has all permissions that remain. Afterwards every active recipient must have all versions of the key.
/// </remarks>
/// <param name="AccessRevision">The latest one the app has seen.</param>
/// <param name="KeyVersion">The current version of the key, or the next one with a new key.</param>
public sealed record ChangeDirectoryAccessRequest(
    long AccessRevision,
    [property: Range(1, int.MaxValue)] int KeyVersion,
    int SignedByKeyVersion,
    NewDirectoryKey? NewKey,
    [property: Required, MaxLength(SharingSizes.MaxRecipients)] IReadOnlyList<NewPermission> Permissions,
    [property: Required, MaxLength(SharingSizes.MaxKeys)] IReadOnlyList<NewSharedKey> Keys);

/// <summary>
/// The properties of the directory, encrypted with its new key.
/// </summary>
public sealed record NewDirectoryKey(
    [property: Range(2, long.MaxValue)] long Revision,
    [property: Required, Length(DataSizes.MinContent, DataSizes.MaxProperties)] byte[] Properties,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

/// <summary>
/// A permission for either a user or a group. For a group it is given to those who have the version of its key.
/// </summary>
public sealed record NewPermission(
    Guid? UserId,
    Guid? GroupId,
    int? GroupKeyVersion,
    [property: Required, AllowedValues(Permissions.Read, Permissions.Write, Permissions.Manage)] string Permission,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

/// <summary>
/// A version of the directory key, encrypted for either a user or a group.
/// </summary>
public sealed record NewSharedKey(
    int KeyVersion,
    Guid? UserId,
    Guid? GroupId,
    int RecipientKeyVersion,
    [property: Required, Length(DataSizes.SharedKey, DataSizes.SharedKey)] byte[] WrappedKey,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

/// <summary>
/// A new group, whose only member is the one who creates it. The app chooses the ID, as it is signed with the key.
/// </summary>
public sealed record CreateGroupRequest(
    Guid Id,
    [property: Required, StringLength(SharingSizes.MaxGroupName)] string Name,
    int SignedByKeyVersion,
    [property: Required] NewGroupKey Key,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] MembershipSignature,
    [property: Required] NewGroupKeyShare Share);

/// <summary>
/// Changes the members of a group, in the same way as the permissions of a directory. The first key of a group created
/// by the admin is version 1.
/// </summary>
public sealed record ChangeGroupAccessRequest(
    long AccessRevision,
    [property: Range(1, int.MaxValue)] int KeyVersion,
    int SignedByKeyVersion,
    NewGroupKey? NewKey,
    [property: Required, MaxLength(SharingSizes.MaxRecipients)] IReadOnlyList<NewMembership> Members,
    [property: Required, MaxLength(SharingSizes.MaxRecipients)] IReadOnlyList<NewGroupKeyShare> Keys);

public sealed record NewGroupKey(
    [property: Required, Length(SharingSizes.KemPublicKey, SharingSizes.KemPublicKey)] byte[] KemPublicKey,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

public sealed record NewMembership(
    Guid UserId,
    bool IsManager,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

/// <summary>
/// The private key of the group, encrypted for a member.
/// </summary>
public sealed record NewGroupKeyShare(
    Guid UserId,
    int RecipientKeyVersion,
    [property: Required, Length(DataSizes.SharedKey, DataSizes.SharedKey)] byte[] WrappedKey,
    [property: Required, Length(DataSizes.Signature, DataSizes.Signature)] byte[] Signature);

/// <summary>
/// Who can use the shared directories, with the signatures that prove it. The app checks them itself.
/// </summary>
public sealed record AccessState(
    IReadOnlyList<DirectoryAccess> Directories,
    IReadOnlyList<GroupAccess> Groups,
    IReadOnlyList<PublicUser> Users);

/// <summary>
/// The access to a shared directory. The permissions of the earlier key versions tell who could save the older entries.
/// </summary>
public sealed record DirectoryAccess(
    Guid Id,
    long AccessRevision,
    bool NeedsNewKey,
    IReadOnlyList<KeyCreator> KeyVersions,
    IReadOnlyList<SignedPermission> Permissions,
    IReadOnlyList<HeldKey> HeldKeys);

public sealed record KeyCreator(int KeyVersion, Signer CreatedBy);

public sealed record SignedPermission(
    int KeyVersion,
    Guid? UserId,
    Guid? GroupId,
    int? GroupKeyVersion,
    string Permission,
    byte[] Signature,
    Signer SignedBy);

/// <summary>
/// Tells that a user or a group has been given a version of the directory key.
/// </summary>
public sealed record HeldKey(int KeyVersion, Guid? UserId, Guid? GroupId, int RecipientKeyVersion);

/// <summary>
/// A group. The members are those the server lets in. One without a signed membership waits for a manager's approval.
/// </summary>
public sealed record GroupAccess(
    Guid Id,
    string Name,
    bool IsDeleted,
    int KeyVersion,
    long AccessRevision,
    bool NeedsNewKey,
    IReadOnlyList<GroupKeyInfo> Keys,
    IReadOnlyList<SignedMembership> Memberships,
    IReadOnlyList<GroupMemberInfo> Members);

/// <summary>
/// A version of the group's key, who has its private key, and that key encrypted for the user who asks.
/// </summary>
public sealed record GroupKeyInfo(
    int KeyVersion,
    byte[] KemPublicKey,
    byte[] Signature,
    Signer CreatedBy,
    IReadOnlyList<Guid> HeldBy,
    SharedKey? Share);

public sealed record SignedMembership(
    int KeyVersion, Guid UserId, bool IsManager, byte[] Signature, Signer SignedBy);

public sealed record GroupMemberInfo(Guid UserId, bool IsManager);

/// <summary>
/// A user and their public keys.
/// </summary>
public sealed record PublicUser(
    Guid Id,
    string UserName,
    string DisplayName,
    bool IsActive,
    IReadOnlyList<PublicKeys> Keys);

public sealed record PublicKeys(int Version, byte[] KemPublicKey, byte[] SigningPublicKey, byte[] Signature);

/// <summary>
/// The users and the groups that a directory can be shared with.
/// </summary>
public sealed record Recipients(IReadOnlyList<GroupAccess> Groups, IReadOnlyList<PublicUser> Users);

/// <summary>
/// A group, as the admin sees it.
/// </summary>
/// <param name="HasKey">Whether the app of a manager of the group has taken it into use.</param>
public sealed record AdminGroupInfo(
    Guid Id, string Name, bool HasKey, DateTime CreatedAt, IReadOnlyList<AdminGroupMember> Members);

public sealed record AdminGroupMember(Guid UserId, bool IsManager, bool IsWaiting);

public sealed record GroupNameRequest(
    [property: Required, StringLength(SharingSizes.MaxGroupName)] string Name);

public sealed record AddMemberRequest(bool IsManager);
