import { HeldControl } from "./held-control.js";
import { InPlace } from "./in-place.js";
import { LaunchKeys } from "./launch-path.js";
import { SETTINGS_FIT } from "./settings-fit.js";
import { SettingNumber } from "./settings-scale.js";
import { ValueCombo } from "./value-combo.js";

// The «Settings» step written over itself (issue #752). It is drawn anew after every press, every answer and every word typed, and the person is in the
// middle of it: a hand on a slider, a caret in a field, a list opened, the rows scrolled. So the new markup is laid over the old elements (in-place.js),
// the boxes are told their values — a box somebody typed in does not follow its markup any more —, and the rows stay at the height they were seen at.
export class SettingsPaint {
  static ROOM = HeldControl.ROOM;
  static LIST = "[data-setting-list]";
  static ROW = HeldControl.ROW;
  static KEPT = "[data-in-place-kept]";

  /** What scrolls the rows: their table alone, or, on a stage too small for that, the whole step (settings-step.css). */
  static scroller(room) {
    return room.scrollHeight > room.clientHeight + 1 ? room : room.querySelector(SettingsPaint.LIST);
  }

  /** Writes `html` over `el`: the step, or the stage it stands in. The keyboard stays where it was, and where its control is gone, near by (launch-path.js). */
  static write(doc, el, html) {
    const room = el.matches(SettingsPaint.ROOM) ? el : el.querySelector(SettingsPaint.ROOM), keys = LaunchKeys.held(doc), at = SettingsPaint.anchors(doc, room);
    InPlace.write(el, html);
    SettingsPaint.drawn(doc, room);
    SettingsPaint.back(room, at);
    LaunchKeys.resume(doc, keys);
  }

  /** The board draws the stage again, `html`, with the settings on it before and after (machine-models.js `patchBuild`): written in place. False, and nothing
   *  written, for any other stage. */
  static over(doc, stage, html) {
    if (!stage.querySelector?.(SettingsPaint.ROOM) || !html.includes(" data-setting-room ")) return false;
    SettingsPaint.write(doc, stage, html);
    return true;
  }

  /** What only the page can do of a drawing: the values of the boxes, the width of the buttons, the list that is open. The boxes of a part another hand
   *  fills — the engine's own fields — say what that hand wrote into them, and no markup does. */
  static drawn(doc, room) {
    for (const box of room.querySelectorAll("input")) if (!box.closest(SettingsPaint.KEPT)) SettingsPaint.tell(doc, box);
    SETTINGS_FIT.measure(room);
    ValueCombo.sync(doc);
  }

  /** The box says what its markup says. The one the caret is in is left alone while it holds the same (`HeldControl.holds`): what is typed there is the
   *  person's own writing of it. */
  static tell(doc, box) {
    const said = box.getAttribute("value") ?? "";
    if (box === doc.activeElement && box.type !== "range") {
      if (!HeldControl.holds(box, said)) box.value = SettingNumber.bare(said);
    } else if (box.value !== said) box.value = said;
  }

  /** The rows seen, each with its height in the room and its group, the one under the hand first: the first of them that stays in its group is held at its
   *  height. */
  static anchors(doc, room) {
    const scroller = SettingsPaint.scroller(room);
    if (!scroller?.getBoundingClientRect) return [];
    const { top, bottom } = scroller.getBoundingClientRect(), hand = doc.activeElement?.closest?.(SettingsPaint.ROW);
    const seen = [...room.querySelectorAll(SettingsPaint.ROW)].map((row) => ({ id: row.dataset.settingRow, place: SettingsPaint.place(row), box: row.getBoundingClientRect(), hand: row === hand }))
      .filter(({ box }) => box.height > 0 && box.bottom > top && box.top < bottom);
    return seen.sort((a, b) => b.hand - a.hand).map(({ id, place, box }) => ({ id, place, top: box.top - top }));
  }

  static place(row) { return row.closest("[data-setting-place]")?.dataset.settingPlace || ""; }

  static back(room, anchors) {
    if (!anchors.length) return;
    const scroller = SettingsPaint.scroller(room), rows = new Map([...room.querySelectorAll(SettingsPaint.ROW)].map((row) => [row.dataset.settingRow, row]));
    const kept = anchors.find(({ id, place }) => rows.has(id) && SettingsPaint.place(rows.get(id)) === place && rows.get(id).getBoundingClientRect().height > 0);
    if (!kept) return;
    const moved = rows.get(kept.id).getBoundingClientRect().top - scroller.getBoundingClientRect().top - kept.top;
    if (Math.abs(moved) >= 1) scroller.scrollTop += moved;
  }

  /** Brings `part` of the step, by its name in place, to the top of what scrolls, as far as it goes: a press elsewhere has asked for it. */
  static seek(room, part) {
    const el = room.querySelector(`[data-in-place="${part}"]`), scroller = SettingsPaint.scroller(room);
    if (el?.getBoundingClientRect && scroller) scroller.scrollTop += el.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
  }
}
