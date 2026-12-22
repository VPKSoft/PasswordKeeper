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

import { TeamOutlined } from "@ant-design/icons";
import { Alert, Button, Modal, Select, Table } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import type { AccessGrant, Permission, ServerStatus, ShareTargets } from "../../../utilities/app/Server";
import { type VaultData, directoryProperties, getKnownPasswords } from "../../../utilities/app/Vault";
import type { CommonProps } from "../../Types";
import { KnownPasswords, UserLabel, permissions, sharingStyles, useUsers, userText } from "../sharing/SharingFields";

/**
 * The props for the {@link SharingPopup} component.
 */
type SharingPopupProps = {
    /** The identifier of the shared directory on the server, or `undefined` to hide the popup. */
    directoryId: string | undefined;
    /** The vault. */
    data: VaultData;
    /** The state of the connection. */
    status: ServerStatus | undefined;
    /** A value indicating whether nothing can be changed. */
    readOnly: boolean;
    /** Gets who the directory can be shared with. */
    loadTargets: () => Promise<ShareTargets>;
    /** Saves who can use the directory. */
    onSave: (directoryId: string, revision: number, grants: AccessGrant[]) => Promise<void>;
    /** Gets the latest changes from the server. */
    onRefresh: () => Promise<void>;
    /** Occurs when the popup is closed. */
    onClose: () => void;
} & CommonProps;

/** The access the user is changing. */
type EditedAccess = {
    /** The revision the changes are based on. */
    revision: number;
    grants: AccessGrant[];
};

const grantKey = ({ userId, groupId }: AccessGrant) => (userId ? `user:${userId}` : `group:${groupId}`);

const toComparable = (grants: AccessGrant[]) =>
    grants
        .map(grant => `${grantKey(grant)}:${grant.permission}`)
        .sort()
        .join();

/**
 * A popup component to see and change who can use a shared directory.
 * @param param0 The component props: {@link SharingPopupProps}.
 * @returns A component.
 */
