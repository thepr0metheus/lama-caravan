// Caravan — the QwenCloud cabinet bridge.
//
// Why it exists: the Token Plan's credits live in QwenCloud's personal cabinet, and its API
// answers only to the browser's signed-in cookies — no API key reaches it, and a headless
// sign-in is stopped by the provider's bot checks. So the board asks the owner's browser
// once: this extension watches the QwenCloud sign-in and hands the session cookies to the
// controller the owner paired it with. The controller reads the credits with them; the
// night discounts need no session and stand either way.
//
// What leaves the browser: the Cookie header of the two QwenCloud domains, only to the
// controller URL the owner typed in the popup, only on a pairing, a sign-in or a refresh.
// Nothing else, nowhere else.
//
// A class because it owns STATE — the pairing, the token, the last send — shared by three
// callers: the cookie watcher, the refresh alarm, the popup. The decisions that can be
// pure are the functions below; scripts/test_js_bridge.py pins them by value.
"use strict";

// The sign-in's ticket. The same name the controller requires (cloud/cabinet.rs TICKET):
// a cookie jar without it is not a signed-in session.
const TICKET = "login_aliyunid_ticket";
// The sign-in lives on both domains: Alibaba Cloud's SSO sets the ticket, the cabinet sits
// on qwencloud.com. The order is the priority: on a name both domains carry, the first wins.
const COOKIE_DOMAINS = ["qwencloud.com", "alibabacloud.com"];
const REFRESH_ALARM = "qwen-cabinet-refresh";
const REFRESH_MINUTES = 30;
const DEBOUNCE_MS = 2000;
// The board's code lives ten minutes (cabinet.rs PAIR_TTL). Counted from the moment it was
// typed, so this is a backstop, not the verdict — the controller's 404 is the verdict.
const CODE_TTL_MS = 10 * 60 * 1000;
const STORE_KEY = "bridgeState";

// pure: one Cookie header out of the jars, in the domains' priority order.
function mergeCookies(jars) {
  const byName = new Map();
  for (const jar of jars) for (const c of jar) if (!byName.has(c.name)) byName.set(c.name, c.value);
  return [...byName.entries()].map(([name, value]) => `${name}=${value}`).join("; ");
}

// pure: is there a live ticket in any jar. An empty value is not a sign-in.
function hasTicket(jars) {
  return jars.some((jar) => jar.some((c) => c.name === TICKET && c.value));
}

class Bridge {
  constructor() {
    this.state = {};
    this.sending = false;
    this.debounce = null;
  }

  async load() {
    const said = await chrome.storage.local.get(STORE_KEY);
    this.state = said[STORE_KEY] || {};
    return this.state;
  }

  async save(patch) {
    this.state = { ...this.state, ...patch };
    await chrome.storage.local.set({ [STORE_KEY]: this.state });
    return this.state;
  }

  async jars() {
    return Promise.all(COOKIE_DOMAINS.map((domain) => chrome.cookies.getAll({ domain })));
  }

  async signedIn() {
    return hasTicket(await this.jars());
  }

  // The popup's Pair: remember the controller and the code, try to claim at once — the
  // owner may already be signed in. A failed claim leaves the code pending: the watcher
  // claims with the same code when the sign-in lands.
  async pair(controller, code) {
    controller = String(controller || "").trim().replace(/\/+$/, "");
    code = String(code || "").trim();
    await this.load();
    if (!/^https?:\/\/\S+$/.test(controller) || !code) {
      return this.save({ lastError: "enter the controller address and the pairing code" });
    }
    await this.save({ controller, code, codeSince: Date.now(), lastError: null });
    return this.send();
  }

  // The popup's Forget: the pairing is gone; the controller address stays, it is not a secret.
  async forget() {
    await this.load();
    return this.save({ code: null, codeSince: null, bridgeToken: null, account: null, email: null, lastSentAt: null, lastError: null });
  }

