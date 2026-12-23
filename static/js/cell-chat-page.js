// A conversation where it stands on its machine's page (issue #746): what keeps a person's place in it while it changes.
//
// It changes under two hands. A message that waits its turn counts its seconds, and its strip moves; and the page writes the whole block anew
// (machine-head.js MachinePanes.replace, machine-models.js `patchBuild`) with the words of its last drawing, older than the conversation. So the
// conversation of the moment is laid over what stands there, in place (in-place.js): the typed text, the caret, the selection, the pictures and
// the history's scroll are never written again. What the page's own writing takes away — the scroll, the keyboard — is remembered and given back:
// so a cursor in the field does not put the page's drawing off, as one in any other field does (topology-render.js, `keeps`).
// And a screen reader is told, once each, that a message waits, that its model comes, how it ended: never the seconds.
//
// What the conversation says, and in what state it is, is cell-chat.js: this asks it for the markup and holds no word of it.
import { InPlace } from "./in-place.js";

export class CellChatPage {
  static VIEW = "[data-cell-chat-view]";
  static DRAFT = "[data-cell-chat-draft]";
  static WAIT = "[data-cell-chat-wait]";
  static LOG = ".cw-chat-turns";
  static WHY = ".cw-chat-ended";
  static STAGE = "[data-build-stage]";
  /** What a wide screen scrolls, under the machine's head (machine-plan.js MachineDrag.PAGE); a narrow one scrolls the document. */
  static PAGE = ".ui-win-body";
  /** So near its end a history stands at it: a line's fraction the browser rounds. */
  static NEAR = 8;

  /** @param chat the conversations: `again(view, format)` — the markup of the one in `view` —, `of(cellId)`, `phase(cellId)` — what is said of a
   *  message that waits, "" for none. */
  constructor(chat) {
    this.chat = chat;
    this.doc = null;           // the page's document, once it is there (`bind`)
    this.making = null;        // the field an input method makes a word in now
    this.voice = null;         // the one live region of the page: it stands outside the block, or a drawing of the block would say it again
    this.shown = new Map();    // an assembly's id → its conversation's element at the last drawing of the page
    this.places = new Map();   // the same id → where the person stands in the history and in the block
    this.heard = new Map();    // the same id → what was said of its message last
    this.sight = new Map();    // the same id → whether its message that waits stood whole before the person's eyes last
    this.unseen = new Set();   // the ids whose message ended with the conversation off the page
  }

  bind(doc) {
    this.doc = doc;
    doc.addEventListener("compositionstart", (event) => { this.making = event.target; });
    doc.addEventListener("compositionend", () => { this.making = null; });
    this.voice = doc.createElement("p");
    for (const [name, value] of Object.entries({ class: "sr-only", role: "status", "data-t": "cell-chat-status" })) this.voice.setAttribute(name, value);
    doc.body?.appendChild(this.voice);
    doc.addEventListener("scroll", (event) => {
      this.scrolled(event.target);
      this.looked(doc);
    }, true);
  }

