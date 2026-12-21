using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class UserSetting
{
    public Guid UserId { get; set; }

    public byte[] EncryptedSettings { get; set; } = null!;

    public long Revision { get; set; }

    public DateTime UpdatedAt { get; set; }

    public virtual User User { get; set; } = null!;
}
