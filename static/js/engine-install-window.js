// The window «Поставить движок» of /engines (#714, the owner's word of 2026-12-20): which machine, which project on GitHub, and the words a
// person copies to an agent — nothing more. The caravan installs nothing here and asks GitHub nothing: the agent reads the project and
// installs the engine so the caravan can start it. The words are the controller's (POST /api/engine-ids/install-brief), built from the
// program's own facts; the window only asks for them with the two fields. A link that names no project is answered with no words, and the
// window says under the field what a link must be; the controller does not say the link back.
import { AliasRefusal } from "./alias-refusal.js";
import { AliasWindow } from "./alias-window.js";
import { t } from "./i18n.js";
import { Button } from "./ui-parts.js";
import { copyText, escapeHtml } from "./utils.js";

export class EngineInstallWindow {
  static PATH = "/api/engine-ids/install-brief";

  /** `call`: the page's api; `machines`: the machines with a scout as the page read them (EngineInstalled.machines: `{hostId, name, cells}`);
   *  `copy`: puts the words on the clipboard and answers whether they landed. */
  constructor({ doc, call, machines = () => [], copy = copyText }) {
    Object.assign(this, { doc, call, machines, copyWords: copy });
    this.win = new AliasWindow(doc);
    this.token = 0;
    this.reset();
  }

  reset() {
    this.hostId = ""; this.link = ""; this.text = ""; this.fits = true; this.error = null; this.copied = ""; this.asking = false;
  }

  get isOpen() { return this.win.isOpen; }

  close() { this.win.close(); }

  /** The machines an engine is installed on for the caravan: those whose scout runs assemblies (a Mac's reports alone). */
  choices() { return (this.machines() || []).filter((machine) => machine.cells !== false); }

  open() {
    this.reset();
    this.token++;
    this.hostId = this.choices()[0]?.hostId || "";
    this.win.open({ title: t("engineInstallTitle"), hook: "engine-install", closeHook: "engine-install-close", cls: "engine-id-window engine-install-window",
      body: this.bodyHtml(), foot: this.footHtml(),
      click: (target) => this.clicked(target), change: (target) => this.changed(target), input: (target) => this.typed(target) });
  }

  typed(target) {
    if (target?.dataset?.engineInstallField !== "link") return undefined;
    this.link = String(target.value || "");
    return this.read();
  }

  changed(target) {
    if (target?.dataset?.engineInstallField !== "machine") return undefined;
    this.hostId = String(target.value || "");
    return this.read();
  }

  clicked(target) {
    return target.closest?.('[data-engine-install-act="copy"]') ? this.copy() : undefined;
  }

  /** The words for the machine and the link as they stand now. The words of the fields before go at once, with their «Скопировано»: until
   *  the answer comes there is nothing to copy, so an agent never gets the words of another machine or project (review I1 of !1205). An
   *  empty link asks nothing; only the last question asked is answered, so an older answer never takes the place of a newer. */
  async read() {
    const mine = ++this.token;
    this.text = ""; this.copied = ""; this.error = null;
    if (!this.link.trim() || !this.hostId) {
      this.fits = true; this.asking = false;
      return this.repaint();
    }
    this.asking = true;
    this.repaint();
    try {
      const answer = await this.call(EngineInstallWindow.PATH, { method: "POST", body: { hostId: this.hostId, link: this.link } });
      if (mine !== this.token) return undefined;
      this.fits = answer?.linkFits === true;
      this.text = this.fits ? String(answer.text || "") : "";
    } catch (error) {
      if (mine !== this.token) return undefined;
      this.fits = true; this.error = error;
    }
    this.asking = false;
    return this.repaint();
  }

  /** The words shown, copied. What the copy says stands only at the words it copied: fields changed meanwhile (another question asked) leave
   *  it unsaid. */
  async copy() {
    if (!this.text) return;
    const mine = this.token;
    const landed = await this.copyWords(this.text);
    if (mine !== this.token) return;
    this.copied = landed ? "done" : "failed";
    this.repaint();
  }

  /** The window drawn anew; the field the keyboard was in, and its caret, are found again, so an answer that comes while a person types
   *  does not take the field from under them. */
  repaint() {
    const at = this.doc.activeElement, field = at?.dataset?.engineInstallField || "";
    const caret = typeof at?.selectionStart === "number" ? [at.selectionStart, at.selectionEnd] : null;
    this.win.paint({ body: this.bodyHtml(), foot: this.footHtml() });
    if (!field) return;
    const same = this.win.find(`[data-engine-install-field="${field}"]`);
    same?.focus?.();
    if (same && caret && typeof same.setSelectionRange === "function") same.setSelectionRange(...caret);
  }

  machineHtml() {
    const choices = this.choices();
    if (!choices.length) return `<p class="engine-install-note" dir="auto" data-t="engine-install-no-machine">${escapeHtml(t("engineInstallMachineNone"))}</p>`;
    const options = choices.map((machine) => `<option value="${escapeHtml(machine.hostId)}"${machine.hostId === this.hostId ? " selected" : ""}>`
      + `${escapeHtml(machine.name || machine.hostId)}</option>`).join("");
    return `<select data-engine-install-field="machine" data-t="engine-install-machine">${options}</select>`;
  }

  bodyHtml() {
    const state = this.text ? "words" : this.asking ? "reading" : "waiting";
    const hint = this.fits ? "" : `<p class="engine-install-hint" role="alert" dir="auto" data-t="engine-install-link-hint">${escapeHtml(t("engineInstallLinkHint"))}</p>`;
    const refused = this.error ? new AliasRefusal(this.error).html('data-t="engine-install-refusal"') : "";
    const failed = this.copied === "failed" ? `<p class="engine-install-hint" role="alert" dir="auto" data-t="engine-install-copy-failed">${escapeHtml(t("engineInstallCopyFailed"))}</p>` : "";
    return `<label class="engine-install-field"><span dir="auto">${escapeHtml(t("engineInstallMachine"))}</span>${this.machineHtml()}</label>`
      + `<label class="engine-install-field"><span dir="auto">${escapeHtml(t("engineInstallLink"))}</span><input type="url" data-engine-install-field="link"`
      + ` data-t="engine-install-link" value="${escapeHtml(this.link)}" placeholder="https://github.com/…/…" spellcheck="false" autocomplete="off"></label>`
      + hint + refused
      + `<label class="engine-install-field"><span dir="auto">${escapeHtml(t("engineInstallText"))}</span><textarea class="engine-install-text" readonly rows="14"`
      + ` data-t="engine-install-text" data-t-state="${state}" placeholder="${escapeHtml(t(state === "reading" ? "engineInstallTextReading" : "engineInstallTextWaiting"))}">${escapeHtml(this.text)}</textarea></label>`
      + failed;
  }

  footHtml() {
    const done = this.copied === "done";
    return new Button({ kind: "main", icon: "copy", text: t(done ? "engineInstallCopied" : "engineInstallCopy"),
      attrs: `dir="auto" data-engine-install-act="copy" data-t="engine-install-copy" data-t-state="${done ? "copied" : "ready"}"`, disabled: !this.text }).html();
  }
}
