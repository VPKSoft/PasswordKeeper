using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class Session
{
    public Guid Id { get; set; }

    public Guid UserId { get; set; }

    public byte[] AccessTokenHash { get; set; } = null!;

    public byte[] RefreshTokenHash { get; set; } = null!;

    public string DeviceName { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public DateTime AccessExpiresAt { get; set; }

    public DateTime RefreshExpiresAt { get; set; }

    public DateTime? RevokedAt { get; set; }

    public byte[]? PreviousRefreshTokenHash { get; set; }

    public virtual User User { get; set; } = null!;
}
