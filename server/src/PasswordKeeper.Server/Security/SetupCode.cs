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

namespace PasswordKeeper.Server.Security;

/// <summary>
/// The code for creating the admin account. It shows that the person can read the log of the server.
/// </summary>
/// <remarks>
/// It is kept only in memory, so each start gives a new one until the admin has been created.
/// </remarks>
public sealed class SetupCode
{
    /// <summary>
    /// The code: four groups of six characters, without letters that look like numbers.
    /// </summary>
    public string Value { get; } = string.Join('-',
        RandomNumberGenerator.GetString("0123456789ABCDEFGHJKMNPQRSTVWXYZ", 24).Chunk(6).Select(group => new string(group)));

    /// <summary>
    /// Compares a typed code with the right one.
    /// </summary>
    public bool Matches(string code) => CryptographicOperations.FixedTimeEquals(
        SHA256.HashData(Encoding.UTF8.GetBytes(code.Trim().ToUpperInvariant())),
        SHA256.HashData(Encoding.UTF8.GetBytes(Value)));
}
