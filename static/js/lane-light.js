// Whose memory a machine's page shows lit (machine-head.js): one holder's blocks on every lane and its row in the list keep their look, its line
// between the lanes and its RAM limits (ram-lane-limits.js) are drawn, and the rest step back (ui.css `.is-lighting`). Cut out of the head, which
// may only shrink (#677).

export class LaneLight {
  constructor() {
    // The holder under the pointer, or the one a touch came to, by its cellId; "" is none.
    this.over = "";
    // Where on the screen the pointer was last heard: Chrome says it came to an element that slid under it too.
    this.at = "";
    // Whether the keyboard moved after the pointer: then its holder is lit, for as long as it stands on one.
    this.keys = false;
  }

  /** The holder `el` belongs to, as a block, a line or a row says it; "" for none. */
  static ownerOf(el) {
    return String(el?.closest?.("[data-lane-owner]")?.dataset?.laneOwner || "");
  }

  /** The holder the keyboard stands on. A focus a click left wears no ring of the keys and stands on none. */
  static keyed(el) {
    return el?.matches?.(":focus-visible") ? LaneLight.ownerOf(el) : "";
  }

  /** Whose light it is: of the pointer and the keyboard the one that moved last, else the other. */
  owner(doc) {
    const keyed = LaneLight.keyed(doc?.activeElement);
    return (this.keys && keyed) || this.over || keyed;
  }

  /** Lights that holder on the page in `root`. While something is carried the light stays as it was: the pieces are a plan's. `drawn` — after a
   *  drawing, which writes blocks, rows and lines without the mark: they are marked again in the same turn, so nothing blinks under a pointer
   *  that stands still (#653). */
  show(root, drawn = false) {
    const head = root?.querySelector?.("[data-machine-head]");
    if (!head) return;
    const doc = head.ownerDocument, was = head.dataset.laneLit || "";
    const owner = doc?.documentElement?.classList?.contains?.("machine-dragging") ? was : this.owner(doc);
    if (owner === was && !(drawn && owner)) return;
    const held = [...(head.querySelectorAll?.("[data-lane-owner]") || [])];
    // A holder that left the page lights nothing, and nothing steps back for it.
    const lit = held.some((el) => el.dataset.laneOwner === owner) ? owner : "";
    head.dataset.laneLit = lit;
    head.classList?.toggle?.("is-lighting", !!lit);
    for (const el of held) el.classList?.toggle?.("is-lit", !!lit && el.dataset.laneOwner === lit);
  }

  /** What turns the light: the pointer, the keyboard, and a touch, which has no hover: it lights the holder it came to, and one that came to none
   *  lets go. Rows that slide under a pointer that stands still, as the list does under the keys, take nothing from the keyboard. */
  bind(doc) {
    const point = (e, over = LaneLight.ownerOf(e.target)) => {
      const at = `${e.screenX},${e.screenY}`;
      if (at !== this.at) this.keys = false;
      Object.assign(this, { at, over });
      this.show(doc);
    };
    doc.addEventListener("mouseover", (e) => point(e));
    doc.addEventListener("mousemove", (e) => { if (this.keys) point(e); });
    doc.addEventListener("mouseout", (e) => { if (!e.relatedTarget) point(e, ""); });
    doc.addEventListener("pointerdown", (e) => { if (e.pointerType !== "mouse") point(e); }, true);
    doc.addEventListener("focusin", (e) => { this.keys ||= !!LaneLight.keyed(e.target); this.show(doc); });
    doc.addEventListener("focusout", () => this.show(doc));
  }
}

export const LANE_LIGHT = new LaneLight();
