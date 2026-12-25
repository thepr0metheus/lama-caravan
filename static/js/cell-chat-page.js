// A conversation where it stands on its machine's page (issue #746): what keeps a person's place in it while it changes.
//
// It changes under two hands. A message that waits its turn counts its seconds, and its strip moves; and the page writes the whole block anew
// (machine-head.js MachinePanes.replace, machine-models.js `patchBuild`) with the words of its last drawing, older than the conversation. So the
// conversation of the moment is laid over what stands there, in place (in-place.js): the typed text, the caret, the selection and the pictures
// are never written again. What the page's own writing takes away — the scroll, the keyboard — is remembered and given back: so a cursor in the
// field does not put the page's drawing off, as one in any other field does (topology-render.js, `keeps`).
// And a screen reader is told, once each, that a message waits, that its model comes, how it ended: never the seconds.
//
// The conversation takes turns with the log on one card (launch-cell-stage.js, issue #676), so it leaves the page and comes back while it goes on:
// the same is kept over that, and what ended meanwhile is shown and said when the person is back. One thing scrolls, the list the card stands in,
// under its tabs: neither the history nor the block has a scroll of its own.
//
// What the conversation says, and in what state it is, is cell-chat.js: this asks it for the markup and holds no word of it.
import { InPlace } from "./in-place.js";

export class CellChatPage {
  static VIEW = "[data-cell-chat-view]";
  static DRAFT = "[data-cell-chat-draft]";
  static SEND = "[data-cell-chat-send]";
  static WAIT = "[data-cell-chat-wait]";
  static LOG = ".cw-chat-turns";
  static ANSWER = ".cw-turn-text";
  static WHY = ".cw-chat-ended";
  /** What scrolls the conversation, and the tabs that stay at its top over it. */
  static ROOM = "[data-stage-list]";
  static TABS = '[role="tablist"]';
  /** What a wide screen scrolls, under the machine's head (machine-plan.js MachineDrag.PAGE); a narrow one scrolls the document. */
  static PAGE = ".ui-win-body";
  /** So near its end a scroll stands at it: a line's fraction the browser rounds. */
  static NEAR = 8;

  /** @param chat the conversations: `again(view, format)` — the markup of the one in `view` —, `of(cellId)`, `phase(cellId)` — what is said of a
   *  message that waits, "" for none. */
  constructor(chat) {
    this.chat = chat;
    this.doc = null;           // the page's document, once it is there (`bind`)
    this.making = null;        // the field an input method makes a word in now
    this.voice = null;         // the one live region of the page: it stands outside the block, or a drawing of the block would say it again
    this.shown = new Map();    // an assembly's id → its conversation's element at the last drawing of the page
    this.places = new Map();   // the same id → where the person left the room it scrolls in; Infinity — at its end, at the field
    this.hands = new Map();    // the same id → how they left the field (`handOf`)
    this.heard = new Map();    // the same id → what was said of its message last
    this.sight = new Map();    // the same id → whether the end of its message under way (`endOf`) stood whole before the person's eyes last
    this.unseen = new Map();   // the same id → what is to be said of its message that ended with the conversation off the page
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
    doc.addEventListener("focusout", ({ target }) => {
      if (target?.matches?.(CellChatPage.DRAFT)) this.hands.set(target.dataset.cellChatDraft, CellChatPage.handOf(target));
    });
  }

  /** What the person has made of a field besides its words: the caret and the selection, how far the words are scrolled, the height it is pulled to. */
  static handOf(box) {
    const { selectionStart: start, selectionEnd: end, selectionDirection: direction, scrollTop: top } = box;
    return { start, end, direction, top, pulled: box.getAttribute("style") };
  }

