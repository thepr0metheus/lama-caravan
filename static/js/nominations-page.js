import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { api, fillVersionChipFromHealth, markPageState, toast } from "./utils.js";
import { NominationAnswers } from "./nomination-answers.js";
import { NominationEmoji } from "./nomination-emoji.js";
import { NominationWindow } from "./nomination-window.js";
import { NominationRows } from "./nomination-rows.js";
import { NominationUnidentified } from "./nomination-unidentified.js";

export class NominationsPage {
  constructor(doc) {
    this.doc = doc;
    this.root = doc.getElementById("nominations");
    this.mode = "all";
    this.task = this.mark = this.open = "";
    /** Which part of the open row is on the page: `results` or `tasks`. A press sets it, and the page that draws itself leaves it as it is. */
    this.part = "results";
    this.engines = [];
    this.serial = 0;
    this.editor = new NominationWindow(this);
    this.answers = new NominationAnswers(this);
    this.unidentified = new NominationUnidentified(this);
    this.emoji = new NominationEmoji(this);
  }

  async start() {
    this.root.addEventListener("click", e => {
      // The words of a head that have a hint lie over the button that opens the row.
      const button = e.target.closest("[data-do]") ?? e.target.closest(".nm-head")?.querySelector("[data-do=open]");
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
    // No window keeps the page then, whatever stands in it.
    this.editor.part = null;
    this.doc.defaultView.location.reload();
    return false;
  }

  /** The tab is looked at again. The page is drawn before anybody answers: an answer whose time is over goes with no network too. */
  back() {
    this.paint();
    this.own().catch(() => {});
    this.load();
  }

  /** Reads the page anew and tells the revision it is of, none where the caravan did not answer. `itself` is a reading nobody asked for: where nothing has changed
   *  it draws nothing, for a person may be in the middle of a press or of a selection. */
  load(itself = false) {
    clearTimeout(this.timer);
    this.latest = this.read(++this.serial,itself);
    return this.latest;
  }

  async read(turn, itself) {
    try {
      const next = await api("/api/nominations");
      // A later reading is on its way: whoever waits for this one gets that.
      if (turn !== this.serial) return this.latest;
      const same = itself && JSON.stringify(next) === JSON.stringify(this.data);
      this.data = next;
      this.unidentified.read(next);
      this.answers.read(next);
      if (!same) this.paint();
      return next.revision;
    } catch (error) {
      if (turn !== this.serial) return this.latest;
      if (!this.data) this.root.textContent = t("nominationUnavailable");
      toast(error.message);
    } finally {
      // A tab nobody looks at reads nothing by itself: `back` reads the page when it is looked at again.
      if (turn === this.serial && this.data && !this.doc.hidden) this.later();
    }
  }

  /** The next reading by itself, for whichever reason comes first. The page has this one timer. The slow ones wait while nobody looks at the page or a window
   *  stands over it. */
  later() {
    const { sources, check } = this.data;
    const soon = Object.values(sources).some(s => s.loading) || ["running","stopping"].includes(check?.state);
    const paces = [
      // An outer source is being read, or a check runs.
      soon ? 2500 : 0,
      // Judges are at work: their scores come from elsewhere.
      this.rows.judges.working ? 15000 : 0,
      // A check is still to come.
      check?.state === "scheduled" || check?.enabled ? 30000 : 0,
      // The caravan asks again for a model nobody knows yet, or for a site that did not answer.
      this.unidentified.wait(),
    ].filter(Boolean);
    if (!paces.length) return;
    const looked = () => !this.doc.hidden && !this.doc.querySelector("dialog[open]");
    this.timer = setTimeout(() => soon || looked() ? this.load(true) : this.later(),Math.min(...paces));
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
    if (action === "whichModels") return this.unidentified.toggle();
    if (!["filter","open","tasks","part","task","mark","dismiss"].includes(action)) {
      const menu = this.root.querySelector(".nm-menu[open]");
      if (menu) {
        menu.open = false;
        menu.querySelector("summary").focus({preventScroll:true});
      }
      if (!this.admin) return;
      if (action === "emoji") return this.emoji.toggle(value);
      const choice = this.rows.check.choice(action,value);
      const starts = choice || (action === "night" && !this.data.check.enabled);
      if (starts && this.data.answers && !await this.answers.password.ready()) return;
      this.editor.open(action,value,choice);
      return;
    }
    if (action === "filter") {
      this.mode = value;
      this.task = this.mark = "";
    }
    if (action === "open" || action === "tasks") this.unfold(value,action === "tasks");
    if (action === "part") this.part = value;
    if (action === "task") this.task = this.task === value ? "" : value;
    if (action === "mark" || action === "dismiss") this.mark = this.mark === value ? "" : value;
    this.paint({ do:action === "tasks" ? "open" : action, value });
    if (action === "tasks") this.reveal();
  }

  /** Opens row `id`, or shuts it at a second press on its head. The number of its tasks (`tasks`) opens it on them and shuts nothing: in an open row it changes the part alone. */
  unfold(id, tasks) {
    const again = this.open === id;
    this.part = tasks || !this.rows.list.row(id).tested.length ? "tasks" : "results";
    this.open = again && !tasks ? "" : id;
    if (!again || !tasks) this.task = this.mark = "";
  }

  /** The button on the page that does `do` with `value`, none where there is no such one now. */
  control(key) { return this.root.querySelector(`[data-do="${key.do}"][data-value="${CSS.escape(key.value)}"]`); }

  /** What stands on the page with that button: the task, the participant's line, or the button itself. */
  line(key) {
    const one = this.control(key);
    return one?.closest(".nm-question,.nm-score,.nm-duo") ?? one;
  }

  /** How much of the top of the screen the bar of the site lies over. */
  get covered() {
    const bar = this.doc.querySelector(".topbar");
    return getComputedStyle(bar).position === "sticky" ? bar.offsetHeight : 0;
  }

  /** How much is left blank over the rows, see `paint`. */
  get blank() { return parseFloat(this.root.style.paddingTop) || 0; }

  /** Whether something of what stands from the top of `first` to the bottom of `last` is on the screen. */
  seen(first, last = first) { return last.getBoundingClientRect().bottom > this.covered && first.getBoundingClientRect().top < window.innerHeight; }

  /** What keeps its place on the screen while the page draws itself: the first of these that is there afterwards. The open task, or the participant whose answer is open, while that is seen;
   *  then the head of the open row, while something of the row is, for a reader is in it. Else the head of the first row that is seen, where the page is scrolled or has something blank over them. */
  held() {
    const tasks = this.part === "tasks", read = tasks ? { do:"task", value:this.task } : { do:"mark", value:this.mark }, line = this.line(read);
    // A task holds its text, and an answer stands under the line of its participant.
    const box = tasks ? line : line?.nextElementSibling, rows = [...this.root.querySelectorAll(".nm-row")];
    // An open row ends with a blank band: whoever has only that on the screen reads the row under it.
    const shown = row => this.seen(row,row.querySelector(".nm-detail")?.lastElementChild ?? row);
    const row = rows.find(one => one.dataset.tId === this.open && shown(one)) ?? (window.scrollY || this.blank ? rows.find(shown) : null);
    const head = { do:"open", value:row?.dataset.tId ?? "" };
    return box && this.seen(box) ? [read,head] : [head];
  }

  /** Where the line of `key` is to stand on the screen, none where it is not there. A browser goes by whole points, so what was held stands a part of one beside its place. It is taken for
   *  standing right there: ten readings would carry it off by a few points otherwise. */
  place(key) {
    const top = this.line(key)?.getBoundingClientRect().top, { kept } = this;
    return kept?.do === key.do && kept.value === key.value && Math.abs(kept.at - top) < 1 ? kept.at : top;
  }

  /** The beginning of the open row is on the screen: its first task, or the first of its scores. Where that has no room under the row, the head of the row goes up to the bar of the site. */
  reveal() {
    const { top } = this.control({ do:"open", value:this.open }).closest(".nm-head").getBoundingClientRect(), under = this.covered;
    const first = this.root.querySelector(".nm-question,.nm-score:not(.nm-label),.nm-site") ?? this.root.querySelector(".nm-detail");
    if (top < under || first.getBoundingClientRect().bottom > window.innerHeight) window.scrollBy(0,top - under);
  }

  /** Draws the page anew. The button `pressed` stays where it was on the screen, whatever has shut over it. Nobody has pressed any where the page draws itself: then it is what is `held`. */
  paint(pressed) {
    if (!this.data) return;
    const focus = this.doc.activeElement;
    const key = this.root.contains(focus) ? { ...focus.dataset } : null;
    const top = window.scrollY, { blank } = this;
    const were = (pressed ? [pressed] : this.held()).map(one => ({ ...one, at:this.place(one) })).filter(one => one.at !== undefined);
    const menu = this.root.querySelector(".nm-menu[open]")?.closest(".nm-row")?.dataset.tId;
    const onMenu = focus?.matches(".nm-menu summary");
    this.rows = new NominationRows(this);
    this.observer.disconnect();
    this.root.innerHTML = this.rows.html();
    this.root.style.paddingTop = "";
    for (const strip of this.root.querySelectorAll(".nm-compact")) this.observer.observe(strip);
    const more = this.root.querySelector(".nm-menu");
    if (more && menu === this.open) more.open = true;
    if (onMenu && more) more.querySelector("summary").focus({ preventScroll:true });
    else if (key) this.focus(key.do,key.value);
    this.kept = were.find(one => this.line(one));
    const to = this.kept ? window.scrollY + this.line(this.kept).getBoundingClientRect().top - this.kept.at : top;
    // Nothing can be scrolled over the top of the page: what has gone from there is left blank, until the page is scrolled. A press leaves no more of it than there was.
    if (to < 0) this.root.style.paddingTop = `${pressed ? Math.min(blank, -to) : -to}px`;
    window.scrollTo(0,to);
    this.emoji.painted();
  }

  focus(action, value) {
    const one = this.control({ do:action, value });
    const summary = one?.closest(".nm-menu:not([open])")?.querySelector("summary");
    (summary || one || this.root.querySelector('[aria-expanded="true"]') || this.root.querySelector("[data-do]"))?.focus({ preventScroll:true });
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
