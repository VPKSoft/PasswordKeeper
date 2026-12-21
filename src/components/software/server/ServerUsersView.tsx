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

import { Button, Form, Popconfirm, Select, Space, Switch, Table, Typography } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import {
    type AssignableRole,
    type Invitation,
    type ManagedUser,
    type ServerError,
    serverCommands,
} from "../../../utilities/app/Server";
import { InvitationText, PasswordField, ServerErrorText, UserNameFields } from "./ServerFields";

/**
 * The props for the {@link ServerUsersView} component.
 */
type ServerUsersViewProps = {
    /** The current locale code. */
    locale: string;
    /** Occurs when the session has ended or the keys have been erased. */
    onSessionLost: (error: ServerError) => void;
};

/**
 * The values for inviting a user. The password is needed only for the next admin, and the role only for others.
 */
type InviteValues = {
    userName: string;
    displayName: string;
    role: AssignableRole;
    password: string;
};

/**
 * A component for the admin to manage the users. The admin never sees the data of the users.
 * @param param0 The component props: {@link ServerUsersViewProps}.
 * @returns A component.
 */
const ServerUsersView = ({ locale, onSessionLost }: ServerUsersViewProps) => {
    const [users, setUsers] = React.useState<ManagedUser[]>([]);
    const [invitation, setInvitation] = React.useState<Invitation>();
    const [form, setForm] = React.useState<"invite" | "transfer">();
    const [busy, error, run] = useServerAction(onSessionLost);
    const ls = useLocalize("server");

    // Run an action and display the users as they are after it, also if it failed.
    const change = React.useCallback(
        async (action?: () => Promise<void>) => {
            const failed = await run(async () => {
                await action?.();
                setUsers(await serverCommands.users());
            });
            return failed;
        },
        [run]
    );

    React.useEffect(() => {
        void change();
    }, [change]);

    const openForm = React.useCallback((newForm?: "invite" | "transfer") => {
        setForm(newForm);
        setInvitation(undefined);
    }, []);

    const onInvite = React.useCallback(
        ({ userName, displayName, role, password }: InviteValues) =>
            void change(async () => {
                const created =
                    form === "transfer"
                        ? await serverCommands.transferAdmin({ password, userName, displayName })
                        : await serverCommands.inviteUser({ userName, displayName, role });
                setInvitation(created);
                setForm(undefined);
            }),
        [change, form]
    );

    const onRenew = React.useCallback(
        (id: string) => void change(async () => setInvitation(await serverCommands.renewInvitation(id))),
        [change]
    );

    const onRename = React.useCallback(
        (user: ManagedUser, text: string) => {
            const displayName = text.trim();
            if (displayName && displayName !== user.displayName) {
                void change(() => serverCommands.updateUser(user.id, { displayName }));
            }
        },
        [change]
    );

    const roles = React.useMemo(
        () => (["member", "manager"] as const).map(role => ({ value: role, label: ls(`role_${role}`) })),
        [ls]
    );

    return (
        <Space direction="vertical" className="Server-content">
            <Space wrap>
                <Button type="primary" onClick={() => openForm("invite")}>
                    {ls("inviteUser")}
                </Button>
                <Button onClick={() => openForm("transfer")}>{ls("transferAdmin")}</Button>
            </Space>
            {form && (
                <Form
                    key={form}
                    layout="vertical"
                    initialValues={{ role: "member" }}
                    onFinish={onInvite}
                    disabled={busy}
                >
                    <p>{ls(form === "transfer" ? "transferAdminHint" : "inviteUserHint")}</p>
                    <UserNameFields withDisplayName />
                    {form === "transfer" ? (
                        <PasswordField />
                    ) : (
                        <Form.Item name="role" label={ls("role")} extra={ls("roleHint")}>
                            <Select options={roles} />
                        </Form.Item>
                    )}
                    <div className="Server-buttonRow">
                        <Button onClick={() => openForm()}>{ls("cancel")}</Button>
                        <Button type="primary" htmlType="submit" loading={busy}>
                            {ls("createInvitation")}
                        </Button>
                    </div>
                </Form>
            )}
            {invitation && <InvitationText invitation={invitation} locale={locale} />}
            <ServerErrorText error={error} />
            <Table<ManagedUser>
                size="small"
                rowKey="id"
                loading={busy}
                dataSource={users}
                pagination={{ pageSize: 10, hideOnSinglePage: true }}
                columns={[
                    { title: ls("userName"), dataIndex: "userName" },
                    {
                        title: ls("displayName"),
                        dataIndex: "displayName",
                        render: (name: string, user) => (
                            <Typography.Text
                                editable={
                                    user.role !== "admin" && {
                                        text: name,
                                        maxLength: 100,
                                        tooltip: ls("rename"),
                                        onChange: text => onRename(user, text),
                                    }
                                }
                            >
                                {name}
                            </Typography.Text>
                        ),
                    },
                    {
                        title: ls("role"),
                        dataIndex: "role",
                        render: (role: ManagedUser["role"], user) =>
                            role === "admin" ? (
                                ls("role_admin")
                            ) : (
                                <Select<AssignableRole>
                                    size="small"
                                    className="Server-role"
                                    value={role}
                                    options={roles}
                                    onChange={newRole =>
                                        void change(() => serverCommands.updateUser(user.id, { role: newRole }))
                                    }
                                />
                            ),
                    },
                    {
                        title: ls("status"),
                        dataIndex: "status",
                        render: (status: ManagedUser["status"], user) =>
                            user.role === "admin" ? (
                                ls("status_active")
                            ) : (
                                <Space>
                                    <Switch
                                        size="small"
                                        checked={status !== "disabled"}
                                        aria-label={ls("enabled")}
                                        onChange={enabled =>
                                            void change(() => serverCommands.updateUser(user.id, { enabled }))
                                        }
                                    />
                                    {ls(`status_${status}`)}
                                </Space>
                            ),
                    },
                    {
                        key: "actions",
                        align: "right",
                        render: (_, user) =>
                            user.role !== "admin" && (
                                <Space>
                                    {user.status === "invited" && (
                                        <Button size="small" onClick={() => onRenew(user.id)}>
                                            {ls("renewInvitation")}
                                        </Button>
                                    )}
                                    <Popconfirm
                                        title={ls("deleteUserQuery", undefined, user, false)}
                                        description={ls("deleteUserHint")}
                                        okText={ls("deleteUser")}
                                        cancelText={ls("cancel")}
                                        okButtonProps={{ danger: true }}
                                        onConfirm={() => void change(() => serverCommands.deleteUser(user.id))}
                                    >
                                        <Button size="small" danger>
                                            {ls("deleteUser")}
                                        </Button>
                                    </Popconfirm>
                                </Space>
                            ),
                    },
                ]}
            />
        </Space>
    );
};

export { ServerUsersView };
