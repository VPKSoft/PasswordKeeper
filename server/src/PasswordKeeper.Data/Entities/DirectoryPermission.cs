using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class DirectoryPermission
{
    public Guid Id { get; set; }

    public Guid DirectoryId { get; set; }

    public Guid? UserId { get; set; }

    public Guid? GroupId { get; set; }

    public int DirectoryKeyVersion { get; set; }

    public string Permission { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public int? GroupKeyVersion { get; set; }

    public virtual VaultDirectory Directory { get; set; } = null!;

    public virtual UserGroup? Group { get; set; }

    public virtual UserKey SignedByKey { get; set; } = null!;

    public virtual User? User { get; set; }
}
