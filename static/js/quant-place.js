// Where the row of bars stands on the page (issue #749; quant-bars.js draws it). A model may have more files than the block has room for, so the
// row scrolls: by its arrows, the wheel, a swipe, the keys. It opens on the file picked, else on the first one from the left that is on the
// machine — also when Hugging Face answers later and the row gets longer. From the person's first move it is theirs: the board writes the block
// again at every change, and what was under the eyes, or under the hand, stays there. The place is held by a bar, not by a number of pixels: the
// files the hub adds stand between the ones already drawn.
//
// A row is held by its scroll alone, and one that is whole in the block, or at its end, has none to give: its bars go to other places, and another
// file comes under the hand. So for half a second a press by hand is taken only where that very file stood before.
import { Slide } from "./step-carry.js";

export class QuantPlace {
  static ROW = "[data-quant-carousel]";
  static VIEW = "[data-quant-viewport]";
  static BAR = "[data-quant-key]";
  static ARROW = "[data-quant-arrow]";
  static LINK = ".launch-quant-fetch";
  static SLOT = ".launch-quant-slot";
  static LINE = ".launch-quant-line";
  /** How far an arrow key turns the row, and how much of what was seen an arrow of the row leaves in sight. */
  static KEY = 160;
  static KEPT = 170;
  /** For so long after a drawing, in ms, a hand is aimed at what stood in the row before it. */
  static SETTLE = 500;
  /** Two lines' words closer than this, from top to top, stand beside one another; the room between them, and between words and the bars. */
  static CLOSE = 15;
  static GAP = 8;

  constructor() {
    this.bound = false;
    // The row on the page: `stage` — the launch it is drawn for —, `view` — its viewport —, `at` — how far this object turned it, or found it turned before
    // the next drawing —, `moved` — whether the person has moved it or pressed in it since it opened, or it was held under their hand —; across the next
    // drawing `held` — the bar that stays in its place — and `places` — what stood where; `before` — the places of the drawings that are gone, each with the
    // time it went. null while no row is drawn: left and shown again, the step opens anew.
    this.row = null;
    // Where the mouse is in the window; null while nobody has moved one, or a finger has the page. The browser's «hover» is not asked: it stays on what was
    // tapped, and is not there yet on a block just written.
    this.mouse = null;
    // Whether the press that goes on now began too early (`early`).
    this.refused = false;
  }

  /** One set of listeners on the document, by the page's entry. */
  bind(doc) {
    if (this.bound || !doc?.addEventListener) return;
    this.bound = true;
    // A redraw alone can fire pointerover beneath a stationary mouse.
    for (const name of ["pointermove", "pointerdown"]) doc.addEventListener(name, (e) => this.pointed(e), true);
    // Before the builder's own: a press draws the block again at once, and that drawing must know the row was touched.
    doc.addEventListener("click", (e) => this.pressed(e), true);
    doc.addEventListener("keydown", (e) => this.keyed(e));
    doc.addEventListener("keyup", (e) => QuantPlace.reached(e));
    doc.addEventListener("wheel", (e) => this.wheeled(e), { passive: false });
    doc.addEventListener("scroll", (e) => this.scrolled(e.target), true);
  }

  /** Where the mouse is now; a press that comes too early begins no carry of a bar (machine-build.js `down`). */
  pointed(e) {
    this.mouse = e.pointerType === "touch" ? null : { x: e.clientX, y: e.clientY };
    if (e.type !== "pointerdown") return;
    this.refused = this.early(e);
    if (this.refused) e.stopPropagation();
  }

  /** Whether a press by hand is on another thing of the row than stood at that point within the last half a second: the hand was aimed at that one. The
   *  time is the press's own: a busy page hears of it later. */
  early(e) {
    const chart = this.row && e.target?.closest?.(QuantPlace.ROW);
    if (!chart) return false;
    // A press can precede the scroll event for the person's turn.
    this.recordTurn(this.row.view);
    const at = (places) => places.find(({ box }) => e.clientX >= box.left && e.clientX < box.right && e.clientY >= box.top && e.clientY < box.bottom)?.name;
    const stands = at(QuantPlace.places(chart));
    return this.row.before.some(({ until, places }) => e.timeStamp - until < QuantPlace.SETTLE && at(places) !== stands);
  }

  /** What of the row is pressed — an arrow, a bar, the link under one —, by its name, and where in the window it stands. The arrows are the first: a bar
   *  scrolled out of the row lies behind one. */
  static places(chart) {
    return [QuantPlace.ARROW, QuantPlace.BAR, QuantPlace.LINK].flatMap((what) => [...chart.querySelectorAll(what)])
      .map((el) => ({ name: el.dataset.quantArrow || el.dataset.quantKey || el.getAttribute("href"), box: el.getBoundingClientRect() }));
  }

