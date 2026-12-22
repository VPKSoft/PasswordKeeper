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

import { Alert, Button, Checkbox, Input, Modal, Select, Table, Tag } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import type { GroupMember, OpenedGroup, ServerStatus, ShareTargets } from "../../../utilities/app/Server";
import { type VaultData, getKnownPasswords } from "../../../utilities/app/Vault";
import type { CommonProps } from "../../Types";
import { KnownPasswords, UserLabel, sharingStyles, useUsers, userText } from "../sharing/SharingFields";

/**
 * The props for the {@link GroupsPopup} component.
 */
type GroupsPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The vault. */
    data: VaultData;
    /** The state of the connection. */
    status: ServerStatus | undefined;
    /** A value indicating whether nothing can be changed. */
    readOnly: boolean;
    /** Gets the users that can be added to a group. */
    loadTargets: () => Promise<ShareTargets>;
    /** Creates a group and returns its identifier. */
    onCreate: (name: string) => Promise<string>;
    /** Saves the members of a group. */
    onSave: (groupId: string, revision: number, members: GroupMember[]) => Promise<void>;
    /** Gets the latest changes from the server. */
    onRefresh: () => Promise<void>;
    /** Occurs when the popup is closed. */
    onClose: () => void;
} & CommonProps;

/** The members the user is changing. */
type EditedMembers = {
    /** The revision the changes are based on. */
    revision: number;
    members: GroupMember[];
};

const toComparable = (members: GroupMember[]) =>
    members
        .map(member => `${member.userId}:${member.isManager}:${member.isWaiting}`)
        .sort()
        .join();

/**
 * Gets the members to start editing from. The user approves themself by taking the group into use.
 * @param group The group.
 * @param ownId The identifier of the signed-in user.
 * @returns The members.
 */
const initialMembers = (group: OpenedGroup | undefined, ownId: string | undefined) =>
    (group?.members ?? []).map(member => (member.userId === ownId ? { ...member, isWaiting: false } : member));

/**
 * A popup component to see the groups of the user, and to change the members of those the user manages.
 * @param param0 The component props: {@link GroupsPopupProps}.
 * @returns A component.
 */
