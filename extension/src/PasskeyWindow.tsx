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
import { AppLink, type FoundPasskey, toCode } from "./AppLink";
import type { AskedPasskey, PasskeyAnswer, PasskeyRequest, PasskeyResponse } from "./PasskeyPage";
import { errorText, text } from "./Texts";

/** The buttons work only after this, so that a page can't make the user click them by accident. */
const buttonDelay = 600;

/** The app stops waiting this much before the page does, so that a passkey saved at the last moment still gets there. */
const answerDelay = 2000;

/** The app isn't in use or is too old, so the browser asks for the passkey as if the extension wasn't there. */
const missingApp = [
    "no_connection",
    "app_not_running",
    "disabled",
    "not_paired",
    "unsupported_protocol",
    "not_a_site",
    "wrong_site",
    "invalid_message",
];

/** What the window displays. */
type View =
    | { name: "loading" }
    | { name: "create"; request: PasskeyRequest & { action: "create" } }
    | { name: "get"; request: PasskeyRequest & { action: "get" }; passkeys: FoundPasskey[] }
    /** The user must finish saving in the app. */
    | { name: "saving" }
    | { name: "error"; code: string };

/** The page that asks, and the connections to it and to the app. */
type Asking = {
    link: AppLink;
    port: chrome.runtime.Port;
    tabId: number;
    origin: string;
    /** When the page stops waiting. */
    endsAt: number;
};

/** Gets the origin of a tab. The browser tells it only when the user has opened the extension on the page. */
const getOrigin = async (tabId: number) => URL.parse((await chrome.tabs.get(tabId)).url ?? "")?.origin;

/** Tells if the names aren't enough for choosing the passkey. */
const hasSimilar = (passkeys: FoundPasskey[], { name, userName, createdAt }: FoundPasskey) =>
    createdAt > 0 && passkeys.filter(other => other.name === name && other.userName === userName).length > 1;

const toTime = (time: number) =>
    new Date(time).toLocaleString(chrome.i18n.getUILanguage(), { dateStyle: "short", timeStyle: "short" });

/**
 * The window that opens when a page asks for a passkey. It is separate from the page, which can't change or cover it.
 * @returns A component.
 */
const PasskeyWindow = () => {
    const [view, setView] = React.useState<View>({ name: "loading" });
    const [host, setHost] = React.useState("");
    const [isReady, setIsReady] = React.useState(false);
    const askingRef = React.useRef<Asking>(undefined);

    /** Answers the page and closes the window. */
    const answer = React.useCallback((value: PasskeyAnswer) => {
        askingRef.current?.port.postMessage(value);
        window.close();
    }, []);

    const fail = React.useCallback(
        (error: unknown) => {
            const code = toCode(error);
            if (missingApp.includes(code)) {
                answer({ type: "useBrowser" });
            } else if (code === "passkey_exists") {
                answer({ type: "failed", error: "InvalidStateError" });
            } else if (code === "passkey_refused") {
                answer({ type: "failed", error: "NotAllowedError" });
            } else {
                setView({ name: "error", code });
            }
        },
        [answer]
    );

    React.useEffect(() => {
        const query = new URLSearchParams(location.search);
        const tabId = Number(query.get("tab"));
        const port = chrome.tabs.connect(tabId, { name: query.get("id") ?? "", frameId: 0 });
        // The page was closed, or it doesn't wait any more
        port.onDisconnect.addListener(() => window.close());

        const start = async ({ origin, request, endsAt }: AskedPasskey) => {
            const link = new AppLink();
            askingRef.current = { link, port, tabId, origin, endsAt };
            if ((await getOrigin(tabId)) !== origin) {
                answer({ type: "useBrowser" });
                return;
            }
            setHost(new URL(origin).host);
            const { isPaired, hasPasskeys, state } = await link.signIn();
            if (!isPaired || !hasPasskeys) {
                answer({ type: "useBrowser" });
            } else if (state !== "unlocked") {
                setView({ name: "error", code: state === "locked" ? "locked" : "signed_out" });
            } else if (request.action === "create") {
                setView({ name: "create", request });
            } else {
                const passkeys = await link.findPasskeys(origin, request);
                if (passkeys.length === 0) {
                    // It can be in the browser, on a phone or on a security key
                    answer({ type: "useBrowser" });
                } else {
                    setView({ name: "get", request, passkeys });
                }
            }
        };
        port.onMessage.addListener(message => void start(message).catch(fail));
        return () => port.disconnect();
    }, [answer, fail]);

    // Each view has its own buttons
    // biome-ignore lint/correctness/useExhaustiveDependencies: the delay starts again when the view changes
    React.useEffect(() => {
        setIsReady(false);
        const timer = setTimeout(() => setIsReady(true), buttonDelay);
        return () => clearTimeout(timer);
    }, [view.name]);

    /** Gets the answer from the app, and gives it to the page if the same site is still open. */
    const run = async (action: (asking: Asking) => Promise<PasskeyResponse>) => {
        const asking = askingRef.current;
        if (!asking) {
            return;
        }
        setIsReady(false);
        try {
            if ((await getOrigin(asking.tabId)) !== asking.origin) {
                setView({ name: "error", code: "page_changed" });
                return;
            }
            answer({ type: "done", response: await action(asking) });
        } catch (error) {
            fail(error);
        }
    };

    const onCreate = (request: PasskeyRequest & { action: "create" }) => {
        setView({ name: "saving" });
        void run(({ link, origin, endsAt }) =>
            link.createPasskey(origin, request, Math.max(endsAt - Date.now() - answerDelay, 0))
        );
    };

    const getOtherButton = (name = "useOtherPasskey") => (
        <button type="button" className="link" onClick={() => answer({ type: "useBrowser" })} disabled={!isReady}>
            {text(name)}
        </button>
    );

    return (
        <main aria-busy={view.name === "loading" || (view.name !== "saving" && !isReady)}>
            {host && <h1>{host}</h1>}
            {view.name === "loading" && <p>{text("loading")}</p>}
            {view.name === "create" && (
                <>
                    <p>{text("createPasskey", view.request.userName)}</p>
                    <button type="button" onClick={() => onCreate(view.request)} disabled={!isReady}>
                        {text("sendToApp")}
                    </button>
                    <p />
                    {getOtherButton("saveElsewhere")}
                </>
            )}
            {view.name === "saving" && <p role="status">{text("savePasskeyInApp")}</p>}
            {view.name === "get" && (
                <>
                    <p>{text("choosePasskey")}</p>
                    <ul>
                        {view.passkeys.map(passkey => (
                            <li key={`${passkey.id} ${passkey.passkeyId}`}>
                                <button
                                    type="button"
                                    className="login"
                                    onClick={() =>
                                        void run(({ link, origin }) =>
                                            link.signInWithPasskey(origin, view.request, passkey)
                                        )
                                    }
                                    disabled={!isReady}
                                >
                                    <span>{passkey.name}</span>
                                    <small>
                                        {passkey.userName}
                                        {passkey.isShared && ` (${text("shared")})`}
                                        {hasSimilar(view.passkeys, passkey) && `, ${toTime(passkey.createdAt)}`}
                                    </small>
                                </button>
                            </li>
                        ))}
                    </ul>
                    {getOtherButton()}
                </>
            )}
            {view.name === "error" && (
                <>
                    <p role="alert">{errorText(view.code)}</p>
                    {getOtherButton()}
                </>
            )}
        </main>
    );
};

export { PasskeyWindow };
