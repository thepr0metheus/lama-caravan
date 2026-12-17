// The parts' strips (ui-parts.js Strip, ui.css .ui-strip) take the mouse wheel here, for every screen at once (issue #115): one listener on the
// document, bound once by the page's entry. A strip scrolls only sideways, and a mouse with no tilt wheel could not reach what lies past its
// edge: a turn up or down over a strip that holds more than it shows moves it sideways instead.
//
// The wheel listener is the strip's own, given the first time the pointer comes onto it. One on the document that may cancel a scroll would
// make the browser wait for the page's script before it scrolled anything at all; `mouseover` waits for nothing. A strip is written anew with
// every drawing of its page, and the new element is met the same way.
//
// The cell editor's tab bar turns the wheel with a handler of its own (form.js), older than this class: it keeps the wheel at the bar's ends.

export class UiStrips {
  static STRIP = "[data-ui-strip]";
  /** The pixels of a line, for a wheel that counts its turn in lines (`deltaMode` 1); a turn counted in pages moves the strip by its width. */
  static LINE = 16;

  constructor(doc) {
    this.doc = doc;
    this.bound = false;
    // The strips that hold a wheel listener already: an element of a past drawing leaves with its drawing, and is let go with it.
    this.met = new WeakSet();
  }

  bind() {
    if (this.bound || !this.doc?.addEventListener) return;
    this.bound = true;
    this.doc.addEventListener("mouseover", (e) => this.reach(e.target));
  }

  /** The strip the pointer came onto takes the wheel, once an element. Says which strip took it now, or null. */
  reach(target) {
    const strip = target?.closest?.(UiStrips.STRIP);
    if (!strip?.addEventListener || this.met.has(strip)) return null;
    this.met.add(strip);
    strip.addEventListener("wheel", (e) => UiStrips.turn(e, strip), { passive: false });
    return strip;
  }

  /** Where a turn of the wheel leaves a strip scrolled `left` of `room` (the most it scrolls), `width` wide: a turn up or down moves it by what
   *  the turn says in pixels, lines or pages. Null when the turn is not the strip's: a sideways turn (the browser scrolls that one itself), a
   *  strip whose parts all fit, and a strip at its end that way — the turn is the page's then. A strip that kept every turn would stop the
   *  page the moment it came under the pointer: the list of models' head comes down under it while the list is scrolled back up. Within a
   *  pixel of its end is its end: a strip laid out in fractions of a pixel stops half a pixel short of the room its whole widths say. */
  static slide({ deltaX = 0, deltaY = 0, deltaMode = 0 } = {}, { left = 0, room = 0, width = 0 } = {}) {
    if (!(Math.abs(deltaY) > Math.abs(deltaX)) || !(room >= 1)) return null;
    const step = deltaY * (deltaMode === 1 ? UiStrips.LINE : deltaMode === 2 ? width : 1);
    if (!step || (step > 0 ? left >= room - 1 : left < 1)) return null;
    return Math.max(0, Math.min(room, left + step));
  }

  /** A turn of the wheel over a strip: moved sideways and kept from the page while `slide` says it is the strip's. Says whether it was. */
  static turn(event, strip) {
    const width = Number(strip?.clientWidth) || 0;
    const to = UiStrips.slide(event, { left: Number(strip?.scrollLeft) || 0, room: (Number(strip?.scrollWidth) || 0) - width, width });
    if (to === null) return false;
    event.preventDefault?.();
    strip.scrollLeft = to;
    return true;
  }
}

export const UI_STRIPS = new UiStrips(globalThis.document);
