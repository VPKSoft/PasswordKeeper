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

import { faTrashCan } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Button, Tooltip } from "antd";
import * as React from "react";
import { type Locales, useLocalize } from "../../I18n";
import { getPasskeys } from "../../misc/EntryTypes";
import type { DataEntry } from "../../types/PasswordEntry";

/**
 * The props for the {@link EntryPasskeysRow} component.
 */
type EntryPasskeysRowProps = {
    /** The login. */
    entry: DataEntry | null | undefined;
    /** A value indicating whether the passkeys can't be removed. */
    readOnly: boolean;
    /** The current application locale. */
    locale: Locales;
    /** Occurs when the user removes a passkey. */
    onRemoved: (index: number) => void;
};

/**
 * A table row for the passkeys of a login. They are created in the browser, and their private keys are never displayed.
 * @param param0 The component props: {@link EntryPasskeysRowProps}.
 * @returns A component.
 */
const EntryPasskeysRow = ({ entry, readOnly, locale, onRemoved }: EntryPasskeysRowProps) => {
    const le = useLocalize("entries");
    // The newest one first, as the site may not know the older ones any more
    const passkeys = getPasskeys(entry).sort((a, b) => b.createdAt - a.createdAt || b.index - a.index);

    return (
        <tr className="EntryPasskeys">
            <td>
                <Tooltip title={le("passkeysHint")}>
                    <div>{le("passkeys")}</div>
                </Tooltip>
            </td>
            <td>
                {passkeys.map(({ index, id, rpId, userName, createdAt }) => (
                    <div key={id} className="EntryPasskeys-passkey">
                        <span>
                            {userName ? `${rpId} (${userName})` : rpId}
                            {createdAt > 0 &&
                                `, ${new Date(createdAt).toLocaleString(locale, { dateStyle: "short", timeStyle: "short" })}`}
                        </span>
                        {!readOnly && (
                            <Tooltip title={le("removePasskeyHint")}>
                                <Button
                                    icon={<FontAwesomeIcon icon={faTrashCan} />}
                                    onClick={() => onRemoved(index)}
                                    aria-label={le("removePasskey")}
                                />
                            </Tooltip>
                        )}
                    </div>
                ))}
            </td>
        </tr>
    );
};

export { EntryPasskeysRow };