  static putHand(box, { start, end, direction, top, pulled } = {}) {
    if (typeof start !== "number") return;
    box.setSelectionRange?.(start, end, direction);
    if (pulled) box.setAttribute("style", pulled);
    box.scrollTop = top;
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

  /** Whether an input method makes a word in `part` of the page now: written anew, the field would break it (#772). The next drawing after the word comes. */
  halfMade(part) { return !!this.making && part.contains(this.making); }

  static atEnd(part) { return !!part && part.scrollHeight - part.scrollTop - part.clientHeight < CellChatPage.NEAR; }

  /** Whether the person is down in the room, at the field. A room nobody scrolled is read from its top, however little of it there is. */
  static atField(room) { return room?.scrollTop > 0 && CellChatPage.atEnd(room); }

  /** Lays the conversation of this moment over `view`. `newest`: down at its newest message and the field; otherwise a room at its end stays
   *  there — the words that come over the field do not push it out of sight. The keyboard, when it was in here and its element went or was shut,
   *  goes to the message that waits, else to the field. */
  bring(view, { format, newest = false } = {}) {
    const cellId = view.dataset.cellChatView;
    const held = view.ownerDocument.activeElement;
    const inside = view.contains(held);
    const room = view.closest(CellChatPage.ROOM), down = newest || CellChatPage.atField(room);
    InPlace.write(view, this.chat.again(view, format));
    const box = view.querySelector(CellChatPage.DRAFT);
    const { draft } = this.chat.of(cellId);
    if (box && box.value !== draft) box.value = draft;
    if (room && down) room.scrollTop = room.scrollHeight;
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

  /** The upper edge of what is seen of `room`: under the tabs that stay there. */
  static topOf(room) { return Math.max(...[room, room.querySelector(CellChatPage.TABS)].filter(Boolean).map((el, i) => el.getBoundingClientRect()[i ? "bottom" : "top"])); }

  /** Whether all of `el` is before the person's eyes: on the screen, and in each part of the page that scrolls it. */
  static seen(el) {
    const { top, bottom } = el.getBoundingClientRect();
    const room = el.closest(CellChatPage.ROOM), page = el.closest(CellChatPage.PAGE);
    const parts = [room && { top: CellChatPage.topOf(room), bottom: room.getBoundingClientRect().bottom }, page?.getBoundingClientRect()].filter(Boolean);
    const from = Math.max(0, ...parts.map((part) => part.top)), to = Math.min(el.ownerDocument.defaultView.innerHeight, ...parts.map((part) => part.bottom));
    return top >= from - 1 && bottom <= to + 1;
  }

  /** What stands last of a message under way: its row that waits its turn; while it is answered, «Send» under the field. null — none is under way. */
  endOf(view) {
    return view.querySelector(CellChatPage.WAIT) || (this.chat.of(view.dataset.cellChatView).busy ? view.querySelector(CellChatPage.SEND) : null);
  }

  /** The end of a message under way comes into sight when it is sent, and stays there whatever grows over it: the machine's head takes another line when
   *  the model starts to load, and on a phone that put «Cancel» under the screen's edge (seen on 2026-12-22). One the person scrolled away from
   *  (`looked`), or one taller than its place, is let be. */
  keepSeen(view) {
    const { cellChatView: cellId } = view.dataset, end = this.endOf(view);
    if (!end || this.sight.get(cellId) === false) return;
    if (!CellChatPage.seen(end)) end.scrollIntoView({ block: "nearest" });
    this.sight.set(cellId, CellChatPage.seen(end));
  }

  /** Something on the page was scrolled: whether the end of a message under way is before the person's eyes now. */
  looked(doc) {
    for (const cellId of this.sight.keys()) {
      const view = CellChatPage.viewOf(doc, cellId), end = view && this.endOf(view);
      if (end) this.sight.set(cellId, CellChatPage.seen(end));
    }
  }

  /** `scroll` moves the page for the path beside the conversation (room-scroll.js PathSight), and says whether it did. What a person has of the conversation
   *  before their eyes stays there: the end of a message under way, and «Send» under the field they write in. Where the window holds not both, these win. */
  through(doc, scroll) {
    const writes = this.held(doc);
    if (!scroll()) return;
    for (const view of doc.querySelectorAll?.(CellChatPage.VIEW) || []) {
      this.keepSeen(view);
      if (writes?.send) view.querySelector(CellChatPage.SEND)?.scrollIntoView({ block: "nearest" });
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

  /** A message ended, minutes after it was sent, maybe: the newest is brought into sight and `words` are said; none for an answer, which a reader
   *  hears as it comes into the history. The keyboard goes back to the field unless the person has it elsewhere by now, and then «Send» is before the
   *  eyes with it, as over a drawing (`resume`): the answer took its place, and in a low window it went under the edge — but not of one who scrolled
   *  the page away (`looked`). Off the page, all of it waits until the conversation is back (`mounted`). */
  ended(doc, cellId, { format, words }) {
    const view = CellChatPage.viewOf(doc, cellId);
    if (!view) {
      this.unseen.set(cellId, words);
      return;
    }
    this.bring(view, { format, newest: true });
    const { activeElement: held, body } = doc;
    if (!held || held === body || view.contains(held)) {
      view.querySelector(CellChatPage.DRAFT)?.focus({ preventScroll: true });
      // The last one wins where the window is too low for both: why a message came back is read before the presses.
      if (this.sight.get(cellId) !== false) for (const part of [CellChatPage.SEND, CellChatPage.WHY]) view.querySelector(part)?.scrollIntoView({ block: "nearest" });
    }
    this.toNewest(view);
    this.say(words);
  }

  /** The room at its end — the newest message and the field —, not the page: it does not jump under a person who reads another part of it. Why a
   *  message ended is read from its first word: where it and the field are taller than the room, it is the presses under them that give way. */
  toNewest(view) {
    const room = view.closest(CellChatPage.ROOM), why = view.querySelector(CellChatPage.WHY);
    if (!room) return;
    room.scrollTop = room.scrollHeight;
    const cut = why ? CellChatPage.topOf(room) - why.getBoundingClientRect().top : 0;
    if (cut > 0) room.scrollTop -= Math.ceil(cut);
  }

  /** A second passed over a message that waits: only its row is written. */
  tick(doc, cellId) {
    const view = CellChatPage.viewOf(doc, cellId), row = view?.querySelector(CellChatPage.WAIT);
    const html = row && this.chat.waitHtml(cellId);
    if (!html) return;
    InPlace.write(row, html);
    this.keepSeen(view);
  }

  /** The page was drawn, or a part of it: every conversation on it is brought to this moment, and stands where the person had it, with its field as
   *  they left it. One come back to shows what waits, or what ended without them, and says it — once. */
  mounted(doc) {
    const views = new Map([...(doc?.querySelectorAll?.(CellChatPage.VIEW) || [])].map((view) => [view.dataset.cellChatView, view]));
    for (const cellId of this.sight.keys()) if (!views.has(cellId)) this.sight.delete(cellId);
    for (const [cellId, view] of views) {
      const before = this.shown.get(cellId);
      this.bring(view);
      if (before !== view) {
        const box = view.querySelector(CellChatPage.DRAFT);
        this.giveBack(view, this.places.get(cellId) ?? (before ? undefined : CellChatPage.opensAt(view)));
        if (box && box !== doc.activeElement) CellChatPage.putHand(box, this.hands.get(cellId));
      }
      this.keepSeen(view);
      if (this.unseen.has(cellId)) {
        this.toNewest(view);
        // Why a message came back may be over by now, and then it is not said: only what stands there is.
        const part = this.unseen.get(cellId) ? view.querySelector(CellChatPage.WHY) : [...view.querySelectorAll(CellChatPage.ANSWER)].at(-1);
        this.say(part?.textContent || "");
        this.unseen.delete(cellId);
      }
    }
    this.shown = views;
  }

  /** Where a conversation nobody scrolled yet is opened: at its end when it has begun and may be gone on with, the newest message and the field
   *  before the eyes; any other at the top, where it is said why nothing can be written and what starts the model. */
  static opensAt(view) { return view.querySelector(CellChatPage.LOG) && view.querySelector(CellChatPage.DRAFT) ? Infinity : 0; }

  /** Where a person has scrolled the room a conversation stands in. */
  scrolled(el) {
    const view = el?.matches?.(CellChatPage.ROOM) && el.querySelector(CellChatPage.VIEW);
    if (view) this.places.set(view.dataset.cellChatView, CellChatPage.atField(el) ? Infinity : el.scrollTop);
  }

  giveBack(view, place) {
    const room = view.closest(CellChatPage.ROOM);
    if (room && place !== undefined) room.scrollTop = Math.min(place, room.scrollHeight);
  }

  /** What of a conversation holds the keyboard now, for a drawing that writes the block again (launch-path.js LaunchKeys): the element by its
   *  name and its place among those of that name, how the person left it, and whether the one who writes in the field has all of «Send» before
   *  their eyes. null — nothing of one. */
  held(doc) {
    const el = doc?.activeElement;
    const view = el?.closest?.(CellChatPage.VIEW);
    const hook = view && el.getAttribute("data-t");
    if (!hook) return null;
    const send = el.matches(CellChatPage.DRAFT) && view.querySelector(CellChatPage.SEND);
    return { cellId: view.dataset.cellChatView, hook, at: CellChatPage.named(view, hook).indexOf(el), hand: CellChatPage.handOf(el), send: !!send && CellChatPage.seen(send) };
  }

  resume(root, { cellId, hook, at, hand, send }) {
    const view = CellChatPage.viewOf(root, cellId);
    if (!view) return;
    this.bring(view);
    // An assembly that stands says more over the block than one that runs: on a phone that put «Send» under the screen's edge from under the hand.
    if (send) view.querySelector(CellChatPage.SEND)?.scrollIntoView({ block: "nearest" });
    const el = CellChatPage.named(view, hook)[at];
    // One that was not written again has it still, a word half made by an input method with it.
    if (!el || el === view.ownerDocument.activeElement) return;
    el.focus({ preventScroll: true });
    CellChatPage.putHand(el, hand);
  }

  static named(view, hook) { return [...view.querySelectorAll(`[data-t="${hook}"]`)]; }
}
