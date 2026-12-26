import { HeldControl } from "./held-control.js";
import { t } from "./i18n.js";
import { SETTINGS_FIT } from "./settings-fit.js";
import { SettingNumber, SettingScale } from "./settings-scale.js";
import { copyText, toast } from "./utils.js";

// The hands of the table on the «Settings» step (issue #752), one for a saved assembly and for a new one: what the slider, «−» and «+» and «×» do to the box
// beside them, the tabs and the search, what is unfolded, the words of a row lit in the command. A hand never writes a value anywhere but the box of its row,
// and says «input» of it as the keyboard would: the host of the table hears one thing, a word typed into a field.
//
// The hosts join here: `{ tableOf(el) }` gives, for an element of a table of its own, `{ view, draw() }` — how the person has it open, and its drawing.

/** A finger, or a pen, on a slider. The browser moves the slider at the very touch and finds out later whose the gesture is: the slider's, or the table's, to
 *  be scrolled by it — and then it takes nothing back. So what the touch says is held here, and is said once the finger goes along the slider or is lifted. */
class SlideTouch {
  /** `range`: the slider; `was`: the word of its box before the touch; `thrown`: the gesture before it scrolled, and what it threw may fly on; `stops`: it does,
   *  and the finger was put there to stop it; the event of the touch says where the finger is. */
  constructor(range, was, { thrown, stops }, { clientX, clientY }) {
    Object.assign(this, { range, was, thrown, stops, x: clientX, y: clientY, along: true, word: null, draws: false });
  }

  /** Lifted now, it is an answer: the slider has followed it somewhere, and the finger had nothing else to do there. */
  get answers() { return this.word !== null && !this.stops; }

  /** The finger is somewhere else: as far along the slider as across it, or farther, or not. */
  go({ clientX, clientY, pointerType }) {
    this.along = Math.abs(clientX - this.x) >= Math.abs(clientY - this.y);
    // Chrome moves a styled range at a pen press but not on the drag that follows (#772). Follow the pen between the two positions of
    // the centre of the thumb. The range clamps the value at its ends; the field takes the same step as for a finger.
    if (pointerType !== "pen" || !this.along || (clientX === this.x && this.word === null)) return;
    const { range } = this, rect = range.getBoundingClientRect();
    const thumb = parseFloat(getComputedStyle(range).getPropertyValue("--sf-thumb"));
    if (!(rect.width > thumb)) return;
    const at = (clientX - rect.left - thumb / 2) / (rect.width - thumb);
    range.value = Number(range.min) + at * (Number(range.max) - Number(range.min));
    range.dispatchEvent(new Event("input", { bubbles: true }));
  }

  /** The slider has followed the finger to `word`. The first time is the touch itself; the next one along the slider draws it, and so do all after it. */
  moved(word) {
    this.draws ||= this.word !== null && this.along;
    this.word = word;
  }
}

export class SettingsHands {
  static ROW = HeldControl.ROW;
  static BOX = HeldControl.BOX;
  static ROOM = HeldControl.ROOM;
  static WORDS = "[data-setting-words]";
  /** The keys that move a slider, and the way of each. */
  static KEYS = { ArrowRight: 1, ArrowUp: 1, PageUp: 1, ArrowLeft: -1, ArrowDown: -1, PageDown: -1 };
  /** For how many ms a table a finger threw has to stand before the next finger on it is taken for an answer: nobody sees it stand and is on a slider sooner. */
  static STILL = 200;

  constructor() {
    this.hosts = [];
    this.pressed = false;
    // The last press was a finger's, or a pen's, and not the mouse's.
    this.finger = false;
    // The fingers that are on a slider now, each by the browser's number of it.
    this.touches = new Map();
    // The browser took the last gesture to scroll by it; when each part of the page scrolled last, and the page itself.
    this.thrown = false;
    this.rolled = new WeakMap();
    this.due = null;
    this.lit = null;
  }

  /** A finger is on a slider: the board does not draw the page anew under it (topology-render.js). */
  get busy() { return this.touches.size > 0; }

  join(host) { if (!this.hosts.includes(host)) this.hosts.push(host); }

  tableOf(el) {
    for (const host of this.hosts) {
      const table = host.tableOf(el);
      if (table) return table;
    }
    return null;
  }

