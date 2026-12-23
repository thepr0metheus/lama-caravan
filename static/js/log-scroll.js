/** A log reader's position across redraws: null means follow the end, a number is the offset of the lines being read. */
export class LogScroll {
  top = null;
  lastTop = null;
  /** The lines that were put in their place last. */
  lines = null;

  get atEnd() { return this.top === null; }

  remember(lines) {
    if (!lines?.clientHeight || lines.scrollTop === this.lastTop) return;
    this.lastTop = lines.scrollTop;
    this.top = this.lastTop + lines.clientHeight >= lines.scrollHeight - 4 ? null : this.lastTop;
  }

  /** Lines the page has drawn anew stand at their start: they are put where they were read. */
  drawn(lines) { if (lines !== this.lines) this.restore(lines); }

  restore(lines) {
    if (!lines) return;
    this.lines = lines;
    lines.scrollTop = this.top ?? lines.scrollHeight;
    // A redraw's own scroll event can arrive after restore. Only movement from this position changes the reading mode.
    this.lastTop = lines.scrollTop;
  }

  follow(lines, enabled) {
    if (!lines) return;
    this.top = enabled ? null : lines.scrollTop;
    this.restore(lines);
  }
}
