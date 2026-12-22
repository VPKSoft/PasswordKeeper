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

using System.Security.Cryptography;
using System.Text.Json;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;

namespace PasswordKeeper.Server.Vaults;

/// <summary>
/// Queries about who can use the shared directories.
/// </summary>
public static class SharingData
{
    /// <summary>
    /// The groups the user has been approved to. Someone the admin has only added isn't in yet.
    /// </summary>
    public static IQueryable<UserGroup> GetGroups(this PasswordKeeperContext context, Guid userId) =>
        context.UserGroups.Where(row => row.DeletedAt == null
            && row.GroupMembers.Any(member => member.UserId == userId)
            && row.GroupMemberships.Any(
                member => member.UserId == userId && member.KeyVersion == row.CurrentKeyVersion));

    /// <summary>
    /// Tells if the user can change the members of a group. The first key of a group is created by one of the managers
    /// the admin has chosen.
    /// </summary>
    public static Task<bool> CanManageGroupAsync(
        this PasswordKeeperContext context, Guid groupId, Guid userId, CancellationToken cancellationToken) =>
        context.UserGroups.AnyAsync(row => row.Id == groupId && row.DeletedAt == null
            && row.GroupMembers.Any(
                member => member.UserId == userId && (row.CurrentKeyVersion > 0 || member.IsManager))
            && (row.CurrentKeyVersion == 0 || row.GroupMemberships.Any(member =>
                member.UserId == userId && member.KeyVersion == row.CurrentKeyVersion && member.IsManager)),
            cancellationToken);

    /// <summary>
    /// Gets everything the app needs to check who can use the user's shared directories and groups.
    /// </summary>
    public static async Task<AccessState> GetAccessAsync(
        this PasswordKeeperContext context, Guid userId, CancellationToken cancellationToken)
    {
        var shared = context.GetDirectories(userId).Where(row => row.OwnerUserId == null);
        var directories = await shared
            .OrderBy(row => row.Id)
            .Select(row => new DirectoryAccess(
                row.Id, row.AccessRevision, row.NeedsNewKey,
                row.DirectoryKeyVersions
                    .OrderBy(version => version.KeyVersion)
                    .Select(version => new KeyCreator(
                        version.KeyVersion, new Signer(version.CreatedByKey.UserId, version.CreatedByKey.KeyVersion)))
                    .ToList(),
                row.DirectoryPermissions
                    .OrderBy(permission => permission.DirectoryKeyVersion).ThenBy(permission => permission.Id)
                    .Select(permission => new SignedPermission(
                        permission.DirectoryKeyVersion, permission.UserId, permission.GroupId,
                        permission.GroupKeyVersion, permission.Permission, permission.Signature,
                        new Signer(permission.SignedByKey.UserId, permission.SignedByKey.KeyVersion)))
                    .ToList(),
                row.DirectoryKeyShares
                    .OrderBy(share => share.KeyVersion).ThenBy(share => share.Id)
                    .Select(share => new HeldKey(
                        share.KeyVersion,
                        share.UserKey == null ? null : share.UserKey.UserId,
                        share.GroupKey == null ? null : share.GroupKey.GroupId,
                        share.UserKey == null ? share.GroupKey!.KeyVersion : share.UserKey.KeyVersion))
                    .ToList()))
            .AsSplitQuery()
            .ToListAsync(cancellationToken);

        // Also a group whose permission has been removed, as its members may have saved some of the entries
        var groupIds = shared
            .SelectMany(row => row.DirectoryPermissions)
            .Where(permission => permission.GroupId != null)
            .Select(permission => permission.GroupId!.Value);
        var groups = await context.UserGroups
            .Where(row => groupIds.Contains(row.Id)
                || (row.DeletedAt == null && row.GroupMembers.Any(member => member.UserId == userId)))
            .GetInfoAsync(userId, cancellationToken);

        var userIds = directories.SelectMany(GetUserIds).Concat(groups.SelectMany(GetUserIds)).ToHashSet();
        return new AccessState(
            directories, groups,
            await context.Users.Where(row => userIds.Contains(row.Id)).GetPublicAsync(cancellationToken));
    }

    /// <summary>
    /// Gets everyone who can be given access. Also the disabled members of the groups, as they may have signed something.
    /// </summary>
    public static async Task<Recipients> GetRecipientsAsync(
        this PasswordKeeperContext context, Guid userId, CancellationToken cancellationToken)
    {
        var groups = await context.UserGroups
            .Where(row => row.DeletedAt == null && row.CurrentKeyVersion > 0)
            .GetInfoAsync(userId, cancellationToken);
        var userIds = groups.SelectMany(GetUserIds).ToHashSet();
        return new Recipients(
            groups,
            await context.Users
                .Where(row => (row.Status == UserStatus.Active && row.UserKeys.Count > 0) || userIds.Contains(row.Id))
                .GetPublicAsync(cancellationToken));
    }

