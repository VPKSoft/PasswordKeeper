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

import { Button, Checkbox, Form, Input, Modal } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import type { DataEntry } from "../../../types/PasswordEntry";

/**
 * The props for the {@link DirectoryPopup} component.
 */
type DirectoryPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    /** The directory to rename, or `undefined` to create a new one. */
    directory: DataEntry | undefined;
    /** A value indicating whether the user can create shared directories. */
    canShare: boolean;
    /** A value indicating whether the directory is being saved. */
    busy: boolean;
    /** Occurs when the popup is closed. The name is given if the user accepted the popup. */
    onClose: (name?: string, isShared?: boolean) => void;
};

/**
 * A popup component to give a name to a directory of the vault.
 * @param param0 The component props: {@link DirectoryPopupProps}.
 * @returns A component.
 */
const DirectoryPopup = ({ visible, directory, canShare, busy, onClose }: DirectoryPopupProps) => {
    const lv = useLocalize("vault");
    const le = useLocalize("entries");
    const lu = useLocalize("ui");
    const lh = useLocalize("sharing");

    const onFinish = React.useCallback(
        ({ name, isShared }: { name: string; isShared?: boolean }) => onClose(name.trim(), isShared),
        [onClose]
    );
    const onCancel = React.useCallback(() => onClose(), [onClose]);

    return (
        <Modal
            title={lv(directory ? "renameDirectory" : "addDirectory")}
            open={visible}
            width={400}
            centered
            footer={null}
            onCancel={onCancel}
            destroyOnHidden
        >
            <Form layout="vertical" initialValues={{ name: directory?.name }} onFinish={onFinish} disabled={busy}>
                <Form.Item
                    name="name"
                    label={le("name")}
                    rules={[{ required: true, whitespace: true, max: 200, message: lv("nameRequired") }]}
                >
                    <Input autoComplete="off" autoFocus />
                </Form.Item>
                {canShare && !directory && (
                    <Form.Item name="isShared" valuePropName="checked" extra={lh("sharedFolderHint")}>
                        <Checkbox>{lh("sharedFolder")}</Checkbox>
                    </Form.Item>
                )}
                <div className="Popup-ButtonRow">
                    <Button htmlType="submit" loading={busy}>
                        {lu("ok")}
                    </Button>
                    <Button onClick={onCancel}>{lu("cancel")}</Button>
                </div>
            </Form>
        </Modal>
    );
};

export { DirectoryPopup };
