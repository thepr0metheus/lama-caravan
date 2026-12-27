import { CaravanIcon } from "./caravan-icons.js";
// DOM/format/HTTP helpers with zero app-state and zero i18n dependencies
// (the /hf modules import from here — keep this module free of i18n-data).

export function $(id) {
  return document.getElementById(id);
}

import { HtmlText } from "./escape-html.js";
import { Units } from "./units.js";
export const escapeHtml = HtmlText.escape;

/** Fill the header's version chip from /health.
 *
 *  The richer label — version PLUS git branch and dirty count — comes from
 *  VersionChip.show() (version-chip.js), which needs /api/state. Pages that never fetch
 *  the fleet state (/models, the standalone Routing) were left showing the
 *  placeholder "branch n/a", which is worse than an empty chip: it reads as a
 *  fact about the checkout rather than as "nobody asked". /health is open and
 *  costs nothing, so those pages can at least say which build they are.
 *  Where state does arrive, VersionChip.show() overwrites this.
 */
export function fillVersionChipFromHealth() {
  const el = $("projectGitBranch");
  if (!el) return;
  fetch("/health").then((r) => r.json()).then((d) => {
    // The state's answer is fuller (the branch, or an image's commit): it wins whenever it came.
    if (!d || !d.version || el.dataset.fromState) return;
    el.textContent = `v${d.version}`;
    el.title = `lama-caravan v${d.version}${d.commit ? ` @ ${d.commit}` : ""}`;
  }).catch(() => {});
}

// Body types fetch() understands as-is. Anything else it coerces with String(),
// which is why a plain object arrives as the 15 bytes "[object Object]".
function _isWireBody(body) {
  if (typeof body === "string") return true;
  for (const name of ["Blob", "FormData", "URLSearchParams", "ArrayBuffer", "ReadableStream"]) {
    const ctor = globalThis[name];
    if (typeof ctor === "function" && body instanceof ctor) return true;
  }
  return ArrayBuffer.isView(body);
}

// Whether the server SAYS this browser is signed out: a plain "no" from /api/auth/me, and nothing else. A 401 is
// believed only when this says so. One poll that came back 401 while the cookie was good threw the owner to the sign-in
// page from the board (2026-10-17, a NAS busy with a copy; the server now answers 503 to a store that does not answer,
// and this is the second line). An answer that does not come, or comes as a refusal, is "not known", not "signed out".
export async function signedOutForSure() {
  try {
    const response = await fetch("/api/auth/me");
    if (!response.ok) return false;
    const me = await response.json();
    return me.authenticated === false;
  } catch {
    return false;
  }
}

// The words for a refusal that a change on any page may meet, in the reader's language. i18n.js, which has the words, gives this function as it
// loads: this module knows no language. Most pages show an error by its message, so the words go in where the message is made. A page with a dictionary of
// its own puts it before the shared one (hf-page.js): what stood here till then comes back to it.
let wordsOfRefusal = null;
export function sayRefusals(words) {
  const before = wordsOfRefusal;
  wordsOfRefusal = words;
  return before;
}

/** The sentence of a refused `answer`: the page's own words, or else the controller's English one. */
export function refusalSaid(answer) { return (answer?.key && wordsOfRefusal?.(answer)) || answer?.error; }

/** Give the page its message and keep the controller's original answer for callers that act on it. */
export class ApiRefusal extends Error {
  constructor(response, data) {
    super(refusalSaid(data) || response.statusText);
    this.status = response.status;
    this.data = data;
  }
}

/** Nothing of the caravan's came back to a request: nobody answered in the time the page gave it, a gateway put a page of its own in the answer's place, or
 *  the answer broke off on its way (`cut`). It is said in the reader's language, as a refusal is: the browser's words for it are English, and every page
 *  printed them (issue #787). They stay in `cause`. `data` is null: a refusal has the caravan's answer there, a fault of the page has none at all. */
export class NoAnswer extends Error {
  constructor({ cut = false, status, cause }) {
    const words = refusalSaid(cut ? { key: "caravanCut", error: "The answer broke off" } : { key: "caravanSilent", error: "The caravan did not answer" });
    super(!cut && status >= 400 ? `${words} (${status})` : words, { cause });
    this.data = null;
    if (status) this.status = status;
  }

