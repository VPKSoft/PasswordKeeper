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

import { Alert, Button, Form, Modal, Tabs } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import { type ServerError, type ServerStatus, serverCommands } from "../../../utilities/app/Server";
import type { CommonProps } from "../../Types";
import { ServerAccountView } from "../server/ServerAccountView";
import { ServerAuditLogView } from "../server/ServerAuditLogView";
import { PasswordField, ServerErrorText } from "../server/ServerFields";
import { ServerGroupsView } from "../server/ServerGroupsView";
import { ServerSignInView } from "../server/ServerSignInView";
import { ServerUsersView } from "../server/ServerUsersView";

/**
 * The props for the {@link ServerPopup} component.
 */
type ServerPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The current locale code. */
    locale: string;
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /** Occurs when the popup is closed. */
    onClose: () => void;
    /** Occurs when the state of the connection has been loaded or changed. */
    onStatusChange: (status: ServerStatus) => void;
    /** Occurs when the user has signed in, or has opened the keys. */
    onSignedIn: (status: ServerStatus) => void;
    /** Occurs when the user has given the master password to open the keys. */
    onUnlock: (succeeded: boolean) => void;
} & CommonProps;

/**
 * A popup for the user's account on a server: signing in, the account itself and, for the admin, managing the users.
 * @param param0 The component props: {@link ServerPopupProps}.
 * @returns A component.
 */
const ServerPopup = ({
    className,
    visible,
    locale,
    onClose,
    onStatusChange,
    onSignedIn: onSignedInCallback,
    onUnlock,
}: ServerPopupProps) => {
    const [status, setStatus] = React.useState<ServerStatus>();
    const [sessionEnded, setSessionEnded] = React.useState(false);
    const [busy, error, run] = useServerAction();
    const ls = useLocalize("server");
    const lh = useLocalize("sharing");

    const loadStatus = React.useCallback(async () => setStatus(await serverCommands.status()), []);

    // The state can change while the popup is closed, e.g. when the view is locked.
    React.useEffect(() => {
        if (visible) {
            setSessionEnded(false);
            void run(loadStatus);
        } else {
            setStatus(undefined);
        }
    }, [loadStatus, run, visible]);

    React.useEffect(() => {
        if (status) {
            onStatusChange(status);
        }
    }, [onStatusChange, status]);

    const onSignedIn = React.useCallback(
        (newStatus: ServerStatus) => {
            setSessionEnded(false);
            setStatus(newStatus);
            onSignedInCallback(newStatus);
        },
        [onSignedInCallback]
    );

    const onSessionLost = React.useCallback(
        (lost: ServerError) => {
            setSessionEnded(lost.code === "session_ended");
            void run(loadStatus);
        },
        [loadStatus, run]
    );

    const onSignOut = React.useCallback(
        () =>
            void run(async () => {
                await serverCommands.signOut();
                await loadStatus();
            }),
        [loadStatus, run]
    );

    const onRemoveCopy = React.useCallback(
        () =>
            void run(async () => {
                await serverCommands.removeCopy();
                await loadStatus();
            }),
        [loadStatus, run]
    );

    const onUnlockClick = React.useCallback(
        async ({ password }: { password: string }) => {
            const failed = await run(async () => onSignedIn(await serverCommands.unlock(password)));
            if (!failed) {
                onUnlock(true);
            } else if (failed.code === "wrong_password") {
                onUnlock(false);
            }
        },
        [onSignedIn, onUnlock, run]
    );

    const accountView = status?.state === "unlocked" && (
        <ServerAccountView //
            status={status}
            locale={locale}
            onSignOut={onSignOut}
            onRemoveCopy={onRemoveCopy}
            onSessionLost={onSessionLost}
        />
    );

    return (
        <Modal //
            title={ls("title")}
            open={visible}
            width={850}
            centered
            onCancel={onClose}
            footer={null}
            maskClosable={false}
            destroyOnHidden
        >
            <div className={classNames(ServerPopup.name, className)}>
                {sessionEnded && <Alert type="info" showIcon message={ls("error_session_ended")} />}
                {status?.state === "signedOut" && <ServerSignInView onSignedIn={onSignedIn} />}
                {status?.state === "locked" && (
                    <Form layout="vertical" onFinish={onUnlockClick} disabled={busy}>
                        <p>{ls("lockedHint", undefined, { ...status.user, server: status.server }, false)}</p>
                        <PasswordField autoFocus />
                        <ServerErrorText error={error} />
                        <div className="Server-buttonRow">
                            <Button onClick={onSignOut}>{ls("signOut")}</Button>
                            <Button type="primary" htmlType="submit" loading={busy}>
                                {ls("unlock")}
                            </Button>
                        </div>
                    </Form>
                )}
                {status?.user?.role === "admin" && accountView ? (
                    <Tabs
                        destroyOnHidden
                        items={[
                            {
                                key: "users",
                                label: ls("users"),
                                children: <ServerUsersView locale={locale} onSessionLost={onSessionLost} />,
                            },
                            {
                                key: "groups",
                                label: lh("groups"),
                                children: <ServerGroupsView onSessionLost={onSessionLost} />,
                            },
                            {
                                key: "auditLog",
                                label: ls("auditLog"),
                                children: <ServerAuditLogView locale={locale} onSessionLost={onSessionLost} />,
                            },
                            { key: "account", label: ls("ownAccount"), children: accountView },
                        ]}
                    />
                ) : (
                    accountView
                )}
            </div>
        </Modal>
    );
};

const StyledServerPopup = styled(ServerPopup)`
    max-height: 75vh;
    overflow-y: auto;
    padding-right: 8px;
    color-scheme: ${props => (props.darkMode ? "dark" : "light")};
    .Server-content {
        width: 100%;
    }
    .Server-role {
        min-width: 110px;
    }
    .Server-member {
        min-width: 260px;
    }
    .Server-buttonRow {
        display: flex;
        justify-content: flex-end;
        gap: 10px;
        margin: 10px 0;
    }
    .ant-alert {
        margin-bottom: 10px;
    }
`;

export { StyledServerPopup };
