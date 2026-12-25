const id = new URLSearchParams(location.search).get("id");
const main = document.querySelector("main");
const { text } = await chrome.runtime.sendMessage({ type: "question", id });
main.textContent = text;
for (const [button, isAccepted] of [
    ["accept", true],
    ["refuse", false],
]) {
    document.getElementById(button).onclick = () => chrome.runtime.sendMessage({ type: "answer", id, isAccepted });
}
main.setAttribute("aria-busy", "false");
