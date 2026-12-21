using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class Entry
{
    public Guid Id { get; set; }

    public Guid DirectoryId { get; set; }

    public int DirectoryKeyVersion { get; set; }

    public long Revision { get; set; }

    public byte[] WrappedEntryKey { get; set; } = null!;

    public byte[] EncryptedContent { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public DateTime UpdatedAt { get; set; }

    public DateTime? DeletedAt { get; set; }

    public long ChangeNumber { get; set; }

    public virtual VaultDirectory Directory { get; set; } = null!;

    public virtual ICollection<EntryRevision> EntryRevisions { get; set; } = new List<EntryRevision>();

    public virtual UserKey SignedByKey { get; set; } = null!;
}
