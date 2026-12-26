// How a room that scrolls brings a row of it into sight: one rule for the path of the launch block and the page around it (machine-build.js, issue #133),
// for the list of models (machine-models.js) and for the texts of a model (main.js). Cut out of machine-build.js in issue #676.
export class RoomScroll {
  /** Where a room scrolled to `top` stands to hold `box` in sight (`room` and `box` are rects in the viewport), read top-down: where it is
   *  when the box is in sight; else as low as it holds the box, so as many of the nodes before it as fit stay above it (the room at its top
   *  when the box fits there), never with the nodes before it scrolled away above it. A rule of numbers alone: `bring` and the path's
   *  `reveal` (machine-build.js) scroll by it. */
  static sight(room, box, top) {
    if (box.top >= room.top && box.bottom <= room.bottom) return top;
    // A point of the viewport is this far down the room's content.
    const at = top - room.top;
    return Math.max(0, Math.min(box.top + at, box.bottom + at - (room.bottom - room.top)));
  }

  /** The room `nodes` scrolled to `position`, unless it stands there already. True when it scrolled. */
  static scroll(nodes, position, axis = "scrollTop") {
    if (Math.abs(position - nodes[axis]) < 1) return false;
    nodes[axis] = position;
    return true;
  }

  /** The box of a node of the path, null for none. The power's node is a press beside its switch in one row: the row is what is in sight, whole. */
  static boxOf(node) {
    return (node?.closest?.(".launch-path-switch") || node)?.getBoundingClientRect?.() || null;
  }

  /** `node` in sight within the scroll of `nodes` (`sight`) — that room alone: the path's, so the page does not move, or the page's own (`show`).
   *  True when it scrolled. */
  static bring(nodes, node, heading = null) {
    const frame = nodes?.getBoundingClientRect?.();
    const box = RoomScroll.boxOf(node);
    if (!frame || !box) return false;
    const top = Math.max(frame.top, heading?.getBoundingClientRect?.().bottom ?? frame.top);
    return RoomScroll.scroll(nodes, RoomScroll.sight({ top, bottom: frame.bottom }, box, Number(nodes.scrollTop) || 0));
  }

  /** Where `page` stands to hold the path whole, from its first node to its last (`sight`): so far as `path`, the room its nodes stand in, shows them —
   *  what that room cuts off it scrolls by itself. null where there is no path, or the page's window is lower than all of it. */
  static pathTop(page, path) {
    const steps = path?.querySelectorAll?.("[data-build-step]") || [], [first, last] = [steps[0], steps[steps.length - 1]].map(RoomScroll.boxOf);
    const room = page?.getBoundingClientRect?.();
    if (!room || !first || last.bottom - first.top > room.bottom - room.top) return null;
    const own = path.getBoundingClientRect();
    return RoomScroll.sight(room, { top: Math.max(first.top, own.top), bottom: Math.min(last.bottom, own.bottom) }, page.scrollTop);
  }

  /** Two nodes of the path in sight within its own room, `nodes` (machine-build.js `reveal`): `waits` so far as `shown` stays in sight beside it,
   *  `shown` in any case; either may be none. True when it scrolled. */
  static bringBoth(nodes, shown, waits) {
    // Project the horizontal phone strip onto the same axis as the vertical path.
    const strip = nodes?.scrollWidth > nodes?.clientWidth;
    const along = (box) => strip && box ? { top: box.left, bottom: box.right } : box;
    const room = along(nodes?.getBoundingClientRect?.());
    if (!room) return false;
    const [shownBox, waitsBox] = [shown, waits].map((node) => along(RoomScroll.boxOf(node)));
    const now = strip ? nodes.scrollLeft : nodes.scrollTop;
    // A box as it would stand with the room scrolled to `top`.
    const at = (box, top) => ({ top: box.top - (top - now), bottom: box.bottom - (top - now) });
    let top = now;
    if (waitsBox) {
      const there = RoomScroll.sight(room, waitsBox, now);
      if (!shownBox || RoomScroll.sight(room, at(shownBox, there), there) === there) top = there;
    }
    if (shownBox) top = RoomScroll.sight(room, at(shownBox, top), top);
    return RoomScroll.scroll(nodes, top, strip ? "scrollLeft" : "scrollTop");
  }
}

/** The path of the launch block in the page's window (issue #676). What a person opens is brought there whole (`bring`), and a path that stood there
 *  whole stands so after every drawing (`keep`): the words over its nodes take two or three lines more when a model stops, loads or fell, and in a
 *  laptop's window the «Power» those words ask for went under the edge. A page the person scrolled some of the path out of is theirs, whatever comes,
 *  until they scroll it all back or open something. There is one path on a page, and one of this. */
export class PathSight {
  /** @param page () → what scrolls the page; @param path () → the room the path's nodes stand in; none of either, nothing is scrolled
   *  @param before (scroll) → runs `scroll`, which says whether the page moved, and puts back what goes before the path (cell-chat-page.js `through`) */
  constructor({ page, path, before = (scroll) => scroll() }) {
    Object.assign(this, { page, path, before });
    this.whole = false;   // whether the path stood whole in the window when it was looked at last
    this.left = false;    // whether that is the person's doing: they scrolled some of it out
    this.at = 0;          // where the page stood then: a scroll that leaves it there is a drawing's, which writes the page and its scroll anew
  }

  scroll() {
    const page = this.page(), top = RoomScroll.pathTop(page, this.path());
    return top !== null && RoomScroll.scroll(page, top);
  }

  look() {
    const page = this.page(), top = RoomScroll.pathTop(page, this.path());
    this.at = Number(page?.scrollTop) || 0;
    this.whole = top !== null && Math.abs(top - this.at) < 1;
  }

  /** The person opened something: its path whole in the window, wherever they had scrolled the one before. */
  bring() {
    this.left = false;
    this.scroll();
    this.look();
  }

  /** The page was drawn, or a part of it: the path that stood whole stands whole. Not `opened` — the empty path of nothing — moves no page: the map over
   *  it grew, and its lanes went from under the hand that had come for them. */
  keep(opened) {
    if (opened && this.whole && !this.left) this.before(() => this.scroll());
    this.look();
  }

  /** Something was scrolled, or (`resized`) the window has another size: what the person sees of the path now is what they chose to see. */
  scrolled(resized = false) {
    if (!resized && Math.abs((Number(this.page()?.scrollTop) || 0) - this.at) < 1) return;
    this.look();
    this.left = !this.whole;
  }
}
