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

import { Button, Space, Table } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import { type AuditEvent, type ServerError, serverCommands } from "../../../utilities/app/Server";
import { ServerErrorText, formatTime } from "./ServerFields";

/** How many events the server returns at a time. */
const pageSize = 100;

/**
 * The props for the {@link ServerAuditLogView} component.
 */
type ServerAuditLogViewProps = {
    /** The current locale code. */
    locale: string;
    /** Occurs when the session has ended or the keys have been erased. */
    onSessionLost: (error: ServerError) => void;
};

/**
 * Converts the details of an event to text.
 * @param details The details as a JSON object.
 * @returns The names and values separated with commas.
 */
const formatDetails = (details: string) => {
    try {
        return Object.entries(JSON.parse(details) as Record<string, unknown>)
            .filter(([, value]) => value !== null)
            .map(([name, value]) => `${name}: ${value}`)
            .join(", ");
    } catch {
        return details;
    }
};

/**
 * A component for the admin to see who has done what.
 * @param param0 The component props: {@link ServerAuditLogViewProps}.
 * @returns A component.
 */
const ServerAuditLogView = ({ locale, onSessionLost }: ServerAuditLogViewProps) => {
    const [events, setEvents] = React.useState<AuditEvent[]>([]);
    const [userNames, setUserNames] = React.useState<Map<string, string>>(new Map());
    const [hasMore, setHasMore] = React.useState(false);
    const [busy, error, run] = useServerAction(onSessionLost);
    const ls = useLocalize("server");

    React.useEffect(() => {
        void run(async () => {
            const [users, latest] = await Promise.all([serverCommands.users(), serverCommands.auditLog()]);
            setUserNames(new Map(users.map(user => [user.id, user.userName])));
            setEvents(latest);
            setHasMore(latest.length === pageSize);
        });
    }, [run]);

    const onMoreClick = React.useCallback(
        () =>
            void run(async () => {
                const older = await serverCommands.auditLog(events.at(-1)?.id);
                setEvents([...events, ...older]);
                setHasMore(older.length === pageSize);
            }),
        [events, run]
    );

    // The deleted users are not in the list any more.
    const renderUser = React.useCallback(
        (id: string | null) => (id ? (userNames.get(id) ?? ls("deletedUser")) : ""),
        [ls, userNames]
    );

    return (
        <Space direction="vertical" className="Server-content">
            <ServerErrorText error={error} />
            <Table<AuditEvent>
                size="small"
                rowKey="id"
                loading={busy}
                dataSource={events}
                pagination={false}
                columns={[
                    {
                        title: ls("time"),
                        dataIndex: "occurredAt",
                        width: 140,
                        render: (time: string) => formatTime(time, locale),
                    },
                    {
                        title: ls("event"),
                        dataIndex: "eventType",
                        // A dot would mean a nested key.
                        render: (type: string) => ls(`event_${type.replace(".", "_")}`, type),
                    },
                    { title: ls("actor"), dataIndex: "actorUserId", width: 120, render: renderUser },
                    { title: ls("target"), dataIndex: "targetId", width: 120, render: renderUser },
                    { title: ls("details"), dataIndex: "details", render: formatDetails },
                ]}
            />
            {hasMore && (
                <Button onClick={onMoreClick} loading={busy}>
                    {ls("showMore")}
                </Button>
            )}
        </Space>
    );
};

export { ServerAuditLogView };
