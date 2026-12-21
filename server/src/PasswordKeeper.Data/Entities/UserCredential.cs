using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class UserCredential
{
    public Guid UserId { get; set; }

    public byte[] KdfSalt { get; set; } = null!;

    public int KdfMemoryKib { get; set; }

    public int KdfIterations { get; set; }

    public int KdfParallelism { get; set; }

    public byte[] AuthKeyHash { get; set; } = null!;

    public byte[]? WrappedUserKey { get; set; }

    public byte[]? RecoveryWrappedUserKey { get; set; }

    public byte[]? RecoveryAuthKeyHash { get; set; }

    public byte[]? TotpSecretProtected { get; set; }

    public DateTime UpdatedAt { get; set; }

    public virtual User User { get; set; } = null!;
}
