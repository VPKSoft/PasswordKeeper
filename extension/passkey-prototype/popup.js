// Opening the popup is what gives access to the page (activeTab). The background script does the rest, as the popup closes
// when the user clicks the page.
const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
const { error } = await chrome.runtime.sendMessage({ type: "start", tabId: tab.id });
const main = document.querySelector("main");
main.textContent = error ?? "Ready. Now press the passkey button of the page.";
main.setAttribute("aria-busy", "false");