  static viewOf(doc, cellId) {
    const id = globalThis.CSS?.escape ? globalThis.CSS.escape(cellId) : String(cellId).replace(/["\\]/g, "\\$&");
    return doc?.querySelector?.(`[data-cell-chat-view="${id}"]`) || null;
  }

  /** Whether the person's cursor stands in the field of `cellId`. */
  typing(cellId) { return this.doc?.activeElement?.dataset?.cellChatDraft === String(cellId); }

  /** Whether the page may be drawn while `el` has the keyboard: a field of a conversation is given back after it with its words, its caret and
   *  its selection (`resume`). Put off by that field, the drawing never came: the page itself puts the cursor there after every answer, and an
   *  assembly stopped since stood as one that runs (issue #746). Only a word half made by an input method would be broken by it. */
  keeps(el) { return !!el?.closest?.(CellChatPage.VIEW) && el !== this.making; }

  static atEnd(part) { return !!part && part.scrollHeight - part.scrollTop - part.clientHeight < CellChatPage.NEAR; }

  /** Whether the person is down in the block, at the field. A block nobody scrolled is read from its top, however little of it there is. */
  static atField(stage) { return stage?.scrollTop > 0 && CellChatPage.atEnd(stage); }

  /** Lays the conversation of this moment over `view`. `newest`: its history at its end; otherwise a history that stood at its end stays there, and
   *  a block at its end does — the words that come over the field do not push it out of sight. The keyboard, when it was in here and its element
   *  went or was shut, goes to the message that waits, else to the field. */
  bring(view, { format, newest = false } = {}) {
    const cellId = view.dataset.cellChatView;
    const held = view.ownerDocument.activeElement;
    const inside = view.contains(held);
    const atEnd = newest || CellChatPage.atEnd(view.querySelector(CellChatPage.LOG));
    const stage = view.closest(CellChatPage.STAGE), atField = CellChatPage.atField(stage);
    InPlace.write(view, this.chat.again(view, format));
    const box = view.querySelector(CellChatPage.DRAFT);
    const { draft } = this.chat.of(cellId);
    if (box && box.value !== draft) box.value = draft;
    const log = view.querySelector(CellChatPage.LOG);
    if (log && atEnd) log.scrollTop = log.scrollHeight;
    if (atField) stage.scrollTop = stage.scrollHeight;
    const wait = view.querySelector(CellChatPage.WAIT);
    const lost = inside && (held.disabled || !view.contains(held));
    if (lost) (wait || box)?.focus({ preventScroll: true });
    this.tellWait(cellId, wait, lost);
  }

  /** What is said of a message that waits: its start and the start of its model. Not said when its row has just taken the keyboard: the reader
   *  says the name of what it stands on. */
  tellWait(cellId, wait, named) {
    const phase = wait ? this.chat.phase(cellId) : "";
    if (!phase || phase === this.heard.get(cellId)) return;
    this.heard.set(cellId, phase);
    if (!named) this.say(this.chat.phaseWords(phase));
  }

  /** Whether all of `el` is before the person's eyes: on the screen, and in each part of the page that scrolls it. */
  static seen(el) {
    const { top, bottom } = el.getBoundingClientRect();
    const parts = [CellChatPage.STAGE, CellChatPage.PAGE].map((part) => el.closest(part)?.getBoundingClientRect()).filter(Boolean);
    const from = Math.max(0, ...parts.map((part) => part.top)), to = Math.min(el.ownerDocument.defaultView.innerHeight, ...parts.map((part) => part.bottom));
    return top >= from - 1 && bottom <= to + 1;
  }

  /** A message that waits comes into sight when it begins to, and stays there whatever grows over it: the machine's head takes another line when
   *  the model starts to load, and on a phone that put «Cancel» under the screen's edge (seen on 2026-12-22). One the person scrolled away from
   *  (`looked`), or one taller than its place, is let be. */
  keepSeen(view) {
    const { cellChatView: cellId } = view.dataset, wait = view.querySelector(CellChatPage.WAIT);
    if (!wait || this.sight.get(cellId) === false) return;
    if (!CellChatPage.seen(wait)) wait.scrollIntoView({ block: "nearest" });
    this.sight.set(cellId, CellChatPage.seen(wait));
  }

  /** Something on the page was scrolled: whether a message that waits is before the person's eyes now. */
  looked(doc) {
    for (const cellId of this.sight.keys()) {
      const wait = CellChatPage.viewOf(doc, cellId)?.querySelector(CellChatPage.WAIT);
      if (wait) this.sight.set(cellId, CellChatPage.seen(wait));
    }
  }

  say(words) { if (this.voice) this.voice.textContent = words; }

  /** A new message of `cellId`: nothing is said of it yet, and what was said of the last one goes. */
  begins(cellId) {
    for (const last of [this.heard, this.sight]) last.delete(cellId);
    this.say("");
  }

  /** The conversation of `cellId` drawn where it stands in `doc`, at its newest message unless told otherwise; `focus` gives the typing back. */
  paint(doc, cellId, { format, newest = true, focus = false } = {}) {
    const view = CellChatPage.viewOf(doc, cellId);
    if (!view) return;
    this.bring(view, { format, newest });
    this.keepSeen(view);
    if (focus) view.querySelector(CellChatPage.DRAFT)?.focus();
  }

  /** A message of a group's queue ended, minutes after it was sent, maybe: the newest is brought into sight and `words` are said. The keyboard goes
   *  back to the field unless the person has it elsewhere by now. Off the page, all of it waits until the conversation is back (`mounted`). */
  ended(doc, cellId, { format, words }) {
    const view = CellChatPage.viewOf(doc, cellId);
    if (!view) {
      this.unseen.add(cellId);
      return;
    }
    this.bring(view, { format, newest: true });
    this.toNewest(view);
    const { activeElement: held, body } = doc;
    if (!held || held === body || view.contains(held)) view.querySelector(CellChatPage.DRAFT)?.focus({ preventScroll: true });
    this.say(words);
  }

  /** The block at its end — the newest message and the field —, not the page: it does not jump under a person who reads another part of it. Why a
   *  message ended is read from its first word: where it and the field are taller than the block, it is the presses under them that give way. */
  toNewest(view) {
    const stage = view.closest(CellChatPage.STAGE), why = view.querySelector(CellChatPage.WHY);
    for (const el of [view.querySelector(CellChatPage.LOG), stage]) if (el) el.scrollTop = el.scrollHeight;
    const cut = stage && why ? stage.getBoundingClientRect().top - why.getBoundingClientRect().top : 0;
    if (cut > 0) stage.scrollTop -= Math.ceil(cut);
  }

  /** A second passed over a message that waits: only its row is written. */
  tick(doc, cellId) {
    const view = CellChatPage.viewOf(doc, cellId), row = view?.querySelector(CellChatPage.WAIT);
    const html = row && this.chat.waitHtml(cellId);
    if (!html) return;
    InPlace.write(row, html);
    this.keepSeen(view);
  }

  /** The page was drawn, or a part of it: every conversation on it is brought to this moment, and stands where the person had it. One come back
   *  to shows what waits, or what ended without them — once. */
  mounted(doc) {
    const views = new Map([...(doc?.querySelectorAll?.(CellChatPage.VIEW) || [])].map((view) => [view.dataset.cellChatView, view]));
    for (const kept of [this.places, this.sight]) for (const cellId of kept.keys()) if (!views.has(cellId)) kept.delete(cellId);
    for (const [cellId, view] of views) {
      const before = this.shown.get(cellId);
      this.bring(view);
      if (before && before !== view) this.giveBack(view, this.places.get(cellId));
      this.keepSeen(view);
      if (this.unseen.delete(cellId)) this.toNewest(view);
    }
    this.shown = views;
  }

  /** Where a person has scrolled the history of a conversation, or the block it stands in. */
  scrolled(el) {
    const part = el?.matches?.(CellChatPage.LOG) ? "log" : el?.matches?.(CellChatPage.STAGE) ? "stage" : "";
    const view = part && (part === "log" ? el.closest(CellChatPage.VIEW) : el.querySelector(CellChatPage.VIEW));
    if (!view) return;
    const cellId = view.dataset.cellChatView, atEnd = part === "log" ? CellChatPage.atEnd(el) : CellChatPage.atField(el);
    this.places.set(cellId, { ...this.places.get(cellId), [part]: atEnd ? Infinity : el.scrollTop });
  }

  giveBack(view, { log, stage } = {}) {
    const history = view.querySelector(CellChatPage.LOG), block = view.closest(CellChatPage.STAGE);
    if (history && log !== undefined) history.scrollTop = Math.min(log, history.scrollHeight);
    if (block && stage !== undefined) block.scrollTop = Math.min(stage, block.scrollHeight);
  }

  /** What of a conversation holds the keyboard now, for a drawing that writes the block again (launch-path.js LaunchKeys): the element by its
   *  name and its place among those of that name, with the caret and the selection — and, for the field, how far its words are scrolled and the
   *  height the person pulled it to. null — nothing of one. */
  held(doc) {
    const el = doc?.activeElement;
    const view = el?.closest?.(CellChatPage.VIEW);
    const hook = view && el.getAttribute("data-t");
    if (!hook) return null;
    const { selectionStart: start, selectionEnd: end, selectionDirection: direction } = el;
    return { cellId: view.dataset.cellChatView, hook, at: CellChatPage.named(view, hook).indexOf(el), start, end, direction,
             pulled: el.getAttribute("style"), top: el.scrollTop };
  }

  resume(root, { cellId, hook, at, start, end, direction, pulled, top }) {
    const view = CellChatPage.viewOf(root, cellId);
    if (!view) return;
    this.bring(view);
    const el = CellChatPage.named(view, hook)[at];
    // One that was not written again has it still, a word half made by an input method with it.
    if (!el || el === view.ownerDocument.activeElement) return;
    el.focus({ preventScroll: true });
    if (typeof start !== "number") return;
    el.setSelectionRange?.(start, end, direction);
    if (pulled) el.setAttribute("style", pulled);
    el.scrollTop = top;
  }

  static named(view, hook) { return [...view.querySelectorAll(`[data-t="${hook}"]`)]; }
}
