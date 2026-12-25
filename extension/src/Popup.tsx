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
import { AppLink, type Credentials, type FoundLogin, type Welcome, toCode } from "./AppLink";
import { type CurrentPage, fillCode, fillLogin, getCurrentPage, readLogin } from "./CurrentPage";
import { preparePage } from "./PasskeyPage";
import { errorText, text } from "./Texts";

/** How long the result is displayed before the popup closes. */
const closeDelay = 900;

/** Gets the name to display for this browser in the app. */
const getBrowserName = () => {
    const agent = navigator.userAgent;
    const names = [
        ["Firefox/", "Firefox"],
        ["Edg/", "Edge"],
        ["OPR/", "Opera"],
        ["Vivaldi/", "Vivaldi"],
    ];
    const known = names.find(([part]) => agent.includes(part))?.[1];
    return known ?? ("brave" in navigator ? "Brave" : "Chrome");
};

/** What the popup displays. */
type View =
    | { name: "loading" }
    | { name: "error"; code: string }
    /** The user hasn't accepted this browser in the app. There is a code if they have been asked to. */
    | { name: "unpaired"; code?: string }
    | { name: "logins"; page: CurrentPage; logins: FoundLogin[]; hasPasskeys: boolean }
    | { name: "save"; page: CurrentPage; login: Credentials }
    | { name: "done"; message: string };

/**
 * The popup of the extension.
 * @returns A component.
 */
const Popup = () => {
    const [view, setView] = React.useState<View>({ name: "loading" });
    const [error, setError] = React.useState<string>();
    const [busy, setBusy] = React.useState(false);
    const linkRef = React.useRef<AppLink>(undefined);

    // Runs something, and displays the error if it fails.
    const run = React.useCallback(async (action: (link: AppLink) => Promise<void>) => {
        if (!linkRef.current) {
            return;
        }
        setBusy(true);
        setError(undefined);
        try {
            await action(linkRef.current);
        } catch (error_) {
            setError(toCode(error_));
        } finally {
            setBusy(false);
        }
    }, []);

    React.useEffect(() => {
        const start = async (link: AppLink) => {
            const { isPaired, state, code, hasPasskeys: isSupported }: Welcome = await link.signIn();
            if (!isPaired) {
                setView({ name: "unpaired", code });
            } else if (state === "unlocked") {
                const page = await getCurrentPage();
                const logins = await link.find(page.origin);
                // Some pages, such as the web stores, don't let extensions in
                const hasPasskeys =
                    isSupported === true &&
                    page.origin.startsWith("https://") &&
                    (await preparePage(page.tabId, page.origin).then(
                        () => true,
                        () => false
                    ));
                setView({ name: "logins", page, logins, hasPasskeys });
            } else {
                setView({ name: "error", code: state === "locked" ? "locked" : "signed_out" });
            }
        };
        const link = new AppLink();
        linkRef.current = link;
        start(link).catch(error_ => setView({ name: "error", code: toCode(error_) }));
        return () => link.close();
    }, []);

    const finish = (message: string, delay = closeDelay) => {
        setView({ name: "done", message });
        setTimeout(() => window.close(), delay);
    };

    const pair = () => run(async link => setView({ name: "unpaired", code: (await link.pair(getBrowserName())).code }));

    const onFill = (page: CurrentPage, { id }: FoundLogin) =>
        run(async link => {
            await fillLogin(page, () => link.get(id, page.origin));
            finish(text("filled"));
        });

    const onFillCode = (page: CurrentPage, { id }: FoundLogin) =>
        run(async link => {
            await fillCode(page, () => link.getCode(id, page.origin));
            finish(text("codeFilled"));
        });

    const onSaveClick = (page: CurrentPage) =>
        run(async () => setView({ name: "save", page, login: await readLogin(page) }));

    const onSave = (page: CurrentPage, login: Credentials) =>
        run(async link => {
            await link.save(page.origin, login);
            finish(text("sentToApp"), 4000);
        });

    return (
        <main aria-busy={busy || view.name === "loading"}>
            {view.name === "loading" && <p>{text("loading")}</p>}
            {view.name === "error" && <p role="alert">{errorText(view.code)}</p>}
            {view.name === "done" && <p role="status">{view.message}</p>}
            {view.name === "unpaired" &&
                (view.code ? (
                    <>
                        <p>{text("compareCode")}</p>
                        <p className="code">{view.code}</p>
                        <p>{text("openAgain")}</p>
                    </>
                ) : (
                    <>
                        <p>{text("notPaired")}</p>
                        <button type="button" onClick={pair} disabled={busy}>
                            {text("connect")}
                        </button>
                    </>
                ))}
            {view.name === "logins" && (
                <>
                    <h1>{view.page.name}</h1>
                    {view.page.origin.startsWith("http://") && <p>{text("notEncrypted")}</p>}
                    {view.logins.length === 0 && <p>{text("noLogins")}</p>}
                    <ul>
                        {view.logins.map((login, i) => (
                            <li key={login.id}>
                                <button
                                    type="button"
                                    className="login"
                                    autoFocus={i === 0}
                                    onClick={() => onFill(view.page, login)}
                                    disabled={busy}
                                >
                                    <span>{login.name}</span>
                                    <small>
                                        {login.userName}
                                        {login.isShared && ` (${text("shared")})`}
                                    </small>
                                </button>
                                {login.hasCode && (
                                    <button
                                        type="button"
                                        onClick={() => onFillCode(view.page, login)}
                                        disabled={busy}
                                        title={text("fillCodeHint")}
                                    >
                                        {text("fillCode")}
                                    </button>
                                )}
                            </li>
                        ))}
                    </ul>
                    {view.hasPasskeys && <p>{text("passkeysReady")}</p>}
                    <button type="button" className="link" onClick={() => onSaveClick(view.page)} disabled={busy}>
                        {text("saveLogin")}
                    </button>
                </>
            )}
            {view.name === "save" && (
                <form
                    onSubmit={e => {
                        e.preventDefault();
                        void onSave(view.page, view.login);
                    }}
                    autoComplete="off"
                >
                    <h1>{view.page.name}</h1>
                    <label>
                        {text("userName")}
                        <input
                            value={view.login.userName}
                            onChange={e => setView({ ...view, login: { ...view.login, userName: e.target.value } })}
                        />
                    </label>
                    <label>
                        {text("password")}
                        <input
                            type="password"
                            autoComplete="off"
                            required
                            value={view.login.password}
                            onChange={e => setView({ ...view, login: { ...view.login, password: e.target.value } })}
                        />
                    </label>
                    <button type="submit" disabled={busy}>
                        {text("sendToApp")}
                    </button>
                </form>
            )}
            {error && <p role="alert">{errorText(error)}</p>}
        </main>
    );
};

export { Popup };
