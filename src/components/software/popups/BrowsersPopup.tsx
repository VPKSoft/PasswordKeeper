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
import { Alert, Button, Modal, Space, Switch, Table, Tooltip } from "antd";
import * as React from "react";
import { type Locales, useLocalize } from "../../../I18n";
import { useServerAction } from "../../../hooks/UseServerAction";
import { type BrowserStatus, browserCommands } from "../../../utilities/app/Browsers";

/**
 * The props for the {@link BrowsersPopup} component.
 */
type BrowsersPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The paired browsers and those that wait. */
    status: BrowserStatus | undefined;
    /** A value indicating whether the vault is open, which accepting a browser needs. */
    isOpen: boolean;
    /** The current application locale used by the i18next library. */
    locale: Locales;
    /** Runs a command and updates the {@link status}. */
    onChange: (command: () => Promise<BrowserStatus>) => Promise<void>;
    /** Occurs when the popup is closed. */
    onClose: () => void;
};

/**
 * A popup component to choose which browsers can get logins from the app.
 * @param param0 The component props: {@link BrowsersPopupProps}.
 * @returns A component.
 */
const BrowsersPopup = ({ visible, status, isOpen, locale, onChange, onClose }: BrowsersPopupProps) => {
    const [busy, error, run] = useServerAction();
    const lb = useLocalize("browsers");
    const lu = useLocalize("ui");

    // The requests expire, and the times of use change
    React.useEffect(() => {
        if (visible) {
            const reload = () => void onChange(browserCommands.status).catch(() => undefined);
            reload();
            const timer = setInterval(reload, 10_000);
            return () => clearInterval(timer);
        }
    }, [onChange, visible]);

    const change = (command: () => Promise<BrowserStatus>) => void run(() => onChange(command));
    const toText = (time: number) => new Date(time).toLocaleString(locale);

    return (
        <Modal
            title={lb("title")}
            open={visible}
            width={600}
            centered
            onCancel={onClose}
            footer={<Button onClick={onClose}>{lu("close", "Close")}</Button>}
        >
            <Space direction="vertical" style={{ width: "100%" }} size="middle">
                <div>{lb("description")}</div>
                <Space>
                    <Switch
                        checked={status?.isEnabled}
                        loading={busy}
                        onChange={isEnabled => change(() => browserCommands.setEnabled(isEnabled))}
                        aria-label={lb("enabled")}
                    />
                    {lb("enabled")}
                </Space>
                {error && <Alert type="error" message={error} showIcon />}
                {status?.waiting.map(({ id, name, code }) => (
                    <Alert
                        key={id}
                        className="BrowsersPopup-waiting"
                        type="warning"
                        message={lb("waiting", undefined, { name }, false)}
                        description={
                            <Space direction="vertical">
                                <strong className="BrowsersPopup-code" style={{ fontSize: "1.5em" }}>
                                    {code}
                                </strong>
                                <div>{lb(isOpen ? "compareCode" : "openFirst")}</div>
                                <Space>
                                    <Button
                                        disabled={!isOpen || busy}
                                        onClick={() => change(() => browserCommands.answer(id, true))}
                                    >
                                        {lb("accept")}
                                    </Button>
                                    <Button
                                        disabled={busy}
                                        onClick={() => change(() => browserCommands.answer(id, false))}
                                    >
                                        {lb("refuse")}
                                    </Button>
                                </Space>
                            </Space>
                        }
                    />
                ))}
                {status?.isEnabled && (
                    <Table
                        rowKey="id"
                        size="small"
                        pagination={false}
                        dataSource={status.browsers}
                        locale={{ emptyText: lb("noBrowsers") }}
                        columns={[
                            { title: lb("name"), dataIndex: "name" },
                            { title: lb("pairedAt"), dataIndex: "pairedAt", render: toText },
                            { title: lb("usedAt"), dataIndex: "usedAt", render: toText },
                            {
                                key: "remove",
                                render: (_, { id }) => (
                                    <Tooltip title={lb("remove")}>
                                        <Button
                                            icon={<FontAwesomeIcon icon={faTrashCan} />}
                                            disabled={busy}
                                            onClick={() => change(() => browserCommands.remove(id))}
                                            aria-label={lb("remove")}
                                        />
                                    </Tooltip>
                                ),
                            },
                        ]}
                    />
                )}
            </Space>
        </Modal>
    );
};

export { BrowsersPopup };
