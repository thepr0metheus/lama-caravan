// The words of a step of the launch path that stay on one line however long they are (issue #747; the owner, 2026-12-22, of the model's name:
// «еще не нравится что если название модели длинное - то оно в несколько строк», and of the two ways shown: «Многоточие»), the models' names on
// Routing (issue #754) and the name of a set of settings on its tile and in the row of facts over them (issue #752, settings-set-tiles.js,
// launch-settings-step.js). At rest words that do not fit end with «…»; while a person points at the step or the row — the mouse over it, Tab on
// it, a finger's tap — they travel to their last letter, stand there and come back. The stylesheet moves them (path-line.css `.launch-path-line`)
// and holds them still where less motion is asked for; what only the page knows is measured here: how far they have to go and how long that takes.
// It is measured when the hand comes, not at every drawing of the page. A step takes this by `line` in LaunchPath.NODES.
import { escapeHtml } from "./utils.js";

export class PathLine {
  static LINE = ".launch-path-line";
  /** What a person points at: a step of the path, a set of settings; on Routing the row the name stands in. */
  static NODE = ":is(.launch-path-node, .set-tile-press, .set-fact, .pb-model, .pb-row, .pb-direct-row, .pb-dock-step)";
  /** Pixels a second, and the seconds the words stand at their first and at their last letter before they turn. */
  static PACE = 50;
  static STANDS = { first: .3, last: .8 };

  static html(words) {
    return `<strong class="launch-path-line"><span>${escapeHtml(words)}</span></strong>`;
  }

  /** The words the hand is on, when they set out, and the words a finger tapped. */
  line = null;
  began = 0;
  tapped = null;

  bind(doc) {
    const lineOf = (e) => e.target.closest?.(PathLine.NODE)?.querySelector(PathLine.LINE) || null;
    for (const type of ["pointerover", "focusin"]) doc.addEventListener(type, (e) => this.met(lineOf(e)));
    // A step written again under the hand loses the keyboard while it is written: only a line still on the page was left.
    for (const type of ["pointerout", "focusout"]) doc.addEventListener(type, () => queueMicrotask(() => this.left()));
    doc.addEventListener("pointerdown", (e) => this.tap(e.pointerType === "touch" ? lineOf(e) : null));
    doc.addEventListener("pointercancel", () => this.tap(null));   // a finger that scrolls the path points at nothing
  }

  /** The hand came to a step. The page writes the path again with every report of a model that starts, and with the press that shows the step's
   *  block: the same words, written again under the hand, go on from where they were. */
  met(line) {
    if (line === this.line) return;
    const again = !!this.line && !this.line.isConnected && this.line.textContent === line?.textContent;
    if (!line && this.line?.isConnected) return;
    if (this.tapped === this.line) this.tap(again ? line : null);
    this.line = line;
    if (!line) return;
    if (!again) this.began = performance.now();
    this.measure(line);
  }

  left() {
    if (this.line?.isConnected && this.line !== this.tapped && !this.line.closest(PathLine.NODE).matches(":hover, :focus-visible, :has(:focus-visible)")) this.line = null;
  }

  /** Nothing hovers after a finger: the step it tapped is the one pointed at until it taps somewhere else. */
  tap(line) {
    this.tapped?.classList.remove("is-tapped");
    this.tapped = line;
    line?.classList.add("is-tapped");
  }

  measure(line) {
    const words = line.ownerDocument.createRange();
    words.selectNodeContents(line);
    const way = words.getBoundingClientRect().width - line.getBoundingClientRect().width;
    line.classList.toggle("is-long", way > 0);
    // One way of the two: half of each stand and the road between them. The way back is the same one, turned.
    const { first, last } = PathLine.STANDS, time = first / 2 + way / PathLine.PACE + last / 2;
    const at = (seconds) => `${(100 * seconds / time).toFixed(2)}%`;
    line.style.setProperty("--line-way", `${-way}px`);
    line.style.setProperty("--line-time", `${time}s`);
    line.style.setProperty("--line-pace", `linear(0, 0 ${at(first / 2)}, 1 ${at(time - last / 2)}, 1)`);
    line.style.setProperty("--line-from", `${(this.began - performance.now()) / 1000}s`);
  }
}

export const PATH_LINE = new PathLine();