const SharingPopup = ({
    className,
    directoryId,
    data,
    status,
    readOnly,
    loadTargets,
    onSave,
    onRefresh,
    onClose,
}: SharingPopupProps) => {
    const [targets, setTargets] = React.useState<ShareTargets>();
    const [edited, setEdited] = React.useState<EditedAccess>();
    const [selected, setSelected] = React.useState<string>();
    const [newPermission, setNewPermission] = React.useState<Permission>("read");
    const [knownPasswords, setKnownPasswords] = React.useState<string[]>([]);
    const [busy, error, run] = useServerAction();
    const lh = useLocalize("sharing");
    const lu = useLocalize("ui");

    // The directory disappears if the user loses the access while the popup is open
    const directory = data.directories.find(item => item.id === directoryId);
    const visible = directory !== undefined;
    const access = directory?.access;
    const canManage = !readOnly && access?.permission === "manage";
    const ownId = status?.user?.id;
    const findUser = useUsers(status, data.users, targets?.users);
    const grants = edited?.grants ?? access?.grants ?? [];
    const isChanged =
        edited !== undefined && access != null && toComparable(edited.grants) !== toComparable(access.grants);
    const isOutdated = isChanged && edited.revision !== access.revision;

    // biome-ignore lint/correctness/useExhaustiveDependencies: everything starts again with another directory
    React.useEffect(() => {
        setEdited(undefined);
        setSelected(undefined);
        setNewPermission("read");
        setKnownPasswords([]);
        setTargets(undefined);
    }, [directoryId, visible]);

    React.useEffect(() => {
        let isCurrent = true;
        if (visible && canManage) {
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
    }, [canManage, loadTargets, run, visible]);

    const change = React.useCallback(
        (newGrants: AccessGrant[]) => {
            if (access) {
                setEdited(current => ({ revision: current?.revision ?? access.revision, grants: newGrants }));
            }
        },
        [access]
    );

    const groupName = (id: string | null) =>
        [...(targets?.groups ?? []), ...data.groups].find(group => group.id === id)?.name ?? lh("unknownGroup");

    const known = new Set(grants.map(grantKey));
    const options = [
        {
            label: lh("users"),
            options: (targets?.users ?? [])
                .filter(user => user.isActive && user.id !== ownId && !known.has(`user:${user.id}`))
                .map(user => ({ value: `user:${user.id}`, label: userText(user) }))
                .filter(option => option.label),
        },
        {
            label: lh("groups"),
            options: (targets?.groups ?? [])
                .filter(group => group.isInUse && !group.isDeleted && !known.has(`group:${group.id}`))
                .map(group => ({ value: `group:${group.id}`, label: group.name })),
        },
    ].filter(group => group.options.length > 0);

    const onAdd = () => {
        const [type, id = ""] = selected?.split(":") ?? [];
        if (type) {
            const isUser = type === "user";
            const grant = { userId: isUser ? id : null, groupId: isUser ? null : id, permission: newPermission };
            change([...grants, grant]);
            setSelected(undefined);
        }
    };

    const onSaveClick = () => {
        if (!directory || !access || !edited) {
            return;
        }
        const kept = new Set(edited.grants.map(grantKey));
        const isRemoved = access.grants.some(grant => !kept.has(grantKey(grant)));
        const names = isRemoved ? getKnownPasswords(data, [directory.id]) : [];
        void run(async () => {
            try {
                await onSave(directory.id, edited.revision, edited.grants);
                setKnownPasswords(names);
            } catch (error) {
                // Shows how it is now, whatever the reason was
                await onRefresh().catch(() => undefined);
                throw error;
            } finally {
                setEdited(undefined);
            }
        });
    };

    const managers = grants.filter(grant => grant.permission === "manage");
    const hasOneManager = managers.length === 1 && managers[0]?.userId != null;
    const permissionOptions = permissions.map(value => ({ value, label: lh(`permission_${value}`) }));
    const selectedUser = selected?.startsWith("user:") ? findUser(selected.slice(5)) : undefined;
    const name = directory && directoryProperties(directory)?.name;

    return (
        <Modal
            title={lh("title", undefined, { name }, false)}
            open={visible}
            width={720}
            centered
            footer={null}
            onCancel={onClose}
            maskClosable={!isChanged}
        >
            <div className={classNames(SharingPopup.name, className)}>
                {directory && !access && <Alert type="error" showIcon message={lh("notTrusted")} />}
                {access && (
                    <>
                        <div>
                            {lh("createdBy")}
                            <UserLabel user={findUser(access.createdBy)} isOwn={access.createdBy === ownId} />
                        </div>
                        <p>{lh("fingerprintHint")}</p>
                    </>
                )}
                {error && <Alert type="error" showIcon message={error} />}
                {isOutdated && <Alert type="warning" showIcon message={lh("outdated")} />}
                {knownPasswords.length > 0 && <KnownPasswords names={knownPasswords} />}
                <Table<AccessGrant>
                    size="small"
                    rowKey={grantKey}
                    loading={busy}
                    dataSource={grants}
                    pagination={false}
                    columns={[
                        {
                            key: "name",
                            title: lh("userOrGroup"),
                            render: (_, { userId, groupId }) =>
                                userId ? (
                                    <UserLabel user={findUser(userId)} isOwn={userId === ownId} />
                                ) : (
                                    <>
                                        <TeamOutlined /> {groupName(groupId)}
                                    </>
                                ),
                        },
                        {
                            title: lh("permission"),
                            dataIndex: "permission",
                            render: (permission: Permission, grant) =>
                                canManage && grant.userId !== ownId ? (
                                    <Select<Permission>
                                        size="small"
                                        className="Sharing-permission"
                                        value={permission}
                                        options={permissionOptions}
                                        onChange={value =>
                                            change(
                                                grants.map(item =>
                                                    item === grant ? { ...item, permission: value } : item
                                                )
                                            )
                                        }
                                    />
                                ) : (
                                    lh(`permission_${permission}`)
                                ),
                        },
                        ...(canManage
                            ? [
                                  {
                                      key: "actions",
                                      align: "right" as const,
                                      render: (_: unknown, grant: AccessGrant) =>
                                          grant.userId !== ownId && (
                                              <Button
                                                  size="small"
                                                  danger
                                                  onClick={() => change(grants.filter(item => item !== grant))}
                                              >
                                                  {lh("remove")}
                                              </Button>
                                          ),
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
                                aria-label={lh("addTarget")}
                                placeholder={lh("addTarget")}
                                value={selected}
                                onChange={setSelected}
                                options={options}
                                notFoundContent={lh("noTargets")}
                                showSearch
                                optionFilterProp="label"
                            />
                            <Select<Permission>
                                className="Sharing-permission"
                                aria-label={lh("permission")}
                                value={newPermission}
                                onChange={setNewPermission}
                                options={permissionOptions}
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
                        {hasOneManager && <Alert type="info" showIcon message={lh("oneManager")} />}
                    </>
                )}
                <div className="Popup-ButtonRow">
                    {canManage && (
                        <Button type="primary" onClick={onSaveClick} disabled={!isChanged} loading={busy}>
                            {lh("save")}
                        </Button>
                    )}
                    <Button onClick={onClose}>{lu("close")}</Button>
                </div>
            </div>
        </Modal>
    );
};

const StyledSharingPopup = styled(SharingPopup)`
    ${sharingStyles}
`;

export { StyledSharingPopup };
