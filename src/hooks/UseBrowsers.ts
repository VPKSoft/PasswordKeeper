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

import * as React from "react";
import { type BrowserEvent, type BrowserStatus, browserCommands } from "../utilities/app/Browsers";

/**
 * A custom hook for the connection to the browser extension.
 * @param onEvent Occurs when the extension has done something the user should see.
 * @returns The state of the connection, and a callback that runs a command and updates the state.
 */
const useBrowsers = (onEvent: (event: BrowserEvent) => void) => {
    const [status, setStatus] = React.useState<BrowserStatus>();

    const onEventRef = React.useRef(onEvent);
    React.useEffect(() => {
        onEventRef.current = onEvent;
    }, [onEvent]);

    const change = React.useCallback(async (command: () => Promise<BrowserStatus>) => setStatus(await command()), []);

    React.useEffect(() => {
        const reload = () => void change(browserCommands.status).catch(() => undefined);
        const unlisten = browserCommands.listen(event => {
            if (event.type === "changed") {
                reload();
            }
            onEventRef.current(event);
        });
        reload();
        return () => void unlisten.then(stop => stop());
    }, [change]);

    return { status, change };
};

export { useBrowsers };
