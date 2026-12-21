/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

using Microsoft.EntityFrameworkCore;
using Npgsql;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// Conversions between the requests and the database.
/// </summary>
public static class AccountData
{
    /// <summary>
    /// Stores a new password. The caller has checked that the user key is there for all but the admin.
    /// </summary>
    public static void SetPassword(this UserCredential credential, NewPassword password, DateTime now)
    {
        credential.KdfSalt = password.Kdf.Salt;
        credential.KdfMemoryKib = password.Kdf.MemoryKib;
        credential.KdfIterations = password.Kdf.Iterations;
        credential.KdfParallelism = password.Kdf.Parallelism;
        credential.AuthKeyHash = SecretToken.Hash(password.AuthKey);
        credential.WrappedUserKey = password.WrappedUserKey;
        credential.UpdatedAt = now;
    }

    /// <summary>
    /// Stores a new recovery key.
    /// </summary>
    public static void SetRecovery(this UserCredential credential, NewRecovery recovery, DateTime now)
    {
        credential.RecoveryAuthKeyHash = SecretToken.Hash(recovery.AuthKey);
        credential.RecoveryWrappedUserKey = recovery.WrappedUserKey;
        credential.UpdatedAt = now;
    }

    /// <summary>
    /// Tells if the user keys are given for a user with a vault, and left out for the admin, who can't have one.
    /// </summary>
    public static bool HasRightKeys(bool isAdmin, params object?[] userKeys) =>
        userKeys.All(key => key is null == isAdmin);

    /// <summary>
    /// Gets what the app shows about a user.
    /// </summary>
    public static UserInfo ToInfo(this User user) => new(user.Id, user.UserName, user.DisplayName, user.Role.RoleName);

    /// <summary>
    /// Gets the encrypted keys of a user, or null for the admin.
    /// </summary>
    public static async Task<VaultKeys?> GetVaultKeysAsync(
        this PasswordKeeperContext context, Guid userId, CancellationToken cancellationToken)
    {
        var wrappedUserKey = await context.UserCredentials
            .Where(row => row.UserId == userId && row.User.RoleId != Roles.AdminId)
            .Select(row => row.WrappedUserKey)
            .SingleOrDefaultAsync(cancellationToken);
        if (wrappedUserKey is null)
        {
            return null;
        }

        var keys = await context.UserKeys
            .Where(row => row.UserId == userId)
            .OrderBy(row => row.KeyVersion)
            .Select(row => new UserKeys(
                row.KeyVersion, row.KemPublicKey, row.SigningPublicKey, row.WrappedPrivateKeys, row.Signature))
            .ToListAsync(cancellationToken);
        return new VaultKeys(wrappedUserKey, keys);
    }

    /// <summary>
    /// Saves the changes. Returns the PostgreSQL error code if they break a unique or a foreign key rule.
    /// </summary>
    public static async Task<string?> TrySaveAsync(
        this PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        try
        {
            await context.SaveChangesAsync(cancellationToken);
            return null;
        }
        catch (DbUpdateException exception) when (exception.InnerException is PostgresException
        {
            SqlState: PostgresErrorCodes.UniqueViolation or PostgresErrorCodes.ForeignKeyViolation,
        } inner)
        {
            return inner.SqlState;
        }
    }
}
