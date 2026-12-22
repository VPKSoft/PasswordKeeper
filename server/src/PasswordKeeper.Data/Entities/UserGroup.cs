using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class UserGroup
{
    public Guid Id { get; set; }

    public string GroupName { get; set; } = null!;

    public int CurrentKeyVersion { get; set; }

    public DateTime CreatedAt { get; set; }

    public long AccessRevision { get; set; }

    public bool NeedsNewKey { get; set; }

    public DateTime? DeletedAt { get; set; }

    public virtual ICollection<DirectoryPermission> DirectoryPermissions { get; set; } = new List<DirectoryPermission>();

    public virtual ICollection<GroupKey> GroupKeys { get; set; } = new List<GroupKey>();

    public virtual ICollection<GroupMember> GroupMembers { get; set; } = new List<GroupMember>();

    public virtual ICollection<GroupMembership> GroupMemberships { get; set; } = new List<GroupMembership>();
}
