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

using System.Security.Cryptography;
using System.Text;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Server.Accounts;

namespace PasswordKeeper.Server.Security;

/// <summary>
/// Creates believable key derivation settings for unknown users, so that asking for them doesn't tell who has an account.
/// </summary>
public sealed class PreloginDecoy
{
    private const string SecretName = "prelogin_decoy";

    private byte[]? _secret;

    /// <summary>
    /// Gets settings that are always the same for the same name, also after a restart.
    /// </summary>
    public async Task<KdfSettings> GetAsync(
        PasswordKeeperContext context, string userName, CancellationToken cancellationToken)
    {
        _secret ??= await LoadSecretAsync(context, cancellationToken);
        var salt = HMACSHA256.HashData(_secret, Encoding.UTF8.GetBytes(userName));
        // The same as KdfParams::DEFAULT in vault-crypto
        return new KdfSettings(salt, 256 * 1024, 3, 4);
    }

    private static async Task<byte[]> LoadSecretAsync(PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var secret = RandomNumberGenerator.GetBytes(32);
        // Does nothing if another request or an earlier start has already created it
        await context.Database.ExecuteSqlAsync(
            $"INSERT INTO password_keeper.server_secrets (secret_name, secret_value) VALUES ({SecretName}, {secret}) ON CONFLICT DO NOTHING",
            cancellationToken);
        return await context.ServerSecrets
            .Where(row => row.SecretName == SecretName)
            .Select(row => row.SecretValue)
            .SingleAsync(cancellationToken);
    }
}
