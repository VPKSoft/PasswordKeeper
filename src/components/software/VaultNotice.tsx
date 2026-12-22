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

import { Alert, Button } from "antd";
import * as React from "react";
import { useLocalize } from "../../I18n";
import type { ServerError, ServerStatus } from "../../utilities/app/Server";
import { formatTime } from "./server/ServerFields";

/**
 * The props for the {@link VaultNotice} component.
 */
type VaultNoticeProps = {
    /** The state of the connection. */
    status: ServerStatus | undefined;
    /** A value indicating whether the vault was opened without a connection. */
    isOffline: boolean;
    /** The reason why the latest changes could not be received, if any. */
    error: ServerError | undefined;
    /** The current locale code. */
    locale: string;
    /** The names of the groups in which someone is waiting for the user. */
    waitingGroups: string[];
    /** Occurs when the user wants to see the groups. */
    onShowGroups: () => void;
    /** Occurs when the user wants to sign in again. */
    onSignIn: () => void;
    /** Occurs when the user wants to try the connection again. */
    onRetry: () => void;
};

/**
 * Tells the user if the displayed vault may not be the latest.
 * @param param0 The component props: {@link VaultNoticeProps}.
 * @returns A component.
 */
const VaultNotice = ({
    status,
    isOffline,
    error,
    locale,
    waitingGroups,
    onShowGroups,
    onSignIn,
    onRetry,
}: VaultNoticeProps) => {
    const lv = useLocalize("vault");
    const ls = useLocalize("server");
    const lh = useLocalize("sharing");

    if (isOffline) {
        const time = status?.syncedAt ? formatTime(new Date(status.syncedAt).toISOString(), locale) : "?";
        return (
            <Alert
                type="warning"
                banner
                message={lv("offline", undefined, { time }, false)}
                action={
                    <Button size="small" onClick={onSignIn}>
                        {ls("signIn")}
                    </Button>
                }
            />
        );
    }
    if (error) {
        const reason = ls(`error_${error.code}`, ls("error_unknown", undefined, error, false));
        return (
            <Alert
                type="warning"
                banner
                message={`${lv("notLatest")} ${reason}`}
                action={
                    <Button size="small" onClick={onRetry}>
                        {lv("retry")}
                    </Button>
                }
            />
        );
    }
    if (waitingGroups.length > 0) {
        return (
            <Alert
                type="info"
                banner
                message={lh("groupsNeedYou", undefined, { names: waitingGroups.join(", ") }, false)}
                action={
                    <Button size="small" onClick={onShowGroups}>
                        {lh("openGroups")}
                    </Button>
                }
            />
        );
    }
    return null;
};

export { VaultNotice };
