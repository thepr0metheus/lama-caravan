/** A log reader's position across redraws: null means follow the end, a number is the offset of the lines being read. */
export class LogScroll {
  top = null;
  lastTop = null;

  get atEnd() { return this.top === null; }

  remember(lines) {
    if (!lines?.clientHeight || lines.scrollTop === this.lastTop) return;
    this.lastTop = lines.scrollTop;
    this.top = this.lastTop + lines.clientHeight >= lines.scrollHeight - 4 ? null : this.lastTop;
  }

  restore(lines) {
    if (!lines) return;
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
