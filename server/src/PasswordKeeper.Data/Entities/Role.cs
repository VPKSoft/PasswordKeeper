using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class Role
{
    public short Id { get; set; }

    public string RoleName { get; set; } = null!;

    public virtual User? User { get; set; }
}
