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

using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.EntityFrameworkCore;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;
using PasswordKeeper.Server.Accounts;
using PasswordKeeper.Server.Security;
using PasswordKeeper.Server.Vaults;

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// The directories and the settings of the signed-in user.
/// </summary>
/// <remarks>
/// Only personal directories so far. Their owner has all permissions, so they need no permission rows.
/// </remarks>
public static class DirectoryEndpoints
{
    public static void MapDirectoryEndpoints(this IEndpointRouteBuilder api)
    {
        var directories = api.MapGroup("/directories").RequireAuthorization(Policies.Vault);
        directories.MapPost("", CreateDirectoryAsync);
        directories.MapPut("/{id:guid}", UpdateDirectoryAsync);
        directories.MapDelete("/{id:guid}", DeleteDirectoryAsync);
        directories.MapGet("/{id:guid}/deleted", GetDeletedEntriesAsync);

        var settings = api.MapGroup("/me/settings").RequireAuthorization(Policies.Vault);
        settings.MapGet("", GetSettingsAsync);
        settings.MapPut("", SaveSettingsAsync);
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> CreateDirectoryAsync(
        CreateDirectoryRequest request, HttpContext http, PasswordKeeperContext context,
        CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var signingKey = await context.GetSigningKeyAsync(userId, cancellationToken);
        if (request.SignedByKeyVersion != signingKey.Version)
        {
            return ApiProblem.KeysChanged();
        }

        context.VaultDirectories.Add(new VaultDirectory
        {
            Id = request.Id,
            OwnerUserId = userId,
            CurrentKeyVersion = 1,
            Revision = 1,
            EncryptedProperties = request.Properties,
            Signature = request.Signature,
            SignedByKeyId = signingKey.Id,
            DirectoryKeyShares =
            [
                new DirectoryKeyShare
                {
                    KeyVersion = 1,
                    UserKeyId = signingKey.Id,
                    WrappedDirectoryKey = request.WrappedKey,
                    Signature = request.WrappedKeySignature,
                    SignedByKeyId = signingKey.Id,
                },
            ],
        });
        return await context.TrySaveAsync(cancellationToken) is null
            ? TypedResults.NoContent()
            : ApiProblem.RevisionConflict();
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> UpdateDirectoryAsync(
        Guid id, UpdateDirectoryRequest request, HttpContext http, PasswordKeeperContext context, TimeProvider time,
        CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var signingKey = await context.GetSigningKeyAsync(userId, cancellationToken);
        var directory = context.GetDirectories(userId).Where(row => row.Id == id);
        var keyVersion = await directory
            .Select(row => (int?)row.CurrentKeyVersion)
            .SingleOrDefaultAsync(cancellationToken);
        if (keyVersion is null)
        {
            return ApiProblem.DirectoryNotFound();
        }

        if (request.SignedByKeyVersion != signingKey.Version || request.KeyVersion != keyVersion)
        {
            return ApiProblem.KeysChanged();
        }

        var now = time.GetUtcNow().UtcDateTime;
        var count = await directory
            .Where(row => row.Revision == request.Revision - 1 && row.CurrentKeyVersion == request.KeyVersion)
            .ExecuteUpdateAsync(row => row
                .SetProperty(item => item.Revision, request.Revision)
                .SetProperty(item => item.EncryptedProperties, request.Properties)
                .SetProperty(item => item.Signature, request.Signature)
                .SetProperty(item => item.SignedByKeyId, signingKey.Id)
                .SetProperty(item => item.UpdatedAt, now), cancellationToken);
        return count == 1 ? TypedResults.NoContent() : ApiProblem.RevisionConflict();
    }

    /// <summary>
    /// Deletes a directory and everything in it, which can't be undone.
    /// </summary>
    private static async Task<Results<NoContent, ProblemHttpResult>> DeleteDirectoryAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        var count = await context.GetDirectories(userId)
            .Where(row => row.Id == id)
            .ExecuteDeleteAsync(cancellationToken);
        return count == 1 ? TypedResults.NoContent() : ApiProblem.DirectoryNotFound();
    }

    /// <summary>
    /// Gets the deleted entries that can still be restored, the latest first. If there are very many, the oldest are
    /// left out.
    /// </summary>
    private static async Task<Results<Ok<List<SealedEntry>>, ProblemHttpResult>> GetDeletedEntriesAsync(
        Guid id, HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        if (!await context.GetDirectories(userId).AnyAsync(row => row.Id == id, cancellationToken))
        {
            return ApiProblem.DirectoryNotFound();
        }

        var deleted = context.Entries
            .Where(row => row.DirectoryId == id && row.DeletedAt != null && row.EncryptedContent.Length > 0)
            .OrderByDescending(row => row.ChangeNumber);
        var (count, _) = await deleted.MeasurePageAsync(VaultData.PageSize, cancellationToken);
        return TypedResults.Ok(await deleted.Take(count).Select(VaultData.ToSealed).ToListAsync(cancellationToken));
    }

    private static async Task<SealedSettings> GetSettingsAsync(
        HttpContext http, PasswordKeeperContext context, CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        return await context.UserSettings
            .Where(row => row.UserId == userId)
            .Select(row => new SealedSettings(row.Revision, row.EncryptedSettings))
            .SingleOrDefaultAsync(cancellationToken) ?? new SealedSettings(0, null);
    }

    private static async Task<Results<NoContent, ProblemHttpResult>> SaveSettingsAsync(
        SaveSettingsRequest request, HttpContext http, PasswordKeeperContext context, TimeProvider time,
        CancellationToken cancellationToken)
    {
        var userId = SessionAuthenticationHandler.GetUserId(http.User);
        if (request.Revision == 1)
        {
            context.UserSettings.Add(new UserSetting
            {
                UserId = userId,
                Revision = 1,
                EncryptedSettings = request.Content,
            });
            return await context.TrySaveAsync(cancellationToken) is null
                ? TypedResults.NoContent()
                : ApiProblem.RevisionConflict();
        }

        var now = time.GetUtcNow().UtcDateTime;
        var count = await context.UserSettings
            .Where(row => row.UserId == userId && row.Revision == request.Revision - 1)
            .ExecuteUpdateAsync(row => row
                .SetProperty(item => item.Revision, request.Revision)
                .SetProperty(item => item.EncryptedSettings, request.Content)
                .SetProperty(item => item.UpdatedAt, now), cancellationToken);
        return count == 1 ? TypedResults.NoContent() : ApiProblem.RevisionConflict();
    }
}
