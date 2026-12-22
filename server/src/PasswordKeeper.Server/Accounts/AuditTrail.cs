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

using System.Text.Json;
using PasswordKeeper.Data.Context;
using PasswordKeeper.Data.Entities;

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// The names of the events in the audit log.
/// </summary>
public static class AuditEvents
{
    public const string AdminCreated = "admin.created";
    public const string AdminTransferStarted = "admin.transfer_started";
    public const string AdminTransferred = "admin.transferred";
    public const string UserInvited = "user.invited";
    public const string InvitationRenewed = "user.invitation_renewed";
    public const string InvitationAccepted = "user.invitation_accepted";
    public const string UserUpdated = "user.updated";
    public const string UserDeleted = "user.deleted";
    public const string SignedIn = "auth.signed_in";
    public const string SignInFailed = "auth.sign_in_failed";
    public const string SignedOut = "auth.signed_out";
    public const string PasswordChanged = "auth.password_changed";
    public const string Recovered = "auth.recovered";
    public const string RefreshTokenReused = "auth.refresh_token_reused";
    public const string SessionRevoked = "auth.session_revoked";
    public const string GroupCreated = "group.created";
    public const string GroupRenamed = "group.renamed";
    public const string GroupDeleted = "group.deleted";
    public const string GroupMemberAdded = "group.member_added";
    public const string GroupMemberRemoved = "group.member_removed";
    public const string GroupAccessChanged = "group.access_changed";
    public const string DirectoryCreated = "directory.created";
    public const string DirectoryDeleted = "directory.deleted";
    public const string DirectoryAccessChanged = "directory.access_changed";
}

/// <summary>
/// Adds events to the audit log. They are saved together with the change they describe.
/// </summary>
public static class AuditTrail
{
    /// <summary>
    /// Adds an event about a user. Never put keys, tokens or anything a user could have typed by mistake in the details,
    /// such as an unknown user name, which may be a password.
    /// </summary>
    public static void AddAuditEvent(
        this PasswordKeeperContext context, string eventType, Guid? actorId, Guid? userId, object? details = null) =>
        context.AddAuditEvent(eventType, actorId, userId is null ? null : "user", userId, details);

    /// <summary>
    /// Adds an event about a group. The rules for the details are the same.
    /// </summary>
    public static void AddGroupEvent(
        this PasswordKeeperContext context, string eventType, Guid actorId, Guid groupId, object? details = null) =>
        context.AddAuditEvent(eventType, actorId, "group", groupId, details);

    /// <summary>
    /// Adds an event about a shared directory. The rules for the details are the same.
    /// </summary>
    public static void AddDirectoryEvent(
        this PasswordKeeperContext context, string eventType, Guid actorId, Guid directoryId, object? details = null) =>
        context.AddAuditEvent(eventType, actorId, "directory", directoryId, details);

    private static void AddAuditEvent(
        this PasswordKeeperContext context, string eventType, Guid? actorId, string? targetType, Guid? targetId,
        object? details) =>
        context.AuditLogs.Add(new AuditLog
        {
            EventType = eventType,
            ActorUserId = actorId,
            TargetType = targetType,
            TargetId = targetId,
            Details = JsonSerializer.Serialize(details ?? new { }, JsonSerializerOptions.Web),
        });
}
