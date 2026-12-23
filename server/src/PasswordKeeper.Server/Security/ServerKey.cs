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
using System.Security.Cryptography.X509Certificates;

namespace PasswordKeeper.Server.Security;

/// <summary>
/// Where the key and the certificate of the server are kept.
/// </summary>
public sealed class ServerKeyOptions
{
    /// <summary>
    /// The folder of the private key. The default is in the local application data of the user who runs the server.
    /// </summary>
    public string? Folder { get; set; }

    /// <summary>
    /// The folder of the certificate, if it isn't the same. The certificate isn't secret.
    /// </summary>
    public string? CertificateFolder { get; set; }
}

/// <summary>
/// The server's own key and the self-signed certificate made with it.
/// </summary>
/// <remarks>
/// The app recognizes the server by the key, so the key must stay the same. A new certificate for it changes nothing.
/// </remarks>
public sealed class ServerKey
{
    private const string Alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    private const int CodeLength = 30;

    // Not a real address. A proxy on the same computer can expect it
    private const string Name = "password-keeper";

    private ServerKey(X509Certificate2 certificate)
    {
        Certificate = certificate;
        Code = GetCode(certificate.PublicKey.ExportSubjectPublicKeyInfo());
    }

    /// <summary>
    /// The certificate with its private key.
    /// </summary>
    public X509Certificate2 Certificate { get; }

    /// <summary>
    /// The code with which the app checks that it has connected to this server. It isn't secret.
    /// </summary>
    public string Code { get; }

    /// <summary>
    /// Gets the code of a public key: the first 150 bits of its SHA-256 hash. The app calculates the same.
    /// </summary>
    public static string GetCode(byte[] subjectPublicKeyInfo)
    {
        var hash = SHA256.HashData(subjectPublicKeyInfo);
        var characters = Enumerable.Range(0, CodeLength).Select(index =>
        {
            var bit = index * 5;
            var twoBytes = (hash[bit / 8] << 8) | hash[(bit / 8) + 1];
            return Alphabet[(twoBytes >> (11 - (bit % 8))) & 31];
        });
        return string.Join('-', characters.Chunk(6).Select(group => new string(group)));
    }

    /// <summary>
    /// Reads the key, or creates it at the first start.
    /// </summary>
    /// <remarks>
    /// A key that can't be read is an error. A new one in its place would lock all users out until they get its code.
    /// </remarks>
    public static ServerKey Load(ServerKeyOptions options, TimeProvider time)
    {
        var folder = options.Folder ?? GetDefaultFolder();
        var certificateFolder = options.CertificateFolder ?? folder;
        Directory.CreateDirectory(folder);
        Directory.CreateDirectory(certificateFolder);

        using var key = LoadKey(Path.Combine(folder, "server.key"));
        using var certificate = LoadCertificate(Path.Combine(certificateFolder, "server.crt"), key, time.GetUtcNow());
        using var withKey = certificate.CopyWithPrivateKey(key);
        // Windows can't use a key that is only in memory for connections
        return new ServerKey(X509CertificateLoader.LoadPkcs12(withKey.Export(X509ContentType.Pkcs12), null));
    }

    private static string GetDefaultFolder()
    {
        var folder = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return folder.Length > 0
            ? Path.Combine(folder, "PasswordKeeperServer")
            : throw new InvalidOperationException(
                "There is no folder for the key of the server. Give one with the setting ServerKey:Folder.");
    }

    private static ECDsa LoadKey(string path)
    {
        if (!File.Exists(path))
        {
            using var created = ECDsa.Create(ECCurve.NamedCurves.nistP256);
            WriteNew(path, created.ExportPkcs8PrivateKeyPem(), isSecret: true);
        }

        var key = ECDsa.Create();
        try
        {
            key.ImportFromPem(File.ReadAllText(path));
            return key;
        }
        catch (Exception exception) when (exception is ArgumentException or CryptographicException)
        {
            key.Dispose();
            throw new InvalidOperationException(
                $"The key of the server in {path} is damaged. Restore it from a backup.", exception);
        }
    }

    private static X509Certificate2 LoadCertificate(string path, ECDsa key, DateTimeOffset now)
    {
        if (File.Exists(path))
        {
            var certificate = TryRead(path);
            if (certificate is not null
                && certificate.NotAfter.ToUniversalTime() > now.UtcDateTime.AddYears(1)
                && certificate.PublicKey.ExportSubjectPublicKeyInfo().AsSpan()
                    .SequenceEqual(key.ExportSubjectPublicKeyInfo()))
            {
                return certificate;
            }

            certificate?.Dispose();
        }

        using var created = Create(key, now);
        WriteNew(path, created.ExportCertificatePem(), isSecret: false);
        return X509Certificate2.CreateFromPem(created.ExportCertificatePem());
    }

    private static X509Certificate2? TryRead(string path)
    {
        try
        {
            return X509Certificate2.CreateFromPem(File.ReadAllText(path));
        }
        catch (CryptographicException)
        {
            return null;
        }
    }

    private static X509Certificate2 Create(ECDsa key, DateTimeOffset now)
    {
        var request = new CertificateRequest($"CN={Name}", key, HashAlgorithmName.SHA256);
        var names = new SubjectAlternativeNameBuilder();
        names.AddDnsName(Name);
        names.AddDnsName("localhost");
        request.CertificateExtensions.Add(names.Build());
        // Can't be used for signing other certificates, even if someone sets a computer to trust it
        request.CertificateExtensions.Add(new X509BasicConstraintsExtension(false, false, 0, true));
        request.CertificateExtensions.Add(new X509KeyUsageExtension(X509KeyUsageFlags.DigitalSignature, true));
        request.CertificateExtensions.Add(
            new X509EnhancedKeyUsageExtension([new Oid("1.3.6.1.5.5.7.3.1", "Server authentication")], false));
        return request.CreateSelfSigned(now.AddDays(-1), now.AddYears(10));
    }

    /// <summary>
    /// Writes a whole file at once, so that an interrupted start doesn't leave half of it.
    /// </summary>
    private static void WriteNew(string path, string text, bool isSecret)
    {
        var temporary = path + ".new";
        File.Delete(temporary);
        var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
        if (isSecret && !OperatingSystem.IsWindows())
        {
            options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
        }

        using (var writer = new StreamWriter(temporary, options))
        {
            writer.Write(text);
        }

        // The key is never written over
        File.Move(temporary, path, overwrite: !isSecret);
    }
}
