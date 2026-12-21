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
import { useLocalize } from "../I18n";
import { type ServerError, toServerError } from "../utilities/app/Server";

/** The errors after which the current view can't be used any more. */
const sessionLostCodes = new Set(["session_ended", "signed_out", "locked"]);

/**
 * The type of the function that runs an action.
 * @param action The action to run.
 * @returns `undefined` if the action succeeded; otherwise the error.
 */
type RunServerAction = (action: () => Promise<void>) => Promise<ServerError | undefined>;

/**
 * A custom hook for running commands of the server, one at a time.
 * @param onSessionLost Occurs when the session has ended or the keys have been erased.
 * @returns A value indicating whether an action is running, the localized error of the latest action and a callback to run an action.
 */
const useServerAction = (
    onSessionLost?: (error: ServerError) => void
): [boolean, string | undefined, RunServerAction] => {
    const [busy, setBusy] = React.useState(false);
    const [error, setError] = React.useState<ServerError>();
    const ls = useLocalize("server");

    const run = React.useCallback<RunServerAction>(
        async action => {
            setBusy(true);
            setError(undefined);
            try {
                await action();
                return undefined;
            } catch (error_) {
                const serverError = toServerError(error_);
                setError(serverError);
                if (sessionLostCodes.has(serverError.code)) {
                    onSessionLost?.(serverError);
                }
                return serverError;
            } finally {
                setBusy(false);
            }
        },
        [onSessionLost]
    );

    const message = error && ls(`error_${error.code}`, ls("error_unknown", undefined, error, false));
    return [busy, message, run];
};

export { useServerAction };
export type { RunServerAction };
