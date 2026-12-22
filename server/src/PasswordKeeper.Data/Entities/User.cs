using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class User
{
    public Guid Id { get; set; }

    public string UserName { get; set; } = null!;

    public string DisplayName { get; set; } = null!;

    public short RoleId { get; set; }

    public string Status { get; set; } = null!;

    public DateTime CreatedAt { get; set; }

    public DateTime UpdatedAt { get; set; }

    public virtual ICollection<DirectoryPermission> DirectoryPermissions { get; set; } = new List<DirectoryPermission>();

    public virtual ICollection<GroupMember> GroupMembers { get; set; } = new List<GroupMember>();

    public virtual ICollection<GroupMembership> GroupMemberships { get; set; } = new List<GroupMembership>();

    public virtual ICollection<Invitation> Invitations { get; set; } = new List<Invitation>();

    public virtual Role Role { get; set; } = null!;

    public virtual ICollection<Session> Sessions { get; set; } = new List<Session>();

    public virtual UserCredential? UserCredential { get; set; }

    public virtual ICollection<UserKey> UserKeys { get; set; } = new List<UserKey>();

    public virtual UserSetting? UserSetting { get; set; }

    public virtual ICollection<VaultDirectory> VaultDirectories { get; set; } = new List<VaultDirectory>();
}