  bind(doc) {
    if (this.doc === doc || !doc?.addEventListener) return;
    this.doc = doc;
    doc.addEventListener("click", (e) => this.click(e.target));
    doc.addEventListener("input", (e) => this.input(e.target));
    doc.addEventListener("keydown", (e) => this.key(e));
    doc.addEventListener("focusin", (e) => this.came(e.target));
    doc.addEventListener("focusout", (e) => this.left(e.target, e.relatedTarget));
    doc.addEventListener("pointerover", (e) => this.light(e.target));
    doc.addEventListener("pointerdown", (e) => this.press(e), true);
    doc.addEventListener("pointermove", (e) => this.touches.get(e.pointerId)?.go(e), true);
    for (const type of ["pointerup", "pointercancel"]) doc.addEventListener(type, (e) => this.release(e), true);
    doc.addEventListener("scroll", (e) => this.roll(e), true);
    doc.addEventListener("mousedown", (e) => this.echo(e), true);
    doc.defaultView?.addEventListener?.("pagehide", () => this.leave());
  }

  /** The page goes from under the fingers, and nobody tells it that they are lifted: kept by the browser for «Back», it would wait for them with its drawing for ever
   *  (#772). What they had not said is dropped, as when the browser takes a gesture; nothing they threw flies on when the page is back. */
  leave() {
    for (const pointerId of [...this.touches.keys()]) this.release({ type: "pointercancel", pointerId });
    this.thrown = false;
  }

  /** Something scrolled. A page that had no time to say so before the finger came says it now — of what the slider stands in: the command goes to the words of
   *  the row under a finger by itself (`light`). */
  roll({ target, timeStamp }) {
    this.rolled.set(target, timeStamp);
    for (const touch of this.touches.values()) touch.stops ||= touch.thrown && target.contains(touch.range);
  }

  /** When what the slider stands in scrolled last: a part of the page, or the page itself. Another part that flies on, as the row of the steps, is none of its (#772). */
  rolledUnder(range) {
    let last = this.rolled.get(this.doc) ?? -Infinity;
    for (let part = range; part; part = part.parentElement) last = Math.max(last, this.rolled.get(part) ?? -Infinity);
    return last;
  }

  /** The mouse went down. A slider under it takes the keyboard, in the browsers too that give it to none by a press: with it the page waits with its drawing.
   *  A finger is only looked after: until it draws the slider, the keyboard stays where the person had it. */
  press(e) {
    this.pressed = true;
    this.finger = !!e.pointerType && e.pointerType !== "mouse";
    const range = e.target?.closest?.("[data-setting-slide]"), { thrown } = this;
    if (!range) return;
    if (!this.finger) return range.focus({ preventScroll: true });
    const stops = thrown && e.timeStamp - this.rolledUnder(range) < SettingsHands.STILL;
    this.touches.set(e.pointerId, new SlideTouch(range, SettingsHands.boxOf(SettingsHands.rowOf(range)).value, { thrown, stops }, e));
  }

  /** The press is over. A finger lifted from a slider leaves it where it stood last. One the browser took, to scroll the table by it, changes nothing, nor does
   *  one that stopped the table: what it had not said is dropped, and what it had drawn when the browser took it goes back to the word before it. */
  release({ type, pointerId }) {
    const touch = this.touches.get(pointerId), taken = type === "pointercancel";
    this.touches.delete(pointerId);
    this.thrown = taken;
    if (touch?.draws && taken) SettingsHands.write(SettingsHands.rowOf(touch.range), touch.was);
    else if (touch && !touch.draws) {
      if (touch.answers && !taken) this.draw(touch);
      else touch.range.value = touch.range.getAttribute("value");
    }
    this.pressed = false;
    setTimeout(() => this.settle());
  }

  /** After a finger the browser may make up a mouse, for the pages that know no fingers. The finger has said its own by then: that mouse moves no slider. The mouse of a
   *  pen that is still down is no such one: a computer moves the slider under the pen by it (#772). */
  echo(e) { if (this.finger && !this.pressed && e.target?.closest?.("[data-setting-slide]")) e.preventDefault(); }

  // ── the hands beside a box ──────────────────────────────────────────────────────────────────────────

