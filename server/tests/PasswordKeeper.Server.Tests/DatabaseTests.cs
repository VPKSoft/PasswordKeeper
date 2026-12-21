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

namespace PasswordKeeper.Server.Tests;

/// <summary>
/// Tests the rules that the database itself enforces, and what the server's database user may do.
/// </summary>
[Collection(DatabaseCollection.Name)]
public class DatabaseTests
{
    private const short AdminRole = 1;
    private const short MemberRole = 3;

    private static CancellationToken Cancellation => TestContext.Current.CancellationToken;

    private static User CreateUser(string userName, short roleId) =>
        new() { UserName = userName, DisplayName = userName, RoleId = roleId };

    private static async Task<string?> SaveAndGetErrorAsync(PasswordKeeperContext context)
    {
        var exception = await Assert.ThrowsAsync<DbUpdateException>(() => context.SaveChangesAsync(Cancellation));
        return Assert.IsType<PostgresException>(exception.InnerException).SqlState;
    }

    [Fact]
    public async Task Roles_are_created_by_the_migrations()
    {
        await using var context = TestDatabase.CreateContext();

        var roles = await context.Roles.OrderBy(role => role.Id).Select(role => role.RoleName).ToListAsync(Cancellation);

        Assert.Equal(["admin", "manager", "member"], roles);
    }

    [Fact]
    public async Task Every_scaffolded_table_can_be_read()
    {
        await using var context = TestDatabase.CreateContext();
        var tables = context.Model.GetEntityTypes().Select(type => type.GetSchemaQualifiedTableName()).ToList();

        Assert.Equal(18, tables.Count);
        foreach (var table in tables)
        {
#pragma warning disable EF1002 // The names come from the model
            await context.Database.ExecuteSqlRawAsync($"SELECT 1 FROM {table} LIMIT 1", Cancellation);
#pragma warning restore EF1002
        }
    }

    [Fact]
    public async Task New_user_gets_the_default_values()
    {
        await using var context = TestDatabase.CreateContext();
        await using var transaction = await TestDatabase.BeginDiscardedAsync(context);
        var user = CreateUser("defaults", MemberRole);

        context.Users.Add(user);
        await context.SaveChangesAsync(Cancellation);

        Assert.Equal(7, user.Id.Version);
        Assert.Equal("invited", user.Status);
        Assert.InRange(user.CreatedAt, DateTime.UtcNow.AddMinutes(-5), DateTime.UtcNow.AddMinutes(5));
    }

    [Fact]
    public async Task Only_one_admin_is_allowed()
    {
        await TestServer.DeleteUsersAsync();
        await using var context = TestDatabase.CreateContext();
        await using var transaction = await TestDatabase.BeginDiscardedAsync(context);
        context.Users.Add(CreateUser("first", AdminRole));
        await context.SaveChangesAsync(Cancellation);

        context.Users.Add(CreateUser("second", AdminRole));

        Assert.Equal(PostgresErrorCodes.UniqueViolation, await SaveAndGetErrorAsync(context));
    }

    [Theory]
    [InlineData("Matti")]
    [InlineData("Äiti")]
    public async Task User_name_must_be_in_lower_case(string userName)
    {
        await using var context = TestDatabase.CreateContext();
        await using var transaction = await TestDatabase.BeginDiscardedAsync(context);

        context.Users.Add(CreateUser(userName, MemberRole));

        Assert.Equal(PostgresErrorCodes.CheckViolation, await SaveAndGetErrorAsync(context));
    }

    [Fact]
    public async Task Audit_events_can_be_added()
    {
        await using var context = TestDatabase.CreateContext();
        await using var transaction = await TestDatabase.BeginDiscardedAsync(context);
        var auditEvent = new AuditLog { EventType = "test" };

        context.AuditLogs.Add(auditEvent);
        await context.SaveChangesAsync(Cancellation);

        Assert.True(auditEvent.Id > 0);
    }

    [Theory]
    [InlineData("UPDATE password_keeper.audit_log SET event_type = 'changed'")]
    [InlineData("DELETE FROM password_keeper.audit_log")]
    [InlineData("TRUNCATE password_keeper.audit_log")]
    [InlineData("INSERT INTO password_keeper.roles (id, role_name) VALUES (4, 'superuser')")]
    [InlineData("UPDATE password_keeper.roles SET role_name = 'member' WHERE id = 1")]
    [InlineData("UPDATE password_keeper.server_secrets SET secret_value = ''")]
    [InlineData("DELETE FROM password_keeper.server_secrets")]
    [InlineData("ALTER TABLE password_keeper.users DROP COLUMN status")]
    [InlineData("CREATE TABLE password_keeper.extra (id INTEGER)")]
    [InlineData("CREATE TABLE public.extra (id INTEGER)")]
    [InlineData("SELECT * FROM flyway.flyway_schema_history")]
    [InlineData("SET ROLE password_keeper_owner")]
    public async Task Server_user_is_not_allowed_to(string sql)
    {
        await using var context = TestDatabase.CreateContext();
        await using var transaction = await TestDatabase.BeginDiscardedAsync(context);

        var exception = await Assert.ThrowsAsync<PostgresException>(
            () => context.Database.ExecuteSqlRawAsync(sql, Cancellation));

        Assert.Equal(PostgresErrorCodes.InsufficientPrivilege, exception.SqlState);
    }
}
