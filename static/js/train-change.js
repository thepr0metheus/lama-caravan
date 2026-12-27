// A save belongs to the assembly under the press. The one editor may be showing another by the time the board answers.
import { BuildEdit } from "./build-edit.js";
import { errorWords, t } from "./i18n.js";
import { toast } from "./utils.js";

export class TrainChange {
  static key(host, id, server) {
    return JSON.stringify([host, id, server.engineId, server.ownLine, server.slotConfig, server.slotValues, server.cacheModels]);
  }

  constructor(commit) {
    const { editor } = commit;
    const { key, run, current, proposal, inputs, asked, inspection } = editor;
    // The record the change was made over goes with it: another one saved after `fresh` read the board is not written over (#787).
    this.body = { ...editor.request(editor.draft), cacheModels: inspection.server.cacheModels === true, read: BuildEdit.recorded(inspection.server) };
    this.title = inspection.title || inspection.id;
    this.change = { current, proposal, inputs, asked };
    Object.assign(this, { commit, editor, key, run, visit: editor.visit });
  }

  get here() { return this.editor.visit === this.visit && this.editor.run === this.run; }

  refused(reason) {
    const { editor } = this;
    // A quick return may precede the refusal. Restore immediately unless a newer edit has the panel.
    if (editor.run === this.run && !editor.saving && !editor.mine && !editor.draft && !editor.asked && !editor.dirty.size) {
      this.commit.again(this.change);
    } else this.run.unwritten = this.change;
    const message = typeof reason === "string" ? reason : errorWords(reason);
    (editor.warn || toast)([this.title, message].join(" · "));
  }

  async fresh() {
    const { editor, key, body } = this;
    editor.saving = true;
    editor.draw();
    try {
      await editor.saved();
      if (this.here) return key === editor.key;
      const held = editor.readCell?.(body);
      if (held && TrainChange.key(body.hostId, body.cellId, held) === key) return true;
      this.refused(t("rackChanged"));
    } catch (failure) {
      if (!this.here) this.refused(failure);
      else {
        Object.assign(editor, { saving: false, stale: true, failure });
        editor.draw();
      }
    }
    return false;
  }
}