  // One send at a time — the watcher, the alarm and the popup can ask together. The flag
  // comes off on EVERY exit, the failures included.
  async send() {
    if (this.sending) return this.state;
    this.sending = true;
    try {
      await this.load();
      const { controller, code, codeSince, bridgeToken } = this.state;
      if (!controller) return this.state;   // not configured — nothing to send to, nothing to say
      const jars = await this.jars();
      if (!hasTicket(jars)) return this.save({ lastError: "not signed in to QwenCloud — open it and sign in" });
      const cookie = mergeCookies(jars);
      const codeAlive = Boolean(code) && Date.now() - (codeSince || 0) < CODE_TTL_MS;
      if (code && !codeAlive) {
        await this.save({ code: null, codeSince: null, lastError: "the pairing code expired — start a new one on the board" });
      }
      if (codeAlive) return await this.claim(controller, code, cookie);
      if (bridgeToken) return await this.refresh(controller, bridgeToken, cookie);
      return this.state;   // signed in, not paired — the board starts the pairing
    } finally {
      this.sending = false;
    }
  }

  async claim(controller, code, cookie) {
    const said = await this.post(controller, { cookie, code });
    if (said.ok) {
      return this.save({
        bridgeToken: said.body.bridgeToken, account: said.body.account, email: said.body.email,
        code: null, codeSince: null, lastSentAt: Date.now(), lastError: null,
      });
    }
    // 404 is the controller's verdict on the code: dead, never coming back. Any other
    // failure (the cookies are not a session yet, the network) leaves the code pending —
    // the owner signs in and the watcher claims with the same code.
    const patch = { lastError: said.error };
    if (said.status === 404) { patch.code = null; patch.codeSince = null; }
    return this.save(patch);
  }

  async refresh(controller, bridgeToken, cookie) {
    const said = await this.post(controller, { cookie, bridgeToken });
    if (said.ok) return this.save({ email: said.body.email, lastSentAt: Date.now(), lastError: null });
    // 403: the controller no longer knows this token (a sign-out on the board, a vault
    // reset). Drop it — a dead token must not be retried every half hour.
    const patch = { lastError: said.error };
    if (said.status === 403) patch.bridgeToken = null;
    return this.save(patch);
  }

  // The wire in one place. Failure is a state with words, not a throw.
  async post(controller, body) {
    try {
      const res = await fetch(`${controller}/api/cabinet-bridge/session`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      let data = {};
      try { data = await res.json(); } catch { /* not JSON — the status line below says what came */ }
      if (res.ok && data.ok) return { ok: true, body: data };
      return { ok: false, status: res.status, error: data.error || `controller answered HTTP ${res.status}` };
    } catch (e) {
      return { ok: false, status: 0, error: `controller unreachable: ${e.message}` };
    }
  }
}

const bridge = new Bridge();

// The sign-in changed: claim or refresh once the cookies settle. Only the ticket matters —
// the other cookies churn on every page load. A removed ticket is a sign-out: there is
// nothing to send, the board says the session expired when it next reads.
chrome.cookies.onChanged.addListener((change) => {
  if (change.cookie.name !== TICKET || change.removed) return;
  clearTimeout(bridge.debounce);
  bridge.debounce = setTimeout(() => { bridge.debounce = null; bridge.send(); }, DEBOUNCE_MS);
});

// A session ages even with the tab closed: refresh while the browser runs. Creating the
// same alarm again replaces it, so a worker restart does not stack them.
chrome.alarms.create(REFRESH_ALARM, { periodInMinutes: REFRESH_MINUTES });
chrome.alarms.onAlarm.addListener((alarm) => { if (alarm.name === REFRESH_ALARM) bridge.send(); });

// The popup's asks; the answer is the state after the ask, and the popup draws it. The
// status carries the sign-in too, so the popup never reads the jars itself — one rule,
// one place (hasTicket above).
chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  const answer = async () => {
    if (msg?.kind === "pair") return bridge.pair(msg.controller, msg.code);
    if (msg?.kind === "send") return bridge.send();
    if (msg?.kind === "forget") return bridge.forget();
    return { ...(await bridge.load()), signedIn: await bridge.signedIn() };
  };
  answer().then(sendResponse);
  return true;   // the answer comes async
});