/*
MIT License

Copyright (c) 2024 Petteri Kautonen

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

import { invoke } from "@tauri-apps/api/core";
import { Button, Modal, Select, Spin } from "antd";
import classNames from "classnames";
import { decodeMigrationUriData, makeOtpAuthKey } from "gauth-decode";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../../I18n";
import { useAntdTheme } from "../../../context/AntdThemeContext";
import { readQrCode } from "../../../utilities/app/QrCodeReader";
import type { Auth2Fa, CommonProps } from "../../Types";
import { DragDropFileStyled } from "../../reusable/DragDropFile";
import { useNotify } from "../../reusable/Notify";

/**
 * The props for the {@link QrCodeInputPopup} component.
 */
type QrCodeInputPopupProps = {
    /** A value indicating whether this popup is visible. */
    visible: boolean;
    onClose: (userAccepted: boolean, otpAuthKey?: string | undefined) => void;
} & CommonProps;

/**
 * An account for one-time passwords read from a QR code.
 */
type OtpAccount = {
    /** The OTP authentication URL of the account. */
    otpAuthKey: string;
    /** The issuer and the name of the account to display. */
    name: string;
    /** A value indicating whether one-time passwords can be generated for the account. */
    isSupported: boolean;
};

/**
 * A popup component for querying the a QR code image from the user.
 * @param param0 The component props: {@link QrCodeInputPopupProps}.
 * @returns A component.
 */
const QrCodeInputPopup = ({
    className, //
    visible,
    onClose,
}: QrCodeInputPopupProps) => {
    const [accounts, setAccounts] = React.useState<OtpAccount[]>([]);
    const [selectedIndex, setSelectedIndex] = React.useState<number>();
    const [reading, setReading] = React.useState(false);
    // Identifies the latest reading, the only one with a result that is still needed.
    const readingId = React.useRef(0);
    const [contextHolder, notification] = useNotify();
    const { antdTheme } = useAntdTheme();

    const lm = useLocalize("messages");
    const lu = useLocalize("ui");

    const clearAccounts = React.useCallback(() => {
        setAccounts([]);
        setSelectedIndex(undefined);
    }, []);

    // Forget everything when the popup closes, also by locking the view, so that an unfinished reading has no effect.
    React.useEffect(() => {
        if (visible) {
            return () => {
                readingId.current++;
                setReading(false);
                clearAccounts();
            };
        }
    }, [visible, clearAccounts]);

    // Read the accounts from the QR code in the given image file.
    const onFilesUpdated = React.useCallback(
        async (e: File | File[]) => {
            const file = Array.isArray(e) ? e[0] : e;
            const id = ++readingId.current;
            const isCancelled = () => id !== readingId.current;

            clearAccounts();
            setReading(true);

            try {
                const text = await readQrCode(file, isOtpAuth, isCancelled);
                if (isCancelled()) {
                    return;
                }

                if (text === undefined) {
                    notification("error", lm("qrCodeNotFound"), 5);
                    return;
                }

                const newAccounts = await getOtpAccounts(text).catch(() => []);
                if (isCancelled()) {
                    return;
                }

                if (!newAccounts.some(f => f.isSupported)) {
                    notification("error", lm("otpAuthKeyGenFailed"), 5);
                    return;
                }

                setAccounts(newAccounts);
                // The user must choose from several accounts
                setSelectedIndex(newAccounts.length === 1 ? 0 : undefined);
                notification("success", lm("qrSuccess"), 5);
            } catch (error) {
                if (!isCancelled()) {
                    const message = error instanceof Error ? error.message : String(error);
                    notification("error", lm("qrCodeImageReadFailed", undefined, { message }), 5);
                }
            } finally {
                if (!isCancelled()) {
                    setReading(false);
                }
            }
        },
        [lm, notification, clearAccounts]
    );

    const selectedKey = selectedIndex === undefined ? undefined : accounts[selectedIndex]?.otpAuthKey;

    // The accounts to choose from. They are numbered, as several may have the same name.
    const accountOptions = React.useMemo(
        () =>
            accounts.map(({ name, isSupported }, index) => {
                const label = `${index + 1}. ${name}`;
                return {
                    value: index,
                    label: isSupported ? label : lm("otpAccountNotSupported", undefined, { name: label }, false),
                    disabled: !isSupported,
                };
            }),
        [accounts, lm]
    );

    // The OK button was clicked.
    const onOkClick = React.useCallback(() => {
        onClose(true, selectedKey);
        clearAccounts();
    }, [onClose, selectedKey, clearAccounts]);

    const onCancelClick = React.useCallback(() => {
        onClose(false);
        clearAccounts();
    }, [onClose, clearAccounts]);

    return (
        <Modal //
            open={visible}
            width={600}
            title={lu("readQrCodeTitle")}
            centered
            onCancel={onCancelClick}
            footer={null}
        >
            <div className={classNames(QrCodeInputPopupStyled.name, className)}>
                {contextHolder}
                {visible && (
                    <Spin spinning={reading}>
                        <DragDropFileStyled //
                            onFileChange={onFilesUpdated}
                            multiple={false}
                            dragDropFileHereText={lm("dragDropFilesHere")}
                            pasteFileText={lm("pasteFromClipboard")}
                            uploadFileText={lm("uploadFile")}
                            darkMode={antdTheme === "dark"}
                        />
                    </Spin>
                )}
                {visible && accounts.length > 1 && (
                    <div className="Popup-accounts">
                        <div>{lm("otpSelectAccount")}</div>
                        <Select //
                            value={selectedIndex}
                            onChange={setSelectedIndex}
                            options={accountOptions}
                            placeholder={lm("otpSelectAccountPlaceholder")}
                            showSearch
                            optionFilterProp="label"
                        />
                    </div>
                )}
                <div className="Popup-ButtonRow">
                    <Button //
                        onClick={onOkClick}
                        disabled={selectedKey === undefined}
                    >
                        {lu("ok")}
                    </Button>
                    <Button //
                        onClick={onCancelClick}
                    >
                        {lu("cancel")}
                    </Button>
                </div>
            </div>
        </Modal>
    );
};

