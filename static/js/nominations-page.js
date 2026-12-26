import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { api, fillVersionChipFromHealth, markPageState, toast } from "./utils.js";
import { NominationWindow } from "./nomination-window.js";
import { NominationRows } from "./nomination-rows.js";

export class NominationsPage {
  constructor(doc) {
    this.doc = doc;
    this.root = doc.getElementById("nominations");
    this.mode = "all";
    this.task = this.mark = this.open = "";
    this.engines = [];
    this.serial = 0;
    this.editor = new NominationWindow(this);
  }

  async start() {
    this.root.addEventListener("click", e => {
      const button = e.target.closest("[data-do]");
      if (button) this.press(button.dataset.do, button.dataset.value);
    });
    this.doc.addEventListener("click", event => {
      const menu = this.root.querySelector(".nm-menu[open]");
      if (menu && !menu.contains(event.target) && !this.editor.box.open) menu.open = false;
    });
    this.doc.addEventListener("keydown", event => {
      const menu = this.root.querySelector(".nm-menu[open]");
      if (event.key === "Escape" && menu && !this.editor.box.open) {
        menu.open = false;
        menu.querySelector("summary").focus();
      }
    });
    this.observer = new ResizeObserver(entries => {
      for (const { target, contentRect } of entries) {
        target.classList.toggle("nm-dense", contentRect.width / Number(target.dataset.count) < 5);
      }
    });
    onLangChange(() => this.paint());
    this.doc.addEventListener("visibilitychange", () => { if (!this.doc.hidden) this.load(); });
    const [me, catalog] = await Promise.all([api("/api/auth/me").catch(() => ({})), api("/api/engine-catalog").catch(() => ({}))]);
    this.engines = catalog.engines || [];
    this.admin = me.enabled === false || me.role === "admin";
    if (me.authenticated) {
      this.doc.getElementById("userChip").hidden = false;
      this.doc.getElementById("userChipName").textContent = me.user + (me.role === "viewer" ? t("userViewerSuffix") : "");
    }
    await this.load();
  }

  async load() {
    clearTimeout(this.timer);
    const turn = ++this.serial;
    try {
      const next = await api("/api/nominations");
      if (turn !== this.serial) return;
      this.data = next;
      this.paint();
      return next.revision;
    } catch (error) {
      if (turn !== this.serial) return;
      if (!this.data) this.root.textContent = t("nominationUnavailable");
      toast(error.message);
    } finally {
      if (turn === this.serial && this.data && Object.values(this.data.sources).some(s => s.loading)) {
        this.timer = setTimeout(() => this.load(), 2500);
      }
    }
  }

  press(action,value) {
    if (!["filter","open","task","mark","dismiss"].includes(action)) {
      const menu = this.root.querySelector(".nm-menu[open]");
      if (menu) {
        menu.open = false;
        menu.querySelector("summary").focus({preventScroll:true});
      }
      if (this.admin) this.editor.open(action,value);
      return;
    }
    if (action === "filter") this.mode = value;
    if (action === "open") this.open = this.open === value ? "" : value;
    if (action === "task") this.task = this.task === value ? "" : value;
    if (action === "mark" || action === "dismiss") this.mark = this.mark === value ? "" : value;
    if (action === "open" || action === "filter") this.task = this.mark = "";
    this.paint();
  }

  paint() {
    if (!this.data) return;
    const focus = this.doc.activeElement;
    const key = this.root.contains(focus) ? { ...focus.dataset } : null;
    const top = window.scrollY;
    const menu = this.root.querySelector(".nm-menu[open]")?.closest(".nm-row")?.dataset.tId;
    const onMenu = focus?.matches(".nm-menu summary");
    this.rows = new NominationRows(this);
    this.observer.disconnect();
    this.root.innerHTML = this.rows.html();
    for (const strip of this.root.querySelectorAll(".nm-compact")) this.observer.observe(strip);
    const more = this.root.querySelector(".nm-menu");
    if (more && menu === this.open) more.open = true;
    if (onMenu && more) more.querySelector("summary").focus({ preventScroll:true });
    else if (key) this.focus(key.do,key.value);
    window.scrollTo(0,top);
  }

  focus(action, value) {
    const buttons = [...this.root.querySelectorAll("[data-do]")];
    const one = buttons.find(b => b.dataset.do === action && b.dataset.value === value);
    const summary = one?.closest(".nm-menu:not([open])")?.querySelector("summary");
    (summary || one || this.root.querySelector('[aria-expanded="true"]') || buttons[0])?.focus({ preventScroll:true });
  }
}

document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  const page = new NominationsPage(document);
  await page.start();
  markPageState("ready");
});
