using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class VaultDirectory
{
    public Guid Id { get; set; }

    public Guid? OwnerUserId { get; set; }

    public int CurrentKeyVersion { get; set; }

    public byte[] EncryptedProperties { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public long Revision { get; set; }

    public DateTime CreatedAt { get; set; }

    public DateTime UpdatedAt { get; set; }

    public long ChangeNumber { get; set; }

    public long AccessRevision { get; set; }

    public bool NeedsNewKey { get; set; }

    public virtual ICollection<DirectoryKeyShare> DirectoryKeyShares { get; set; } = new List<DirectoryKeyShare>();

    public virtual ICollection<DirectoryKeyVersion> DirectoryKeyVersions { get; set; } = new List<DirectoryKeyVersion>();

    public virtual ICollection<DirectoryPermission> DirectoryPermissions { get; set; } = new List<DirectoryPermission>();

    public virtual ICollection<Entry> Entries { get; set; } = new List<Entry>();

    public virtual User? OwnerUser { get; set; }

    public virtual UserKey SignedByKey { get; set; } = null!;
}
