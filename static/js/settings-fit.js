// The variants of a list in «Главное» stand as buttons where their column has room for the row of them, and as a list where it has not (issue #752: on
// the first mock-up the row lay over the explanation). The words are of six languages and the fonts are the page's, so nobody knows the width but the
// page: both are drawn, and one of them is put away. It is measured in the same task the table was drawn in, so nothing is seen to change; what was
// found is kept for the next drawing, and measured again when the list itself gets another width.
//
// The room is measured too. In a low block, and on a phone, the step scrolls whole: a table of two rows between its parts is no table. The stylesheet cannot
// ask for that by the block's height: the page weighs the block by its floor first (launch-path.css `--stage-height`, 274 px), so the rules of a low block held
// for a moment of every layout of a high one, its boxes were made anew, and a slider lost the hand that drew it after one step.
export class SettingsFit {
  static EITHER = "[data-setting-either]";
  static LIST = "[data-setting-list]";
  /** The blocks where the step scrolls whole, px: to this height, to this width, and a small one of both. */
  static LOW = 360;
  static NARROW = 560;
  static SMALL = [860, 487];

  static whole(wide, high) {
    return high <= SettingsFit.LOW || wide <= SettingsFit.NARROW || (wide <= SettingsFit.SMALL[0] && high <= SettingsFit.SMALL[1]);
  }

  constructor(observer = globalThis.ResizeObserver) {
    /** The settings whose variants stood as a list when they were last measured. */
    this.lists = new Set();
    /** The step scrolled whole when its block was last measured. */
    this.whole = false;
    this.watched = null;
    this.watcher = observer ? new observer(() => this.measure(this.watched)) : null;
  }

  /** The class of the step's room: what was measured last is said by the next drawing at once. */
  get roomClass() { return `settings-room${this.whole ? " is-whole" : ""}`; }

  /** Measures `room` and what it holds, and goes on with it when its block or its list gets another size. */
  measure(room) {
    if (!room?.querySelectorAll) return;
    const stage = room.parentElement;
    if (stage?.clientWidth && stage.clientHeight) {
      this.whole = SettingsFit.whole(stage.clientWidth, stage.clientHeight);
      room.classList?.toggle("is-whole", this.whole);
    }
    for (const either of room.querySelectorAll(SettingsFit.EITHER)) {
      const row = either.querySelector(".ui-seg"), width = either.parentElement?.clientWidth || 0;
      if (!width || !row?.offsetWidth) continue;   // the table is not in sight: what was found stands
      const list = row.offsetWidth > width;
      either.classList.toggle("is-list", list);
      if (list) this.lists.add(either.dataset.settingEither);
      else this.lists.delete(either.dataset.settingEither);
    }
    const list = room.querySelector(SettingsFit.LIST);
    if (!this.watcher || !list || (this.watched === room && this.list === list)) return;
    this.watcher.disconnect();
    this.watched = room;
    this.list = list;
    this.watcher.observe(list);
    if (stage) this.watcher.observe(stage);
  }
}

export const SETTINGS_FIT = new SettingsFit();
