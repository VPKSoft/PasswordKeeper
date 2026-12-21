using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class GroupKeyShare
{
    public Guid GroupKeyId { get; set; }

    public Guid UserKeyId { get; set; }

    public byte[] WrappedPrivateKey { get; set; } = null!;

    public Guid SignedByKeyId { get; set; }

    public byte[] Signature { get; set; } = null!;

    public virtual GroupKey GroupKey { get; set; } = null!;

    public virtual UserKey SignedByKey { get; set; } = null!;

    public virtual UserKey UserKey { get; set; } = null!;
}