  pressed(e) {
    const row = e.target?.closest?.(QuantPlace.ROW);
    // «Clear the pick» stands over the row, and moves it no more than a press in it does.
    if (this.row && (row || e.target?.closest?.("[data-build-empty]"))) this.row.moved = true;
    // A press of the keyboard has no `detail`: it is on the file it is on, wherever that stands now.
    if (e.detail && (this.refused || this.early(e))) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    const line = row && e.target.closest(QuantPlace.LINE);
    if (line) row.ownerDocument.elementsFromPoint(e.clientX, e.clientY).map((el) => el.closest?.(QuantPlace.BAR)).find(Boolean)?.click();
    const arrow = row && e.target.closest(QuantPlace.ARROW), view = arrow && row.querySelector(QuantPlace.VIEW);
    if (view && arrow.getAttribute("aria-disabled") !== "true") QuantPlace.turn(view, Number(arrow.dataset.quantArrow) * Math.max(QuantPlace.KEY, view.clientWidth - QuantPlace.KEPT));
  }

  keyed(e) {
    const view = e.target?.closest?.(QuantPlace.VIEW), way = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!view || !way || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    QuantPlace.turn(view, way * QuantPlace.KEY);
  }

  /** The bar Tab has come to, or the sign under it, stands whole in the row: one that is seen in part is seen enough for the browser. */
  static reached(e) {
    const slot = e.key === "Tab" && e.target?.closest?.(QuantPlace.SLOT), view = slot && slot.closest(QuantPlace.VIEW);
    if (view) QuantPlace.sight(view, slot);
  }

  /** The row turned no further than the whole of `el` comes into sight. */
  static sight(view, el) {
    const room = view.getBoundingClientRect(), box = el.getBoundingClientRect();
    view.scrollLeft += Math.min(0, box.left - room.left) || Math.max(0, box.right - room.right);
  }

  static turn(view, by) {
    view.scrollBy({ left: by, behavior: Slide.reduced() ? "auto" : "smooth" });
  }

  /** The wheel turns the row sideways while it can: over a row that is whole on the page, or at its end, it is the page's. */
  wheeled(e) {
    const view = e.target?.closest?.(QuantPlace.VIEW), room = view ? view.scrollWidth - view.clientWidth : 0;
    if (Math.abs(e.deltaY) <= Math.abs(e.deltaX) || room < 1 || (e.deltaY < 0 ? view.scrollLeft < 1 : view.scrollLeft > room - 1)) return;
    e.preventDefault();
    view.scrollLeft += e.deltaY;
  }

  scrolled(view) {
    if (!view?.matches?.(QuantPlace.VIEW)) return;
    QuantPlace.edges(view.closest(QuantPlace.ROW), view);
    this.recordTurn(view);
  }

  recordTurn(view) {
    if (this.row?.view !== view || Math.abs(view.scrollLeft - this.row.at) <= 1) return;
    this.row.moved = true;
    // Earlier drawings no longer describe what the person turned the row to.
    this.row.before = [];
  }

  /** Before the block is written again: what stands where, and which bar is to stay where it is. The one under the mouse or with the keyboard, else, in a
   *  row the person moved, the one in the middle of what is seen. None: the row opens by its rule. `x` is the point of the window that is held, `part` how
   *  far into the bar it is: the bar may be narrower in the next drawing. */
  hold() {
    const { view, at } = this.row || {};
    if (!view?.isConnected) return;
    // What the row was turned by in this very frame the page has not told yet (`scrolled`).
    const moved = this.row.moved || Math.abs(view.scrollLeft - at) > 1;
    const room = view.getBoundingClientRect(), middle = room.left + room.width / 2, { x, y } = this.mouse || {};
    const bars = [...view.querySelectorAll(QuantPlace.BAR)].map((bar) => ({ bar, box: bar.getBoundingClientRect() }));
    const near = ({ box }) => Math.abs(box.left + box.width / 2 - middle);
    const over = x >= room.left && x < room.right && y >= room.top && y < room.bottom && bars.find(({ box }) => x >= box.left && x < box.right);
    const typed = bars.find(({ bar, box }) => bar.matches(":focus") && box.right > room.left && box.left < room.right);
    const kept = over || typed || (moved && bars.reduce((best, one) => (near(one) < near(best) ? one : best), bars[0]));
    const part = over ? (x - over.box.left) / over.box.width : .5;
    const held = kept ? { key: kept.bar.dataset.quantKey, file: kept.bar.dataset.quantFile, x: kept.box.left + part * kept.box.width, part } : null;
    Object.assign(this.row, { moved, at: view.scrollLeft, held, places: QuantPlace.places(view.closest(QuantPlace.ROW)) });
  }

