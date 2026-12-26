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

import { Alert } from "antd";
import * as React from "react";
import { useLocalize } from "../../I18n";
import { useAntdToken } from "../../context/AntdThemeContext";
import { browserCommands } from "../../utilities/app/Browsers";

/** A new passkey that a page waits for. */
type WaitedPasskey = {
    id: string;
    /** When the page stops waiting, in milliseconds since 1970. */
    endsAt: number;
};

/**
 * The props for the {@link PasskeyWaitNotice} component.
 */
type PasskeyWaitNoticeProps = {
    /** The passkey that the page waits for. */
    passkey: WaitedPasskey;
};

/** Formats seconds as minutes and seconds. */
const toTime = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

/**
 * Tells how long the page still waits for a new passkey. The site chooses the time, and it can be only a minute.
 * @param param0 The component props: {@link PasskeyWaitNoticeProps}.
 * @returns A component.
 */
const PasskeyWaitNotice = ({ passkey: { id, endsAt } }: PasskeyWaitNoticeProps) => {
    const [isWaited, setIsWaited] = React.useState(true);
    const [now, setNow] = React.useState(Date.now);

    const lb = useLocalize("browsers");
    const { token } = useAntdToken();

    // The page can stop waiting also earlier, such as when the user closes it.
    React.useEffect(() => {
        let isStopped = false;
        const timer = setInterval(async () => {
            const isStillWaited = await browserCommands.isPasskeyWaited(id).catch(() => true);
            if (!isStopped) {
                setNow(Date.now());
                setIsWaited(isStillWaited);
            }
        }, 1000);
        return () => {
            isStopped = true;
            clearInterval(timer);
        };
    }, [id]);

    const time = toTime(Math.max(Math.ceil((endsAt - now) / 1000), 0));

    const [before, after] = lb("passkeyWaits", undefined, { time }).split(time);
    // The color is behind the time, as a text of that color would be hard to read in the light mode
    const timeStyle: React.CSSProperties = {
        background: token.colorWarning,
        borderRadius: token.borderRadiusSM,
        color: "#000",
        fontSize: token.fontSizeLG,
        fontVariantNumeric: "tabular-nums",
        padding: "0 6px",
    };

    // A screen reader shouldn't read the time every second
    return isWaited ? (
        <Alert
            className="PasskeyWaitNotice"
            type="info"
            role="note"
            message={
                <>
                    {before}
                    <strong style={timeStyle}>{time}</strong>
                    {after}
                </>
            }
        />
    ) : (
        <Alert className="PasskeyWaitNotice" type="warning" showIcon message={lb("passkeyWaitEnded")} />
    );
};

export { PasskeyWaitNotice };
export type { WaitedPasskey };
