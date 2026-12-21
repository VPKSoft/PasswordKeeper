using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class AuditLog
{
    public long Id { get; set; }

    public DateTime OccurredAt { get; set; }

    public Guid? ActorUserId { get; set; }

    public string EventType { get; set; } = null!;

    public string? TargetType { get; set; }

    public Guid? TargetId { get; set; }

    public string Details { get; set; } = null!;
}
