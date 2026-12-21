using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class Invitation
{
    public Guid Id { get; set; }

    public Guid UserId { get; set; }

    public byte[] TokenHash { get; set; } = null!;

    public DateTime ExpiresAt { get; set; }

    public DateTime? UsedAt { get; set; }

    public bool GrantsAdmin { get; set; }

    public virtual User User { get; set; } = null!;
}
