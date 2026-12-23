// The build form of the machine's page, made up: what the «Settings» step of a saved build asks of it (remote-cells.js CellForm), and one field for all of its own.
// The pages of the Chrome tests stand on it (test_js_settings_bar_chrome.py, test_js_alias_notes_chrome.py, test_js_settings_step_chrome.py): all that is
// drawn over it is the page's own. Loaded by a page the tests serve, so the modules of static/js are named as the page names them.
import { SettingsRun } from "/static/js/settings-run.js";

export class SavedForm {
  /** `read(key)`: the record of build `key` as the board has it, `{ config, values, engineId }`; `write(key, record)`: what a save leaves of it there; `host`: its
   *  machine. `saves` are the records sent, in order; `slow` is a promise a save waits for, when a case gives one. */
  constructor({ read, write, host = "box" }) {
    Object.assign(this, { recordOf: read, write, key: "", record: null, held: { hostId: host }, heard: {}, saves: [], slow: null, home: "" });
  }

  holds(key) { return !!this.key && this.key === String(key); }
  cellId() { return this.key; }
  runner() { return this.record?.config.RUNNER || ""; }
  engineId() { return this.record?.engineId || ""; }
  /** The engine's own fields are one node: `mount` moves it, as the page does (CellForm.mount), and tells of it at once. */
  hostId() { return this.home; }
  mount(home) {
    const doc = globalThis.document, left = this.home;
    if (!this.node) {
      doc.body.insertAdjacentHTML("beforeend", `<div id="cellEditorHome" hidden><div id="cellEditor"><label>GPU layers <input id="ce-layers" value="all"></label></div></div>`);
      this.node = doc.getElementById("cellEditor");
    }
    const host = doc.getElementById(home);
    if (!host) return false;
    if (this.node.parentElement !== host) host.append(this.node);
    this.home = home;
    if (left !== home) this.say("moved", home, left);
    return true;
  }
  element() { return null; }

  fill(key) {
    const { config, values, engineId } = this.recordOf(String(key));
    Object.assign(this, { key: String(key), record: { config: { ...config }, values: values && { ...values }, engineId } });
    this.say("filled");
    return true;
  }

  read() { return { ...this.record.config }; }
  readAs() { return this.read(); }
  valuesNow() { return this.record.values && { ...this.record.values }; }
  putValues(next) { this.record.values = next && { ...next }; return true; }
  pick(number, engine) { this.record.engineId = number; this.record.config.RUNNER = engine; }

  on(kind, heard) { (this.heard[kind] ||= []).push(heard); }
  say(kind, ...said) { for (const heard of this.heard[kind] || []) heard(...said); }

  /** The controller keeps what is sent, and the page hears its answer, as the real save tells it (remote-cells.js submitRemoteLlamaStart). Its question is a
   *  window, which takes the keyboard from the bar and leaves it to nobody. */
  async save() {
    globalThis.document.activeElement?.blur?.();
    this.say("answered");
    await this.slow;
    const sent = { config: this.read(), values: this.valuesNow(), engineId: this.engineId(), cacheModels: false };
    SettingsRun.saved(this.key, { config: sent.config, values: sent.values, engineId: sent.engineId });
    this.write(this.key, { config: { ...sent.config }, values: sent.values && { ...sent.values }, engineId: sent.engineId });
    this.saves.push(sent);
    this.say("saved", sent, this.key);
    return true;
  }
}