const GroupsPopup = ({
    className,
    visible,
    data,
    status,
    readOnly,
    loadTargets,
    onCreate,
    onSave,
    onRefresh,
    onClose,
}: GroupsPopupProps) => {
    const [targets, setTargets] = React.useState<ShareTargets>();
    const [groupId, setGroupId] = React.useState<string>();
    const [edited, setEdited] = React.useState<EditedMembers>();
    const [selected, setSelected] = React.useState<string>();
    const [newName, setNewName] = React.useState("");
    const [knownPasswords, setKnownPasswords] = React.useState<string[]>([]);
    const [busy, error, run] = useServerAction();
    const lh = useLocalize("sharing");
    const lu = useLocalize("ui");

    const ownId = status?.user?.id;
    const canCreate = !readOnly && status?.user?.role === "manager";
    const groups = React.useMemo(
        () => data.groups.filter(item => !item.isDeleted).sort((a, b) => a.name.localeCompare(b.name)),
        [data.groups]
    );
    const group = groups.find(item => item.id === groupId) ?? groups[0];
    const canManage = !readOnly && group?.isManager === true;
    const findUser = useUsers(status, data.users, targets?.users);
    const members = edited?.members ?? initialMembers(group, ownId);
    const isChanged =
        canManage &&
        (!group.isInUse ||
            (edited !== undefined && toComparable(edited.members) !== toComparable(initialMembers(group, ownId))));
    const isOutdated = edited !== undefined && isChanged && edited.revision !== group?.revision;

    // biome-ignore lint/correctness/useExhaustiveDependencies: everything starts again when the popup opens
    React.useEffect(() => {
        setTargets(undefined);
        setGroupId(undefined);
        setEdited(undefined);
        setSelected(undefined);
        setNewName("");
        setKnownPasswords([]);
    }, [visible]);

    React.useEffect(() => {
        let isCurrent = true;
        if (visible && !readOnly) {
            void run(async () => {
                const result = await loadTargets();
                if (isCurrent) {
                    setTargets(result);
                }
            });
        }
        return () => {
            isCurrent = false;
        };
    }, [loadTargets, readOnly, run, visible]);

    const openGroup = React.useCallback((id: string) => {
        setGroupId(id);
        setEdited(undefined);
        setSelected(undefined);
        setKnownPasswords([]);
    }, []);

    const onCreateClick = () => {
        const name = newName.trim();
        if (name) {
            void run(async () => {
                openGroup(await onCreate(name));
                setNewName("");
            });
        }
    };

    const change = (newMembers: GroupMember[]) => {
        if (group) {
            // Remembers which group was opened, as another one can become the first in the list
            setGroupId(group.id);
            setEdited(current => ({ revision: current?.revision ?? group.revision, members: newMembers }));
        }
    };

    const update = (member: GroupMember, changes: Partial<GroupMember>) =>
        change(members.map(item => (item === member ? { ...item, ...changes } : item)));

    const onAdd = () => {
        if (selected) {
            change([...members, { userId: selected, isManager: false, isWaiting: false }]);
            setSelected(undefined);
        }
    };

    const onSaveClick = () => {
        if (!group) {
            return;
        }
        const kept = new Set(members.map(member => member.userId));
        const isRemoved = group.members.some(member => !member.isWaiting && !kept.has(member.userId));
        const directoryIds = data.directories
            .filter(directory => directory.access?.grants.some(grant => grant.groupId === group.id))
            .map(directory => directory.id);
        const names = isRemoved ? getKnownPasswords(data, directoryIds) : [];
        void run(async () => {
            try {
                // Those left out here keep waiting
                const approved = members.filter(member => !member.isWaiting);
                await onSave(group.id, edited?.revision ?? group.revision, approved);
                setKnownPasswords(names);
            } catch (error) {
                await onRefresh().catch(() => undefined);
                throw error;
            } finally {
                setEdited(undefined);
            }
        });
    };

    const known = new Set(members.map(member => member.userId));
    const options = (targets?.users ?? [])
        .filter(user => user.isActive && user.id !== ownId && !known.has(user.id))
        .map(user => ({ value: user.id, label: userText(user) }))
        .filter(option => option.label);
    const selectedUser = selected ? findUser(selected) : undefined;
    const hasOneManager = members.filter(member => member.isManager && !member.isWaiting).length === 1;

    return (
        <Modal
            title={lh("groups")}
            open={visible}
            width={720}
            centered
            footer={null}
            onCancel={onClose}
            maskClosable={!isChanged}
        >
            <div className={classNames(GroupsPopup.name, className)}>
                {canCreate && (
                    <div className="Sharing-row">
                        <Input
                            className="Sharing-target"
                            aria-label={lh("newGroup")}
                            placeholder={lh("newGroup")}
                            value={newName}
                            maxLength={100}
                            autoComplete="off"
                            onChange={event => setNewName(event.target.value)}
                            onPressEnter={onCreateClick}
                        />
                        <Button onClick={onCreateClick} disabled={!newName.trim() || busy}>
                            {lh("createGroup")}
                        </Button>
                    </div>
                )}
                {error && <Alert type="error" showIcon message={error} />}
                {!group && <p>{lh(canCreate ? "noGroupsManager" : "noGroups")}</p>}
                {group && (
                    <>
                        <Select
                            aria-label={lh("group")}
                            value={group.id}
                            onChange={openGroup}
                            options={groups.map(item => ({ value: item.id, label: item.name }))}
                            showSearch
                            optionFilterProp="label"
                        />
                        {group.createdBy && (
                            <div>
                                {lh("createdBy")}
                                <UserLabel user={findUser(group.createdBy)} isOwn={group.createdBy === ownId} />
                            </div>
                        )}
                        {!group.isInUse && (
                            <Alert type="info" showIcon message={lh(canManage ? "takeIntoUseHint" : "notInUse")} />
                        )}
                        {canManage && group.isInUse && members.some(member => member.isWaiting) && (
                            <Alert type="info" showIcon message={lh("approveHint")} />
                        )}
                        {isOutdated && <Alert type="warning" showIcon message={lh("outdated")} />}
                        {knownPasswords.length > 0 && <KnownPasswords names={knownPasswords} />}
                        <Table<GroupMember>
                            size="small"
                            rowKey="userId"
                            loading={busy}
                            dataSource={members}
                            pagination={false}
                            columns={[
                                {
                                    key: "name",
                                    title: lh("member"),
                                    render: (_, { userId, isWaiting }) => (
                                        <>
                                            <UserLabel user={findUser(userId)} isOwn={userId === ownId} />
                                            {isWaiting && (
                                                <div>
                                                    <Tag color="orange">{lh("waiting")}</Tag>
                                                </div>
                                            )}
                                        </>
                                    ),
                                },
                                {
                                    title: lh("manager"),
                                    dataIndex: "isManager",
                                    align: "center",
                                    render: (isManager: boolean, member) => (
                                        <Checkbox
                                            aria-label={lh("manager")}
                                            checked={isManager}
                                            disabled={!canManage || member.userId === ownId || member.isWaiting}
                                            onChange={event => update(member, { isManager: event.target.checked })}
                                        />
                                    ),
                                },
                                ...(canManage
                                    ? [
                                          {
                                              key: "actions",
                                              align: "right" as const,
                                              render: (_: unknown, member: GroupMember) =>
                                                  member.userId !== ownId &&
                                                  (member.isWaiting ? (
                                                      <Button
                                                          size="small"
                                                          onClick={() => update(member, { isWaiting: false })}
                                                      >
                                                          {lh("approve")}
                                                      </Button>
                                                  ) : (
                                                      <Button
                                                          size="small"
                                                          danger
                                                          onClick={() =>
                                                              change(members.filter(item => item !== member))
                                                          }
                                                      >
                                                          {lh("remove")}
                                                      </Button>
                                                  )),
                                          },
                                      ]
                                    : []),
                            ]}
                        />
                        {canManage && (
                            <>
                                <div className="Sharing-row">
                                    <Select
                                        className="Sharing-target"
                                        aria-label={lh("addMember")}
                                        placeholder={lh("addMember")}
                                        value={selected}
                                        onChange={setSelected}
                                        options={options}
                                        notFoundContent={lh("noTargets")}
                                        showSearch
                                        optionFilterProp="label"
                                    />
                                    <Button onClick={onAdd} disabled={!selected || busy}>
                                        {lh("add")}
                                    </Button>
                                </div>
                                {selectedUser && (
                                    <div>
                                        {lh("compareFingerprint")}
                                        <UserLabel user={selectedUser} isOwn={false} />
                                    </div>
                                )}
                                {hasOneManager && <Alert type="info" showIcon message={lh("oneGroupManager")} />}
                            </>
                        )}
                    </>
                )}
                <div className="Popup-ButtonRow">
                    {canManage && (
                        <Button type="primary" onClick={onSaveClick} disabled={!isChanged} loading={busy}>
                            {lh(group.isInUse ? "save" : "takeIntoUse")}
                        </Button>
                    )}
                    <Button onClick={onClose}>{lu("close")}</Button>
                </div>
            </div>
        </Modal>
    );
};

const StyledGroupsPopup = styled(GroupsPopup)`
    ${sharingStyles}
`;

export { StyledGroupsPopup };
