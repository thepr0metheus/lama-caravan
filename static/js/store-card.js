import { CaravanIcon } from "./caravan-icons.js";
// One place's disk as a card: its name and state, the room left and the bar
// of how full. The /models page draws it in the summary over the list, the
// /hf page in its side column (issue #25: the owner asked for the same block
// on both) — one rule, so the two screens cannot disagree about one disk.
//
// A pure rule over the facts the server sends (/api/model-stores): no state
// of its own and no dictionary of its own — the page hands its words in, so
// /hf says them from its own table while the block stays the same.
import { escapeHtml, fmtSpace } from "./utils.js";

// State → the tone of its chip, and → the key of its word. A state the server
// adds tomorrow falls through to "unknown", never to "ok".
const TONES = { ok: "good", "low-space": "warn", "read-only": "warn", foreign: "bad", "not-mounted": "bad", missing: "bad", unknown: "bad" };
const WORDS = { ok: "storeStateOk", "low-space": "storeStateLowSpace", "read-only": "storeStateReadOnly", foreign: "storeStateForeign", "not-mounted": "storeStateNotMounted", missing: "storeStateMissing", unknown: "storeStateUnknown" };
// Only these states come with numbers. A library that is not mounted would
// report the free space of the LOCAL disk its bare mount point sits on — the
// server does not send those numbers, and the page does not draw them either.
const MEASURED = new Set(["ok", "low-space", "read-only"]);

export class StoreCard {
  static state(s) {
    return WORDS[s.state] ? s.state : "unknown";
  }

  // A state's word, by the one map above: what a refusal says of a place that is not usable now (model-rename.js).
  static stateWord(state, words) {
    return words(WORDS[StoreCard.state({ state })]);
  }

  // How full a place is, in percent; null when it was not measured.
  static used(s) {
    if (!StoreCard.measured(s) || !Number.isFinite(s.total) || s.total <= 0) return null;
    return Math.max(0, Math.min(100, Math.round(100 - (100 * (s.free || 0)) / s.total)));
  }

  // Whether the server's state comes with numbers at all.
  static measured(s) {
    return MEASURED.has(StoreCard.state(s));
  }

  // The place's name: this disk by the page's word, a library by its own (or
  // its id when unnamed).
  static nameOf(s, words) {
    return s.builtin ? words("storeLocalName") : (s.name || s.id);
  }

  // The state's word in its tone, with the reason in the tooltip. The one in
  // the list of places carries the hook; the summary's repeats it for the eye.
  static chip(s, words, hooked = false) {
    const state = StoreCard.state(s);
    const tip = s.detail ? ` title="${escapeHtml(s.detail)}"` : "";
    return `<span class="mdl-store-state ${TONES[state]}"${hooked ? ` data-t="models-store-state"` : ""}${tip}>${escapeHtml(words(WORDS[state]))}</span>`;
  }

  // The bar is how FULL the place is, so a glance answers "is there room"
  // without reading two numbers and dividing. It is a shape, not a verdict: a
  // disk 93% full with room to spare is still available, and painting it green
  // fought the word next to it while red would have argued with the same word
  // the other way. Only the state the server judged turns it amber.
  static bar(s, used) {
    return `<span class="mdl-store-bar${s.state === "low-space" ? " low" : ""}" aria-hidden="true"><i style="width:${used}%"></i></span>`;
  }

  // The room left: the free space bold, the whole it is free of, the bar and
  // the percent full.
  static room(s, used, words) {
    return `<div class="mdl-free"><b>${escapeHtml(fmtSpace(s.free || 0))}</b><span>${escapeHtml(words("mdlFreeOf", { total: fmtSpace(s.total) }))}</span></div>`
      + `${StoreCard.bar(s, used)}<div class="mdl-full">${escapeHtml(words("mdlPercentFull", { pct: String(used) }))}</div>`;
  }

  // The card itself. `openHtml` is the way into the place where a list of
  // places exists (/models); a page without one (/hf) draws none — absence
  // named, not a button that leads nowhere.
  static html(s, words, openHtml = "") {
    const used = StoreCard.used(s);
    const head = `<div class="mdl-card-h"><span aria-hidden="true">${s.builtin ? CaravanIcon.html("home") : CaravanIcon.html("library")}</span><span class="nm">${escapeHtml(StoreCard.nameOf(s, words))}</span>`
      + `${StoreCard.state(s) === "ok" ? "" : StoreCard.chip(s, words)}${openHtml}</div>`;
    return `<div class="mdl-card" data-t="models-place-card" data-t-id="${escapeHtml(s.id)}">${head}${used === null ? "" : StoreCard.room(s, used, words)}</div>`;
  }
}