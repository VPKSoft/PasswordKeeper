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

import { Alert, Typography } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import type { KnownUser, Permission, ServerStatus } from "../../../utilities/app/Server";

/** The permissions from the lowest to the highest. */
const permissions: Permission[] = ["read", "write", "manage"];

/** Gets the users by their identifiers. */
type FindUser = (id: string) => KnownUser | undefined;

/**
 * A custom hook to find users from the vault and from the list for sharing.
 * @param status The state of the connection, as the names of the signed-in user can be missing from the lists.
 * @param lists The lists of users. The first one with the user is used.
 * @returns A function to find a user.
 */
const useUsers = (status: ServerStatus | undefined, ...lists: (KnownUser[] | undefined)[]): FindUser => {
    const [first, second] = lists;
    return React.useMemo(() => {
        const users = new Map([...(second ?? []), ...(first ?? [])].map(user => [user.id, user]));
        const own = status?.user;
        if (own) {
            const { id, userName, displayName } = own;
            users.set(id, { id, userName, displayName, isActive: true, fingerprint: status.fingerprint });
        }
        return id => users.get(id);
    }, [first, second, status]);
};

/**
 * Gets the text for a user.
 * @param user The user, or `undefined` if the server hasn't told about them.
 * @returns The names, or an empty text if they are not known.
 */
const userText = (user: KnownUser | undefined) => (user?.userName ? `${user.displayName} (${user.userName})` : "");

/**
 * The props for the {@link UserLabel} component.
 */
type UserLabelProps = {
    /** The user, or `undefined` if the server hasn't told about them. */
    user: KnownUser | undefined;
    /** A value indicating whether this is the signed-in user. */
    isOwn: boolean;
};

/**
 * Displays the name of a user and the fingerprint to compare.
 * @param param0 The component props: {@link UserLabelProps}.
 * @returns A component.
 */
const UserLabel = ({ user, isOwn }: UserLabelProps) => {
    const lh = useLocalize("sharing");
    return (
        <>
            <div>
                {userText(user) || lh(user ? "changedUser" : "unknownUser")}
                {isOwn && ` – ${lh("you")}`}
                {user?.userName && !user.isActive && ` – ${lh("disabled")}`}
            </div>
            {user?.fingerprint && (
                <Typography.Text type="secondary" className="Sharing-fingerprint">
                    {user.fingerprint}
                </Typography.Text>
            )}
        </>
    );
};

/**
 * Tells which passwords should be changed after someone was removed.
 * @param param0 The component props.
 * @returns A component.
 */
const KnownPasswords = ({ names }: { names: string[] }) => {
    const lh = useLocalize("sharing");
    return (
        <Alert
            type="warning"
            showIcon
            message={lh("changePasswords")}
            description={
                <ul className="Sharing-passwords">
                    {names.map((name, index) => (
                        <li key={index}>{name}</li>
                    ))}
                </ul>
            }
        />
    );
};

/** The styles that the popups for sharing have in common. */
const sharingStyles = `
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 75vh;
    overflow-y: auto;
    padding-right: 8px;
    p {
        margin: 0;
    }
    .Sharing-fingerprint {
        font-size: 12px;
        font-variant-numeric: tabular-nums;
    }
    .Sharing-row {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 10px;
    }
    .Sharing-target {
        flex: 1;
        min-width: 260px;
    }
    .Sharing-permission {
        min-width: 150px;
    }
    .Sharing-passwords {
        max-height: 120px;
        overflow-y: auto;
        margin: 0;
        padding-left: 18px;
    }
    .Popup-ButtonRow {
        display: flex;
        justify-content: flex-end;
        gap: 10px;
    }
`;

export { KnownPasswords, UserLabel, permissions, sharingStyles, useUsers, userText };
export type { FindUser };
