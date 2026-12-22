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

import { invoke } from "@tauri-apps/api/core";
import * as React from "react";
import type { Auth2Fa } from "../components/Types";

/** How often the clock is checked, in milliseconds. */
const checkInterval = 200;

/**
 * A custom hook for the current one-time code of an OTPAuth URL.
 *
 * The seconds left are always calculated from the clock and the end of the code's validity. The timer only
 * tells when to look at the clock, so a late or skipped timer, for example when the window is hidden or the
 * computer sleeps, can't leave an old code on display or make the counter drift.
 * @param otpAuthUrl The OTPAuth URL.
 * @returns The current code, undefined until the first one is generated, and the whole seconds it is still valid for.
 */
const useOneTimeCode = (otpAuthUrl: string): { code: Auth2Fa | undefined; remaining: number } => {
    const [state, setState] = React.useState<{ url: string; code: Auth2Fa; remaining: number }>();

    React.useEffect(() => {
        let code: Auth2Fa | undefined;
        let loading = false;
        let stopped = false;

        const check = async () => {
            if (loading || stopped || code?.success === false) {
                return;
            }

            let remaining = code ? Math.ceil(code.valid_until - Date.now() / 1_000) : 0;

            // More than the period is left if the clock was set back.
            if (!code || remaining <= 0 || remaining > code.period) {
                loading = true;
                try {
                    code = await invoke<Auth2Fa>("gen_otpauth", { otpauth: otpAuthUrl });
                } catch {
                    // Tried again on the next check.
                    return;
                } finally {
                    loading = false;
                }
                remaining = Math.min(Math.max(Math.ceil(code.valid_until - Date.now() / 1_000), 0), code.period);
            }

            // The URL can have changed while the code was generated.
            if (!stopped) {
                const next = { url: otpAuthUrl, code, remaining };
                setState(f => (f?.url === next.url && f.code === next.code && f.remaining === remaining ? f : next));
            }
        };

        const onCheck = () => void check();
        onCheck();
        const timer = setInterval(onCheck, checkInterval);
        document.addEventListener("visibilitychange", onCheck);

        return () => {
            stopped = true;
            clearInterval(timer);
            document.removeEventListener("visibilitychange", onCheck);
        };
    }, [otpAuthUrl]);

    // Never give the code of the previous URL.
    return state?.url === otpAuthUrl
        ? { code: state.code, remaining: state.remaining }
        : { code: undefined, remaining: 0 };
};

export { useOneTimeCode };