/**
 * Checks if the text of a QR code is for OTP authentication.
 * @param text The text of the QR code.
 * @returns `true` if the text is an OTP authentication URL or a Google Authenticator export, `false` otherwise.
 */
const isOtpAuth = (text: string) => /^otpauth(-migration)?:/i.test(text);

/**
 * Gets the accounts for one-time passwords from the text of a QR code.
 * @param text The text of the QR code.
 * @returns The accounts, of which a Google Authenticator export may have several.
 */
const getOtpAccounts = async (text: string): Promise<OtpAccount[]> => {
    if (!/^otpauth-migration:/i.test(text)) {
        return [{ otpAuthKey: text, name: "", isSupported: await canGenerate(text) }];
    }

    const data = new URL(text).searchParams.get("data");
    const otpData = data ? await decodeMigrationUriData(data) : [];
    return Promise.all(
        otpData.map(async f => {
            const otpAuthKey = makeOtpAuthKey(f);
            // The name may already begin with the issuer
            const hasIssuer = f.issuer === "" || f.name.startsWith(`${f.issuer}:`);
            const name = hasIssuer ? f.name : [f.issuer, f.name].filter(Boolean).join(": ");
            return { otpAuthKey, name, isSupported: await canGenerate(otpAuthKey) };
        })
    );
};

/**
 * Checks if one-time passwords can be generated, which isn't possible for example for counter-based ones.
 * @param otpAuthKey The OTP authentication URL.
 * @returns `true` if the passwords can be generated, `false` otherwise.
 */
const canGenerate = async (otpAuthKey: string) =>
    (await invoke<Auth2Fa>("gen_otpauth", { otpauth: otpAuthKey })).success;

const QrCodeInputPopupStyled = styled(QrCodeInputPopup)`
    display: flex;
    flex-direction: column;
    height: 100%;
    .Popup-entryEditor {
        height: 100%;
    }
    .Popup-accounts {
        display: flex;
        flex-direction: column;
        gap: 4px;
        margin: 8px 0;
    }
    .Popup-ButtonRow {
        display: flex;
        width: 100%;
        flex-direction: row;
        justify-content: flex-end;
    }
`;

export { QrCodeInputPopupStyled };
