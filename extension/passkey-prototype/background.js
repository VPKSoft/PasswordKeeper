import { createPasskey, usePasskey } from "./authenticator.js";
import { relay, replaceFunctions } from "./inject.js";

/** Only for the prototype: the passkeys are forgotten when the background script stops. */
const passkeys = [];
/** The tabs where the user has opened the extension, and the site that was open. */
const tabs = new Map();
/** The questions waiting for an answer. */
const questions = new Map();

const start = async tabId => {
    const target = { tabId };
    await chrome.scripting.executeScript({ target, func: relay, injectImmediately: true });
    await chrome.scripting.executeScript({
        target,
        func: replaceFunctions,
        world: "MAIN",
        injectImmediately: true,
    });
};

// In Chrome the access lasts while the user stays on the site, so the next page of the same site can be prepared too.
// Without access the address is missing and the start fails
chrome.tabs.onUpdated.addListener((tabId, { status }, { url }) => {
    if (!status || !tabs.has(tabId)) {
        return;
    }
    if (url && new URL(url).origin !== tabs.get(tabId)) {
        tabs.delete(tabId);
        return;
    }
    start(tabId).catch(() => status === "complete" && tabs.delete(tabId));
});

const confirm = async text => {
    const id = crypto.randomUUID();
    const answer = new Promise(resolve => questions.set(id, { text, resolve }));
    const { id: windowId } = await chrome.windows.create({
        url: chrome.runtime.getURL(`confirm.html?id=${id}`),
        type: "popup",
        width: 420,
        height: 260,
    });
    const listen = closedId => closedId === windowId && questions.get(id)?.resolve(false);
    chrome.windows.onRemoved.addListener(listen);
    const isAccepted = await answer;
    questions.delete(id);
    chrome.windows.onRemoved.removeListener(listen);
    await chrome.windows.remove(windowId).catch(() => undefined);
    return isAccepted;
};

const answerPage = async ({ action, options }, origin) => {
    const { protocol, hostname } = new URL(origin);
    const rpId = options.rpId ?? hostname;
    // The real feature must also refuse public suffixes, such as co.uk, which site-match knows
    if (protocol !== "https:" || !(hostname === rpId || hostname.endsWith(`.${rpId}`)) || !rpId.includes(".")) {
        return { error: "SecurityError" };
    }
    const own = passkeys.filter(passkey => passkey.rpId === rpId);
    if (action === "create") {
        if (!options.algorithms.includes(-7)) {
            return { useBrowser: true };
        }
        if (own.some(({ id }) => options.excluded.includes(id))) {
            return { error: "InvalidStateError" };
        }
        if (!(await confirm(`Create a passkey for ${options.userName} on ${rpId}?`))) {
            return { error: "NotAllowedError" };
        }
        const { passkey, answer } = await createPasskey({ ...options, rpId, origin });
        passkeys.push(passkey);
        return answer;
    }
    const passkey = own.find(({ id }) => options.allowed.length === 0 || options.allowed.includes(id));
    if (!passkey) {
        // It can still be on a security key or a phone
        return { useBrowser: true };
    }
    if (!(await confirm(`Sign in to ${rpId} as ${passkey.userName}?`))) {
        return { error: "NotAllowedError" };
    }
    return await usePasskey(passkey, { ...options, origin });
};

const handle = async (message, sender) => {
    const isOwnPage = sender.url?.startsWith(chrome.runtime.getURL(""));
    if (message.type === "passkey" && !isOwnPage && sender.tab && sender.frameId === 0) {
        // The browser tells the address, so the page can't lie about it
        return await answerPage(message, new URL(sender.url).origin);
    }
    if (!isOwnPage) {
        return { error: "NotAllowedError" };
    }
    switch (message.type) {
        case "start": {
            const { url } = await chrome.tabs.get(message.tabId);
            await start(message.tabId);
            tabs.set(message.tabId, new URL(url).origin);
            return {};
        }
        case "question":
            return { text: questions.get(message.id)?.text };
        case "answer":
            questions.get(message.id)?.resolve(message.isAccepted);
            return {};
    }
};

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
    handle(message, sender).then(sendResponse, error => sendResponse({ error: String(error) }));
    return true;
});
