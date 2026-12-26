// The window «A new password for …» of /system (#768). The page of before asked for it with the browser's own prompt(), which shows the password to the room, says nothing of
// how long it must be, and closes over a refusal. Here it is a field of dots with a button that shows them, and what is wrong stands under it.
import { AliasWindow } from "./alias-window.js";
import { AccountRules } from "./account-rules.js";
import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { Reading } from "./system-reading.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class PasswordWindow {
  /** `send(name, password)`: the change, a promise that throws when the controller refuses; `done(name)`: it was made. */
  constructor(doc, { send, done }) {
    Object.assign(this, { send, done, win: new AliasWindow(doc), name: "", shown: false, busy: false });
  }

  /** One change at a time: while one is on its way, its window is the next to stand. */
  open(name) {
    if (this.busy) return;
    this.name = name;
    this.stand();
  }

  stand() {
    const { name } = this;
    this.shown = false;
    const dialog = this.win.open({ title: IsolatedWords.text("sysPeopleNewPass", { name }), body: this.body(), foot: this.foot(), cls: "sys-window", hook: "system-password", closeHook: "system-password-close",
      click: (target) => this.pressed(target.closest?.("[data-password]")?.getAttribute("data-password")) });
    // «Enter» in the field sends it, as in any form.
    dialog.addEventListener("submit", () => void this.change());
    this.field.focus();
  }

  get field() { return this.win.find("input"); }

  body() {
    return `<div class="sys-field"><label><span>${escapeHtml(t("sysPeoplePass"))}</span><input type="password" autocomplete="new-password" data-t="system-password-field"></label>`
      + `<p class="is-bad" role="alert" data-t="system-password-said" hidden></p><p class="sys-soft">${escapeHtml(t("sysPeoplePassSo"))}</p></div>`;
  }

  foot() {
    return `<div class="sys-buttons">${new Button({ kind: "main", text: t("sysPeoplePassDo"), submit: true, attrs: 'data-t="system-password-do"' }).html()}`
      + `${new Button({ text: t("sysPeoplePassShow"), attrs: 'data-password="show" data-t="system-password-show"' }).html()}${new Button({ text: t("cancel"), attrs: 'data-password="shut" data-t="system-password-shut"' }).html()}</div>`;
  }

  pressed(act) {
    if (act === "shut") this.win.close();
    if (act !== "show") return;
    this.shown = !this.shown;
    // The field itself is told, and not drawn again: what is typed in it is nowhere else.
    this.field.type = this.shown ? "text" : "password";
    this.win.find('[data-password="show"]').textContent = t(this.shown ? "sysPeoplePassHide" : "sysPeoplePassShow");
  }

  refuse(words) {
    const said = this.win.find('[data-t="system-password-said"]');
    if (!said) return;
    said.textContent = words;
    said.hidden = !words;
  }

  async change() {
    if (this.busy) return;
    const { name } = this, password = this.field.value, wrong = AccountRules.password(password);
    this.refuse(wrong);
    if (wrong) return;
    let refused = "";
    this.busy = true;
    try { await this.send(name, password); } catch (error) { refused = Reading.why(error); }
    this.busy = false;
    if (!refused) { this.win.close(); this.done(name); return; }
    // A window shut meanwhile comes back: nothing else says that the password is still the one of before.
    if (!this.win.isOpen) this.stand();
    this.refuse(refused);
  }
}
