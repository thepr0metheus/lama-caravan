import { CaravanIcon } from "./caravan-icons.js";
// DOM/format/HTTP helpers with zero app-state and zero i18n dependencies
// (the /hf modules import from here — keep this module free of i18n-data).

export function $(id) {
  return document.getElementById(id);
}

import { HtmlText } from "./escape-html.js";
export const escapeHtml = HtmlText.escape;

/** Fill the header's version chip from /health.
 *
 *  The richer label — version PLUS git branch and dirty count — comes from
 *  renderProjectGitBranch(), which needs /api/state. Pages that never fetch
 *  the fleet state (/models, the standalone Routing) were left showing the
 *  placeholder "branch n/a", which is worse than an empty chip: it reads as a
 *  fact about the checkout rather than as "nobody asked". /health is open and
 *  costs nothing, so those pages can at least say which build they are.
 *  Where state does arrive, renderProjectGitBranch() overwrites this.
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
  const response = await fetch(path, {
    headers: { "Content-Type": "application/json" },
    ...encoded,
  });
  // 304: what the caller holds under the tag it asked with (`If-None-Match`) is what there is — no body, nothing new: null.
  // Only a caller that sends a tag gets one (the board's read of its picture, issue #85).
  if (response.status === 304) return null;
  const text = await response.text();
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    // Not the caravan's answer: a gateway between the page and the controller gave its own page. The NAS's proxy gave up on a cell's
    // answer that took 71 s (2026-11-03), and its HTML read as JSON said "Unexpected token '<'" in the cell's talk window.
    const status = [response.status, response.statusText].filter(Boolean).join(" ");
    const err = new Error(`${status}: not the caravan's answer — a gateway between this page and the controller answered instead, maybe because it stopped waiting`);
    err.status = response.status;
    err.data = null;
    throw err;
  }
  if (!response.ok) {
    // Session expired / auth just enabled: hand the user to the login page
    // (auth endpoints handle their own errors inline).
    if (response.status === 401 && !path.startsWith("/api/auth/")
        && location.pathname !== "/login" && await signedOutForSure()) {
      window.location = "/login";
    }
    // The refusal's status and its whole answer travel with the error: a caller that can act
    // on a refusal reads them (isStaleCopy below); every other caller sees the message as before.
    const err = new Error(data.error || response.statusText);
    err.status = response.status;
    err.data = data;
    throw err;
  }
  return data;
}

// The controller's refusal of a save made from an older copy of its lists than the stored one
// (ProxyRevisions, rust/crates/admin/src/proxies/config.rs): 409, `stale`, and the current topology to
// make the change again on. One reading of that shape for every page that saves whole lists.
export function isStaleCopy(err) {
  return err?.status === 409 && err.data?.stale === true && !!err.data.topology;
}

export function toast(message, icon = "", ms = 3200) {
  const el = $("toast");
  if (icon) CaravanIcon.paint(el, icon, message);
  else el.textContent = message;
  el.classList.add("show");
  setTimeout(() => el.classList.remove("show"), ms);
}

// Gigabytes the way the pages print them: whole numbers from 100 GB up, one
// decimal from 10, two below. One copy for the models page and its stores
// panel — two copies of a format drift apart, and then one number reads
// differently in two places on the same screen.
export function fmtGb(bytes, unit = "GB") {
  const gb = bytes / 2 ** 30;
  return gb >= 100 ? `${Math.round(gb)} ${unit}` : `${gb.toFixed(gb >= 10 ? 1 : 2)} ${unit}`;
}

// A whole store's capacity, where models are measured in gigabytes but the
// store itself is not: "5532 GB free of 7143 GB" is two numbers nobody reads,
// and the same shelf says "5.4 TB free of 7.0 TB" at a glance. Files keep
// fmtGb — a model IS a gigabytes-sized thing.
export function fmtSpace(bytes) {
  const tb = bytes / 2 ** 40;
  return tb >= 1 ? `${tb.toFixed(tb >= 10 ? 0 : 1)} TB` : fmtGb(bytes);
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

export function formatBytesMiB(value) {
  const n = Number(value);
  if (!Number.isFinite(n)) return value || "";
  return `${Math.round(n)} MiB`;
}

/** A size in GB as the cell form says it: one decimal from 10 GB, two under; "n/a" for none. */
export function formatSizeGb(value, unit = "GB") {
  const n = Number(value || 0);
  if (!Number.isFinite(n) || n <= 0) return "n/a";
  return `${n.toFixed(n >= 10 ? 1 : 2)} ${unit}`;
}

export function formatMemoryMiB(value, unit = "GB") {
  const n = Number(value);
  if (!Number.isFinite(n)) return value || "";
  if (n >= 1024) return `${(n / 1024).toFixed(n >= 10240 ? 1 : 2)} ${unit}`;
  return `${Math.round(n)} MiB`;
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
