// The popup: the one-time pairing and the bridge's state. Thin on purpose — every decision
// lives in background.js (pinned by scripts/test_js_bridge.py); this draws and asks. The
// sign-in word comes from the background's status, so the ticket rule has one home.
"use strict";

const $ = (id) => document.getElementById(id);
// The same console the board's cabinet link opens (static/js/cloud.js,
// CLOUD_PICKER_META["qwen-token"].console). Signed out, it lands on the provider's sign-in —
// which is exactly what the pairing waits for.
const CONSOLE_URL = "https://home.qwencloud.com/analytics/token-plan/individual?region=ap-southeast-1";

function say(id, text, kind) {
  const el = $(id);
  el.textContent = text;
  el.className = `status ${kind || ""}`.trim();
}

async function draw() {
  const state = await chrome.runtime.sendMessage({ kind: "status" });
  $("controller").value = state.controller || "";
  if (!state.code) $("code").value = "";
  if (state.bridgeToken) {
    const who = state.email ? `${state.account} · ${state.email}` : state.account;
    const when = state.lastSentAt ? new Date(state.lastSentAt).toLocaleString() : "never";
    say("paired", `Paired: ${who}. Last sent: ${when}.`, "good");
  } else if (state.code) {
    say("paired", `Code ${state.code} waits for the QwenCloud sign-in.`, "wait");
  } else {
    say("paired", "Not paired yet.", "");
  }
  say("error", state.lastError || "", state.lastError ? "bad" : "");
  say("signin", state.signedIn ? "QwenCloud: signed in" : "QwenCloud: not signed in — open it and sign in",
    state.signedIn ? "good" : "wait");
}

$("pair").addEventListener("click", async () => {
  const controller = $("controller").value.trim();
  const code = $("code").value.trim();
  let origin;
  try { origin = new URL(controller).origin; } catch {
    say("error", "enter the controller address, e.g. https://caravan.example.com", "bad");
    return;
  }
  // The controller is not a QwenCloud domain: access to it is asked here, from the click,
  // because Chrome grants optional permissions only from a user gesture.
  const granted = await chrome.permissions.request({ origins: [`${origin}/*`] });
  if (!granted) {
    say("error", "the extension needs access to the controller — press Pair again and allow it", "bad");
    return;
  }
  await chrome.runtime.sendMessage({ kind: "pair", controller, code });
  await draw();
});

$("open").addEventListener("click", () => chrome.tabs.create({ url: CONSOLE_URL }));
$("send").addEventListener("click", async () => { await chrome.runtime.sendMessage({ kind: "send" }); await draw(); });
$("forget").addEventListener("click", async () => { await chrome.runtime.sendMessage({ kind: "forget" }); await draw(); });

draw();