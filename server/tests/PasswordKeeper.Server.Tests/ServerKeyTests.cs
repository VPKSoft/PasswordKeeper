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

using System.Security.Cryptography.X509Certificates;
using PasswordKeeper.Server.Security;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests the key by which the app recognizes the server.
/// </summary>
public sealed class ServerKeyTests : IDisposable
{
    private readonly string _folder = Directory.CreateTempSubdirectory("password-keeper-test-").FullName;

    private string KeyFile => Path.Combine(_folder, "server.key");

    private string CertificateFile => Path.Combine(_folder, "server.crt");

    public void Dispose() => Directory.Delete(_folder, recursive: true);

    private ServerKey Load(TimeProvider? time = null) =>
        ServerKey.Load(new ServerKeyOptions { Folder = _folder }, time ?? TimeProvider.System);

    [Fact]
    public void The_code_is_calculated_like_in_the_app()
    {
        // The same value is in known_servers.rs of the app
        Assert.Equal("1DSMHY-G3H5RC-93P0FK-BKPRJQ-YEFCG4", ServerKey.GetCode("a public key"u8.ToArray()));
    }

    [Fact]
    public void The_key_and_the_certificate_stay_the_same_after_a_restart()
    {
        var first = Load();
        var second = Load();

        Assert.True(first.Certificate.HasPrivateKey);
        Assert.Equal(first.Code, second.Code);
        Assert.Equal(first.Certificate.Thumbprint, second.Certificate.Thumbprint);
        if (!OperatingSystem.IsWindows())
        {
            Assert.Equal(UnixFileMode.UserRead | UnixFileMode.UserWrite, File.GetUnixFileMode(KeyFile));
        }
    }

    [Fact]
    public void A_new_certificate_keeps_the_code()
    {
        var first = Load();
        var old = Load(new LaterTime(TimeSpan.FromDays(9.5 * 365)));
        File.Delete(CertificateFile);
        var missing = Load();

        Assert.NotEqual(first.Certificate.Thumbprint, old.Certificate.Thumbprint);
        Assert.NotEqual(first.Certificate.Thumbprint, missing.Certificate.Thumbprint);
        Assert.Equal(first.Code, old.Code);
        Assert.Equal(first.Code, missing.Code);
    }

    [Fact]
    public void A_certificate_of_another_key_is_replaced()
    {
        var first = Load();
        File.Delete(KeyFile);
        var second = Load();

        Assert.NotEqual(first.Code, second.Code);
        Assert.Equal(second.Code, ServerKey.GetCode(second.Certificate.PublicKey.ExportSubjectPublicKeyInfo()));
    }

    [Fact]
    public void A_damaged_key_is_not_replaced()
    {
        Load();
        File.WriteAllText(KeyFile, "damaged");

        Assert.Throws<InvalidOperationException>(() => Load());
        Assert.Equal("damaged", File.ReadAllText(KeyFile));
    }

    [Fact]
    public void The_certificate_can_not_sign_others()
    {
        var constraints = Load().Certificate.Extensions.OfType<X509BasicConstraintsExtension>().Single();

        Assert.False(constraints.CertificateAuthority);
    }

    private sealed class LaterTime(TimeSpan later) : TimeProvider
    {
        public override DateTimeOffset GetUtcNow() => base.GetUtcNow() + later;
    }
}
