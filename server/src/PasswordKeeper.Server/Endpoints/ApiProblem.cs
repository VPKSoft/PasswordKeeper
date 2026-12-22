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

namespace PasswordKeeper.Server.Endpoints;

/// <summary>
/// The errors of the API. The app shows its own text for each code.
/// </summary>
public static class ApiProblem
{
    public static ProblemHttpResult SignInFailed() =>
        Create(StatusCodes.Status401Unauthorized, "sign_in_failed", "The user name or the key is wrong.");

    public static ProblemHttpResult AccountDisabled() =>
        Create(StatusCodes.Status403Forbidden, "account_disabled", "The account has been disabled.");

    public static ProblemHttpResult SessionEnded() =>
        Create(StatusCodes.Status401Unauthorized, "session_ended", "The session has ended. Sign in again.");

    public static ProblemHttpResult TooManyAttempts() =>
        Create(StatusCodes.Status429TooManyRequests, "too_many_attempts", "Too many attempts. Wait a minute.");

    public static ProblemHttpResult WrongSetupCode() =>
        Create(StatusCodes.Status403Forbidden, "wrong_setup_code", "The setup code is wrong.");

    public static ProblemHttpResult AlreadySetUp() =>
        Create(StatusCodes.Status409Conflict, "already_set_up", "The admin account already exists.");

    public static ProblemHttpResult InvalidInvitation() =>
        Create(StatusCodes.Status404NotFound, "invalid_invitation", "The invitation is wrong, used or too old.");

    public static ProblemHttpResult WrongKeys() =>
        Create(StatusCodes.Status400BadRequest, "wrong_keys", "The user keys are required, except for the admin.");

    public static ProblemHttpResult UserNameTaken() =>
        Create(StatusCodes.Status409Conflict, "user_name_taken", "The user name is already in use.");

    public static ProblemHttpResult UserNotFound() =>
        Create(StatusCodes.Status404NotFound, "user_not_found", "There is no such user.");

    public static ProblemHttpResult AdminCannotChange() =>
        Create(StatusCodes.Status409Conflict, "admin_cannot_change", "The admin account can only be transferred.");

    public static ProblemHttpResult NotInvited() =>
        Create(StatusCodes.Status409Conflict, "not_invited", "The user isn't waiting for an invitation.");

    public static ProblemHttpResult SignaturesInUse() =>
        Create(StatusCodes.Status409Conflict, "signatures_in_use",
            "Others still use data signed by the user. Disable the user instead.");

    public static ProblemHttpResult SessionNotFound() =>
        Create(StatusCodes.Status404NotFound, "session_not_found", "There is no such session.");

    public static ProblemHttpResult DirectoryNotFound() =>
        Create(StatusCodes.Status404NotFound, "directory_not_found", "There is no such directory.");

    public static ProblemHttpResult EntryNotFound() =>
        Create(StatusCodes.Status404NotFound, "entry_not_found", "There is no such entry.");

    public static ProblemHttpResult RevisionConflict() =>
        Create(StatusCodes.Status409Conflict, "revision_conflict", "The data has changed. Synchronize first.");

    public static ProblemHttpResult KeysChanged() =>
        Create(StatusCodes.Status409Conflict, "keys_changed", "The keys have changed. Synchronize first.");

    public static ProblemHttpResult PermissionNeeded() =>
        Create(StatusCodes.Status403Forbidden, "permission_needed", "The permission to the directory isn't enough.");

    public static ProblemHttpResult ManagerNeeded() =>
        Create(StatusCodes.Status403Forbidden, "manager_needed", "Only a manager can do this.");

    public static ProblemHttpResult NewKeyNeeded() =>
        Create(StatusCodes.Status409Conflict, "new_key_needed", "Removing or lowering access needs a new key.");

    public static ProblemHttpResult IncompleteAccess() =>
        Create(StatusCodes.Status400BadRequest, "incomplete_access",
            "The access has no manager, or someone doesn't get the key.");

    public static ProblemHttpResult RecipientNotFound() =>
        Create(StatusCodes.Status404NotFound, "recipient_not_found", "There is no such user or group to share with.");

    public static ProblemHttpResult GroupNotFound() =>
        Create(StatusCodes.Status404NotFound, "group_not_found", "There is no such group.");

    public static ProblemHttpResult GroupNameTaken() =>
        Create(StatusCodes.Status409Conflict, "group_name_taken", "The group name is already in use.");

    public static ProblemHttpResult GroupInUse() =>
        Create(StatusCodes.Status409Conflict, "group_in_use", "Remove the group from the shared directories first.");

    public static ProblemHttpResult AlreadyMember() =>
        Create(StatusCodes.Status409Conflict, "already_member", "The user is already a member of the group.");

    public static ProblemHttpResult HttpsRequired() =>
        Create(StatusCodes.Status400BadRequest, "https_required", "Use an encrypted connection (HTTPS).");

    private static ProblemHttpResult Create(int status, string code, string detail) =>
        TypedResults.Problem(detail, statusCode: status, extensions: new Dictionary<string, object?> { ["code"] = code });
}
