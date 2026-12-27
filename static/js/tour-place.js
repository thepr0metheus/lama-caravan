// Where a step of a tour stands (issue #669): what it tells about (`TourTarget`), how that comes into sight and stays there (`TourSight`), and the places
// of its ring and of its card (`TourPlace`). The engine of the tours draws by it (onboarding.js); no app imports, as there: the /hf page takes it too.
import { RoomScroll } from "./room-scroll.js";

// The ring goes so far past what it holds; the card keeps so far from the ring, and so far from the edges of the window.
const RING = 6, GAP = 14, EDGE = 12;

/** What a step tells about: the first element of its anchor that is on screen, or a whole block of a column under its heading. */
export class TourTarget {
  /** @param el  what the step stands on
   *  @param until  a selector of the headings `el` is one of: the step tells about all that stands under it, as far as the next of them on the screen — the
   *    fields of a block are no element of their own (index.html `.tr-block-head`; fold.css gives them their order)
   *  @param end  the step tells about the end of a long block, the buttons under it: that is what comes into sight and what the ring keeps */
  constructor(el, { until = "", end = false } = {}) { Object.assign(this, { el, until, end }); }

  /** What `selector` matches that is on screen. Not every match is: a page draws one of several alike (a panel for each cell, one of them shown), or a
   *  selector list names where each kind of form keeps the same thing (the command of llama.cpp and of the other runners) — the first match hidden
   *  dropped the step on every page (2026-10-27). */
  static shown(selector) {
    return [...(selector ? document.querySelectorAll(selector) : [])].filter((el) => {
      const { width, height } = el.getBoundingClientRect();
      return !el.closest("[hidden]") && (width >= 4 || height >= 4) && getComputedStyle(el).visibility !== "hidden";
    });
  }

  /** The target of a step, null when nothing of it is on screen. */
  static of(step) {
    const [el] = TourTarget.shown(step.anchor);
    return el ? new TourTarget(el, step) : null;
  }

  /** What `room` shows, in the window: its box within its borders and its scroll bars; the whole window, for what scrolls the page. */
  static frame(room) {
    if (room === document.scrollingElement) return { left: 0, top: 0, right: window.innerWidth, bottom: window.innerHeight };
    const box = room.getBoundingClientRect(), left = box.left + room.clientLeft, top = box.top + room.clientTop;
    return { left, top, right: left + room.clientWidth, bottom: top + room.clientHeight };
  }

  /** Its box in the window, with what the rooms around it cut off. */
  box() {
    const { left, top, right, bottom } = this.el.getBoundingClientRect();
    if (!this.until) return { left, top, right, bottom };
    const under = TourTarget.shown(this.until).map((head) => head.getBoundingClientRect().top).filter((next) => next > top);
    // Clear of the next heading by the ring and as much again. Nothing stands under the heading: the heading alone.
    const end = under.length ? Math.min(...under) - 2 * RING : this.column().getBoundingClientRect().bottom;
    return { left, top, right, bottom: Math.max(bottom, end) };
  }

  /** The column its heading stands in: the nearest box around it, for a part laid out by `display: contents` has none. */
  column() {
    let column = this.el.parentElement;
    while (getComputedStyle(column).display === "contents") column = column.parentElement;
    return column;
  }

  /** What cuts it off, the nearest first: every box around it that shows only what is within it, and what scrolls the page. Nothing cuts what is fixed in
   *  the window. */
  rooms() {
    const rooms = [];
    let css = getComputedStyle(this.el), box = this.el;
    while ((box = /absolute|fixed/.test(css.position) ? box.offsetParent : box.parentElement) && box !== document.body) {
      css = getComputedStyle(box);
      if (css.display !== "contents" && css.overflow !== "visible") rooms.push(box);
    }
    return box && document.scrollingElement ? [...rooms, document.scrollingElement] : rooms;
  }

  /** What `rooms` show of it: a line at the edge of the room it is scrolled out of. */
  seen(rooms = this.rooms()) {
    return rooms.map(TourTarget.frame).reduce((box, frame) => {
      const x = (at) => Math.min(Math.max(at, frame.left), frame.right), y = (at) => Math.min(Math.max(at, frame.top), frame.bottom);
      return { left: x(box.left), top: y(box.top), right: x(box.right), bottom: y(box.bottom) };
    }, this.box());
  }

  /** Where `room` stands to show, along one axis, what the rooms within it show of the target (`box`): by the rule of the launch path (RoomScroll.sight).
   *  What is in sight stays; else the room goes as little as it can, and what is longer than the room stands from its beginning — or to its end (`end`).
   *  @param card  the card takes so much of the window's height, and in sight is what is over it — under it, for the end (TourPlace.of `lacks`) */
  sight(room, box, [start, finish, scroll], card = 0) {
    const css = getComputedStyle(room), pad = (side) => parseFloat(css.getPropertyValue(`scroll-padding-${side}`)) || 0, frame = TourTarget.frame(room);
    const view = { top: frame[start] + pad(start), bottom: frame[finish] - pad(finish) };
    if (card) Object.assign(view, this.end ? { top: card } : { bottom: window.innerHeight - card });
    const last = box[finish] - (view.bottom - view.top);
    return RoomScroll.sight(view, { top: this.end ? Math.max(box[start], last) : box[start], bottom: box[finish] }, room[scroll]);
  }

