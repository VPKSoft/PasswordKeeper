using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class GroupMembership
{
    public Guid GroupId { get; set; }

    public int KeyVersion { get; set; }

    public Guid UserId { get; set; }

    public bool IsManager { get; set; }

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public virtual UserGroup Group { get; set; } = null!;

    public virtual UserKey SignedByKey { get; set; } = null!;

    public virtual User User { get; set; } = null!;
}
