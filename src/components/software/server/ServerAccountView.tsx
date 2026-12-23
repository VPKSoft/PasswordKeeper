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

import { Alert, Button, Descriptions, Form, Popconfirm, Space, Table } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import { type ServerError, type ServerSession, type ServerStatus, serverCommands } from "../../../utilities/app/Server";
import { StyledPasswordTextBox } from "../../reusable/inputs/PasswordTextBox";
import { NewPasswordFields, PasswordField, ServerErrorText, formatTime } from "./ServerFields";

/**
 * The props for the {@link ServerAccountView} component.
 */
type ServerAccountViewProps = {
    /** The state of the connection. */
    status: ServerStatus;
    /** The current locale code. */
    locale: string;
    /** Occurs when the user wants to sign out. */
    onSignOut: () => void;
    /** Occurs when the user wants to remove the copy of the vault from this device. */
    onRemoveCopy: () => void;
    /** Occurs when the session has ended or the keys have been erased. */
    onSessionLost: (error: ServerError) => void;
};

/**
 * A component for the user's own account: the password, the account key and the signed-in devices.
 * @param param0 The component props: {@link ServerAccountViewProps}.
 * @returns A component.
 */
const ServerAccountView = ({ status, locale, onSignOut, onRemoveCopy, onSessionLost }: ServerAccountViewProps) => {
    const [form, setForm] = React.useState<"password" | "accountKey">();
    const [accountKey, setAccountKey] = React.useState<string>();
    const [passwordChanged, setPasswordChanged] = React.useState(false);
    const [sessions, setSessions] = React.useState<ServerSession[]>([]);
    const [busy, error, run] = useServerAction(onSessionLost);
    const ls = useLocalize("server");
    const lv = useLocalize("vault");
    const lc = useLocalize("common");

    const loadSessions = React.useCallback(async () => setSessions(await serverCommands.sessions()), []);

    React.useEffect(() => {
        if (!status.isOffline) {
            void run(loadSessions);
        }
    }, [loadSessions, run, status.isOffline]);

    const openForm = React.useCallback((newForm?: "password" | "accountKey") => {
        setForm(newForm);
        setAccountKey(undefined);
        setPasswordChanged(false);
    }, []);

    const onChangePassword = React.useCallback(
        ({ password, newPassword }: { password: string; newPassword: string }) =>
            void run(async () => {
                await serverCommands.changePassword(password, newPassword);
                setForm(undefined);
                setPasswordChanged(true);
                await loadSessions();
            }),
        [loadSessions, run]
    );

    const onShowAccountKey = React.useCallback(
        ({ password }: { password: string }) =>
            void run(async () => {
                setAccountKey(await serverCommands.accountKey(password));
                setForm(undefined);
            }),
        [run]
    );

    const onRevoke = React.useCallback(
        (id: string) =>
            void run(async () => {
                await serverCommands.revokeSession(id);
                await loadSessions();
            }),
        [loadSessions, run]
    );

    return (
        <Space direction="vertical" className="Server-content">
            <Descriptions
                size="small"
                column={1}
                bordered
                items={[
                    { key: "server", label: ls("server"), children: status.server },
                    ...(status.serverCode
                        ? [
                              {
                                  key: "serverCode",
                                  label: ls("serverCode"),
                                  children: (
                                      <>
                                          {status.serverCode}
                                          <br />
                                          {ls("serverCodeHint")}
                                      </>
                                  ),
                              },
                          ]
                        : []),
                    {
                        key: "user",
                        label: ls("user"),
                        children: `${status.user?.displayName} (${status.user?.userName})`,
                    },
                    { key: "role", label: ls("role"), children: ls(`role_${status.user?.role}`) },
                    ...(status.fingerprint
                        ? [{ key: "fingerprint", label: ls("fingerprint"), children: status.fingerprint }]
                        : []),
                ]}
            />
            {!status.isAccountKeySaved && <Alert type="warning" showIcon message={ls("accountKeyNotSaved")} />}
            {status.isOffline && <Alert type="info" showIcon message={ls("error_offline")} />}
            {status.user?.role !== "admin" && lv("removeCopyHint")}
            <Space wrap>
                {!status.isOffline && <Button onClick={() => openForm("password")}>{ls("changePassword")}</Button>}
                <Button onClick={() => openForm("accountKey")}>{ls("showAccountKey")}</Button>
                {status.user?.role !== "admin" && (
                    <Popconfirm
                        title={lv("removeCopyQuery")}
                        okText={lc("yes")}
                        cancelText={lc("no")}
                        onConfirm={onRemoveCopy}
                    >
                        <Button>{lv("removeCopy")}</Button>
                    </Popconfirm>
                )}
                <Button onClick={onSignOut}>{ls("signOut")}</Button>
            </Space>
            {form && (
                <Form
                    key={form}
                    layout="vertical"
                    disabled={busy}
                    onFinish={form === "password" ? onChangePassword : onShowAccountKey}
                >
                    <PasswordField autoFocus />
                    {form === "password" && <NewPasswordFields />}
                    <div className="Server-buttonRow">
                        <Button onClick={() => openForm()}>{ls("cancel")}</Button>
                        <Button type="primary" htmlType="submit" loading={busy}>
                            {ls(form === "password" ? "changePassword" : "showAccountKey")}
                        </Button>
                    </div>
                </Form>
            )}
            {accountKey && (
                <>
                    <StyledPasswordTextBox value={accountKey} readonly initialShowPassword showCopyButton />
                    {ls("accountKeyHint")}
                </>
            )}
            {passwordChanged && <Alert type="success" showIcon message={ls("passwordChanged")} />}
            <ServerErrorText error={error} />
            {!status.isOffline && (
                <Table<ServerSession>
                    size="small"
                    rowKey="id"
                    loading={busy}
                    dataSource={sessions}
                    pagination={false}
                    columns={[
                        { title: ls("device"), dataIndex: "deviceName" },
                        {
                            title: ls("signedInAt"),
                            dataIndex: "createdAt",
                            render: (time: string) => formatTime(time, locale),
                        },
                        {
                            key: "actions",
                            align: "right",
                            render: (_, session) =>
                                session.isCurrent ? (
                                    ls("thisDevice")
                                ) : (
                                    <Button size="small" onClick={() => onRevoke(session.id)}>
                                        {ls("signOut")}
                                    </Button>
                                ),
                        },
                    ]}
                />
            )}
        </Space>
    );
};

export { ServerAccountView };
