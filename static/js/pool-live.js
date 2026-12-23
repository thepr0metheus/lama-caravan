// The parts of Routing that change while a person looks at them (issue #754): a machine's block, a pool's row, the strip below. On the monitor's beat
// each is written over where it stands (in-place.js), and only when it reads otherwise than it was drawn: what stays is the same element, so the
// keyboard keeps its button, a long name goes on under the mouse, and an open list stays open.
//
// A drawing of the whole page makes every element anew, a few times a minute while models change. What would jump then is set right here: a ring goes on
// turning from where it was, because all of them count their turn from one moment, and the keyboard goes back to the button it was on.
import { InPlace } from "./in-place.js";

export class PoolLive {
  constructor() {
    this.drawn = new Map();   // a part's mark (`data-pb-live`) → its markup as the page holds it
  }

  /** The markup of part `id`, put on the page by a drawing of the whole of it. */
  keep(id, html) {
    this.drawn.set(id, html);
    return html;
  }

  /** Writes over the parts that read otherwise now; `parts` — a part's mark → a function that draws it. How many were written. */
  paint(root, parts) {
    let painted = 0;
    for (const el of root.querySelectorAll("[data-pb-live]")) {
      const id = el.dataset.pbLive, html = parts.get(id)?.();
      if (html === undefined || html === this.drawn.get(id)) continue;
      InPlace.write(el, this.keep(id, html));
      painted += 1;
    }
    if (painted) PoolLive.turn(root);
    return painted;
  }

  /** Every ring at one point of its turn, whenever each was drawn. */
  static turn(root) {
    for (const one of root.getAnimations?.({ subtree: true }) || []) if (one.animationName === "pb-mark-turn") one.startTime = 0;
  }

  /** What names the element of `root` the keyboard is on, in this drawing and in the next one; "" — it is on none. */
  static addressOf(el, root) {
    if (!el || el === root || !root?.contains?.(el)) return "";
    const said = (node, names) => names.map((name) => `[${name}="${CSS.escape(node.getAttribute(name))}"]`).join("");
    const block = el.parentElement.closest("[data-t-id]"), own = el.getAttributeNames().filter((name) => name.startsWith("data-") && name !== "data-t-state");
    return own.length ? `${block ? `${said(block, ["data-t", "data-t-id"])} ` : ""}${said(el, own)}` : "";
  }

  /** The keyboard back on the element `address` names, where the drawing left it to nobody. */
  static focus(root, address) {
    const { ownerDocument: doc } = root;
    if (address && (!doc.activeElement || doc.activeElement === doc.body)) root.querySelector(address)?.focus({ preventScroll: true });
  }
}
