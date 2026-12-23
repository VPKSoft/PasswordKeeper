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

import { Button, Input, type InputRef } from "antd";
import classNames from "classnames";
import * as React from "react";
import { styled } from "styled-components";
import { useLocalize } from "../../I18n";
import type { CommonProps } from "../Types";

/**
 * The props for the {@link LockScreen} component.
 */
type LockScreenProps = {
    /** A value indicating whether to use dark mode with the application. */
    darkMode: boolean;
    /**
     * A callback to unlock the view with the master password.
     * @returns `true` if the password was right.
     */
    onUnlock: (password: string) => Promise<boolean>;
    /** Occurs when the user wants to close the app, as the lock screen also covers the title bar. */
    onExit: () => void;
    /** Occurs when the user does something in the lock screen. */
    onUserInteraction: () => void;
} & CommonProps;

/**
 * A component that covers the whole window while the vault is locked, and asks for the master password.
 * @param param0 The component props: {@link LockScreenProps}.
 * @returns A component.
 */
const LockScreen = ({
    className, //
    onUnlock,
    onExit,
    onUserInteraction,
}: LockScreenProps) => {
    const [password, setPassword] = React.useState("");
    const [busy, setBusy] = React.useState(false);
    const inputRef = React.useRef<InputRef>(null);

    const lm = useLocalize("messages");
    const ls = useLocalize("server");

    const onSubmit = React.useCallback(
        async (e: React.FormEvent) => {
            e.preventDefault();
            if (password === "" || busy) {
                return;
            }
            // Checking the password takes a moment
            setBusy(true);
            const isUnlocked = await onUnlock(password);
            setBusy(false);
            if (!isUnlocked) {
                setPassword("");
                inputRef.current?.focus();
            }
        },
        [busy, onUnlock, password]
    );

    const onPasswordChange = React.useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
        setPassword(e.target.value);
    }, []);

    return (
        <div
            className={classNames(LockScreen.name, className)}
            onMouseDown={onUserInteraction}
            onMouseMove={onUserInteraction}
            onKeyDown={onUserInteraction}
        >
            <form className="LockScreen-form" onSubmit={onSubmit}>
                <div className="LockScreen-title">{lm("programLocked")}</div>
                <Input.Password
                    autoFocus
                    autoComplete="off"
                    aria-label={ls("masterPassword")}
                    placeholder={ls("masterPassword")}
                    value={password}
                    onChange={onPasswordChange}
                    readOnly={busy}
                    ref={inputRef}
                />
                <div className="LockScreen-buttonRow">
                    <Button onClick={onExit}>{lm("exitProgram")}</Button>
                    <Button type="primary" htmlType="submit" loading={busy} disabled={password === ""}>
                        {ls("unlock")}
                    </Button>
                </div>
            </form>
        </div>
    );
};

const StyledLockScreen = styled(LockScreen)`
    position: fixed;
    z-index: 100;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: ${props => (props.darkMode ? "#000000" : "#ffffff")};
    color: ${props => (props.darkMode ? "#ffffff" : "#000000")};
    form {
        display: flex;
        flex-direction: column;
        gap: 16px;
        width: 360px;
        max-width: 90vw;
    }
    .LockScreen-title {
        font-size: xx-large;
        text-align: center;
    }
    .LockScreen-buttonRow {
        display: flex;
        justify-content: flex-end;
        gap: 8px;
    }
`;

export { StyledLockScreen };
