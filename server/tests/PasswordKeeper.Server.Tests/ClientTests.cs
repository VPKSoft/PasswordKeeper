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

using System.ComponentModel;
using System.Diagnostics;
using System.Net;
using System.Text;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Hosting.Server;
using Microsoft.AspNetCore.Hosting.Server.Features;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests that the server and the Rust client of the app understand each other.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class ClientTests
{
    [Theory]
    [InlineData("server")]
    [InlineData("vault")]
    [InlineData("sharing")]
    public async Task Client_of_the_app_works_with_the_server(string test)
    {
        Assert.SkipUnless(await RunCargoAsync("--version") is { ExitCode: 0 }, "Rust is not installed.");

        await TestServer.DeleteUsersAsync();
        await using var server = new TestServer();
        server.UseKestrel(options => options.Listen(IPAddress.Loopback, 0, listen => listen.UseHttps()));
        server.StartServer();
        var address = server.Services.GetRequiredService<IServer>().Features
            .Get<IServerAddressesFeature>()!.Addresses.First();
        Assert.StartsWith("https://", address);

        var result = await RunCargoAsync(
            $"test --manifest-path \"{FindManifest()}\" --locked -p server-client --test {test} -- --ignored",
            ("PASSWORD_KEEPER_TEST_SERVER", address),
            ("PASSWORD_KEEPER_TEST_SERVER_CODE", server.ServerCode),
            ("PASSWORD_KEEPER_TEST_SETUP_CODE", server.SetupCode));
        Assert.True(result!.Value.ExitCode == 0, result.Value.Output);
        Assert.Contains("1 passed", result.Value.Output);
        if (test == "vault")
        {
            // The entries, one of them deleted, its earlier versions, the directory and the settings
            await AssertNothingIsReadableAsync(server, 7, "mail 🔑", "Koti ä", "correct horse battery");
        }
        else if (test == "sharing")
        {
            await AssertNothingIsReadableAsync(server, 6, "secret ", "Shared 🔑", "correct horse battery");
        }
    }

    /// <summary>
    /// Searches the database and the log for what the test has saved.
    /// </summary>
    private static async Task AssertNothingIsReadableAsync(TestServer server, int minCount, params string[] texts)
    {
        var cancellation = TestContext.Current.CancellationToken;
        await using var context = TestDatabase.CreateContext();
        var data = new List<byte[]>();
        data.AddRange(await context.Entries.Select(row => row.EncryptedContent).ToListAsync(cancellation));
        data.AddRange(await context.EntryRevisions.Select(row => row.EncryptedContent).ToListAsync(cancellation));
        data.AddRange(await context.VaultDirectories.Select(row => row.EncryptedProperties).ToListAsync(cancellation));
        data.AddRange(await context.UserSettings.Select(row => row.EncryptedSettings).ToListAsync(cancellation));

        Assert.InRange(data.Count, minCount, 20);
        Assert.NotEmpty(server.Log);
        foreach (var text in texts)
        {
            Assert.DoesNotContain(data, row => row.AsSpan().IndexOf(Encoding.UTF8.GetBytes(text)) >= 0);
            Assert.DoesNotContain(server.Log, line => line.Contains(text));
        }
    }

    private static string FindManifest()
    {
        var folder = new DirectoryInfo(AppContext.BaseDirectory);
        while (folder is not null && !File.Exists(Path.Combine(folder.FullName, "src-tauri", "Cargo.toml")))
        {
            folder = folder.Parent;
        }

        return Path.Combine(folder!.FullName, "src-tauri", "Cargo.toml");
    }

    private static async Task<(int ExitCode, string Output)?> RunCargoAsync(
        string arguments, params (string Name, string Value)[] variables)
    {
        var start = new ProcessStartInfo("cargo", arguments)
        {
            RedirectStandardOutput = true,
            RedirectStandardError = true,
        };
        foreach (var (name, value) in variables)
        {
            start.Environment[name] = value;
        }

        try
        {
            using var process = Process.Start(start)!;
            var cancellation = TestContext.Current.CancellationToken;
            var output = process.StandardOutput.ReadToEndAsync(cancellation);
            var errors = process.StandardError.ReadToEndAsync(cancellation);
            await process.WaitForExitAsync(cancellation);
            return (process.ExitCode, await errors + await output);
        }
        catch (Win32Exception)
        {
            return null;
        }
    }
}
