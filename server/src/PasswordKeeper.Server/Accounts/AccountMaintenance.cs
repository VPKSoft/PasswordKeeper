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
using Microsoft.Extensions.Options;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// Writes the setup code to the log if there is no admin, and once a day deletes old sessions and what is left of
/// entries deleted long ago.
/// </summary>
public sealed partial class AccountMaintenance(
    IServiceScopeFactory scopes, SetupCode setupCode, TimeProvider time, IOptions<VaultHistory> history,
    ILogger<AccountMaintenance> logger)
    : BackgroundService
{
    // Kept for a while after the end, so that the user can be told about the use of an old refresh token
    private static readonly TimeSpan KeepEndedSessions = TimeSpan.FromDays(30);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!await TryRunAsync(LogSetupCodeAsync, stoppingToken))
        {
            await Task.Delay(TimeSpan.FromSeconds(10), time, stoppingToken);
        }

        using var timer = new PeriodicTimer(TimeSpan.FromDays(1), time);
        do
        {
            await TryRunAsync(DeleteOldSessionsAsync, stoppingToken);
            await TryRunAsync(EraseDeletedEntriesAsync, stoppingToken);
        }
        while (await timer.WaitForNextTickAsync(stoppingToken));
    }

    private async Task<bool> TryRunAsync(
        Func<PasswordKeeperContext, CancellationToken, Task> action, CancellationToken cancellationToken)
    {
        try
        {
            await using var scope = scopes.CreateAsyncScope();
            await action(scope.ServiceProvider.GetRequiredService<PasswordKeeperContext>(), cancellationToken);
            return true;
        }
        catch (Exception exception) when (exception is not OperationCanceledException)
        {
            LogDatabaseUnavailable(exception.GetType().Name);
            return false;
        }
    }

    private async Task LogSetupCodeAsync(PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        if (!await context.Users.AnyAsync(user => user.RoleId == Roles.AdminId, cancellationToken))
        {
            LogSetupCode(setupCode.Value);
        }
    }

    private async Task DeleteOldSessionsAsync(PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var limit = time.GetUtcNow().UtcDateTime - KeepEndedSessions;
        await context.Sessions
            .Where(row => row.RefreshExpiresAt < limit || row.RevokedAt < limit)
            .ExecuteDeleteAsync(cancellationToken);
    }

    private Task EraseDeletedEntriesAsync(PasswordKeeperContext context, CancellationToken cancellationToken) =>
        context.EraseDeletedAsync(
            time.GetUtcNow().UtcDateTime.AddDays(-history.Value.DeletedDays), cancellationToken);

    [LoggerMessage(LogLevel.Warning, "There is no admin yet. Create the account in the app with the setup code {Code}")]
    private partial void LogSetupCode(string code);

    [LoggerMessage(LogLevel.Warning, "The database can't be used ({Error}). Trying again later")]
    private partial void LogDatabaseUnavailable(string error);
}
