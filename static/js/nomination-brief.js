import { t, errorWords } from "./i18n.js";
import { api, copyText, escapeHtml as esc } from "./utils.js";

export class NominationBrief {
  constructor(editor,n) {
    this.editor = editor;
    this.n = n;
    this.easy = n ? editor.rows.list.easy(n.id).map(q => q.id) : [];
    this.count = n ? 5 : 10;
    this.author = "agent";
    this.purpose = "add";
    this.turn = 0;
  }

  choice(action,items) {
    return items.map(([value,label]) => this.editor.button(action,label,value,`aria-pressed="${value === this[action]}"`)).join("");
  }

  body() {
    const author = this.n ? "" : `<div class="nm-options">${t("nomTasks")}
      <div class="nm-flex">${this.choice("author",[["agent",t("nomAuto")],["manual",t("nomManual")]])}</div></div>`;
    const purpose = !this.easy.length ? "" : `<div class="nm-options">${t("nomPurpose")}
      <div class="nm-flex">${this.choice("purpose",[["add",t("nomAdd")],["replace",t("nomReplace",{n:this.easy.length})]])}</div></div>`;
    const choices = this.n ? [5,10,20] : [5,10,20,30];
    return `${author}<div class="nm-agent">${purpose}
      <div class="nm-options nm-count">${t("nomCount")}<div class="nm-flex">${this.choice("count",choices.map(n => [n,n]))}</div></div>
      <label class="nm-options">${t("nomWish")}<textarea name="wish" rows="2" maxlength="2000" placeholder="${esc(t("nomWishHint"))}"></textarea></label>
      <label>${t("nomBrief")}<textarea name="brief" readonly rows="11" placeholder="${t("nomFill")}"></textarea></label>
      <small>${t("nomPaste")}</small>
      <div class="nm-flex">${this.editor.button("copy",t("engineInstallCopy"),"",'class="nm-main" disabled')}
        ${this.editor.button("close",t("close"))}<small class="nm-agents"></small></div></div>`;
  }

  bind() {
    this.box = this.editor.box.querySelector(".nm-agent");
    this.copy = this.box.querySelector("[data-do=copy]");
    this.text = this.editor.field("brief");
    for (const field of ["wish","name","meaning"]) this.editor.field(field)?.addEventListener("input",() => this.refresh());
    this.agents(this.box.querySelector(".nm-agents"));
    this.refresh();
  }

  async agents(area) {
    try {
      const {accounts} = await api("/api/auth/agents");
      const names = accounts.filter(a => a.tokenState === "active" && a.grants.some(g => g.action === "nominations.write")).map(a => a.name);
      area.innerHTML = names.length ? esc(t("nomAllowed",{names:names.join(", ")})) : `<a href="/system">${t("nomNobody")}</a>`;
    } catch (e) { area.textContent = errorWords(e); }
  }

  refresh() {
    const turn = ++this.turn;
    clearTimeout(this.timer);
    const manual = this.author === "manual";
    this.box.hidden = manual;
    if (!this.n) this.editor.box.querySelector(".nm-manual").hidden = !manual;
    if (manual) return;
    this.text.value = "";
    this.copy.disabled = true;
    this.copy.textContent = t("engineInstallCopy");
    const replace = this.purpose === "replace";
    this.box.querySelector(".nm-count").hidden = replace;
    const name = this.n ? this.editor.words.title(this.n) : this.editor.field("name").value.trim();
    if (!name) return;
    const meaning = this.n ? this.editor.words.meaning(this.n) : this.editor.field("meaning").value.trim();
    const body = {name, count:replace ? this.easy.length : this.count};
    if (!this.n) body.check = this.editor.check;
    if (meaning) body.meaning = meaning;
    if (this.n) body.nomination = this.n.id;
    if (replace) body.replace = this.easy;
    const wish = this.editor.field("wish").value.trim();
    if (wish) body.wish = wish;
    this.timer = setTimeout(() => this.read(turn,body),150);
  }

  async read(turn,body) {
    if (!this.box.isConnected) return;
    try {
      const answer = await this.editor.post("brief",body);
      if (this.turn !== turn) return;
      this.text.value = answer.text;
      this.copy.disabled = false;
    } catch (e) {
      if (this.turn === turn) this.text.value = errorWords(e);
    }
  }

  async press(action,value) {
    if (action === "copy") {
      const turn = this.turn;
      const copied = await copyText(this.text.value);
      if (turn !== this.turn) return;
      if (!copied) {
        this.text.select();
        throw new Error(t("engineInstallCopyFailed"));
      }
      this.copy.textContent = t("engineInstallCopied");
      return;
    }
    this[action] = action === "count" ? Number(value) : value;
    for (const button of this.editor.box.querySelectorAll(`[data-do="${action}"]`)) {
      button.setAttribute("aria-pressed",String(button.dataset.value === value));
    }
    this.refresh();
  }
}