  static rowOf(el) { return el?.closest?.(SettingsHands.ROW) || null; }

  static boxOf(row) { return row?.querySelector(SettingsHands.BOX) || null; }

  /** `word` put into the box of `row`, and heard of as a word typed. */
  static write(row, word) {
    const box = SettingsHands.boxOf(row);
    if (!box) return false;
    box.value = word;
    box.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }

  /** The slider was moved: the box says the point of its scale nearest to it, and the drawing puts it there (settings-paint.js). Under a finger, once that
   *  draws it. */
  slide(range) {
    const word = SettingScale.of(range.dataset.settingSlide).word(range.value), touch = [...this.touches.values()].find((one) => one.range === range);
    if (!touch) return SettingsHands.write(SettingsHands.rowOf(range), word);
    touch.moved(word);
    return touch.draws && this.draw(touch);
  }

  /** What a finger says of a slider, said. The slider has the keyboard from now on, as one under the mouse. */
  draw({ range, word }) {
    range.focus({ preventScroll: true });
    return SettingsHands.write(SettingsHands.rowOf(range), word);
  }

  /** The arrows go from point to point of the scale, from the number the row has now: the browser's own step of a slider knows no points. */
  key(e) {
    const range = e.target?.closest?.("[data-setting-slide]"), by = SettingsHands.KEYS[e.key], end = { Home: -1, End: 1 }[e.key];
    if (!range || !(by || end)) return false;
    e.preventDefault();
    const scale = SettingScale.of(range.dataset.settingSlide), row = SettingsHands.rowOf(range);
    const now = SettingNumber.bare(SettingsHands.boxOf(row)?.value) || scale.word(range.value);
    return SettingsHands.write(row, end ? scale.end(end) : scale.next(now, by));
  }

  /** «−» and «+»: one less or one more than the number of the row; from no value «+» begins at one. A press that shuts its own button leaves the keyboard to
   *  the other one. */
  nudge(button) {
    const row = SettingsHands.rowOf(button), box = SettingsHands.boxOf(row), by = Number(button.dataset.settingNudge);
    const stands = Number(SettingNumber.bare(box?.value)) || 0;
    SettingsHands.write(row, String(Math.max(1, stands + by)));
    const next = row.isConnected && row.querySelector(`[data-setting-nudge="${by}"]`);
    if (next?.disabled) row.querySelector(`[data-setting-nudge="${-by}"]`)?.focus({ preventScroll: true });
  }

  clear(button) {
    const row = SettingsHands.rowOf(button);
    SettingsHands.write(row, "");
    SettingsHands.boxOf(row)?.focus({ preventScroll: true });
  }

  // ── the table: its tabs, its search, what is unfolded ───────────────────────────────────────────────

  click(target) {
    const at = (selector) => target?.closest?.(selector);
    const nudge = at("[data-setting-nudge]"), clear = at("[data-setting-clear]"), slide = at("[data-setting-slide]");
    if (nudge) return this.nudge(nudge);
    if (clear) return this.clear(clear);
    // A press of the mouse where the slider already stands moves nothing, but it is an answer: that number is wanted. A finger has said its own when it was lifted.
    if (slide) return !this.finger && SettingsHands.boxOf(SettingsHands.rowOf(slide))?.value === "" ? this.slide(slide) : null;
    const copy = at("[data-setting-copy]");
    if (copy) return copy.getAttribute("aria-disabled") === "true" ? null : copyText(copy.dataset.settingCopy).then((ok) => toast(t(ok ? "cwCopied" : "cwCopyFailed")));
    const tab = at("[data-setting-tab]"), fold = at("[data-setting-fold]"), show = at("[data-setting-show]"), command = at("[data-setting-command]");
    const table = (tab || fold || show || command) && this.tableOf(target);
    if (!table) return null;
    const { view } = table;
    if (tab) view.pick(tab.dataset.settingTab);
    if (fold) view[fold.dataset.settingFold] = !view[fold.dataset.settingFold];
    if (command) view.command = !view.command;
    if (show) view.offs = true;
    const room = target.closest(SettingsHands.ROOM);
    table.draw();
    if (show) this.show(room, show.dataset.settingShow);
    return true;
  }

