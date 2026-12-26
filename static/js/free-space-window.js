// The window «Free up space» of /system (#768, the accepted mockup): the models of the disk in three groups, what is ticked, how much room that gives, and one question before
// it goes. The window of before was a list of files with a button that ticked them all; nobody looks for a file, so here one line is one model, with its files under its name.
//
// Three steps in one window, for the page's own question would stand under it: the list, «Delete these?», and what came of it where something stayed. What goes is asked and
// sent by the one door of the caravan's deletions (model-deletion.js): the question names the models, and is asked again when an assembly has come to need one meanwhile.
import { AliasWindow } from "./alias-window.js";
import { DiskOwners, FreeSpace, FreeTicks } from "./free-space.js";
import { t } from "./i18n.js";
import { InPlace } from "./in-place.js";
import { IsolatedWords } from "./isolated-words.js";
import { ModelDeletion } from "./model-deletion.js";
import { Reading } from "./system-reading.js";
import { SystemParts } from "./system-row.js";
import { SystemSizes } from "./system-sizes.js";
import { Button, Pill } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class FreeSpaceWindow {
  static GROUPS = { free: "sysFreeGroupFree", other: "sysFreeGroupOther", needed: "sysFreeGroupNeeded" };
  static SORTS = { big: "sysFreeBig", old: "sysFreeOld" };

  /** `row`: the row «Models' disk» — its `space` and `share`, `unknown`: why there is none, `refresh()`: both read again, `page`: the page it stands on. */
  constructor(row) {
    this.row = row;
    this.win = new AliasWindow(row.page.doc);
    this.fresh();
    this.deletion = new ModelDeletion({
      rows: () => this.leaving(),
      list: () => this.row.page.files.value,
      refresh: () => this.row.refresh(),
      back: () => this.win.find('[data-free="delete"]')?.focus(),
      ask: ({ head }) => this.ask(head),
      tell: (said) => this.tell(said),
      toast: (words) => this.done(words),
      failed: (error) => this.tell({ head: t("sysFreeFailed"), lines: [Reading.why(error)], paths: [], ok: t("okAction") }),
      hold: (on) => { this.busy = on; this.paint(); },
    });
  }

  /** As a person opens it: nothing ticked, the biggest first, what the assemblies need out of the way. */
  fresh() {
    Object.assign(this, { step: "list", drawn: "", picked: new FreeTicks(), find: "", sort: "big", shown: "", needed: false, busy: false, going: [], head: "", said: null, answer: null });
  }

  /** Opened while a deletion is under way, it says so, as it did before it was closed. */
  open() {
    if (!this.busy) this.fresh();
    this.stand();
  }

  stand() {
    this.win.open({ title: this.title(), body: this.body(), foot: this.foot(), cls: "sys-window free-space-window", hook: "system-free-space", closeHook: "system-free-space-close",
      click: AliasWindow.single((target) => this.pressed(target.closest?.("[data-free]"))), change: (target) => this.changed(target), input: (target) => this.typed(target), closed: () => this.answered(false) });
    this.drawn = this.step;
    this.ticks();
  }

  // ── the deletion, as model-deletion.js takes it
  /** The files that are ticked, as the list has them now; `going`: their models, for the question. */
  leaving() {
    this.going = this.ticked;
    return this.going.flatMap((one) => one.rows);
  }

  /** Whether what the question named still stands as it was ticked: a folder that grew while the question stood is not what «yes» is said to. A list that does not read for a moment
   *  takes nothing back. */
  get stands() {
    if (!this.space) return true;
    const still = new Set(this.ticked.flatMap((one) => one.rows.map((row) => row.path)));
    return this.going.every((one) => one.rows.every((row) => still.has(row.path)));
  }

  /** Asked again, it is another question: it is drawn anew, with the keyboard on «Back». */
  ask(head) { return this.wait({ step: "sure", drawn: "", head }); }

  /** Something stayed, nothing went, or nobody knows what did: the window waits for its reader, and so does what is done after it. */
  tell(said) { return this.wait({ step: "said", said }); }

  /** The window at this step, until a person answers it by its button, or closes it. */
  wait(step) {
    Object.assign(this, step);
    this.show();
    return new Promise((answer) => { this.answer = answer; });
  }

  answered(yes) { const { answer } = this; this.answer = null; answer?.(yes); }

  /** What there is to say is read: a window closed while the controller was at work opens again for it. */
  show() { if (this.win.isOpen) this.paint(); else this.stand(); }

  /** Everything went: the window has nothing more to say, and the row shows the room. */
  done(words) { this.win.close(); this.row.page.say(words); }

  // ── what a person does
  pressed(control) {
    if (!control) return;
    const act = control.getAttribute("data-free"), id = control.getAttribute("data-free-id");
    if (act === "files") this.shown = this.shown === id ? "" : id;
    else if (act === "sort") this.sort = id;
    else if (act === "needed") this.needed = !this.needed;
    else if (act === "delete") { void this.deletion.run(); return; }
    else if (act === "do") { this.answered(this.stands || ModelDeletion.ANOTHER); return; }
    else if (act === "back") { this.step = "list"; this.answered(false); }
    else if (act === "read") { Object.assign(this, { step: "list", said: null }); this.answered(true); }
    else return;
    this.paint();
  }

  changed(target) {
    const act = target.getAttribute?.("data-free"), id = target.getAttribute?.("data-free-id");
    if (act !== "pick" && act !== "group") return;
    const { space } = this;
    if (space) this.picked.press(act === "group" ? this.list(id) : space.models.filter((one) => one.key === id), target.checked);
    this.paint();
  }

  typed(target) {
    if (target.getAttribute?.("data-free") !== "find") return;
    this.find = target.value;
    this.paint();
  }

  // ── the drawing
  /** The models as the last answer has them: a refusal since takes nothing from who picks among them. Null while no answer says which of them may go. */
  get space() { return this.row.listed; }
  list(group) { return this.space.list(group, this); }

  /** What is ticked and may still go, as the list has it now. */
  get ticked() { return this.space?.spare(this.picked) || []; }

  static size(models) { return models.reduce((sum, one) => sum + one.bytes, 0); }

  /** Drawn over itself while its step is the same: the list stays where it was scrolled to, the keyboard in the field. The ticks are held against each new reading of the list,
   *  shut or open: a deletion under way may ask again. */
  paint() {
    if (this.space) this.picked.keep(this.space);
    if (!this.win.isOpen) return;
    this.win.find("h2").textContent = this.title();
    if (this.drawn === this.step) {
      InPlace.write(this.win.find("[data-win-body]").firstElementChild, this.body());
      InPlace.write(this.win.find("[data-win-foot]").firstElementChild, this.foot());
    } else {
      this.win.paint({ body: this.body(), foot: this.foot() });
      // The keyboard goes where nothing is lost by a press too many: on «Back», on the only button, and back on the one that led away from the list.
      this.win.find({ sure: '[data-free="back"]', said: '[data-free="read"]', list: '[data-free="delete"]' }[this.step])?.focus();
      this.drawn = this.step;
    }
    this.ticks();
  }

  /** What a box shows is its own state and not its markup: it is told what is ticked. */
  ticks() {
    this.win.dialog.querySelectorAll("input[data-free-on]").forEach((box) => {
      const on = box.getAttribute("data-free-on");
      box.checked = on === "all";
      box.indeterminate = on === "some";
    });
  }

  title() {
    if (this.step === "sure") return t("sysFreeSure", { n: this.going.length, size: SystemSizes.bytes(FreeSpaceWindow.size(this.going)) });
    return this.step === "said" ? this.said.head : t("sysFreeTitle");
  }

  body() { return `<div class="free-space">${{ list: () => this.listHtml(), sure: () => this.sureHtml(), said: () => this.saidHtml() }[this.step]()}</div>`; }

  foot() {
    const button = (kind, act, text, disabled = false) => new Button({ kind, text, disabled, attrs: `data-free="${act}" data-t="system-free-${act}"` }).html();
    if (this.step === "said") return `<div class="free-foot">${button("main", "read", this.said.ok)}</div>`;
    if (this.step === "sure") {
      return `<div class="free-foot">${button("plain", "back", t("sysFreeBack"), this.busy)}${button("halt", "do", this.busy ? t("sysFreeBusy") : t("sysFreeDo", { n: this.going.length }), this.busy)}</div>`;
    }
    const { ticked } = this, words = ticked.length ? t("sysFreePicked", { n: ticked.length, size: SystemSizes.bytes(FreeSpaceWindow.size(ticked)) }) : t("sysFreeNone");
    return `<div class="free-foot"><span role="status" data-t="system-free-picked">${escapeHtml(words)}</span>${button("danger", "delete", t("sysFreeDelete"), !ticked.length || this.busy)}</div>`;
  }

  listHtml() {
    const { space, row } = this, { files, controller } = row.page, refused = [files, controller].find((one) => one.failed);
    if (!space) return `<p>${escapeHtml(t("sysDiskUnknown"))} ${escapeHtml(row.unknown)}</p>`;
    const share = row.shareOf(space), picked = FreeSpaceWindow.size(this.ticked) / SystemSizes.BYTES, free = SystemSizes.gb(share.free);
    const now = picked > 0 ? SystemParts.filled("sysFreeWill", { free: escapeHtml(free), after: `<b class="is-good">${escapeHtml(SystemSizes.gb(share.free + picked))}</b>` }) : IsolatedWords.html("sysFreeNow", { free });
    const sorts = Object.entries(FreeSpaceWindow.SORTS).map(([id, key]) => new Pill({ text: t(key), on: this.sort === id, attrs: `data-free="sort" data-free-id="${id}" data-t="system-free-sort" data-t-id="${id}"` }).html());
    return `${refused ? `<p data-t="system-free-unread">${escapeHtml(refused.words)}</p>` : ""}${share.bar(picked)}<p class="free-now" data-t="system-free-now">${now}</p>`
      + `<div class="free-tools"><input type="search" value="${escapeHtml(this.find)}" placeholder="${escapeHtml(t("sysFreeFind"))}" aria-label="${escapeHtml(t("sysFreeFind"))}" autocomplete="off" spellcheck="false" data-free="find" data-t="system-free-find">`
      + `<div class="free-sorts" role="group" aria-label="${escapeHtml(t("sysFreeSort"))}">${sorts.join("")}</div></div>${this.nothing()}`
      + `<ul class="free-list" tabindex="0" aria-label="${escapeHtml(t("sysFreeList"))}" data-t="system-free-list">${FreeSpace.GROUPS.map((group) => this.groupHtml(group)).join("")}</ul>`;
  }

  /** Why the list has nothing to tick: the disk holds no model, every file is needed, or nothing answers to what is typed. */
  nothing() {
    const { space } = this, all = FreeSpace.GROUPS.flatMap((group) => this.list(group));
    const key = !space.models.length ? "sysFreeEmpty" : !all.length ? "sysFreeNothingFound" : !this.find.trim() && all.every((one) => one.group === "needed") ? "sysFreeNothing" : "";
    return key ? `<p class="sys-soft" data-t="system-free-nothing">${escapeHtml(t(key))}</p>` : "";
  }

  groupHtml(group) {
    const models = this.list(group);
    if (!models.length) return "";
    const name = t(FreeSpaceWindow.GROUPS[group]), kept = group === "needed", found = !!this.find.trim(), open = !kept || this.needed || found;
    const box = kept ? `<span class="free-turn${open ? " is-open" : ""}" aria-hidden="true"></span>`
      : `<input type="checkbox" data-free="group" data-free-id="${group}" data-free-on="${this.picked.over(models)}" aria-label="${escapeHtml(t("sysFreePickAll", { group: name }))}" data-t="system-free-pick-all" data-t-id="${group}">`;
    // What the assemblies need is opened by its name; while something is looked for it is open already, and there is nothing to press.
    const head = kept && !found ? `<button type="button" data-free="needed" aria-expanded="${open}" data-t="system-free-needed">${escapeHtml(name)}</button>` : `<b>${escapeHtml(name)}</b>`;
    return `<li class="free-head" data-t="system-free-group" data-t-id="${group}" data-in-place="group:${group}">${box}<span class="free-group">${head}</span><span class="sys-soft">${escapeHtml(t("sysFreeModels", { n: models.length }))}</span>`
      + `<span class="free-size">${escapeHtml(SystemSizes.bytes(FreeSpaceWindow.size(models)))}</span></li>${open ? models.map((one) => this.modelHtml(one)).join("") : ""}`;
  }

  modelHtml(model) {
    const key = escapeHtml(model.key), on = this.picked.over([model]), open = this.shown === model.key, kept = model.group === "needed";
    const box = kept ? '<span class="free-lock" aria-hidden="true"></span>'
      : `<input type="checkbox" data-free="pick" data-free-id="${key}" data-free-on="${on}" aria-label="${escapeHtml([model.name, model.author].filter(Boolean).join(" · "))}" data-t="system-free-pick" data-t-id="${key}">`;
    const files = open ? `<ul class="free-files" data-t="system-free-files">${model.files.map((file) => `<li><bdi>${escapeHtml(file.label)}</bdi><span>${escapeHtml(SystemSizes.bytes(file.bytes))}</span></li>`).join("")}</ul>` : "";
    return `<li class="free-model${on === "none" ? "" : " is-on"}" data-t="system-free-model" data-t-id="${key}" data-in-place="model:${key}">${box}`
      + `<button type="button" class="free-name" data-free="files" data-free-id="${key}" aria-expanded="${open}" data-t="system-free-model-files" data-t-id="${key}"><b><bdi>${escapeHtml(model.name)}</bdi></b><span class="sys-soft">${this.about(model)}</span></button>`
      + `<span class="free-size">${escapeHtml(SystemSizes.bytes(model.bytes))}</span>${files}</li>`;
  }

  /** The line under a model's name: whose it is, its variants, and then either how long it has been here or who needs it. */
  about(model) {
    const names = [model.author, model.variants.join(", ")].filter(Boolean).map((word) => `<bdi>${escapeHtml(word)}</bdi>`);
    if (model.group === "needed") return [...names, ...this.needs(model)].join(" · ");
    const files = model.files.length > 1 ? [escapeHtml(t("sysFreeFiles", { n: model.files.length }))] : [];
    return [...names, ...files, escapeHtml(model.ageDays ? t("sysFreeAge", { n: model.ageDays }) : t("sysFreeToday"))].join(" · ");
  }

  needs(model) {
    const owners = new DiskOwners(this.row.page.topology.value?.nodes || [], this.space).of(model);
    return [owners.builds && IsolatedWords.html("sysFreeBuilds", { hosts: owners.hosts }, { n: owners.builds }),
      owners.models.length && IsolatedWords.html("sysFreeForModels", { models: owners.models }, { n: owners.models.length }),
      owners.own && escapeHtml(t("sysFreeForOwn"))].filter(Boolean);
  }

  sureHtml() {
    const rows = this.going.map((one) => `<li><bdi>${escapeHtml(one.name)}</bdi><span>${escapeHtml(SystemSizes.bytes(one.bytes))}</span></li>`).join("");
    return `${this.head ? `<p data-t="system-free-again">${escapeHtml(this.head)}</p>` : ""}<ul class="free-files is-sure" tabindex="0" aria-label="${escapeHtml(t("sysFreeList"))}">${rows}</ul><p>${escapeHtml(t("sysFreeSureText"))}</p>`;
  }

  saidHtml() { return [...this.said.lines, ...this.said.paths].map((words) => `<p class="free-said">${escapeHtml(words)}</p>`).join(""); }
}
