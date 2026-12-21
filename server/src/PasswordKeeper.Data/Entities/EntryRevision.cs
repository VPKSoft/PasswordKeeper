using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class EntryRevision
{
    public Guid EntryId { get; set; }

    public long Revision { get; set; }

    public int DirectoryKeyVersion { get; set; }

    public byte[] WrappedEntryKey { get; set; } = null!;

    public byte[] EncryptedContent { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public virtual Entry Entry { get; set; } = null!;

    public virtual UserKey SignedByKey { get; set; } = null!;
}
