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

import { Button } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../I18n";
import type { ServerStatus } from "../../utilities/app/Server";
import type { CommonProps } from "../Types";

/**
 * The props for the {@link StartView} component.
 */
type StartViewProps = {
    /** The state of the connection. It is not known until it has been loaded. */
    status: ServerStatus | undefined;
    /** Occurs when the user wants to sign in or see the account. */
    onServerClick: () => void;
} & CommonProps;

/**
 * Displayed instead of the passwords when there are none to show, as nobody has signed in or the user is the admin.
 * @param param0 The component props: {@link StartViewProps}.
 * @returns A component.
 */
const StartView = ({ className, status, onServerClick }: StartViewProps) => {
    const lm = useLocalize("menu");
    const ls = useLocalize("server");
    const lv = useLocalize("vault");

    if (!status) {
        return null;
    }
    const isSignedOut = status.state === "signedOut";

    return (
        <div className={classNames(StartView.name, className)}>
            <h2>{lv(isSignedOut ? "startTitle" : "adminTitle")}</h2>
            <p>{lv(isSignedOut ? "startHint" : "adminHint")}</p>
            {isSignedOut && <p>{lv("startFileHint")}</p>}
            <Button type="primary" onClick={onServerClick}>
                {isSignedOut ? ls("signIn") : lm("serverAccount")}
            </Button>
        </div>
    );
};

const StyledStartView = styled(StartView)`
    max-width: 520px;
    margin: 60px auto 0 auto;
    padding: 0 12px;
    text-align: center;
`;

export { StyledStartView };
