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

using System.ComponentModel.DataAnnotations;

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// The Argon2id settings of a user. The limits are the same as in the vault-crypto library.
/// </summary>
public sealed record KdfSettings(
    [property: Required, Length(32, 32)] byte[] Salt,
    [property: Range(64 * 1024, 2 * 1024 * 1024)] int MemoryKib,
    [property: Range(3, 20)] int Iterations,
    [property: Range(1, 16)] int Parallelism);

/// <summary>
/// What a user signs in with. The user key is wrapped in the app, and is left out for the admin, who has no vault.
/// </summary>
public sealed record NewPassword(
    [property: Required] KdfSettings Kdf,
    [property: Required, Length(32, 32)] byte[] AuthKey,
    [property: Length(113, 113)] byte[]? WrappedUserKey);

/// <summary>
/// The recovery key of a user, in the same form as the password.
/// </summary>
public sealed record NewRecovery(
    [property: Required, Length(32, 32)] byte[] AuthKey,
    [property: Length(113, 113)] byte[]? WrappedUserKey);

/// <summary>
/// The public keys of a user, and the private ones encrypted with the user key.
/// </summary>
public sealed record UserKeys(
    [property: Range(1, int.MaxValue)] int Version,
    [property: Required, Length(1216, 1216)] byte[] KemPublicKey,
    [property: Required, Length(32, 32)] byte[] SigningPublicKey,
    [property: Required, Length(145, 145)] byte[] WrappedPrivateKeys,
    [property: Required, Length(64, 64)] byte[] Signature);

public sealed record PreloginRequest([property: Required, StringLength(64)] string UserName);

public sealed record LoginRequest(
    [property: Required, StringLength(64)] string UserName,
    [property: Required, Length(32, 32)] byte[] AuthKey,
    [property: Required, StringLength(100)] string DeviceName);

public sealed record RefreshRequest([property: Required, StringLength(100)] string RefreshToken);

public sealed record ChangePasswordRequest(
    [property: Required, Length(32, 32)] byte[] CurrentAuthKey,
    [property: Required] NewPassword Password);

public sealed record OpenRecoveryRequest(
    [property: Required, StringLength(64)] string UserName,
    [property: Required, Length(32, 32)] byte[] RecoveryAuthKey);

public sealed record RecoverRequest(
    [property: Required, StringLength(64)] string UserName,
    [property: Required, Length(32, 32)] byte[] RecoveryAuthKey,
    [property: Required] NewPassword Password,
    [property: Required] NewRecovery Recovery,
    [property: Required, StringLength(100)] string DeviceName);

public sealed record SetupRequest(
    [property: Required, StringLength(64)] string Code,
    [property: Required, RegularExpression(UserNames.Pattern)] string UserName,
    [property: Required, StringLength(100)] string DisplayName,
    [property: Required] NewPassword Password,
    [property: Required] NewRecovery Recovery,
    [property: Required, StringLength(100)] string DeviceName);

public sealed record OpenInvitationRequest([property: Required, StringLength(100)] string Token);

public sealed record AcceptInvitationRequest(
    [property: Required, StringLength(100)] string Token,
    [property: Required] NewPassword Password,
    [property: Required] NewRecovery Recovery,
    UserKeys? Keys,
    [property: Required, StringLength(100)] string DeviceName);

public sealed record CreateUserRequest(
    [property: Required, RegularExpression(UserNames.Pattern)] string UserName,
    [property: Required, StringLength(100)] string DisplayName,
    [property: Required, AllowedValues(Roles.Manager, Roles.Member)] string Role);

public sealed record UpdateUserRequest(
    [property: StringLength(100, MinimumLength = 1)] string? DisplayName,
    [property: AllowedValues(Roles.Manager, Roles.Member, null)] string? Role,
    bool? Enabled);

public sealed record TransferAdminRequest(
    [property: Required, Length(32, 32)] byte[] CurrentAuthKey,
    [property: Required, RegularExpression(UserNames.Pattern)] string UserName,
    [property: Required, StringLength(100)] string DisplayName);

public sealed record SetupState(bool Required);

public sealed record UserInfo(Guid Id, string UserName, string DisplayName, string Role);

public sealed record AdminUserInfo(
    Guid Id, string UserName, string DisplayName, string Role, string Status, DateTime CreatedAt);

/// <summary>
/// The encrypted keys the app needs to open the vault of the user.
/// </summary>
public sealed record VaultKeys(byte[] WrappedUserKey, IReadOnlyList<UserKeys> Keys);

public sealed record Tokens(
    string AccessToken, DateTime AccessExpiresAt, string RefreshToken, DateTime RefreshExpiresAt);

public sealed record SignedIn(UserInfo User, Tokens Tokens, VaultKeys? Vault);

public sealed record RecoveryInfo(Guid UserId, string Role, byte[]? RecoveryWrappedUserKey);

public sealed record InvitationInfo(Guid UserId, string UserName, string DisplayName, bool IsAdmin);

public sealed record CreatedInvitation(Guid UserId, string Token, DateTime ExpiresAt);

public sealed record SessionInfo(Guid Id, string DeviceName, DateTime CreatedAt, DateTime ExpiresAt, bool IsCurrent);

public sealed record AuditEvent(
    long Id, DateTime OccurredAt, Guid? ActorUserId, string EventType, string? TargetType, Guid? TargetId, string Details);
