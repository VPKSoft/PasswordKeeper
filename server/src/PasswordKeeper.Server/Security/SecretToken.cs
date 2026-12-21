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

using System.Buffers.Text;
using System.Security.Cryptography;
using System.Text;

namespace PasswordKeeper.Server.Security;

/// <summary>
/// Random tokens and sign-in keys. Only their hashes are stored.
/// </summary>
/// <remarks>
/// All of them have 256 random bits, as the sign-in key is derived from the random account key too. They can't be
/// guessed from a fast hash, so a slow one like Argon2id would add nothing but load. The app runs Argon2id on the password.
/// </remarks>
public static class SecretToken
{
    /// <summary>
    /// Creates a random token.
    /// </summary>
    public static string Create() => Base64Url.EncodeToString(RandomNumberGenerator.GetBytes(32));

    /// <summary>
    /// Gets the hash to store or search for.
    /// </summary>
    public static byte[] Hash(string token) => SHA256.HashData(Encoding.UTF8.GetBytes(token));

    /// <summary>
    /// Gets the hash of a sign-in key.
    /// </summary>
    public static byte[] Hash(byte[] authKey) => SHA256.HashData(authKey);

    /// <summary>
    /// Compares a sign-in key with a stored hash, always in the same time.
    /// </summary>
    public static bool Matches(byte[] authKey, byte[]? storedHash) =>
        CryptographicOperations.FixedTimeEquals(Hash(authKey), storedHash ?? new byte[32]) && storedHash is not null;
}
