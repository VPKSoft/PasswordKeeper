using System;
using System.Collections.Generic;

namespace PasswordKeeper.Data.Entities;

public partial class ServerSecret
{
    public string SecretName { get; set; } = null!;

    public byte[] SecretValue { get; set; } = null!;
}