  /** What is thrown on where a request, or the reading of its `response`, threw `thrown`. A request the page gave up by itself ends with the page's own
   *  reason, whole. A time limit is none: the caravan did not answer within it. */
  static of(thrown, signal, response) {
    const late = thrown?.name === "TimeoutError";
    return signal?.aborted && !late ? thrown : new NoAnswer({ cut: !!response && !late, status: response?.status, cause: thrown });
  }

  /** Of a `response` whose `text` is no JSON: one that began as the caravan's own broke off, any other is a gateway's. The NAS's proxy gave up on a cell's
   *  answer that took 71 s (2026-11-03), and its HTML read as JSON said "Unexpected token '<'" in the cell's talk window. */
  static page(text, { status, statusText, ok }) {
    const cut = text ? /^\s*[[{]/.test(text) : ok, said = [status, statusText].filter(Boolean).join(" ");
    return new NoAnswer({ cut, status, cause: new Error(cut ? `${said}: the answer ends after ${text.length} characters`
      : `${said}: not the caravan's answer — a gateway between this page and the controller answered instead, maybe because it stopped waiting`) });
  }
}

/** One request and the caravan's answer to it, a refusal among them, as they came: `{ response, data }`. No answer is thrown (NoAnswer). */
export async function asked(path, options = {}) {
  let response, text;
  try {
    response = await fetch(path, options);
    // 304: what the caller holds under the tag it asked with (`If-None-Match`) is what there is — no body, nothing new: null.
    // Only a caller that sends a tag gets one (the board's read of its picture, issue #85).
    if (response.status === 304) return { response, data: null };
    text = await response.text();
  } catch (thrown) {
    throw NoAnswer.of(thrown, options.signal, response);
  }
  try {
    return { response, data: JSON.parse(text) };
  } catch {
    throw NoAnswer.page(text, response);
  }
}

/** The answer of a request a page makes past `api()`: a refusal comes with its sentence said the same way. */
export function answerSaid({ response, data }) {
  return response.ok ? data : { ...data, error: refusalSaid(data) };
}

/** The `answer` of a controller that made the change. One that refused it, which answerSaid gives as an answer too, is an error with its sentence, `refused`. */
export function agreed(answer) {
  if (!answer?.ok) throw Object.assign(new Error(refusalSaid(answer) || ""), { refused: true });
  return answer;
}

export async function api(path, options = {}) {
  // Serialised here, not at each call site. Three settings calls passed a plain
  // object, so the wire body was the literal text "[object Object]", the server
  // answered "request body is not valid JSON", and settings restore had been
  // dead since the day it was written — silently, because the page only showed
  // its generic failure toast. 89 callers already pass a string and are
  // untouched; the next one to forget no longer finds out in production.
  const body = options.body;
  const encoded = (body === undefined || body === null || _isWireBody(body))
    ? options : { ...options, body: JSON.stringify(body) };
  const { response, data } = await asked(path, { headers: { "Content-Type": "application/json" }, ...encoded });
  if (!response.ok && response.status !== 304) {
    // Session expired / auth just enabled: hand the user to the login page
    // (auth endpoints handle their own errors inline).
    if (response.status === 401 && !path.startsWith("/api/auth/")
        && location.pathname !== "/login" && await signedOutForSure()) {
      window.location = "/login";
    }
    throw new ApiRefusal(response, data);
  }
  return data;
}

/** Whether a refused `answer` says that only an administrator reads what the page asked for (issue #772, `Guard`, rust/crates/admin/src/web/server.rs). Asking
 *  again gives the same: a page that offers another try offers none here. */
export function isAdminsOnly(answer) { return answer?.key === "onlyAdminSees"; }

/** What a refused question for the line of a build says, as the blocks of that line take it (`ok: false`): the controller's refusal of the line, or that
 *  only an administrator reads it, which the door says without an `ok`. Null where the controller could not be asked. */
export function refusedLine(error) {
  const said = error?.data;
  return said?.ok === false ? said : isAdminsOnly(said) ? { ...said, ok: false } : null;
}

/** Whether a refused `answer` is the one any change meets while a settings file of the caravan does not read, or was there and is gone (`Unread`,
 *  rust/crates/files/src/reading.rs). */
export function isUnread(answer) { return ["settingsUnread", "settingsGone"].includes(answer?.key); }

/** Whether the controller refused a change because of what it holds by now: another hand changed the data, or its work on it is not over. Unread
 *  settings are a 409 as well and say nothing of the data: a page that answers a conflict in words of its own asks this, never the status alone. */
export function isConflict(err) { return err?.status === 409 && !isUnread(err.data); }

// Whether nothing of the caravan's came back: the connection ended, or a gateway answered instead (NoAnswer). What was asked may be done, or still go on.
export function isUnanswered(err) {
  return !!err && !err.data;
}

// The controller's refusal of a request made from an older picture than the one it holds: 409 and `stale`.
export function isStale(err) {
  return err?.status === 409 && err.data?.stale === true;
}

// The same for a save made from an older copy of its lists than the stored one
// (ProxyRevisions, rust/crates/admin/src/proxies/config.rs): with the current topology to
// make the change again on. One reading of that shape for every page that saves whole lists.
export function isStaleCopy(err) {
  return isStale(err) && !!err.data.topology;
}

// A person reads about a thousand letters a minute, and a Chinese character stands for some four of them.
const LETTER_MS = 60;
const HAN_LETTERS = 4;
const HELD_MOST_MS = 20000;

/** How long `words` stay on the screen, in ms: `least`, or as long as it takes to read them, twenty seconds at most. A refusal that names the cause and
 *  the ways out is some 230 letters, and nobody read it in 3.2 s (#769). */
export function heldMs(words, least) {
  const said = String(words);
  const han = said.match(/\p{Script=Han}/gu)?.length ?? 0;
  return Math.max(least, Math.min(HELD_MOST_MS, LETTER_MS * (said.length + (HAN_LETTERS - 1) * han)));
}

let hiding = 0;

export function toast(message, icon = "", ms = 3200) {
  const el = $("toast");
  if (icon) CaravanIcon.paint(el, icon, message);
  else el.textContent = message;
  el.classList.add("show");
  // The words before these had a time of their own: it would take these away with them.
  clearTimeout(hiding);
  hiding = setTimeout(() => el.classList.remove("show"), heldMs(message, ms));
}

// Gigabytes the way the pages print them: whole numbers from 100 GB up, one
// decimal from 10, two below. One copy for the models page and its stores
// panel — two copies of a format drift apart, and then one number reads
// differently in two places on the same screen.
export function fmtGb(bytes, unit = Units.word("GB")) {
  const gb = bytes / 2 ** 30;
  return gb >= 100 ? `${Math.round(gb)}\u00a0${unit}` : `${gb.toFixed(gb >= 10 ? 1 : 2)}\u00a0${unit}`;
}

// A whole store's capacity, where models are measured in gigabytes but the
// store itself is not: "5532 GB free of 7143 GB" is two numbers nobody reads,
// and the same shelf says "5.4 TB free of 7.0 TB" at a glance. Files keep
// fmtGb — a model IS a gigabytes-sized thing.
export function fmtSpace(bytes) {
  const tb = bytes / 2 ** 40;
  return tb >= 1 ? Units.say(tb.toFixed(tb >= 10 ? 0 : 1), "TB") : fmtGb(bytes);
}

export function pill(text, kind) {
  return `<span class="pill ${kind || ""}">${text}</span>`;
}

// Clipboard with a plain-http fallback: navigator.clipboard needs a secure
// context, but the LAN UI usually runs on http:// — the legacy
// textarea+execCommand path still works there. Resolves true only when the
// text actually landed in the clipboard.
export async function copyText(text) {
  if (navigator.clipboard?.writeText) {
    try { await navigator.clipboard.writeText(text); return true; } catch { /* fall through */ }
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.style.position = "fixed";
  ta.style.opacity = "0";
  document.body.appendChild(ta);
  ta.select();
  let ok = false;
  try { ok = document.execCommand("copy"); } catch { /* stays false */ }
  ta.remove();
  return ok;
}

export function formatBool(value) {
  return ["1", "true", "yes", "on"].includes(String(value).toLowerCase());
}

/** A size in GB as the cell form says it: one decimal from 10 GB, two under; "n/a" for none. */
export function formatSizeGb(value, unit = Units.word("GB")) {
  const n = Number(value || 0);
  if (!Number.isFinite(n) || n <= 0) return "n/a";
  return `${n.toFixed(n >= 10 ? 1 : 2)}\u00a0${unit}`;
}

export function formatMemoryMiB(value, unit = Units.word("GB")) {
  const n = Number(value);
  if (!Number.isFinite(n)) return value || "";
  if (n >= 1024) return `${(n / 1024).toFixed(n >= 10240 ? 1 : 2)}\u00a0${unit}`;
  return Units.say(Math.round(n), "MiB");
}

export function positionTooltip(trigger) {
  const tooltip = trigger?.querySelector?.(".tooltip");
  if (!tooltip) return;
  const rect = trigger.getBoundingClientRect();
  const vw = window.innerWidth || document.documentElement.clientWidth || 1024;
  const pad = 12;
  const width = Math.min(tooltip.offsetWidth || 320, vw - pad * 2);
  const height = tooltip.offsetHeight || 80;
  let left = rect.left + rect.width / 2;
  left = Math.max(pad + width / 2, Math.min(vw - pad - width / 2, left));
  let top = rect.top - 8;
  const below = top - height < pad;
  if (below) top = rect.bottom + 8;
  tooltip.style.setProperty("--tooltip-left", `${Math.round(left)}px`);
  tooltip.style.setProperty("--tooltip-top", `${Math.round(top)}px`);
  tooltip.classList.toggle("below", below);
}

export function bindTooltips() {
  document.addEventListener("pointerover", (event) => {
    const trigger = event.target.closest?.(".tip-trigger, .inline-tip");
    if (trigger) positionTooltip(trigger);
  });
  document.addEventListener("focusin", (event) => {
    const trigger = event.target.closest?.(".tip-trigger, .inline-tip");
    if (trigger) positionTooltip(trigger);
  });
  window.addEventListener("resize", () => {
    document.querySelectorAll(".tip-trigger:hover, .inline-tip:hover, .tip-trigger:focus, .inline-tip:focus").forEach(positionTooltip);
  });
}


// ── Page readiness, for automation ───────────────────────────────────────────
// Pages fill from /api/* after first paint, so "the DOM exists" and "the data
// arrived" are different moments. Without a signal, anything driving this UI —
// a test, a screenshot job — has to guess which it is looking at, and guessing
// is how a suite becomes the kind that fails one run in ten and gets ignored.
//
// ONE flag on <body>, not one per container: every page here has a single
// first load that fills it, so a per-container version would be more moving
// parts saying the same thing.
//
//   data-t-state="loading"  set in the HTML, before any script runs
//                 "ready"   first load arrived and rendered
//                 "error"   first load FAILED — and this is the point: a page
//                           stuck at "loading" forever makes a waiter time out
//                           slowly with no reason; "error" fails it at once,
//                           with the cause in aria-label.
export function markPageState(state, detail = "") {
  const b = document.body;
  if (!b) return;
  b.dataset.tState = state;
  if (detail) b.dataset.tStateDetail = String(detail).slice(0, 200);
  else delete b.dataset.tStateDetail;
  b.setAttribute("aria-busy", state === "loading" ? "true" : "false");
}

// Compact token count: 32768 -> "32.8k", 262144 -> "262k", 1500 -> "1.5k".
export function formatCtxTokens(value) {
  const n = Number(value);
  if (!Number.isFinite(n) || n < 0) return "—";
  if (n < 1000) return String(Math.round(n));
  const k = n / 1000;
  return (k >= 100 ? Math.round(k) : Number(k.toFixed(1))) + "k";
}
