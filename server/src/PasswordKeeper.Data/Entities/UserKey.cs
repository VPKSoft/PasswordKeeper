using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class UserKey
{
    public Guid Id { get; set; }

    public Guid UserId { get; set; }

    public int KeyVersion { get; set; }

    public byte[] KemPublicKey { get; set; } = null!;

    public byte[] SigningPublicKey { get; set; } = null!;

    public byte[] WrappedPrivateKeys { get; set; } = null!;

    public byte[] Signature { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public virtual ICollection<DirectoryKeyShare> DirectoryKeyShareSignedByKeys { get; set; } = new List<DirectoryKeyShare>();

    public virtual ICollection<DirectoryKeyShare> DirectoryKeyShareUserKeys { get; set; } = new List<DirectoryKeyShare>();

    public virtual ICollection<DirectoryKeyVersion> DirectoryKeyVersions { get; set; } = new List<DirectoryKeyVersion>();

    public virtual ICollection<DirectoryPermission> DirectoryPermissions { get; set; } = new List<DirectoryPermission>();

    public virtual ICollection<Entry> Entries { get; set; } = new List<Entry>();

    public virtual ICollection<EntryRevision> EntryRevisions { get; set; } = new List<EntryRevision>();

    public virtual ICollection<GroupKeyShare> GroupKeyShareSignedByKeys { get; set; } = new List<GroupKeyShare>();

    public virtual ICollection<GroupKeyShare> GroupKeyShareUserKeys { get; set; } = new List<GroupKeyShare>();

    public virtual ICollection<GroupKey> GroupKeys { get; set; } = new List<GroupKey>();

    public virtual ICollection<GroupMembership> GroupMemberships { get; set; } = new List<GroupMembership>();

    public virtual User User { get; set; } = null!;

    public virtual ICollection<VaultDirectory> VaultDirectories { get; set; } = new List<VaultDirectory>();
}
