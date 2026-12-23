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

/** What to do in a page. */
type PageAction =
    /** Tells which fields the page has. */
    | { type: "look" }
    | { type: "fill"; userName: string; password: string }
    | { type: "fillCode"; code: string }
    /** Reads what the user has typed. */
    | { type: "read" };

/** The fields that a page has, or those that were filled in. */
type PageFields = {
    userName: boolean;
    password: boolean;
    code: boolean;
    /** What the user has typed, only when it is read. */
    typed?: { userName: string; password: string };
};

/**
 * Runs in a frame of the page, separated from the scripts of the page itself. The browser copies only this function there,
 * so it can't use anything outside of itself.
 * @param origin The origin that the login is for.
 * @param action What to do.
 * @returns The fields, or `null` if the frame isn't only a part of the same site.
 */
const runInPage = (origin: string, action: PageAction): PageFields | null => {
    // The page may have changed after the user chose the login. A frame of another site gets nothing, and neither does a
    // frame of this site that is inside another one. The origin of a sandboxed page is "null"
    for (let current: Window = window; ; current = current.parent) {
        try {
            if ((current as Window & { origin: string }).origin !== origin) {
                return null;
            }
        } catch {
            return null;
        }
        if (current === current.parent) {
            break;
        }
    }

    const collect = (root: Document | ShadowRoot): HTMLInputElement[] =>
        [...root.querySelectorAll("*")].flatMap(element => [
            ...(element instanceof HTMLInputElement ? [element] : []),
            ...(element.shadowRoot ? collect(element.shadowRoot) : []),
        ]);

    // A field that the user can't see must not be filled in without them knowing it
    const isUsable = (input: HTMLInputElement) => {
        const { width, height } = input.getBoundingClientRect();
        return (
            !input.disabled &&
            !input.readOnly &&
            width > 1 &&
            height > 1 &&
            input.checkVisibility({ opacityProperty: true, visibilityProperty: true })
        );
    };

    const inputs = collect(document).filter(isUsable);
    const hasPurpose = (input: HTMLInputElement, purpose: string) =>
        (input.getAttribute("autocomplete") ?? "").toLowerCase().split(/\s+/).includes(purpose);
    const describe = (input: HTMLInputElement) =>
        [input.name, input.id, input.placeholder, input.getAttribute("aria-label")].join(" ");

    const isCode = (input: HTMLInputElement) =>
        hasPurpose(input, "one-time-code") ||
        (["text", "tel", "number", "password"].includes(input.type) &&
            /otp|2fa|mfa|two.?factor|one.?time|authenticator|verification.?code|kertak/i.test(describe(input)));

    const passwords = inputs.filter(input => input.type === "password" && !isCode(input));
    const texts = inputs.filter(input => ["text", "email", "tel"].includes(input.type) && !isCode(input));

    // The field for the current password. One for a new password isn't filled with the old one
    const password =
        passwords.find(input => hasPurpose(input, "current-password")) ??
        passwords.find(input => !hasPurpose(input, "new-password"));

    const findUserName = (nearest?: HTMLInputElement) => {
        const near = nearest ? texts.filter(input => input.form === nearest.form) : texts;
        const marked = near.find(input => hasPurpose(input, "username"));
        if (marked || !nearest) {
            return (
                marked ??
                near.find(
                    input =>
                        input.type === "email" ||
                        hasPurpose(input, "email") ||
                        /user|login|e-?mail|account|tunnus|sähköposti/i.test(describe(input))
                )
            );
        }
        return near.findLast(input => inputs.indexOf(input) < inputs.indexOf(nearest));
    };

    const fill = (input: HTMLInputElement, value: string) => {
        input.focus();
        input.value = value;
        // The scripts of the page notice the change from these
        input.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
        input.dispatchEvent(new Event("change", { bubbles: true, composed: true }));
    };

    const userName = findUserName(password);
    const code = inputs.find(input => isCode(input));
    // Some pages have a field for each digit
    const digits = inputs.filter(
        input => input.maxLength === 1 && ["text", "tel", "number", "password"].includes(input.type)
    );
    const hasDigits = digits.length >= 6 && (!code || code.maxLength === 1);

    switch (action.type) {
        case "look": {
            return { userName: !!userName, password: !!password, code: !!code || hasDigits };
        }
        case "fill": {
            const fillsUserName = !!userName && action.userName !== "";
            const fillsPassword = !!password && action.password !== "";
            if (fillsUserName) {
                fill(userName, action.userName);
            }
            if (fillsPassword) {
                fill(password, action.password);
            }
            return { userName: fillsUserName, password: fillsPassword, code: false };
        }
        case "fillCode": {
            const fillsDigits = hasDigits && digits.length >= action.code.length;
            if (fillsDigits) {
                for (const [i, digit] of [...action.code].entries()) {
                    fill(digits[i], digit);
                }
            } else if (code) {
                fill(code, action.code);
            }
            return { userName: false, password: false, code: fillsDigits || !!code };
        }
        case "read": {
            const typed = passwords.filter(input => input.value !== "");
            // When changing a password, the new one is after the old one
            const chosen =
                typed.find(input => hasPurpose(input, "new-password")) ?? (typed.length > 2 ? typed[1] : typed[0]);
            const typedUserName = findUserName(chosen);
            return {
                userName: !!typedUserName,
                password: !!chosen,
                code: false,
                typed: { userName: typedUserName?.value ?? "", password: chosen?.value ?? "" },
            };
        }
    }
};

export { runInPage };
export type { PageAction, PageFields };
