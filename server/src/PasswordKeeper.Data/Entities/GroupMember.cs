using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class GroupMember
{
    public Guid GroupId { get; set; }

    public Guid UserId { get; set; }

    public bool IsManager { get; set; }

    public DateTime CreatedAt { get; set; }

    public virtual UserGroup Group { get; set; } = null!;

    public virtual User User { get; set; } = null!;
}
