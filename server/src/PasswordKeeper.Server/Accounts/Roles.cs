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

namespace PasswordKeeper.Server.Accounts;

/// <summary>
/// The roles, which the first migration adds to the database.
/// </summary>
public static class Roles
{
    public const string Admin = "admin";
    public const string Manager = "manager";
    public const string Member = "member";

    public const short AdminId = 1;
    public const short ManagerId = 2;
    public const short MemberId = 3;

    /// <summary>
    /// Gets the ID of a role that can be given to a user. There is only one admin, so it is not one of them.
    /// </summary>
    public static short GetAssignableId(string role) => role switch
    {
        Manager => ManagerId,
        Member => MemberId,
        _ => throw new ArgumentOutOfRangeException(nameof(role), role, null),
    };
}

/// <summary>
/// The states of a user, as in the database.
/// </summary>
public static class UserStatus
{
    public const string Invited = "invited";
    public const string Active = "active";
    public const string Disabled = "disabled";
}

/// <summary>
/// The rules for user names.
/// </summary>
public static class UserNames
{
    /// <summary>
    /// Only basic letters are allowed, because many others look the same and could be used to pose as someone else.
    /// The display name can contain anything.
    /// </summary>
    public const string Pattern = "[A-Za-z0-9][A-Za-z0-9._@-]{0,63}";

    /// <summary>
    /// Gets the form in which a name is stored and searched for.
    /// </summary>
    public static string Normalize(string userName) => userName.Trim().ToLowerInvariant();
}