  /** A switch named among those that are off: its row, brought in sight under the head of its group, with the keyboard on what it says. */
  show(room, id) {
    const row = [...room.querySelectorAll(SettingsHands.ROW)].find((one) => one.dataset.settingRow === id);
    row?.scrollIntoView?.({ block: "nearest" });
    HeldControl.fieldOf(row)?.focus({ preventScroll: true });
  }

  input(target) {
    if (target?.matches?.("[data-setting-slide]")) return this.slide(target);
    if (!target?.matches?.("[data-setting-find]")) return null;
    const table = this.tableOf(target);
    if (!table) return null;
    table.view.query = target.value;
    table.view.stays = null;
    return table.draw();
  }

  // ── the row under the hand ──────────────────────────────────────────────────────────────────────────

  /** The keyboard came into a row: its number is one word, to be typed over, and the row stays where it is while it is edited. */
  came(target) {
    const row = SettingsHands.rowOf(target);
    this.light(target);
    if (!row) return;
    if (target === SettingsHands.boxOf(row) && row.classList.contains("is-main") && row.dataset.settingType === "number") {
      const bare = SettingNumber.bare(target.value);
      if (bare !== target.value) target.value = bare;
    }
    const table = this.tableOf(row), place = row.closest("[data-setting-place]")?.dataset.settingPlace;
    if (table && place !== "main" && table.view.stays?.id !== row.dataset.settingRow) table.view.stays = { id: row.dataset.settingRow, place };
  }

  /** It left: the number has its thousands apart again, and the row goes where its value has it — once the press that took the keyboard is over, or the
   *  rows would move between the button going down and going up. */
  left(target, to) {
    const row = SettingsHands.rowOf(target);
    if (!row || !row.isConnected) return;
    const box = SettingsHands.boxOf(row);
    if (target === box && row.classList.contains("is-main") && row.dataset.settingType === "number") target.value = SettingNumber.spaced(target.value);
    if (to && row.contains(to)) return;
    const table = this.tableOf(row);
    if (!table) return;
    if (table.view.stays?.id === row.dataset.settingRow) table.view.stays = null;
    this.due = table;
    if (!this.pressed) setTimeout(() => this.settle());
  }

  settle() {
    const { due } = this;
    if (!due || this.pressed) return;
    this.due = null;
    due.draw();
  }

  /** The words of the row under the mouse, else of the one with the keyboard, are lit in the command and brought in sight there. */
  light(target) {
    const room = target?.closest?.(SettingsHands.ROOM) || this.lit?.room;
    if (!room) return;
    const row = SettingsHands.rowOf(target) || SettingsHands.rowOf(this.doc?.activeElement);
    this.lit = { room, id: row && room.contains(row) ? row.dataset.settingRow : "" };
    this.relight();
  }

  relight() {
    if (!this.lit?.room?.isConnected) { this.lit = null; return; }
    const { room, id } = this.lit, line = room.querySelector(".setting-command-words");
    if (!line) return;
    let first = null;
    for (const words of line.querySelectorAll(SettingsHands.WORDS)) {
      const on = id !== "" && words.dataset.settingWords === id;
      words.classList.toggle("is-lit", on);
      if (on) first ??= words;
    }
    SettingsHands.scroll(line, first, !!line.closest(".is-open"));
  }

  /** The command goes to the lit words, a step before them — less of a step where they would not be whole after it —; with none a folded one goes back to its
   *  beginning. */
  static scroll(line, words, open) {
    if (!words) {
      if (!open) line.scrollLeft = 0;
      return;
    }
    const left = words.offsetLeft - line.offsetLeft, top = words.offsetTop - line.offsetTop;
    const spare = line.clientWidth - 20 - words.offsetWidth;
    if (!open) line.scrollLeft = left > spare ? left - Math.max(0, Math.min(60, spare)) : 0;
    else if (top < line.scrollTop || top + words.offsetHeight > line.scrollTop + line.clientHeight) line.scrollTop = top - 28;
  }

  /** The page wrote the table whole (topology-render.js): what is measured and lit is done again. */
  drawn(room) {
    SETTINGS_FIT.measure(room);
    if (this.lit) this.lit.room = room;
    this.relight();
  }
}

export const SETTINGS_HANDS = new SettingsHands();
