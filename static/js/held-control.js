import { PoolLive } from "./pool-live.js";
import { SettingNumber } from "./settings-scale.js";
import { UI_MENUS } from "./ui-menus.js";

// The control of an assembly's settings the keyboard stands on, found again after its part of the page was written anew (#750, #752). The step's own
// drawing (settings-paint.js) and the board's (machine-models.js `patchBuild`, machine-head.js MachinePanes), all through launch-path.js LaunchKeys, write
// markup over the control the person is at: the keyboard would fall to the page, and the next Tab would start from its top.
export class HeldControl {
  /** Where these controls stand: the settings of a build, the engine's fields in them included. */
  static ROOM = "[data-setting-room]";
  /** The place of the bar under them, «Discard» and «Apply» (settings-bar.js). It keeps the keyboard for a button that is gone, or waits for an answer. */
  static BAR = "[data-setting-foot]";
  static ROW = "[data-setting-row]";
  /** A set of a new build, its press first and the menu of what may be done with it (settings-set-tiles.js). */
  static SET = ".set-tile";
  /** What may have the keyboard in them. */
  static CONTROLS = ":is(button, input, a, code)";
  /** The box of a row: its field, or the one its list opens under. */
  static BOX = ".sf-box input, .sf-list .vc-input";

  /** The control that has the keyboard, or null: none of the settings and of their bar. */
  static in(doc) {
    const el = doc?.activeElement, bar = !!el?.closest?.(HeldControl.BAR);
    return bar || el?.closest?.(HeldControl.ROOM) ? new HeldControl(el, bar) : null;
  }

  /** What an attribute of a control says of the moment, and not of the control: its state, the command a press copies. */
  static NOW = new Set(["tState", "settingCopy"]);

  /** The name of a control: its attributes and the row it stands in — a segment of a switch is named by its alias and the word it writes, a press by its
   *  hook, the hand beside a box by what it does there. "" for one that says nothing. */
  static nameOf(el) {
    const own = Object.entries({ ...el.dataset }).map(([name, said]) => [name, HeldControl.NOW.has(name) ? "" : said]).sort();
    return own.length ? JSON.stringify([el.closest?.(HeldControl.ROW)?.dataset?.settingRow ?? "", own]) : "";
  }

  /** What a row is edited by: the word it says among its buttons, else its box. */
  static fieldOf(row) { return row?.querySelector('.sr-field [aria-pressed="true"]') || row?.querySelector(HeldControl.BOX) || null; }

  /** Whether `box` holds what `said` says: the same word, spaces at its edges and between its thousands aside; of a setting that is a number, the same
   *  number — «0.», on the way to «0.5», is 0. */
  static holds(box, said) {
    const typed = SettingNumber.bare(box.value), word = SettingNumber.bare(said), number = box.closest?.(HeldControl.ROW)?.dataset?.settingType === "number";
    return typed === word || (number && typed !== "" && word !== "" && Number(typed) === Number(word));
  }

  constructor(el, bar) {
    this.el = el;
    this.bar = bar;
    this.name = HeldControl.nameOf(el);
    this.row = el.closest?.(HeldControl.ROW)?.dataset?.settingRow ?? "";
    this.set = el.closest?.(HeldControl.SET)?.dataset?.inPlace ?? "";
    this.caret = typeof el.selectionStart === "number" ? [el.selectionStart, el.selectionEnd] : null;
    this.typed = typeof el.value === "string" ? el.value : null;
  }

  /** The control as the drawing has it: itself, or the one named as it is. One that is gone — its press took it away — or may not be pressed leaves the
   *  keyboard near by: a button of the bar to the bar's place, a control of a row to the field of that row, the menu of a set to the set, or to the first
   *  one where it is gone too, any other to the first press of the step. */
  again(doc) {
    const { el, name, row, set, bar } = this, all = (selector) => [...(doc.querySelectorAll?.(selector) || [])];
    if (el.isConnected && !el.disabled) return el;
    const place = bar ? HeldControl.BAR : HeldControl.ROOM;
    const same = (el.id && doc.getElementById?.(el.id)) || (name && all(`${place} ${HeldControl.CONTROLS}`).find((one) => !one.disabled && HeldControl.nameOf(one) === name));
    if (same || bar) return same || doc.querySelector?.(place);
    const at = row ? all(`${place} ${HeldControl.ROW}`).find((one) => one.dataset.settingRow === row) : null;
    const sets = set ? all(`${place} ${HeldControl.SET}`) : [], tile = sets.find((one) => one.dataset.inPlace === set) || sets[0];
    return HeldControl.fieldOf(at) || tile?.querySelector("button") || all(`${place} button`).find((one) => !one.disabled) || null;
  }

  /** The keyboard given back, with the caret — and with the text the hand typed, where the drawing says the same (`holds`): the space typed before the
   *  next word stays in the box, and so does the point before the next digit. A value another hand wrote meanwhile is as it was drawn.
   *  A field filled again where it stands kept the keyboard and lost the caret; one nobody wrote is left alone. False, and nothing done, where nothing
   *  of the settings is left. */
  back(doc) {
    const again = this.again(doc);
    if (!again) return false;
    if (this.typed !== null && again.value !== this.typed && HeldControl.holds(again, this.typed)) again.value = this.typed;
    const kept = again === doc.activeElement;
    if (!kept) again.focus?.({ preventScroll: true });
    if (this.caret && !(kept && again.selectionStart === this.caret[0] && again.selectionEnd === this.caret[1])) again.setSelectionRange?.(this.caret[0], this.caret[1]);
    return true;
  }
}

/** What a hand holds of a page about to be drawn anew, wherever it stands (issue #764): the press the keyboard is on, the «⋯» lists that stand open and the rows a person unfolded. Each is
 *  known by its name in the markup (pool-live.js `addressOf`), so nothing opens in the place of one that is gone. What knows more of itself — a field with its caret, a node of the launch
 *  path — is given back before it (launch-path.js LaunchKeys, machine-head.js MachinePanes), and keeps the keyboard. */
export class HeldPress {
  constructor(root) {
    const named = (selector, of = (el) => el) => [...(root?.querySelectorAll?.(selector) || [])].map((el) => PoolLive.addressOf(of(el), root)).filter(Boolean);
    this.rows = named("details[open]");
    this.lists = named('[role="menu"]:not([hidden])', (list) => list.previousElementSibling);
    this.at = PoolLive.addressOf(root?.ownerDocument?.activeElement, root);
  }

  back(root) {
    for (const at of this.rows) root.querySelector(at)?.setAttribute("open", "");
    for (const at of this.lists) {
      const more = root.querySelector(at), list = more?.nextElementSibling;
      if (list?.hidden) UI_MENUS.show(list, more);
    }
    PoolLive.focus(root, this.at);
  }
}
