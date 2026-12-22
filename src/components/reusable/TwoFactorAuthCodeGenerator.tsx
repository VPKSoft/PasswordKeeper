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

import { faCopy } from "@fortawesome/free-solid-svg-icons";
import { FontAwesomeIcon } from "@fortawesome/react-fontawesome";
import { Button, Tooltip } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../I18n";
import { clipboardNotifyOther } from "../../hooks/UseCaptureClipboardCopy";
import { useOneTimeCode } from "../../hooks/UseOneTimeCode";
import type { CommonProps } from "../Types";
import { CountdownRingStyled } from "./CountdownRing";
import { useNotify } from "./Notify";

/**
 * The props for the {@link TwoFactorAuthCodeGenerator} component.
 */
type TwoFactorAuthCodeGeneratorProps = {
    otpAuthUrl: string;
    darkMode: boolean;
} & CommonProps;

/**
 * A component for displaying the current one-time code of an OTPAuth URL and the time it is still valid for.
 * @param param0 The component props: {@link TwoFactorAuthCodeGeneratorProps}.
 * @returns A component.
 */
const TwoFactorAuthCodeGenerator = ({
    className, //
    otpAuthUrl,
    darkMode,
}: TwoFactorAuthCodeGeneratorProps) => {
    const lu = useLocalize("ui");
    const [contextHolder, notification] = useNotify();

    const { code, remaining } = useOneTimeCode(otpAuthUrl);
    const key = code?.success === false ? "⚠⚠⚠⚠⚠⚠" : (code?.key ?? "");

    // Copy the 2FA key value into the clipboard.
    const copyToClipboard = React.useCallback(() => {
        if (code?.success) {
            navigator.clipboard
                .writeText(code.key)
                .then(() => {
                    notification("success", lu("clipboardCopySuccess"), 5);
                    clipboardNotifyOther();
                })
                .catch(() => {
                    notification("error", lu("clipboardCopyFailed"), 5);
                });
        }
    }, [code, lu, notification]);

    return (
        <div //
            className={classNames(TwoFactorAuthCodeGeneratorStyled.name, className)}
        >
            {contextHolder}
            {code?.success && (
                // The key starts a new ring for each code, so a full ring appears at once.
                <CountdownRingStyled //
                    key={code.valid_until}
                    remaining={remaining}
                    duration={code.period}
                    darkMode={darkMode}
                />
            )}
            <div className="SpaceBetween" />
            {[...key].map((digit, index) => (
                <div className="NumberBoxBorder" key={index}>
                    {digit}
                </div>
            ))}
            <Tooltip title={lu("copyClipboard")}>
                <Button //
                    icon={<FontAwesomeIcon icon={faCopy} />}
                    className="CopyButton"
                    disabled={!code?.success}
                    onClick={copyToClipboard}
                />
            </Tooltip>
        </div>
    );
};

const TwoFactorAuthCodeGeneratorStyled = styled(TwoFactorAuthCodeGenerator)`
    display: flex;
    flex-direction: row;
    min-height: 60px;
    .SpaceBetween {
        margin: 10px;
    }
    .NumberBoxBorder {
        display: flex;
        border-style: solid;
        border-width: 1px;
        align-items: center;
        width: 26px;
        align-self: center;
        height: 26px;
        border-radius: 5px;
        margin-right: 4px;
        justify-content: center;
        text-align: center;
        vertical-align: middle;
    }
    .CopyButton {
        height: 36px;
        align-self: center;
    }
`;

export { TwoFactorAuthCodeGeneratorStyled };