    /// <summary>
    /// A short value that changes when the access does, so that the app gets it only then.
    /// </summary>
    public static string GetTag(this AccessState access) =>
        Convert.ToBase64String(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(access, JsonSerializerOptions.Web)));

    /// <summary>
    /// Asks the managers' apps for new keys, because the user loses their access or can no longer sign in.
    /// </summary>
    public static async Task RequireNewKeysForUserAsync(
        this PasswordKeeperContext context, Guid userId, CancellationToken cancellationToken)
    {
        await context.VaultDirectories
            .Where(row => row.DirectoryPermissions.Any(permission =>
                permission.UserId == userId && permission.DirectoryKeyVersion == row.CurrentKeyVersion))
            .RequireNewKeysAsync(cancellationToken);
        await context.UserGroups
            .Where(row => row.GroupMemberships.Any(member =>
                member.UserId == userId && member.KeyVersion == row.CurrentKeyVersion))
            .RequireNewKeysAsync(cancellationToken);
    }

    /// <summary>
    /// Asks for new keys to the directories a group uses, after the group itself has got a new key.
    /// </summary>
    public static Task RequireNewKeysForGroupAsync(
        this PasswordKeeperContext context, Guid groupId, CancellationToken cancellationToken) =>
        context.VaultDirectories
            .Where(row => row.DirectoryPermissions.Any(permission =>
                permission.GroupId == groupId && permission.DirectoryKeyVersion == row.CurrentKeyVersion))
            .RequireNewKeysAsync(cancellationToken);

    // The revision grows too, so that a change someone is making at the same moment doesn't hide this
    private static Task RequireNewKeysAsync(
        this IQueryable<VaultDirectory> directories, CancellationToken cancellationToken) =>
        directories.ExecuteUpdateAsync(row => row
            .SetProperty(item => item.NeedsNewKey, true)
            .SetProperty(item => item.AccessRevision, item => item.AccessRevision + 1), cancellationToken);

    public static Task RequireNewKeysAsync(this IQueryable<UserGroup> groups, CancellationToken cancellationToken) =>
        groups.ExecuteUpdateAsync(row => row
            .SetProperty(item => item.NeedsNewKey, true)
            .SetProperty(item => item.AccessRevision, item => item.AccessRevision + 1), cancellationToken);

    private static Task<List<GroupAccess>> GetInfoAsync(
        this IQueryable<UserGroup> groups, Guid userId, CancellationToken cancellationToken) =>
        groups
            .OrderBy(row => row.Id)
            .Select(row => new GroupAccess(
                row.Id, row.GroupName, row.DeletedAt != null, row.CurrentKeyVersion, row.AccessRevision,
                row.NeedsNewKey,
                row.GroupKeys
                    .OrderBy(key => key.KeyVersion)
                    .Select(key => new GroupKeyInfo(
                        key.KeyVersion, key.KemPublicKey, key.Signature,
                        new Signer(key.SignedByKey.UserId, key.SignedByKey.KeyVersion),
                        key.GroupKeyShares
                            .OrderBy(share => share.UserKeyId)
                            .Select(share => share.UserKey.UserId)
                            .ToList(),
                        // Not to someone who has been removed from the group
                        key.GroupKeyShares
                            .Where(share => share.UserKey.UserId == userId
                                && row.GroupMembers.Any(member => member.UserId == userId))
                            .OrderByDescending(share => share.UserKey.KeyVersion)
                            .Select(share => new SharedKey(
                                key.KeyVersion, share.UserKey.KeyVersion, share.WrappedPrivateKey, share.Signature,
                                new Signer(share.SignedByKey.UserId, share.SignedByKey.KeyVersion), null))
                            .FirstOrDefault()))
                    .ToList(),
                row.GroupMemberships
                    .OrderBy(member => member.KeyVersion).ThenBy(member => member.UserId)
                    .Select(member => new SignedMembership(
                        member.KeyVersion, member.UserId, member.IsManager, member.Signature,
                        new Signer(member.SignedByKey.UserId, member.SignedByKey.KeyVersion)))
                    .ToList(),
                row.GroupMembers
                    .OrderBy(member => member.UserId)
                    .Select(member => new GroupMemberInfo(member.UserId, member.IsManager))
                    .ToList()))
            .AsSplitQuery()
            .ToListAsync(cancellationToken);

    private static Task<List<PublicUser>> GetPublicAsync(
        this IQueryable<User> users, CancellationToken cancellationToken) =>
        users
            .OrderBy(row => row.Id)
            .Select(row => new PublicUser(
                row.Id, row.UserName, row.DisplayName, row.Status == UserStatus.Active,
                row.UserKeys
                    .OrderBy(key => key.KeyVersion)
                    .Select(key => new PublicKeys(
                        key.KeyVersion, key.KemPublicKey, key.SigningPublicKey, key.Signature))
                    .ToList()))
            .ToListAsync(cancellationToken);

    private static IEnumerable<Guid> GetUserIds(DirectoryAccess directory) =>
        directory.KeyVersions.Select(version => version.CreatedBy.UserId)
            .Concat(directory.Permissions.Select(permission => permission.SignedBy.UserId))
            .Concat(directory.Permissions.Where(row => row.UserId != null).Select(row => row.UserId!.Value));

    private static IEnumerable<Guid> GetUserIds(GroupAccess group) =>
        group.Keys.Select(key => key.CreatedBy.UserId)
            .Concat(group.Memberships.SelectMany(member => new[] { member.UserId, member.SignedBy.UserId }))
            .Concat(group.Members.Select(member => member.UserId));
}
