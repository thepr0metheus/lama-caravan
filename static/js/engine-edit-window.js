// The window «Engine Strata» on /engines (issue #760): the engine's name, its icon and the owner's note on it, which every page shows under the mouse. One entry of
// the catalogue is written for all the engine's versions (engine-entry.js); an engine the catalogue has no entry of gets one. The fields stay the very elements a
// person types in: while the write is on its way they are shut, and a refusal is said over them.
import { AliasWindow } from "./alias-window.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIconField } from "./engine-icon-field.js";
import { EngineNote } from "./engine-note.js";
import { errorWords, lang, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button } from "./ui-parts.js";
import { escapeHtml, toast } from "./utils.js";

export class EngineEditWindow {
  /** `save`: writes what the person changed of the entry; it throws the refusal. */
  constructor({ doc, save }) {
    this.win = new AliasWindow(doc);
    this.save = save;
  }

  /** `engine`: its row of the catalogue. */
  open(engine) {
    this.icon = new EngineIconField();
    this.id = engine.id;
    const name = EngineGroups.label(engine), field = (key, input) => `<label><span>${escapeHtml(t(key))}</span>${input}</label>`;
    this.win.open({ title: IsolatedWords.text("engineEditTitle", { engine: name }), hook: "engine-edit", closeHook: "engine-edit-close", cls: "engine-id-window engine-edit-window",
      body: `<div data-engine-edit-refusal></div><fieldset data-engine-edit-fields>${field("engineGroupName", `<input name="name" maxlength="80" value="${escapeHtml(name)}" data-t="engine-edit-name">`)}${this.icon.html(engine, { address: true })}`
        // Until the owner writes a note, the pages say what the engine says of itself: the empty field shows it.
        + `${field("engineNoteTitle", `<textarea name="note" rows="9" maxlength="1000" dir="auto" placeholder="${escapeHtml(EngineNote.ownWords(engine, t, lang) || "")}" data-t="engine-edit-note">${escapeHtml(engine.note || "")}</textarea>`)}</fieldset>`
        + `<p class="engine-id-note" dir="auto">${escapeHtml(t("engineNoteHint"))}</p>`,
      foot: new Button({ kind: "quiet", text: t("cancel"), attrs: 'dir="auto" data-win-close' }).html() + new Button({ kind: "main", text: t("save"), attrs: 'dir="auto" data-engine-edit-save data-t="engine-edit-save"' }).html(),
      click: (target) => { if (target.closest("[data-engine-edit-save]")) void this.write(); }, change: (target) => this.typed(target), input: (target) => this.typed(target) });
    this.opened = this.texts;
  }

  get name() { return this.win.find('[name="name"]').value.trim(); }

  /** What the two fields of text say. */
  get texts() { return { name: this.name, note: this.win.find('[name="note"]').value.trim() }; }

  /** Those of them the person changed. The other one may have been written in another window since this one was opened, and is not sent back over that (#772). */
  get changed() { return Object.fromEntries(Object.entries(this.texts).filter(([field, text]) => text !== this.opened[field])); }

  /** An engine has a name: a blank one is not written. */
  typed(target) {
    if (!this.icon.input(target)) this.win.find("[data-engine-edit-save]").disabled = !this.name;
  }

  async write() {
    const { dialog } = this.win, fields = this.win.find("[data-engine-edit-fields]"), save = this.win.find("[data-engine-edit-save]");
    const said = { id: this.id, ...this.changed }, shut = (busy) => { fields.disabled = busy; save.disabled = busy; };
    shut(true);
    let refusal = "";
    try { await this.save({ ...said, ...await this.icon.payload() }); } catch (error) { refusal = errorWords(error); }
    // The person may have shut the window meanwhile, and opened another one.
    if (this.win.dialog !== dialog) { if (refusal) toast(refusal); return; }
    if (!refusal) { this.win.close(); return; }
    shut(false); save.focus();
    this.win.find("[data-engine-edit-refusal]").innerHTML = `<p class="alias-refusal" role="alert" dir="auto" data-t="engine-edit-refusal">${escapeHtml(refusal)}</p>`;
  }
}
