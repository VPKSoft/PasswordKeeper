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

import * as React from "react";

/**
 * A custom hook for capturing and reporting clipboard copy events for the current {@link document}.
 * @returns The current clipboard text value and a callback to reset the clipboard value.
 */
const useCaptureClipboardCopy = (): [string, () => void] => {
    const [clipboardValue, setClipboardValue] = React.useState<string>("");

    const resetClipboardValue = React.useCallback(() => {
        return navigator.clipboard
            .readText()
            .then(setClipboardValue)
            .catch(() => setClipboardValue(""));
    }, []);

    const clipboardCopyEvent = React.useCallback(() => {
        void navigator.clipboard.readText().then(setClipboardValue);
    }, []);

    React.useEffect(() => {
        document.addEventListener("copy", clipboardCopyEvent);
        document.addEventListener("clipboardOther", clipboardCopyEvent);

        return () => {
            document.removeEventListener("copy", clipboardCopyEvent);
            document.removeEventListener("clipboardOther", clipboardCopyEvent);
        };
    }, [clipboardCopyEvent]);

    return [clipboardValue, resetClipboardValue];
};

/**
 * Tells the {@link useCaptureClipboardCopy} hook that something was copied without a copy event of the user.
 */
const clipboardNotifyOther = () => {
    document.dispatchEvent(new CustomEvent("clipboardOther"));
};

export { useCaptureClipboardCopy, clipboardNotifyOther };
