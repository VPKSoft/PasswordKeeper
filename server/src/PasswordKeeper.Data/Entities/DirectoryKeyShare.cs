using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class DirectoryKeyShare
{
    public Guid Id { get; set; }

    public Guid DirectoryId { get; set; }

    public int KeyVersion { get; set; }

    public Guid? UserKeyId { get; set; }

    public Guid? GroupKeyId { get; set; }

    public byte[] WrappedDirectoryKey { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public virtual VaultDirectory Directory { get; set; } = null!;

    public virtual GroupKey? GroupKey { get; set; }

    public virtual UserKey SignedByKey { get; set; } = null!;

    public virtual UserKey? UserKey { get; set; }
}