  /** Scrolls `rooms` until it is in sight, the nearest first — clear of `card`, so much of the window's height. */
  bring(rooms, card = 0) {
    rooms.forEach((room, i) => {
      const box = this.seen(rooms.slice(0, i));
      RoomScroll.scroll(room, this.sight(room, box, ["left", "right", "scrollLeft"]), "scrollLeft");
      RoomScroll.scroll(room, this.sight(room, box, ["top", "bottom", "scrollTop"], card), "scrollTop");
    });
  }
}

/** How a step is kept in sight, from look to look. One just shown is brought there smoothly. What the page moved since — an answer came late, the window
 *  changed, the page was laid out anew and other rooms stand around the step — is brought back at once. A room the person scrolled is theirs until the next
 *  step or another window: nothing is moved then, and the ring goes with the target. */
export class TourSight {
  /** The longest a room is on its way, ms: Chrome 159 takes 1.5 s for a smooth scroll of 8000 px and more (measured). */
  static WAY = 1600;

  /** A step was shown. */
  show() {
    this.laid();
    this.smooth = true;
  }

  /** The window changed: where the rooms stand says nothing of the person. */
  laid() { Object.assign(this, { stood: [], comes: 0, theirs: false, smooth: false }); }

  /** Where `rooms` are scrolled to: each with how far across and down. */
  static at(rooms) { return rooms.map((room) => [room, room.scrollLeft, room.scrollTop]); }

  /** What is seen of `target`, with the rooms once they have come to it; null while they are on their way.
   *  @param lacks  (seen) → how much of the window's height the card has no place for beside what is seen (TourPlace.of): the rooms give it */
  look(target, lacks = () => 0) {
    const rooms = target.rooms(), from = TourSight.at(rooms), way = performance.now() < this.comes;
    const same = rooms.length === this.stood.length && rooms.every((room, i) => room === this.stood[i][0]), moved = same && String(from) !== String(this.stood);
    if (moved && way) return null;
    this.comes = 0;
    this.theirs ||= moved;
    if (this.theirs) return target.seen(rooms);
    target.bring(rooms);
    const card = lacks(target.seen(rooms));
    if (card) target.bring(rooms, card);
    const to = TourSight.at(rooms), seen = target.seen(rooms);
    if ((way && !same) || String(to) !== String(from)) {
      // Measured there and put back before anything is drawn: the ring goes at once to where the target will stand, not after it.
      rooms.forEach((room, i) => {
        [, room.scrollLeft, room.scrollTop] = from[i];
        room.scrollTo({ left: to[i][1], top: to[i][2], behavior: this.smooth ? "smooth" : "instant" });
      });
      if (this.smooth) this.comes = performance.now() + TourSight.WAY;
    }
    Object.assign(this, { stood: to, smooth: false });
    return seen;
  }
}

/** Where the ring of a step and its card stand: the ring around what is seen, the card beside the ring and never over it, both in the window. */
export class TourPlace {
  /** @param seen  what is seen of the target (`TourTarget.seen`)  @param card  its width and height  @param window  the window's
   *  @param end  what the step tells about is at the end of the target (TourTarget)
   *  @return `lacks`: the card lies on the very beginning of what is seen — on its end, for `end`; it needs so much of the window's height clear of it */
  static of(seen, [width, height], [w, h], end = false) {
    // Kept 2 px within the window: at its edge (the monitors' tabs), or as tall as a column, it was drawn past it.
    const ring = { left: Math.max(2, seen.left - RING), top: Math.max(2, seen.top - RING), right: Math.min(w - 2, seen.right + RING), bottom: Math.min(h - 2, seen.bottom + RING) };
    const right = w - width - EDGE, foot = h - height - EDGE, within = (at, most) => Math.max(EDGE, Math.min(at, most));
    const x = within((ring.left + ring.right - width) / 2, right), y = within(ring.top + EDGE, foot);
    // Under the ring, over it, to its right, to its left: the first place the card has whole.
    const free = [[x, ring.bottom + GAP], [x, ring.top - GAP - height], [ring.right + GAP, y], [ring.left - GAP - width, y]]
      .find(([left, top]) => left >= EDGE && left <= right && top >= EDGE && top <= foot);
    if (free) return { ring, card: free };
    // None: the target is as large as the window. The ring gives up what the card takes — its foot, else its right —, so long as half of it is left; its
    // beginning, where its heading is, only when that leaves the most (a tongue at the edge of a narrow window), or when the step tells about the end.
    const under = { card: [x, foot], ring: { ...ring, bottom: foot - GAP } }, beside = { card: [right, y], ring: { ...ring, right: right - GAP } };
    const over = { card: [x, EDGE], ring: { ...ring, top: EDGE + height + GAP } };
    const area = ({ ring: r }) => Math.max(0, r.right - r.left) * Math.max(0, r.bottom - r.top), order = end ? [over, beside, under] : [under, beside, over];
    const best = order.slice(0, 2).find((place) => 2 * area(place) >= area({ ring })) || order.reduce((most, place) => (area(place) > area(most) ? place : most));
    const lies = best === order[2] && (end ? foot < seen.bottom : EDGE + height > seen.top);
    return { ...best, lacks: lies ? height + EDGE + GAP + RING : 0 };
  }
}
