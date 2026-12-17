import { LogScroll } from "./log-scroll.js";
import { escapeHtml } from "./utils.js";

/** The bounded log shared by the install card and the two install dialogs. */
export class InstallLogWindow {
  /** The tail size, also the number of contiguous new lines reserved while reading. */
  static SHOWN = 200;
  static READING = 2 * InstallLogWindow.SHOWN;

  constructor() {
    this.reset();
  }

  reset() {
    this.scroll = new LogScroll();
    this.first = null;
    this.kept = [];
    this.below = 0;
  }

  /** true when scrolling to the bottom of the reading window must reveal the current end. */
  remember(viewport) {
    const wasAtEnd = this.scroll.atEnd;
    this.scroll.remember(viewport);
    return !wasAtEnd && this.scroll.atEnd && this.below > 0;
  }

  /** Save only discarded lines in the last window. A scroll can still be pending until the next redraw. */
  keepReading(lines, firstLine, dropped) {
    if (this.first === null || !dropped) return;
    const from = Math.max(this.first - firstLine, 0);
    const to = Math.min(this.first + InstallLogWindow.READING - firstLine, dropped);
    if (from < to) this.kept = this.kept.concat(lines.slice(from, to));
  }

  read({ lines, firstLine }) {
    const { SHOWN, READING } = InstallLogWindow;
    if (this.scroll.atEnd || this.first === null) {
      this.first = firstLine + Math.max(0, lines.length - SHOWN);
      this.kept = [];
    }
    // Leave the old window in place while reading, with one window's worth of room for contiguous new output.
    const end = this.first + (this.scroll.atEnd ? SHOWN : READING) - firstLine;
    this.below = Math.max(0, lines.length - end);
    const shown = lines.slice(Math.max(0, this.first - firstLine), Math.max(0, end));
    return this.kept.concat(shown);
  }

  /** The latest line below a full reading window. Keep it out of the viewport so its replacement cannot move a reader. */
  latestHtml(lines) {
    if (!this.below) return "";
    const gap = this.below > 1 ? "[…]\n" : "";
    return `<pre class="engine-add-log" data-t="engine-install-log-latest">${gap}${escapeHtml(lines.at(-1))}</pre>`;
  }

  dialogHtml(job, attrs) {
    const shown = this.read(job);
    return `<pre class="engine-add-log" ${attrs} aria-live="polite">${escapeHtml(shown.join("\n"))}</pre>`
      + this.latestHtml(job.lines);
  }
}
