using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class GroupKey
{
    public Guid Id { get; set; }

    public Guid GroupId { get; set; }

    public int KeyVersion { get; set; }

    public byte[] KemPublicKey { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public virtual ICollection<DirectoryKeyShare> DirectoryKeyShares { get; set; } = new List<DirectoryKeyShare>();

    public virtual UserGroup Group { get; set; } = null!;

    public virtual ICollection<GroupKeyShare> GroupKeyShares { get; set; } = new List<GroupKeyShare>();

    public virtual UserKey SignedByKey { get; set; } = null!;
}
