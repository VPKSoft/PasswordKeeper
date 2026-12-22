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

import { Button, Checkbox, Form, Input, Popconfirm, Select, Space, Table, Tag, Typography } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import {
    type GroupMember,
    type ManagedGroup,
    type ManagedUser,
    type ServerError,
    serverCommands,
} from "../../../utilities/app/Server";
import { ServerErrorText } from "./ServerFields";

/**
 * The props for the {@link ServerGroupsView} component.
 */
type ServerGroupsViewProps = {
    /** Occurs when the session has ended or the keys have been erased. */
    onSessionLost: (error: ServerError) => void;
};

/**
 * A component for the admin to manage the groups. A manager of the group must approve those the admin adds.
 * @param param0 The component props: {@link ServerGroupsViewProps}.
 * @returns A component.
 */
const ServerGroupsView = ({ onSessionLost }: ServerGroupsViewProps) => {
    const [groups, setGroups] = React.useState<ManagedGroup[]>([]);
    const [users, setUsers] = React.useState<ManagedUser[]>([]);
    const [newName, setNewName] = React.useState("");
    const [busy, error, run] = useServerAction(onSessionLost);
    const ls = useLocalize("server");
    const lh = useLocalize("sharing");

    const load = React.useCallback(async () => {
        const [newGroups, newUsers] = await Promise.all([serverCommands.groups(), serverCommands.users()]);
        setGroups(newGroups);
        setUsers(newUsers);
    }, []);

    // Run an action and display the groups as they are after it.
    const change = React.useCallback(
        (action?: () => Promise<unknown>) =>
            run(async () => {
                await action?.();
                await load();
            }),
        [load, run]
    );

    React.useEffect(() => {
        void change();
    }, [change]);

    const onCreate = async () => {
        const name = newName.trim();
        if (name && !(await change(() => serverCommands.addGroup(name)))) {
            setNewName("");
        }
    };

    const onRename = (group: ManagedGroup, text: string) => {
        const name = text.trim();
        if (name && name !== group.name) {
            void change(() => serverCommands.renameGroup(group.id, name));
        }
    };

    const renderMembers = (group: ManagedGroup) => {
        const known = new Set(group.members.map(member => member.userId));
        const options = users
            .filter(user => user.role !== "admin" && user.status === "active" && !known.has(user.id))
            .map(user => ({ value: user.id, label: `${user.displayName} (${user.userName})` }));
        return (
            <Space direction="vertical" className="Server-content">
                <Table<GroupMember>
                    size="small"
                    rowKey="userId"
                    dataSource={group.members}
                    pagination={false}
                    columns={[
                        {
                            title: lh("member"),
                            dataIndex: "userId",
                            render: (id: string) => {
                                const user = users.find(item => item.id === id);
                                return user ? `${user.displayName} (${user.userName})` : ls("deletedUser");
                            },
                        },
                        {
                            key: "status",
                            title: ls("status"),
                            render: (_, { isManager, isWaiting }) => (
                                <>
                                    {isManager && <Tag>{lh("manager")}</Tag>}
                                    {isWaiting && <Tag color="orange">{lh("waiting")}</Tag>}
                                </>
                            ),
                        },
                        {
                            key: "actions",
                            align: "right",
                            render: (_, { userId }) => (
                                <Popconfirm
                                    title={lh("removeMemberQuery")}
                                    description={lh("removeMemberHint")}
                                    okText={lh("remove")}
                                    cancelText={ls("cancel")}
                                    okButtonProps={{ danger: true }}
                                    onConfirm={() =>
                                        void change(() => serverCommands.removeGroupMember(group.id, userId))
                                    }
                                >
                                    <Button size="small" danger>
                                        {lh("remove")}
                                    </Button>
                                </Popconfirm>
                            ),
                        },
                    ]}
                />
                <Form<{ userId: string; isManager?: boolean }>
                    // Clears the fields after someone was added
                    key={group.members.length}
                    layout="inline"
                    disabled={busy}
                    initialValues={{ isManager: group.members.length === 0 }}
                    onFinish={({ userId, isManager }) =>
                        void change(() => serverCommands.addGroupMember(group.id, userId, isManager === true))
                    }
                >
                    <Form.Item name="userId" rules={[{ required: true, message: ls("required") }]}>
                        <Select
                            className="Server-member"
                            aria-label={lh("addMember")}
                            placeholder={lh("addMember")}
                            options={options}
                            notFoundContent={lh("noTargets")}
                            showSearch
                            optionFilterProp="label"
                        />
                    </Form.Item>
                    <Form.Item name="isManager" valuePropName="checked">
                        <Checkbox>{lh("manager")}</Checkbox>
                    </Form.Item>
                    <Button htmlType="submit">{lh("add")}</Button>
                </Form>
            </Space>
        );
    };

    return (
        <Space direction="vertical" className="Server-content">
            {lh("adminGroupsHint")}
            <Space wrap>
                <Input
                    aria-label={lh("newGroup")}
                    placeholder={lh("newGroup")}
                    value={newName}
                    maxLength={100}
                    autoComplete="off"
                    onChange={event => setNewName(event.target.value)}
                    onPressEnter={() => void onCreate()}
                />
                <Button type="primary" onClick={() => void onCreate()} disabled={!newName.trim() || busy}>
                    {lh("createGroup")}
                </Button>
            </Space>
            <ServerErrorText error={error} />
            <Table<ManagedGroup>
                size="small"
                rowKey="id"
                loading={busy}
                dataSource={groups}
                pagination={{ pageSize: 10, hideOnSinglePage: true }}
                expandable={{ expandedRowRender: renderMembers }}
                columns={[
                    {
                        title: lh("group"),
                        dataIndex: "name",
                        render: (name: string, group) => (
                            <Typography.Text
                                editable={{
                                    text: name,
                                    maxLength: 100,
                                    tooltip: ls("rename"),
                                    onChange: text => onRename(group, text),
                                }}
                            >
                                {name}
                            </Typography.Text>
                        ),
                    },
                    {
                        title: lh("members"),
                        dataIndex: "members",
                        render: (members: GroupMember[]) => members.length,
                    },
                    {
                        title: ls("status"),
                        dataIndex: "hasKey",
                        render: (hasKey: boolean) => lh(hasKey ? "groupInUse" : "groupNotInUse"),
                    },
                    {
                        key: "actions",
                        align: "right",
                        render: (_, group) => (
                            <Popconfirm
                                title={lh("deleteGroupQuery", undefined, group, false)}
                                okText={ls("deleteUser")}
                                cancelText={ls("cancel")}
                                okButtonProps={{ danger: true }}
                                onConfirm={() => void change(() => serverCommands.deleteGroup(group.id))}
                            >
                                <Button size="small" danger>
                                    {ls("deleteUser")}
                                </Button>
                            </Popconfirm>
                        ),
                    },
                ]}
            />
        </Space>
    );
};

export { ServerGroupsView };
