// New scouts report one reserve per disk. Keep the older per-folder interface for
// machines that cannot select a disk or check a download yet.
import { MachineSize } from "./machine-size.js";
import { DiskShelf } from "./disk-shelf.js";
import { DiskActions } from "./disk-actions.js";
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { ModelCacheLine } from "./model-cache.js";
import { Badge, Button, Meter } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class ModelDisk {
  constructor(node, picked = "", admin = true) {
    this.admin = admin;
    this.line = ModelCacheLine.of(node, true);
    this.id = escapeHtml(this.line.id);
    this.picked = String(picked || "");
  }

  static of(node, picked = "", admin = true) {
    return new ModelDisk(node, picked, admin);
  }

  /** A quiet button with its hook: `hook` names the attribute the binding finds it by (model-cache.js bind), `t` its test name. */
  button(text, testName, hook, title = "") {
    if (!this.admin) return "";
    return new Button({ kind: "quiet", text, title, attrs: `data-t="${testName}" data-t-id="${this.id}" data-${hook}="${this.id}"` }).html();
  }

  /** The ✕ that removes a folder: an icon with its words for the screen reader and the tip. */
  removeButton(testName, hook, title) {
    if (!this.admin) return "";
    return new Button({ kind: "icon", icon: "close", label: t("modelDiskRemove"), title, attrs: `data-t="${testName}" data-t-id="${this.id}" data-${hook}="${this.id}"` }).html();
  }

  /** One row: its name and its buttons, then what it holds. `tone` "bad" for what stops a start. */
  row({ testName, state = "", label, help = "", value, buttons = "", tone = "" }) {
    return `<div class="mdisk-row${tone ? ` mdisk-row--${tone}` : ""}" data-t="${testName}" data-t-id="${this.id}"${state ? ` data-t-state="${state}"` : ""}>`
      + `<div class="mdisk-row-head"><span class="mdisk-label"${help ? ` title="${escapeHtml(help)}"` : ""}>${escapeHtml(label)}</span>`
      + `${buttons ? `<span class="mdisk-actions">${buttons}</span>` : ""}</div>${value}</div>`;
  }

  /** A path, read left to right in every language. */
  path(dir) {
    return `<code class="mdisk-path" dir="ltr">${escapeHtml(dir)}</code>`;
  }

  /** The figures of the disk the cache lies on, for its bar: its size, the other files, and the cache while it was measured; null while the disk was not — an empty bar would read as a
   *  free disk. */
  meterParts() {
    const disk = this.line.disk;
    if (!disk) return null;
    const used = disk.totalBytes - disk.freeBytes;
    const held = this.line.heldBytes;
    const parts = held === null ? [{ value: used, kind: "other", title: t("modelDiskOthers") }]
      : [{ value: Math.max(0, used - held), kind: "other", title: t("modelDiskOthers") }, { value: held, series: 1, title: t("modelDiskCacheShare") }];
    return { total: disk.totalBytes, parts };
  }

  /** The disk as a bar: the other files hatched, the cache in its colour. */
  meterHtml() {
    const figures = this.meterParts();
    if (!figures) return "";
    return `<div class="mdisk-bar" data-live-diskbar>${new Meter({ label: t("modelDiskDisk"), parts: figures.parts, total: figures.total, tile: false }).html()}</div>`;
  }

  /** The cache's rule: the budget in GB where the scout keeps one (2.38), the last N models where it does not. The same boxes, with the same hooks, as on the card. */
  settingRow() {
    if (!this.admin) return "";
    const line = this.line;
    const keep = line.facts.keep;
    const box = line.budgets
      ? `<span class="mdisk-budget"><input type="number" class="cache-budget" min="1" step="1" inputmode="numeric" value="${line.budgetGb ?? ""}"`
        + ` placeholder="${escapeHtml(t("modelCacheBudgetUnset"))}" data-t="node-cache-budget" data-t-id="${this.id}" data-cache-budget="${this.id}">`
        + `<span>${escapeHtml(MachineSize.unit)}</span>${this.maxNote(line.budgetMaxBytes)}</span>`
      : `<select class="cache-keep" data-t="node-cache-keep" data-t-id="${this.id}" data-cache-keep="${this.id}">`
        + line.choices.map((n) => `<option value="${n}"${n === keep ? " selected" : ""}>${n}</option>`).join("") + `</select>`;
    const label = line.budgets ? "modelCacheBudgetLabel" : "modelCacheKeepLabel";
    const help = line.budgets ? t("modelCacheBudgetHelp", { n: keep }) : t("modelCacheKeepHelp");
    return `<div class="mdisk-setting"><span class="mdisk-label" title="${escapeHtml(help)}">${escapeHtml(t(label))}</span>${box}</div>`;
  }

  /** Where the cache is: its path, Change…, and ✕ when the operator chose it. */
  folderRow() {
    const line = this.line;
    if (!line.folder) return "";
    const remove = line.cacheChosen ? this.removeButton("node-cache-dir-remove", "cache-dir-remove", t("modelDiskCacheRemoveHelp", { dir: line.ownFolder || "?" })) : "";
    return this.row({ testName: "node-cache-dir", label: t("modelCacheDirLabel"), value: this.path(line.folder),
                      buttons: this.button(t("modelCacheDirChange"), "node-cache-dir-change", "cache-dir", t("modelCacheDirHelp")) + remove });
  }

  /** What the engines' SSD cache takes on its disk, said as what it is (issue #91: «SSD cache · 818 GB» did not say what the 818 was): "used 818 GB";
   *  "" while the scout measured nothing there, or nothing lies there yet. The drawing and the live patch say it with this one rule. */
  usedWords() {
    const bytes = this.line.workBytes;
    return bytes ? t("modelDiskWorkUsed", { size: MachineSize.bytes(bytes) }) : "";
  }

  /** Where the SSD cache lies: the folder, what lies there and the limit over its models, with what the operator should know when he chooses it — the engines that need it want a fast disk, and what they
   *  write to it — or, red, that none is chosen and they do not start. A scout that keeps no such folder apart gets no row. Its name says whose it
   *  is, the engines', so that it does not read as a second model cache beside the card of the one (issue #91). */
  workRow() {
    const line = this.line;
    const work = line.work;
    if (!work) return "";
    const help = t("modelDiskWorkHelp");
    const fast = `<span class="mdisk-hint" data-t="node-cache-work-fast" data-t-id="${this.id}">${escapeHtml(t("modelDiskWorkFast"))}</span>`;
    if (!work.chosen) {
      return this.row({ testName: "node-cache-work", state: "unset", tone: "bad", label: t("modelDiskWorkLabel"), help,
                        value: `<span class="mdisk-note">${escapeHtml(t("modelDiskWorkUnset"))}</span>${fast}`,
                        buttons: this.button(t("modelDiskWorkChoose"), "node-cache-work-set", "cache-work", help) });
    }
    const used = this.usedWords();
    const size = used ? ` · <span data-live-workbytes>${escapeHtml(used)}</span>` : "";
    // The disk's kind, as the system says it: a spinning one is said in red, as what stalls the engines that need a fast disk; no word, the hint of what they need.
    const disk = line.workSpins === true
      ? `<span class="mdisk-warn" data-t="node-cache-work-hdd" data-t-id="${this.id}">${CaravanIcon.html("warn")} ${escapeHtml(t("modelDiskWorkHdd"))}</span>`
      : line.workSpins === false ? "" : fast;
    const short = line.workShortBytes === null ? ""
      : `<span class="mdisk-warn" data-t="node-cache-work-short" data-t-id="${this.id}">${CaravanIcon.html("warn")} ${escapeHtml(t("modelDiskWorkShort", { free: MachineSize.bytes(line.workDisk.freeBytes), room: MachineSize.bytes(line.workShortBytes) }))}</span>`;
    const wear = `<span class="mdisk-hint" data-t="node-cache-work-wear" data-t-id="${this.id}">${escapeHtml(t("modelDiskWorkWear"))}</span>`;
    // Said in words as well as by the card: the cache's switch above looked as if it turned the SSD cache off too (the owner, 2026-11-03: "it scares").
    const apart = `<span class="mdisk-hint" data-t="node-cache-work-apart" data-t-id="${this.id}">${escapeHtml(t("modelDiskWorkApart"))}</span>`;
    return `<div class="mdisk-row" data-t="node-cache-work" data-t-id="${this.id}" data-t-state="chosen">`
      + `<div class="mdisk-row-head"><span class="mdisk-label" title="${escapeHtml(help)}">${escapeHtml(t("modelDiskWorkLabel"))}${size}</span>`
      + `<span class="mdisk-actions">${this.button(t("modelCacheDirChange"), "node-cache-work-set", "cache-work", help)}`
      + `${this.removeButton("node-cache-work-remove", "cache-work-remove", t("modelDiskWorkRemoveHelp"))}</span></div>`
      + `${this.path(work.dir)}${this.workLimitHtml()}${this.workDiskHtml()}${this.inventoryHtml()}${disk}${short}${apart}${wear}</div>`;
  }

  /** The whole disk under the work folder, as one bar (issue #34, the owner: «тут надо писать и показывать шкалу занятости
   *  всего диска. чтобы видно и не отмеченное место вне диапазона»): the models, the rest of the folder, what else lies on
   *  the disk outside the folder (hatched — unmarked), and the free track; the «at most» limit stands as a tick over them.
   *  The same idea as the disk card on /models (#25). No measurement → no bar, never a zero one. */
  workDiskHtml() {
    const line = this.line;
    const disk = line.workDisk;
    if (!disk) return "";
    const total = disk.totalBytes;
    const free = Math.max(0, disk.freeBytes);
    const folder = Number.isFinite(line.workBytes) ? Math.max(0, line.workBytes) : null;
    const models = folder === null ? 0 : Math.min(folder, Math.max(0, line.workModelsBytes || 0));
    const rest = folder === null ? 0 : folder - models;
    const other = Math.max(0, total - free - (folder ?? 0));
    const pct = (bytes) => Math.round((bytes / total) * 1000) / 10;
    const budget = line.workBudgetGb;
    const limit = budget === null ? ""
      : `<span class="mdisk-work-limit" style="left:${Math.min(100, pct(budget * ModelCacheLine.GIB))}%" title="${escapeHtml(t("modelDiskWorkLimit"))} ${escapeHtml(MachineSize.bytes(budget * ModelCacheLine.GIB))}"></span>`;
    // Each figure says what it is (issue #91): the disk's free of its whole, then what lies on it outside the folder.
    const outside = other > 0 ? ` · ${t("modelDiskWorkOutside", { size: MachineSize.bytes(other) })}` : "";
    const label = t("modelDiskWorkDiskFree", { free: MachineSize.bytes(free), total: MachineSize.bytes(total) }) + outside;
    return `<div class="mdisk-work-disk" data-t="node-cache-work-disk" data-t-id="${this.id}">`
      + `<div class="mdisk-work-bar" role="img" aria-label="${escapeHtml(label)}">`
      + `<i class="is-models" style="width:${pct(models)}%"></i><i class="is-rest" style="width:${pct(rest)}%"></i><i class="is-other" style="width:${pct(other)}%"></i>${limit}</div>`
      + `<div class="mdisk-figures">${escapeHtml(label)}</div></div>`;
  }

  /** Models and their quants, with a progress bar only until all split parts landed. The picked model's row stands open
   *  and lit (issue #35, the owner: «эту строку отобразить и подсветить… и остальные модели свернутыми»); a picked model
   *  the folder does not hold yet is said as not on disk yet — it loads with the launch. The rest fold to their heads,
   *  quant, size and state staying there, and open on a press of the caret. */
  inventoryHtml() {
    const rows = this.line.workInventory;
    if (rows === null) return `<p class="mdisk-note">${escapeHtml(t("cacheQuantUnknown"))}</p>`;
    const modelOf = (name) => name.split("/")[0];
    const picked = this.picked;
    const synthetic = picked && !rows.some((row) => modelOf(row.name) === picked)
      ? `<div class="mdisk-quant is-picked" data-work-quant="${escapeHtml(picked)}"><div class="mdisk-quant-head"><div><strong>${escapeHtml(picked)}</strong>`
        + `<span class="mdisk-quant-state">${escapeHtml(t("modelDiskWorkNotYet"))}</span></div></div></div>`
      : "";
    if (!rows.length && !synthetic) return `<p class="mdisk-note">${escapeHtml(t("modelDiskWorkNoModels"))}</p>`;
    return `<div class="mdisk-inventory" data-work-inventory="${this.id}">${synthetic}${rows.map((row) => this.quantRow(row, modelOf(row.name) === picked)).join("")}</div>`;
  }

  /** One quant of the work folder: its head always says the model, the quant, the state and the size; the progress stands
   *  under it only while the row is open — the picked one always is, the rest on a press of the caret. */
  quantRow(row, isPicked) {
    const name = escapeHtml(row.name);
    const pieces = row.name.split("/");
    const quant = pieces.pop();
    // The name reads as the Models list reads it (issue #37, the owner: «должно быть как слева, такой формат»): the model
    // itself in the head, its repository small under it as author/model — never the inverted model/author.
    const model = pieces[0] ?? "";
    const repo = pieces[1] ? `${pieces[1]}/${model}` : "";
    const state = row.loading ? "cacheQuantLoading" : row.complete ? "cacheQuantReady" : "cacheQuantIncomplete";
    const busy = row.loading !== false || row.inUse !== false;
    const open = isPicked || ModelCacheLine.workQuantOpen.has(row.name);
    const progress = open && row.complete === false && Number.isInteger(row.totalFiles) && row.totalFiles > 0
      ? `<div class="mdisk-quant-progress"><progress max="${row.totalFiles}" value="${Number.isFinite(row.progressParts) ? row.progressParts : row.completeFiles}" aria-label="${escapeHtml(t("cacheQuantParts"))}"></progress>`
        + `<span>${escapeHtml(t("cacheQuantProgress", { done: row.completeFiles, total: row.totalFiles }))}</span></div>` : "";
    return `<div class="mdisk-quant${isPicked ? " is-picked" : ""}${open ? "" : " is-shut"}" data-work-quant="${name}"><div class="mdisk-quant-head">`
      + `<button type="button" class="mdisk-quant-toggle" data-work-quant-toggle="${name}" aria-expanded="${open}" title="${escapeHtml(t(open ? "modelDiskQuantShut" : "modelDiskQuantOpen"))}"><span aria-hidden="true">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span></button>`
      + `<button type="button" class="mdisk-quant-pick" data-machine-model-choose="${escapeHtml(model)}" data-t="machine-model-choose" data-t-id="${escapeHtml(model)}" aria-pressed="${isPicked}" title="${escapeHtml(t("machineModelsHint"))}"><strong>${escapeHtml(model)}</strong>`
      + (repo ? `<small class="mdisk-quant-repo" title="${escapeHtml(repo)}">${repo.split("/").map((part) => escapeHtml(part)).join("/<wbr>")}</small>` : "")
      + `<span class="mdisk-quant-state">${escapeHtml(quant)} · ${escapeHtml(t(state))}${row.inUse ? ` · ${escapeHtml(t("cacheQuantInUse"))}` : ""}</span></button>`
      + `<span class="mdisk-quant-size" data-live-quantbytes>${escapeHtml(MachineSize.bytes(row.bytes))}</span>`
      + `<button type="button" class="ui-btn ui-btn--quiet" data-work-quant-delete="${name}"${busy || !this.admin ? " disabled" : ""} title="${escapeHtml(t(busy ? "cacheQuantStopFirst" : "cacheQuantDeleteTitle"))}">${escapeHtml(t("deleteAction"))}</button></div>${progress}</div>`;
  }

  /** «не больше ≈916 GB»: the bound the machine's disk puts on this limit (#164). The number is the scout's, out of the
   *  same report the figure next to it came from — the page counts no bound of its own, so the hint here and the scout's
   *  refusal of a bigger number cannot disagree. Nothing when the machine did not name a bound: the disk was not measured,
   *  and a ceiling nobody measured would be drawn, not said. */
  maxNote(bytes) {
    return bytes === null ? ""
      : `<span class="mdisk-note" data-t="node-cache-limit-max" data-t-id="${this.id}">`
        + `${escapeHtml(t("modelCacheLimitMax", { size: MachineSize.bytes(bytes) }))}</span>`;
  }

  /** What the engines' models take, with their names in the tip, and the box of the limit over them, in GB as the cache's budget is. */
  workLimitHtml() {
    if (!this.admin) return "";
    const line = this.line;
    if (line.workBudgetGb === null) return "";
    const help = t("modelDiskWorkLimitHelp");
    const names = line.workModels.map((row) => `${row.name} · ${MachineSize.bytes(row.bytes)}`).join("\n");
    const models = line.workModelsBytes === null ? ""
      : `<span class="mdisk-note" title="${escapeHtml(names || t("modelDiskWorkNoModels"))}" data-live-workmodels>${escapeHtml(t("modelDiskWorkModels", { size: MachineSize.bytes(line.workModelsBytes) }))}</span>`;
    return `<div class="mdisk-setting">${models}<span class="mdisk-budget" title="${escapeHtml(help)}"><span>${escapeHtml(t("modelDiskWorkLimit"))}</span>`
      + `<input type="number" class="cache-budget" min="1" step="1" inputmode="numeric" value="${line.workBudgetGb}" aria-label="${escapeHtml(help)}"`
      + ` data-t="node-cache-work-budget" data-t-id="${this.id}" data-cache-work-budget="${this.id}"><span>${escapeHtml(MachineSize.unit)}</span>${this.maxNote(line.workBudgetMaxBytes)}</span></div>`;
  }

  /** Where a machine whose cache is off reads its models: through the controller, or a folder where the library is mounted (the card's row, model-cache.js readsHtml, drawn as a row). */
  readsRow() {
    const line = this.line;
    if (!line.switches) return "";
    const help = t("modelCacheLibraryHelp");
    if (line.through) {
      return this.row({ testName: "node-cache-library", state: "through", label: t("modelCacheLibraryLabel"),
                        value: `<span class="mdisk-note">${escapeHtml(t("modelCacheThroughWord"))}</span>`,
                        buttons: this.button(t("modelCacheUseFolder"), "node-cache-library-set", "cache-library", help) });
    }
    const back = line.canThrough ? this.button(t("modelCacheUseThrough"), "node-cache-through", "cache-through", t("modelCacheThroughHelp")) : "";
    const value = line.library ? this.path(line.library) : `<span class="mdisk-note">${escapeHtml(t("modelCacheLibraryNotSet"))}</span>`;
    return this.row({ testName: "node-cache-library", state: "folder", label: t("modelCacheLibraryLabel"), value,
                      buttons: this.button(t("modelCacheDirChange"), "node-cache-library-set", "cache-library", help) + back });
  }

  /** How far a move is, in words. */
  movingWords() {
    const moving = this.line.moving;
    if (!moving) return "";
    const what = t(moving.what === "cache" ? "modelDiskWhatCache" : "modelDiskWhatWork");
    return t("modelDiskMoving", { what, to: moving.to, done: this.line.size(moving.doneBytes), total: this.line.size(moving.totalBytes) });
  }

  /** The share of a move done, in percent; 0 before the first byte. */
  static share(moving) {
    return moving && moving.totalBytes > 0 ? Math.min(100, Math.round((moving.doneBytes / moving.totalBytes) * 10000) / 100) : 0;
  }

  /** A folder's files on their way: what moves where, how far, and a bar of it — one segment always drawn, so that the patch has it to widen from 0. */
  movingRow() {
    const moving = this.line.moving;
    if (!moving) return "";
    return `<div class="mdisk-moving" data-t="node-cache-moving" data-t-id="${this.id}" data-t-state="${escapeHtml(moving.what)}">`
      + `<span class="mdisk-note" data-live-movewords>${escapeHtml(this.movingWords())}</span>`
      + `<div class="ui-meter-bar" role="img" aria-label="${escapeHtml(this.movingWords())}"><span class="ui-meter-seg" data-live-moveshare style="width: ${ModelDisk.share(moving)}%"></span></div></div>`;
  }

  /** Why the last move did not happen, until the next one. */
  errorRow() {
    const words = this.line.moveError;
    return words ? `<div class="mdisk-error" data-t="node-cache-move-error" data-t-id="${this.id}">${escapeHtml(t("modelDiskMoveFailed", { words }))}</div>` : "";
  }

  /** The files the scout did not download, with the button that deletes them after a question (the same hooks as the card's line). */
  foreignRow() {
    const foreign = this.line.foreign;
    if (!foreign) return "";
    return `<div class="mdisk-foreign" data-t="node-cache-foreign" data-t-id="${this.id}" title="${escapeHtml(`${t("modelCacheForeignHelp")}\n${this.line.folders()}`.trim())}">`
      + `<span class="mdisk-note">${escapeHtml(t("modelCacheForeign", { n: foreign.files, size: this.line.size(foreign.bytes) }))}</span>`
      + this.button(t("modelCacheDeleteBtn"), "node-cache-delete", "cache-delete-foreign") + `</div>`;
  }

  /** The head: the cache's name, on or off, and what it can be told — Clear while it holds something, the switch. */
  headHtml() {
    const line = this.line;
    const actions = !line.switches ? ""
      : line.off ? this.button(t("modelCacheTurnOn"), "node-cache-on", "cache-on", t("modelCacheOnHelp"))
      : (line.heldBytes ? this.button(t("modelCacheClear"), "node-cache-clear", "cache-clear", t("modelCacheClearHelp")) : "")
        + this.button(t("modelCacheTurnOff"), "node-cache-off", "cache-off", t("modelCacheOffHelp"));
    const state = line.switches ? new Badge({ tone: line.off ? "idle" : "good", text: t(line.off ? "modelCacheOffWord" : "modelDiskOnWord") }).html() : "";
    // Off, the block folds to this compact line until the caret is pressed (issue #61): the disk, the figures and the rows hide under it.
    const open = ModelCacheLine.cacheOffOpen.has(this.id);
    const fold = !line.shared && line.off && line.switches
      ? `<button type="button" class="mdisk-fold" data-t="node-cache-fold" data-t-id="${this.id}" data-cache-fold="${this.id}" aria-expanded="${open}" title="${escapeHtml(t(open ? "collapse" : "expand"))}"><span aria-hidden="true">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span></button>`
      : "";
    return `<div class="mdisk-head">${fold}<span class="mdisk-name" title="${escapeHtml(t(line.shared ? "diskPolicy" : "modelCacheKeepHelp"))}">${escapeHtml(t("modelCacheHead"))}</span>${state}`
      + `${actions ? `<span class="mdisk-actions">${actions}</span>` : ""}</div>`;
  }

  /** What moves with every chunk, written again in place — the disk's bar, a move's words and bar — as the figures are: they never redraw the page (the card's rule, model-cache.js
   *  fingerprint). A bar whose parts came or went is drawn again by the fingerprint instead. */
  static patch(nodeEl, n) {
    const disk = ModelDisk.of(n);
    if (disk.line.shared) DiskActions.patch(nodeEl, disk);
    const figures = disk.meterParts();
    const segs = [...(nodeEl?.querySelector?.("[data-live-diskbar]")?.querySelectorAll(".ui-meter-seg") || [])];
    const cut = figures ? Meter.cut(figures.total, figures.parts) : null;
    if (cut && cut.length === segs.length) cut.forEach(({ width }, i) => ModelDisk.widen(segs[i], width));
    const words = nodeEl?.querySelector?.("[data-live-movewords]");
    const said = disk.movingWords();
    if (words && said && words.textContent !== said) words.textContent = said;
    ModelDisk.widen(nodeEl?.querySelector?.("[data-live-moveshare]"), ModelDisk.share(disk.line.moving));
    // What the SSD cache holds grows with every chunk of a copy into it.
    const line = disk.line;
    ModelDisk.say(nodeEl?.querySelector?.("[data-live-workbytes]"), disk.usedWords());
    ModelDisk.say(nodeEl?.querySelector?.("[data-live-workmodels]"), line.workModelsBytes === null ? "" : t("modelDiskWorkModels", { size: MachineSize.bytes(line.workModelsBytes) }));
    nodeEl?.querySelectorAll?.("[data-work-quant]").forEach((element) => {
      const row = line.workInventory?.find((item) => item.name === element.dataset.workQuant);
      if (row) {
        ModelDisk.say(element.querySelector("[data-live-quantbytes]"), MachineSize.bytes(row.bytes));
        const bar = element.querySelector("progress");
        if (bar && Number.isFinite(row.progressParts)) bar.value = row.progressParts;
      }
    });
  }

  /** Words written again in place, when there are any and they changed. */
  static say(el, words) {
    if (el && words && el.textContent !== words) el.textContent = words;
  }

  static widen(seg, width) {
    const w = `${width}%`;
    if (seg && seg.style.width !== w) seg.style.width = w;
  }

  /** A move under way, in the card of the folder that moves. */
  movingIn(what) {
    return this.line.moving?.what === what ? this.movingRow() : "";
  }

  /** The SSD cache as a card of its own beside the cache's, not a row under its switch: Turn off and Clear are the cache's and never touch it (the owner,
   *  2026-11-03: "the cache of ordinary models and of Strata's must be apart, and the cache's Turn off must not touch Strata"). */
  workCard() {
    const work = this.line.work;
    if (!work) return "";
    return `<div class="mdisk mdisk--work${work.chosen ? "" : " mdisk--bad"}" data-t="node-strata" data-t-id="${this.id}">${this.workRow()}${this.movingIn("work")}</div>`;
  }

  /** The engine's own data folders (issue #258): what an engine wrote outside the library — Strata's draft layer and packs — named by the operator, weighed by the scout,
   *  never touched by the caravan: no move, no delete, only the list and the weight, so the disk's weight the library does not account for is explained. A folder that is
   *  gone is named as gone, not weighed as zero. A scout from before the folders gets no card. */
  engineDataCard() {
    const line = this.line;
    const data = line.engineData;
    if (!data) return "";
    const rows = line.engineDataDirs;
    const help = t("modelDiskEngineDataHelp");
    const total = Number.isFinite(data.bytes) ? ` · ${escapeHtml(MachineSize.bytes(data.bytes))}` : "";
    const head = `<div class="mdisk-row-head"><span class="mdisk-label" title="${escapeHtml(help)}">${escapeHtml(t("modelDiskEngineDataLabel"))}${total}</span>`
      + `<span class="mdisk-actions">${this.button(t(rows.length ? "modelCacheDirChange" : "modelDiskEngineDataName"), "node-engine-data-set", "engine-data", help)}</span></div>`;
    const body = rows.length
      ? rows.map((row) => {
        const weight = row.exists && Number.isFinite(row.bytes)
          ? `<span class="mdisk-note">${escapeHtml(MachineSize.bytes(row.bytes))}${Number.isFinite(row.files) ? ` · ${escapeHtml(t("modelDiskEngineDataFiles", { n: row.files }))}` : ""}</span>`
          : row.exists ? "" : `<span class="mdisk-warn">${escapeHtml(t("modelDiskEngineDataGone"))}</span>`;
        return `<div class="mdisk-enginedata-row" data-t="node-engine-data-dir" data-t-id="${this.id}">${this.path(row.dir)}${weight}</div>`;
      }).join("")
      : `<span class="mdisk-note">${escapeHtml(t("modelDiskEngineDataUnset"))}</span>`;
    return `<div class="mdisk mdisk--enginedata" data-t="node-engine-data" data-t-id="${this.id}"><div class="mdisk-row">${head}${body}</div></div>`;
  }

  html() {
    const line = this.line;
    if (!line.drawn) return "";
    if (line.shared) return new DiskShelf(this).html();
    // Off, the block keeps only its compact line until the caret is pressed (issue #61): the disk, the figures and the rows — the reads-from and
    // the foreign files — hide, and the fold survives the redraws (ModelCacheLine.cacheOffOpen). On, it stands in full as before.
    const folded = line.off && !ModelCacheLine.cacheOffOpen.has(this.id);
    const figures = `<div class="mdisk-figures" data-t="node-cache-figures" data-t-id="${this.id}" data-live-cachefigures>${escapeHtml(line.figures())}</div>`;
    // Off, the cache keeps no copies: no rule and no folder for them, and where the models are read from instead.
    const cache = line.off ? this.readsRow() : `${this.settingRow()}${this.folderRow()}`;
    const body = folded ? "" : `${this.meterHtml()}${figures}<div class="mdisk-rows">${cache}${this.movingIn("cache")}${this.foreignRow()}</div>`;
    const cacheCard = `<div class="mdisk" data-t="node-cache" data-t-id="${this.id}" data-t-state="${line.off ? "off" : "on"}">${this.headHtml()}${body}</div>`;
    // The last move's failure says no folder of its own: it stands under both cards.
    return `<div class="mdisk-stack">${cacheCard}${this.workCard()}${this.engineDataCard()}${this.errorRow()}</div>`;
  }
}
