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
using Microsoft.EntityFrameworkCore.Storage;
using Microsoft.Extensions.Configuration;
using Npgsql;
using PasswordKeeper.Data.Context;

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Connects to the test database, which the setup scripts create with the Flyway migrations.
/// </summary>
internal static class TestDatabase
{
    /// <summary>
    /// The connection string of the test database, for the same database user as the server uses.
    /// </summary>
    public static string ConnectionString { get; } = GetConnectionString();

    private static string GetConnectionString()
    {
        var connectionString = new ConfigurationBuilder()
            .AddUserSecrets(typeof(TestDatabase).Assembly)
            .AddEnvironmentVariables()
            .Build()
            .GetConnectionString("PasswordKeeperTest")
        ?? throw new InvalidOperationException(
            "The test database is missing. Run \"setup.ps1 -Test\" or \"setup.sh --test\" in the server folder.");
        // The tests delete all users
        return new NpgsqlConnectionStringBuilder(connectionString).Database!.EndsWith("_test", StringComparison.Ordinal)
            ? connectionString
            : throw new InvalidOperationException("The name of the test database must end with \"_test\".");
    }

    /// <summary>
    /// Creates a context for the test database.
    /// </summary>
    public static PasswordKeeperContext CreateContext() =>
        new(new DbContextOptionsBuilder<PasswordKeeperContext>().UseNpgsql(ConnectionString).Options);

    /// <summary>
    /// Starts a transaction that is never committed, so that a test leaves nothing in the database.
    /// </summary>
    public static Task<IDbContextTransaction> BeginDiscardedAsync(PasswordKeeperContext context) =>
        context.Database.BeginTransactionAsync(TestContext.Current.CancellationToken);
}
