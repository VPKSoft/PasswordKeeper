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

import { Alert, Button, Modal, Space, Spin } from "antd";
import * as React from "react";
import { useLocalize } from "../../../I18n";
import type { ImportResult } from "../../../utilities/app/Vault";

/**
 * The props for the {@link ImportResultPopup} component.
 */
type ImportResultPopupProps = {
    /** The name of the file being imported, or `undefined` to hide this popup. */
    fileName: string | undefined;
    /** The result, or `undefined` while importing. */
    result: ImportResult | undefined;
    /** The name of the password manager that the file is from, or `undefined` for a file of this app. */
    format?: string;
    /** The names of the entries and files that had something that can't be imported. */
    leftOut?: string[];
    /** Occurs when the popup is closed. */
    onClose: () => void;
};

/**
 * A popup component to display how importing a file went.
 * @param param0 The component props: {@link ImportResultPopupProps}.
 * @returns A component.
 */
const ImportResultPopup = ({ fileName, result, format, leftOut = [], onClose }: ImportResultPopupProps) => {
    const lv = useLocalize("vault");
    const lu = useLocalize("ui");
    const isComplete = result?.tooLarge.length === 0 && result.different.length === 0 && leftOut.length === 0;

    return (
        <Modal
            title={lv("importFile")}
            open={fileName !== undefined}
            width={600}
            centered
            closable={result !== undefined}
            keyboard={result !== undefined}
            maskClosable={false}
            onCancel={onClose}
            footer={result && <Button onClick={onClose}>{lu("ok")}</Button>}
        >
            <Space direction="vertical" style={{ width: "100%" }}>
                <div>{fileName}</div>
                {result ? (
                    <>
                        <Alert
                            type={isComplete ? "success" : "warning"}
                            showIcon
                            message={lv(isComplete ? "importSucceeded" : "importIncomplete")}
                            description={
                                <>
                                    {format && <div>{lv("importFormat", undefined, { format }, false)}</div>}
                                    <div>{lv("importSaved", undefined, { count: result.saved })}</div>
                                    {result.existing > 0 && (
                                        <div>{lv("importExisting", undefined, { count: result.existing })}</div>
                                    )}
                                </>
                            }
                        />
                        {result.tooLarge.length > 0 && (
                            <Alert
                                type="error"
                                message={lv("importTooLarge")}
                                description={result.tooLarge.join(", ")}
                            />
                        )}
                        {result.different.length > 0 && (
                            <Alert
                                type="error"
                                message={lv("importDifferent")}
                                description={result.different.join(", ")}
                            />
                        )}
                        {leftOut.length > 0 && (
                            <Alert type="warning" message={lv("importLeftOut")} description={leftOut.join(", ")} />
                        )}
                        {format ? (
                            <Alert type="warning" showIcon message={lv("importDeleteFile")} />
                        ) : (
                            <div>{lv("importFileKept")}</div>
                        )}
                    </>
                ) : (
                    <Space>
                        <Spin />
                        {lv("importing")}
                    </Space>
                )}
            </Space>
        </Modal>
    );
};

export { ImportResultPopup };