  /** After the block is written, and when the window changes its size. */
  mounted(doc) {
    const chart = doc?.querySelector?.(QuantPlace.ROW), view = chart?.querySelector(QuantPlace.VIEW);
    if (!view) { this.row = null; return; }
    const stage = chart.dataset.stageKey, was = this.row?.stage === stage ? this.row : null, bars = [...view.querySelectorAll(QuantPlace.BAR)];
    if (!was) this.mouse = null; // A pointer left on the previous step has not touched this row.
    QuantPlace.arrows(chart);
    QuantPlace.room(chart);
    // Written again, or the same row in a window of another size.
    const again = !!was && was.view !== view, now = performance.now(), room = view.getBoundingClientRect();
    // A file fetched since is called by another key, and is the same file.
    const held = again && was.held && (bars.find((bar) => bar.dataset.quantKey === was.held.key) || bars.find((bar) => bar.dataset.quantFile === was.held.file));
    const open = bars.find((bar) => bar.matches('[aria-pressed="true"], [aria-current="true"]')) || bars.find((bar) => bar.matches("[data-quant-whole]"));
    const from = again ? was.at : view.scrollLeft;
    if (open) QuantPlace.put(view, open, { x: room.left + view.clientWidth / 2, part: .5 });
    const opens = view.scrollLeft;
    if (held) QuantPlace.put(view, held, was.held);
    else if (was?.moved) view.scrollLeft = from;
    // Where the bar's point was an arrow stands now: the bar is beside it.
    if (held && (was.held.x < room.left || was.held.x >= room.right)) QuantPlace.sight(view, held);
    // Held elsewhere than it would open, the row is the person's: the next drawing, with the hand gone, does not open it anew.
    const moved = !!was?.moved || (!!held && Math.abs(view.scrollLeft - opens) > 1);
    const before = [...(was?.before || []), ...(again && was.places ? [{ until: now, places: was.places }] : [])].filter(({ until }) => now - until < QuantPlace.SETTLE);
    this.row = { stage, view, at: view.scrollLeft, moved, held: null, places: null, before };
    QuantPlace.edges(chart, view);
    QuantPlace.captions(chart);
  }

  /** The row turned so that the point `part` of the way into `bar` stands at the window's `x`, as far as the row can be turned. */
  static put(view, bar, { x, part }) {
    const box = bar.getBoundingClientRect();
    view.scrollLeft += box.left + part * box.width - x;
  }

  /** The bars are as high as the rest of the step leaves them room (launch-quant.css). The rest is measured as it is drawn: what one language writes in a line
   *  another writes in two. */
  static room(chart) {
    const { firstElementChild: first, lastElementChild: last } = chart.closest("[data-build-stage]");
    const beside = last.getBoundingClientRect().bottom - first.getBoundingClientRect().top - chart.querySelector(".launch-quant-lines").getBoundingClientRect().height;
    chart.style.setProperty("--quant-beside", `${Math.ceil(beside)}px`);
  }

  /** The arrows stand beside a row that is longer than the block, and take no room of one that is not: by the bars' least width, the sheet's. */
  static arrows(chart) {
    const slots = chart.querySelectorAll(".launch-quant-slot");
    const whole = slots.length * parseFloat(getComputedStyle(slots[0]).minWidth) <= chart.clientWidth;
    for (const arrow of chart.querySelectorAll(QuantPlace.ARROW)) arrow.hidden = whole;
  }

  /** An arrow at the row's end is shut, and keeps the keyboard. */
  static edges(chart, view) {
    const room = view.scrollWidth - view.clientWidth;
    for (const arrow of chart.querySelectorAll(QuantPlace.ARROW)) {
      const end = Number(arrow.dataset.quantArrow) < 0 ? view.scrollLeft <= 2 : view.scrollLeft >= room - 2;
      if (end) arrow.setAttribute("aria-disabled", "true"); else arrow.removeAttribute("aria-disabled");
    }
  }

  /** The words of the lines stand at the right where no bar is under them, else at the left; those of two lines close to one another, side by side.
   *  Words there is no room for are not drawn: the line says them in its hover. */
  static captions(chart) {
    const lines = chart.querySelector(".launch-quant-lines"), all = [...lines.querySelectorAll("span")];
    if (!all.length) return;
    const room = lines.getBoundingClientRect(), last = [...chart.querySelectorAll(QuantPlace.BAR)].pop().getBoundingClientRect();
    const words = all.map((el) => ({ el, top: el.getBoundingClientRect().top, wide: el.offsetWidth })).sort((a, b) => a.top - b.top);
    const right = room.right - last.right > Math.max(...words.map(({ wide }) => wide)) + 2 * QuantPlace.GAP;
    let at = 0, before = null;
    for (const one of words) {
      at = before && one.top - before.top < QuantPlace.CLOSE ? at + before.wide + QuantPlace.GAP : 0;
      before = one;
      Object.assign(one.el.style, right ? { right: `${at}px`, left: "auto" } : { left: `${at}px`, right: "auto" });
      one.el.parentElement.classList.toggle("is-bare", at + one.wide > room.width);
    }
  }
}

export const QUANT_PLACE = new QuantPlace();
