using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class DirectoryKeyVersion
{
    public Guid DirectoryId { get; set; }

    public int KeyVersion { get; set; }

    public Guid CreatedByKeyId { get; set; }

    public DateTime CreatedAt { get; set; }

    public virtual UserKey CreatedByKey { get; set; } = null!;

    public virtual VaultDirectory Directory { get; set; } = null!;
}
