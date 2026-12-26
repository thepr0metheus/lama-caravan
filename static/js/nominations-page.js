import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { api, fillVersionChipFromHealth, markPageState, toast } from "./utils.js";
import { NominationAnswers } from "./nomination-answers.js";
import { NominationWindow } from "./nomination-window.js";
import { NominationRows } from "./nomination-rows.js";
import { NominationUnidentified } from "./nomination-unidentified.js";

export class NominationsPage {
  constructor(doc) {
    this.doc = doc;
    this.root = doc.getElementById("nominations");
    this.mode = "all";
    this.task = this.mark = this.open = "";
    this.engines = [];
    this.serial = 0;
    this.editor = new NominationWindow(this);
    this.answers = new NominationAnswers(this);
    this.unidentified = new NominationUnidentified(this);
  }

  async start() {
    this.root.addEventListener("click", e => {
      const button = e.target.closest("[data-do]");
      if (button) this.press(button.dataset.do, button.dataset.value);
    });
    this.doc.addEventListener("click", event => {
      this.userMenu(event.target);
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
    const [me, catalog] = await Promise.all([api("/api/auth/me").catch(() => ({})), api("/api/engine-catalog").catch(() => ({}))]);
    this.engines = catalog.engines || [];
    this.admin = me.enabled === false || me.role === "admin";
    this.user = me.user;
    if (me.authenticated) {
      this.doc.getElementById("userChip").hidden = false;
      this.doc.getElementById("userChipName").textContent = me.user + (me.role === "viewer" ? t("userViewerSuffix") : "");
    }
    this.doc.addEventListener("visibilitychange", () => {
      if (this.doc.hidden) clearTimeout(this.timer);
      else this.back();
    });
    await this.load();
  }

  /** Whether the page is still of the account it was loaded for. Under another name it is loaded anew, and nothing it holds stays. */
  async own() {
    const { user } = await api("/api/auth/me");
    if (user === this.user) return true;
    this.doc.defaultView.location.reload();
    return false;
  }

  /** The tab is looked at again. The page is drawn before anybody answers: an answer whose time is over goes with no network too. */
  back() {
    this.paint();
    this.own().catch(() => {});
    this.load();
  }

  async load() {
    clearTimeout(this.timer);
    const turn = ++this.serial;
    try {
      const next = await api("/api/nominations");
      if (turn !== this.serial) return;
      this.data = next;
      this.unidentified.read(next);
      this.answers.read(next);
      this.paint();
      return next.revision;
    } catch (error) {
      if (turn !== this.serial) return;
      if (!this.data) this.root.textContent = t("nominationUnavailable");
      toast(error.message);
    } finally {
      // A tab nobody looks at reads nothing by itself: `back` reads the page when it is looked at again.
      if (turn === this.serial && this.data && !this.doc.hidden) this.later();
    }
  }

  /** The next reading by itself, for whichever reason comes first. The page has this one timer. */
  later() {
    const { sources, check } = this.data;
    const paces = [
      // An outer source is being read, or a check runs.
      Object.values(sources).some(s => s.loading) || ["running","stopping"].includes(check?.state) ? 2500 : 0,
      // A check is still to come.
      check?.state === "scheduled" || check?.enabled ? 30000 : 0,
      // The caravan asks again for a model nobody knows yet, or for a site that did not answer.
      this.unidentified.wait(),
    ].filter(Boolean);
    if (paces.length) this.timer = setTimeout(() => this.load(), Math.min(...paces));
  }

  /** The person's menu in the header. Who logs out leaves no answer on the screen: the browser's Back may bring this very page again. */
  userMenu(target) {
    const menu = this.doc.getElementById("userMenu"), button = this.doc.getElementById("userChipBtn");
    menu.hidden = target.closest("#userChipBtn") ? !menu.hidden : target.closest("#userChip") ? menu.hidden : true;
    button.setAttribute("aria-expanded", String(!menu.hidden));
    if (!target.closest("#userMenuLogout")) return;
    this.answers.forget();
    this.paint();
    api("/api/auth/logout", { method:"POST", body:{} }).finally(() => { this.doc.defaultView.location.href = "/login"; });
  }

  async press(action,value) {
    if (["answer","answers"].includes(action)) return this.answers.show(value);
    if (action === "names") return this.unidentified.toggle();
    if (!["filter","open","task","mark","dismiss"].includes(action)) {
      const menu = this.root.querySelector(".nm-menu[open]");
      if (menu) {
        menu.open = false;
        menu.querySelector("summary").focus({preventScroll:true});
      }
      if (!this.admin) return;
      const starts = action === "check" || (action === "night" && !this.data.check.enabled);
      if (starts && this.data.answers && !await this.answers.password.ready()) return;
      this.editor.open(action,value);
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
