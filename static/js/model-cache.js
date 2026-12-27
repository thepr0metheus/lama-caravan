import { BOARD_VIEW } from "./board-view.js";
// A reserve covers a whole disk. Only legacy scouts still accept per-folder budgets or counts.
import { MachineSize } from "./machine-size.js";
import { ShelfGroup } from "./shelf-group.js";
import { RackGauge } from "./rack-gauge.js";
import { CaravanIcon } from "./caravan-icons.js";
import { appConfirm, appConfirmChoice, appConfirmFields, appPrompt } from "./dialogs.js";
import { t } from "./i18n.js";
import { LastCopy } from "./last-copy.js";
import { LibraryFolder } from "./library-folder.js";
import { topology, ui } from "./state.js";
import { Units } from "./units.js";
import { api, escapeHtml, fmtGb, fmtSpace, toast } from "./utils.js";
export class ModelCacheLine {
  static KEEPS = [1, 2, 3, 4, 5];

  static DISK_LOW_USED_PCT = 90;

  constructor(node, machine = BOARD_VIEW.isMachine) {
    this.machine = machine;
    this.id = String(node?.id ?? "");
    this.name = String(node?.name || node?.id || "");
    // The machine's system as its scout says it (darwin, linux), "" when it says none: where a share is mounted there differs.
    this.platform = String(node?.platform || "");
    const facts = node?.modelCache;
    this.facts = facts && typeof facts === "object" && Number.isInteger(facts.keep) && facts.keep > 0 ? facts : null;
  }

  static of(node, machine) { return new ModelCacheLine(node, machine); }

  /** Inventory and fileFacts belong to a shelf, even when both folders share a disk. */
  get shelves() {
    if (!this.facts) return [];
    const shelves = [["cache", ModelCacheLine.shelf(this.facts)]];
    if (this.work?.chosen) shelves.push(["work", ModelCacheLine.shelf(this.work)]);
    return shelves;
  }

  get shared() { return this.facts?.reserveBytes === RackGauge.reserve; }

  canDelete(row) {
    if (row?.inUse !== false || row.loading !== false) return false;
    if (!this.shared) return true;
    if (!this.counts) {
      this.counts = new Map();
      for (const item of this.workInventory || []) this.counts.set(item.name, (this.counts.get(item.name) || 0) + 1);
    }
    return this.work?.chosen === true && row.complete === true && row.held === false && row.files?.length > 0
      && Number.isSafeInteger(row.bytes) && row.bytes >= 0 && this.counts.get(row.name) === 1;
  }

  size(bytes) { return this.shared ? RackGauge.folderSize(bytes) : fmtGb(bytes ?? 0, this.machine ? MachineSize.unit : Units.word("GB")); }

  get drawn() { return this.facts !== null; }

  get foreign() {
    const f = this.facts?.foreign;
    return f && Number.isFinite(f.files) && f.files > 0 && Number.isFinite(f.bytes) ? f : null;
  }

  /** A null budget means none chosen. Older scouts lack the field. */
  get budgets() {
    return !!this.facts && "budgetBytes" in this.facts;
  }

  get switches() {
    return !!this.facts && typeof this.facts.off === "boolean";
  }

  get off() { return this.facts?.off === true; }

  /** Where the library lies on this machine, as its scout was told; "" while it was not. */
  get library() {
    return String(this.facts?.library || "");
  }

  /** Whether a model comes through the controller with the cache off, and no folder of the library is read. */
  get through() {
    return this.facts?.through === true;
  }

  /** Whether this machine can read a model that way. A scout that does not say cannot: the way is offered to none that may refuse it. */
  get canThrough() {
    return this.facts?.canThrough === true;
  }

  /** The budget the scout keeps, in whole GB as the box shows it, or null while none is chosen. */
  get budgetGb() {
    const bytes = this.facts?.budgetBytes;
    return Number.isFinite(bytes) && bytes > 0 ? Math.round(bytes / ModelCacheLine.GIB) : null;
  }

  /** The most this budget may be on the disk the cache lies on, in bytes, as the scout that stands on that disk says it
   *  (#164). Null when the machine did not name a bound — and the page then says nothing about a ceiling it does not
   *  know, while the scout still refuses a number its disk cannot give. */
  get budgetMaxBytes() {
    const bytes = this.facts?.budgetMaxBytes;
    return Number.isFinite(bytes) && bytes > 0 ? bytes : null;
  }

  /** The folder the cache is in (2.38), or "" when the scout does not say — and then nothing offers to move it. */
  get folder() {
    const dir = this.facts?.dir;
    return typeof dir === "string" && dir.startsWith("/") ? dir : "";
  }

  /** Whether the cache lies in a folder the operator chose, not where it lies by itself: only such a folder can be removed. */
  get cacheChosen() {
    return this.facts?.dirChosen === true;
  }

  /** Where the cache goes back to when the chosen folder is removed, as the scout says it; "" when it does not say. */
  get ownFolder() {
    const dir = this.facts?.dirOwn;
    return typeof dir === "string" && dir.startsWith("/") ? dir : "";
  }

  get work() {
    const w = this.facts?.work;
    return w && typeof w.dir === "string" && w.dir.startsWith("/") && typeof w.chosen === "boolean" ? w : null;
  }

  /** What the folder holds — the engines' models and what their cells made from them — in bytes, or null when the scout did not measure it. */
  get workBytes() {
    const bytes = this.work?.bytes;
    return Number.isFinite(bytes) && bytes >= 0 ? bytes : null;
  }

  /** What the engines' models there take, in bytes, or null when the scout did not say (an older one keeps no models there). */
  get workModelsBytes() {
    const bytes = this.work?.modelsBytes;
    return Number.isFinite(bytes) && bytes >= 0 ? bytes : null;
  }

  /** What the cells made from their models on the folder (their packs), in bytes, or null when the scout did not say. */
  get workMadeBytes() {
    const bytes = this.work?.madeBytes;
    return Number.isFinite(bytes) && bytes >= 0 ? bytes : null;
  }

  /** The library-relative names the machine holds a copy of on its cache (issue #170), as the scout read them off its cache: {files, more}, `more`
   *  when the cache holds more names than one report carries — a name missing from such a list says nothing. Null when the scout said no list. */
  get copies() {
    const said = this.facts?.copies;
    return said && Array.isArray(said.files) ? { files: said.files.filter((name) => typeof name === "string" && name), more: said.more === true } : null;
  }

  /** The folder's limit over its models, in whole GB as the box shows it, or null for a scout that keeps none. */
  get workBudgetGb() {
    const bytes = this.work?.budgetBytes;
    return Number.isFinite(bytes) && bytes > 0 ? Math.round(bytes / ModelCacheLine.GIB) : null;
  }

  /** The most this folder's limit may be on its disk, in bytes, as the scout that stands on the disk says it (#164);
   *  null when the machine names no bound. */
  get workBudgetMaxBytes() {
    const bytes = this.work?.budgetMaxBytes;
    return Number.isFinite(bytes) && bytes > 0 ? bytes : null;
  }

  /** {free, total} of the folder's disk, or null when the scout did not measure it. */
  get workDisk() {
    const d = this.work?.disk;
    return d && Number.isFinite(d.freeBytes) && Number.isFinite(d.totalBytes) && d.totalBytes > 0 && d.freeBytes <= d.totalBytes ? d : null;
  }

  /** Whether the folder's disk spins — an HDD — as the system says it: true, false, or null where it does not say (a share, an older scout). */
  get workSpins() {
    const said = this.work?.rotational;
    return typeof said === "boolean" ? said : null;
  }

  /** The engines' models in the folder, biggest first, as the scout lists them: [{name, bytes}]. */
  get workModels() {
    const rows = this.work?.models;
    return Array.isArray(rows) ? rows.filter((row) => typeof row?.name === "string" && Number.isFinite(row.bytes)) : [];
  }

  /** Filter only for display. DiskPlan still receives the original, possibly incomplete ledger. */
  static group(row) {
    return typeof row?.name === "string" && row.name && Number.isFinite(row.bytes) && row.bytes >= 0
      && Array.isArray(row.files) && row.files.every(f => typeof f === "string" && f);
  }
  static shelf(source) {
    const rows = source?.inventory;
    const inventory = Array.isArray(rows) ? rows.filter(ModelCacheLine.group).map(row => new ShelfGroup(row)) : null;
    return { ...source, inventory, partial:inventory === null || inventory.length !== rows.length };
  }
  get workInventory() { return ModelCacheLine.shelf(this.work).inventory; }

  /** Only older scouts use a separate work budget. Use their reported bound. */
  get workShortBytes() {
    const disk = this.workDisk;
    const models = this.workModelsBytes;
    const budget = this.work?.budgetBytes;
    const max = this.workBudgetMaxBytes;
    if (this.shared || !disk || models === null || max === null || !Number.isFinite(budget) || budget <= 0 || budget <= max) return null;
    return Math.max(0, budget - models);
  }

  /** The engine's own data folders the operator named (issue #258): {dirs, bytes?, files?} as the scout weighed them, or null for a scout from before the folders. */
  get engineData() {
    const data = this.facts?.engineData;
    return data && Array.isArray(data.dirs) ? data : null;
  }

  /** The named folders as the scout says them: [{dir, exists, bytes?, files?}]; a row without a path or without its standing is no fact. */
  get engineDataDirs() {
    return (this.engineData?.dirs ?? []).filter((row) => typeof row?.dir === "string" && row.dir.startsWith("/") && typeof row.exists === "boolean");
  }

  /** A folder's files on their way: {what, to, doneBytes, totalBytes}, or null when none moves. */
  get moving() {
    const m = this.facts?.moving;
    return m && (m.what === "cache" || m.what === "work") && typeof m.to === "string" && Number.isFinite(m.doneBytes) && Number.isFinite(m.totalBytes) ? m : null;
  }

  /** The words of the last move that failed, or "". */
  get moveError() {
    return typeof this.facts?.moveError === "string" ? this.facts.moveError : "";
  }

  /** The box's choices: the scout's range, and the setting it reports if that is not in it (so the box never shows a setting it does not hold). */
  get choices() {
    const keep = this.facts?.keep;
    return ModelCacheLine.KEEPS.includes(keep) ? ModelCacheLine.KEEPS : [...ModelCacheLine.KEEPS, keep].sort((a, b) => a - b);
  }

  /** Bytes the scout says it holds in the cache, or null when it did not measure them. */
  get heldBytes() {
    const bytes = this.facts?.managedBytes;
    return Number.isFinite(bytes) ? bytes : null;
  }

  /** {free, total} of the cache folder's disk, or null when the scout could not measure it — or said what cannot be (more free than the disk holds). */
  get disk() {
    const d = this.facts?.disk;
    return d && Number.isFinite(d.freeBytes) && Number.isFinite(d.totalBytes) && d.totalBytes > 0 && d.freeBytes <= d.totalBytes ? d : null;
  }

  /** Whole percent of disk used. */
  get diskUsedPct() {
    const d = this.disk;
    return d ? Math.floor(((d.totalBytes - d.freeBytes) / d.totalBytes) * 100) : null;
  }

  /** Whether the disk is almost full. False for a disk nobody measured: the sign says only what the scout measured, and says nothing otherwise. */
  get diskLow() {
    const pct = this.diskUsedPct;
    return pct !== null && pct >= ModelCacheLine.DISK_LOW_USED_PCT;
  }

  /** The sign's words: "disk 94% full". */
  diskWords() {
    const pct = this.diskUsedPct;
    return pct === null ? "" : t("diskLowChip", { pct });
  }

  /** The sign for a machine's head: ⚠ and the words, with the rule in its tip — not the figures, which move with every download while a tip is written once. */
  diskChipHtml() {
    if (!this.diskLow) return "";
    const id = escapeHtml(this.id);
    return `<span class="node-disk-low" data-t="node-disk-low" data-t-id="${id}" title="${escapeHtml(t("diskLowTitle", { limit: ModelCacheLine.DISK_LOW_USED_PCT }))}">`
      + `${CaravanIcon.html("warn")} <span data-live-diskpct>${escapeHtml(this.diskWords())}</span></span>`;
  }

  /** What the cache holds and what the disk has left, as words — only the parts the scout measured: a part it did not is left out, not zero. */
  figures() {
    if (this.shared) return this.disk ? t("modelCacheFree", { free: RackGauge.folderSize(this.disk.freeBytes), total: RackGauge.folderSize(this.disk.totalBytes) }) : "";
    const held = this.heldBytes === null ? "" : t("modelCacheHeld", { size: this.size(this.heldBytes) });
    const space = this.machine ? MachineSize.bytes : fmtSpace;
    const disk = this.disk ? t("modelCacheFree", { free: space(this.disk.freeBytes), total: space(this.disk.totalBytes) }) : "";
    return [held, disk].filter(Boolean).join(" · ");
  }

  /** The folders of the foreign files, one to a line, biggest first as the scout lists them. */
  folders() {
    return (this.foreign?.folders || []).map((row) => `${row.folder} · ${this.size(row.bytes)}`).join("\n");
  }

  /** A gibibyte: the board's GB everywhere (fmtGb), so a budget of "100" is the 100 the figures beside it say. */
  static GIB = 2 ** 30;
  /** The work-folder quants the operator unfolded (issue #35): the picked model's row stands open without being asked;
   *  the rest keep their head until a press of the caret, and the fold survives the page's redraws. */
  static workQuantOpen = new Set();

  /** The machines whose off cache the operator unfolded (issue #61): off, the block keeps only its compact line — the name, Off and Turn on —
   *  until a press of the caret; the disk, the reads-from and the foreign files hide, and the fold survives the page's redraws. */
  static cacheOffOpen = new Set();

  /** Redraw structural changes. Byte counters are patched in place. */
  fingerprint() {
    if (!this.drawn) return "-";
    const foreign = this.foreign ? `${this.foreign.files}/${this.foreign.bytes}` : "none";
    const shelves = this.shared ? JSON.stringify([this.facts.disk?.mount, this.facts.disk?.device, this.work?.disk?.mount, this.work?.disk?.device,
      ...this.shelves.map(([, shelf]) => [shelf.partial, shelf.inventory?.map((group) => group.standing)])]) : "";
    const budget = this.budgets ? `b${this.budgetGb ?? "-"}` : "";
    const held = this.switches && this.heldBytes ? "h" : "";
    const work = this.work
      ? `${this.work.chosen ? "w" : "c"}${this.work.dir}:${this.workBudgetGb ?? "-"}:${this.workSpins ?? "?"}:${this.workModels.map((row) => row.name).join("|")}:${this.workShortBytes === null ? "" : "short"}`
      : "";
    // How far a move is moves with every chunk, as the figures do: patched in place (model-disk.js ModelDisk.patch), not drawn again.
    const moving = this.moving ? `${this.moving.what}>${this.moving.to}` : "";
    return `${shelves}${this.facts.keep}${budget}:${foreign}:${this.heldBytes === null ? 0 : 1}${this.disk ? 1 : 0}${this.diskLow ? "!" : ""}:${this.folder}${this.cacheChosen ? "*" : ""}:${this.off ? `off:${this.library}` : held}${this.through ? ":through" : ""}${this.canThrough ? ":can" : ""}`
      + `:${work}:${moving}:${this.moveError ? "e" : ""}:${JSON.stringify(this.shared ? null : this.workInventory?.map(({ name, files, complete, loading, inUse }) => ({ name, files, complete, loading, inUse })) ?? null)}`
      // The engine's own data folders (issue #258) change only when an engine writes — a setup, not a serving chunk — so their weight is drawn again with the list, not patched.
      + `:${JSON.stringify(this.engineData ? this.engineDataDirs.map(({ dir, exists, bytes, files, disk }) => ({ dir, exists, bytes, files, mount:disk?.mount, device:disk?.device, total:disk?.totalBytes })) : null)}`
      + `:${this.foldsOpened()}`;
  }

  /** Reopen the same controls after a redraw. */
  foldsOpened() {
    const block = this.off && ModelCacheLine.cacheOffOpen.has(this.id) ? "open" : "";
    const quants = (this.workInventory || []).map((row) => row.name).filter((name) => ModelCacheLine.workQuantOpen.has(name));
    return `${block}/${quants.join("|")}`;
  }

  /** Where a machine whose cache is off reads its models. By default through the controller; a folder where the library is mounted is the operator's word (the owner, 2026-11-02). With the cache on a model
   *  comes through the controller anyway and no such folder matters: this row made the owner ask what it was for. */
  readsHtml(id) {
    const label = `<span class="cache-dir-label">${escapeHtml(t("modelCacheLibraryLabel"))}</span>`;
    const row = (place, button) => `<div class="cache-dir" data-t="node-cache-library" data-t-id="${id}" data-t-state="${this.through ? "through" : "folder"}">${label}${place}${button}</div>`;
    const folderButton = (word) => `<button type="button" class="cache-dir-change" data-t="node-cache-library-set" data-t-id="${id}" data-cache-library="${id}" title="${escapeHtml(t("modelCacheLibraryHelp"))}">${escapeHtml(t(word))}</button>`;
    if (this.through) return row(`<code class="cache-dir-path">${escapeHtml(t("modelCacheThroughWord"))}</code>`, folderButton("modelCacheUseFolder"));
    const back = this.canThrough
      ? `<button type="button" class="cache-dir-change" data-t="node-cache-through" data-t-id="${id}" data-cache-through="${id}" title="${escapeHtml(t("modelCacheThroughHelp"))}">${escapeHtml(t("modelCacheUseThrough"))}</button>`
      : "";
    return row(`<code class="cache-dir-path" dir="ltr" title="${escapeHtml(this.library)}">${escapeHtml(this.library || t("modelCacheLibraryNotSet"))}</code>`, folderButton("modelCacheDirChange") + back);
  }

  html() {
    if (!this.drawn) return "";
    const id = escapeHtml(this.id);
    if (ui.accountRole !== "admin") return `<div class="cache-line"><span data-live-cachefigures>${escapeHtml(this.figures())}</span></div>`;
    const keep = this.facts.keep;
    const options = this.choices.map((n) => `<option value="${n}"${n === keep ? " selected" : ""}>${n}</option>`).join("");
    const help = escapeHtml(t(this.shared ? "diskPolicy" : "modelCacheKeepHelp"));
    const foreign = this.foreign;
    const line = foreign
      ? `<div class="cache-foreign" data-t="node-cache-foreign" data-t-id="${id}" title="${escapeHtml(`${t("modelCacheForeignHelp")}\n${this.folders()}`.trim())}">`
        + `<span class="cache-foreign-text">${escapeHtml(t("modelCacheForeign", { n: foreign.files, size: this.size(foreign.bytes) }))}</span>`
        + `<button type="button" class="cache-foreign-delete" data-t="node-cache-delete" data-t-id="${id}" data-cache-delete-foreign="${id}">`
        + `${escapeHtml(t("modelCacheDeleteBtn"))}</button></div>`
      : "";
    // The setting: the budget in GB where the scout keeps one (2.38), the last N models where it does not. The card has no room
    // for the bound the disk puts on the number (#164), so it is said in the hint of the field; the machine's page shows it in
    // words next to the box, and the scout refuses a bigger number either way.
    const budgetHelp = escapeHtml([t("modelCacheBudgetHelp", { n: keep }),
      this.budgetMaxBytes === null ? "" : t("modelCacheLimitMax", { size: this.size(this.budgetMaxBytes) })].filter(Boolean).join("\n"));
    const setting = this.budgets
      ? `<label class="cache-budget-label" title="${budgetHelp}"><span>${escapeHtml(t("modelCacheBudgetLabel"))}</span>`
        + `<input type="number" class="cache-budget" min="1" step="1" inputmode="numeric" value="${this.budgetGb ?? ""}"`
        + ` placeholder="${escapeHtml(t("modelCacheBudgetUnset", { n: keep }))}" data-t="node-cache-budget" data-t-id="${id}" data-cache-budget="${id}">`
        + `<span>${escapeHtml(this.machine ? MachineSize.unit : t("modelCacheGb"))}</span></label>`
      : `<label class="cache-keep-label" title="${help}"><span>${escapeHtml(t("modelCacheKeepLabel"))}</span>`
        + `<select class="cache-keep" data-t="node-cache-keep" data-t-id="${id}" data-cache-keep="${id}">${options}</select></label>`;
    // Where the cache is, and the button that moves it (2.38: the owner wants it on an HDD, not on the SSD's writes).
    const folder = this.folder
      ? `<div class="cache-dir" data-t="node-cache-dir" data-t-id="${id}"><span class="cache-dir-label">${escapeHtml(t("modelCacheDirLabel"))}</span>`
        // A path reads left to right in every language: in Arabic and Urdu its first "/" went to the end.
        + `<code class="cache-dir-path" dir="ltr" title="${escapeHtml(this.folder)}">${escapeHtml(this.folder)}</code>`
        + `<button type="button" class="cache-dir-change" data-t="node-cache-dir-change" data-t-id="${id}" data-cache-dir="${id}"`
        + ` title="${escapeHtml(t("modelCacheDirHelp"))}">${escapeHtml(t("modelCacheDirChange"))}</button></div>`
      : "";
    const title = `<span class="cache-title" title="${help}">${escapeHtml(t("modelCacheHead"))}</span>`;
    const figures = `<span class="cache-figures" data-t="node-cache-figures" data-t-id="${id}" data-live-cachefigures>${escapeHtml(this.figures())}</span>`;
    const library = this.switches && this.off ? this.readsHtml(id) : "";
    if (this.off) {
      return `<div class="cache-line is-off" data-t="node-cache" data-t-id="${id}" data-t-state="off">${title}`
        + `<span class="cache-off-word">${escapeHtml(t("modelCacheOffWord"))}</span>${figures}`
        + `<button type="button" class="cache-dir-change" data-t="node-cache-on" data-t-id="${id}" data-cache-on="${id}" title="${escapeHtml(t("modelCacheOnHelp"))}">${escapeHtml(t("modelCacheTurnOn"))}</button>`
        + `${library}${line}</div>`;
    }
    // Clear and the switch: only for a scout that can, and Clear only while there is something to clear.
    const clear = this.switches && this.heldBytes
      ? `<button type="button" class="cache-dir-change" data-t="node-cache-clear" data-t-id="${id}" data-cache-clear="${id}" title="${escapeHtml(t("modelCacheClearHelp"))}">${escapeHtml(t("modelCacheClear"))}</button>`
      : "";
    const turnOff = this.switches
      ? `<button type="button" class="cache-dir-change" data-t="node-cache-off" data-t-id="${id}" data-cache-off="${id}" title="${escapeHtml(t("modelCacheOffHelp"))}">${escapeHtml(t("modelCacheTurnOff"))}</button>`
      : "";
    return `<div class="cache-line" data-t="node-cache" data-t-id="${id}">${title}${this.shared ? "" : setting}${figures}${clear}${turnOff}${this.shared ? "" : folder}${line}</div>`;
  }

  /** The words for what the scout did when the setting was set: the setting, and the files that went with it — or why none did. */
  static keptWords(host, keep, answer) {
    const result = answer?.result || {};
    const kept = t("modelCacheKept", { host, n: result.keep ?? keep });
    if (result.waiting === true) return `${kept}. ${t("modelCacheNothingYet", { host })}`;
    return result.removed > 0 ? `${kept} · ${ModelCacheLine.freedWords(result)}` : kept;
  }

  static freedWords(result, line) {
    return t("modelCacheFreed", { size: line?.shared ? line.size(result?.freedBytes) : MachineSize.pageBytes(Number(result?.freedBytes) || 0), n: Number(result?.removed) || 0 });
  }

  /** The box was changed: tell the scout, say what it did, and draw what the controller now holds (`refresh`). A refusal is said in the scout's
   *  words, and the box goes back to the setting the controller holds: the controller's record did not change, so the board's redraw sees no
   *  structure moved and would leave the refused number in the box. */
  static async setKeep(box, refresh) {
    const hostId = box.dataset.cacheKeep || "";
    const keep = Number(box.value);
    const node = ModelCacheLine.nodeOf(hostId);
    box.disabled = true;
    try {
      const answer = await api("/api/topology/client-llama/cache-keep", { method: "POST", body: JSON.stringify({ hostId, keep }) });
      toast(ModelCacheLine.keptWords(node?.name || hostId, keep, answer));
    } catch (err) {
      toast(err.message);
      const held = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId)).facts?.keep;
      if (held !== undefined) box.value = String(held);
    }
    box.disabled = false;
    // A box that has the focus holds the board's redraw back until it lets go: the figures below it would stay as they were.
    box.blur();
    await refresh();
  }

  /** The budget box was changed (2.38): a whole number of GB is the budget, an empty box takes it off — the last N models rule again. A number
   *  that is no budget is said, and the box goes back to what the controller holds; the scout refuses any other in its own words. */
  static async setBudget(box, refresh) {
    const hostId = box.dataset.cacheBudget || "";
    const node = ModelCacheLine.nodeOf(hostId);
    const host = node?.name || hostId;
    const text = String(box.value || "").trim();
    const gb = text === "" ? null : Number(text);
    const held = () => { box.value = String(ModelCacheLine.of(ModelCacheLine.nodeOf(hostId)).budgetGb ?? ""); };
    if (gb !== null && !(Number.isInteger(gb) && gb >= 1)) {
      toast(t("modelCacheBudgetBad", { unit: BOARD_VIEW.isMachine ? MachineSize.unit : t("modelCacheGb") }));
      held();
      return;
    }
    box.disabled = true;
    try {
      const budgetBytes = gb === null ? null : gb * ModelCacheLine.GIB;
      const answer = await api("/api/topology/client-llama/cache-budget", { method: "POST", body: JSON.stringify({ hostId, budgetBytes }) });
      const said = gb === null ? t("modelCacheBudgetOff", { host }) : t("modelCacheBudgetSet", { host, size: MachineSize.pageBytes(budgetBytes) });
      const result = answer?.result || {};
      toast(result.waiting === true ? `${said}. ${t("modelCacheNothingYet", { host })}`
        : result.removed > 0 ? `${said} · ${ModelCacheLine.freedWords(result)}` : said);
    } catch (err) {
      toast(err.message);
      held();
    }
    box.disabled = false;
    box.blur();
    await refresh();
  }

  /** The limit box of the SSD cache was changed: a whole number of GB is the limit, an empty box gives the folder its own (300 GB). A number that is no limit is said, and
   *  the box goes back to what the controller holds; the scout refuses any other in its own words. */
  static async setWorkBudget(box, refresh) {
    const hostId = box.dataset.cacheWorkBudget || "";
    const host = ModelCacheLine.nodeOf(hostId)?.name || hostId;
    const text = String(box.value || "").trim();
    const gb = text === "" ? null : Number(text);
    const held = () => { box.value = String(ModelCacheLine.of(ModelCacheLine.nodeOf(hostId)).workBudgetGb ?? ""); };
    if (gb !== null && !(Number.isInteger(gb) && gb >= 1)) {
      toast(t("modelDiskWorkLimitBad"));
      held();
      return;
    }
    box.disabled = true;
    try {
      const answer = await api("/api/topology/client-llama/cache-work-budget", { method: "POST", body: JSON.stringify({ hostId, budgetBytes: gb === null ? null : gb * ModelCacheLine.GIB }) });
      const result = answer?.result || {};
      const said = t("modelDiskWorkLimitSet", { host, size: MachineSize.pageBytes(Number(result.budgetBytes) || 0) });
      toast(Number(result.removed) > 0 ? `${said} · ${ModelCacheLine.freedWords(result)}` : said);
    } catch (err) {
      toast(err.message);
      held();
    }
    box.disabled = false;
    box.blur();
    await refresh();
  }

  /** What the files of the folder a move leaves become: "move" — they go with it — or "delete"; null when the operator stepped back. Asked only when there is something there: an empty
   *  folder has nothing to carry, and is asked nothing. */
  static async carry({ title, detail, size, confirmLabel, line, facts = line?.facts }) {
    if (line?.shared && !Number.isSafeInteger(size)) { toast(t("diskPartial")); return null; }
    if (!(size > 0)) return "delete";
    return appConfirmChoice(t("modelDiskCarryQuestion", { size: line ? line.size(size) : MachineSize.pageBytes(size), last: LastCopy.before(facts, "modelLastCopiesKeepOld") }), {
      title, detail, confirmLabel, choice: "move", choiceLabel: t("modelDiskCarryWhat"),
      choices: [{ value: "move", label: t("modelDiskCarryMove") }, { value: "delete", label: t("modelDiskCarryDelete"), confirmLabel: t("deleteAction") }],
    });
  }

  /** What the scout said of a folder's change: a move under way, or what went — and nothing of what went when nothing did ("Freed 0.00 GB · files deleted: 0"
   *  read as a deletion on a folder that held nothing, 2026-11-03). */
  static changedWords(result, done, line) {
    if (result?.moving === true) return t("modelDiskMoveStarted", { dir: result.dir || "", size: line?.shared ? line.size(result.totalBytes) : MachineSize.pageBytes(Number(result.totalBytes) || 0) });
    return Number(result?.removed) > 0 ? `${done} · ${ModelCacheLine.freedWords(result, line)}` : done;
  }

  /** "Change…" by the cache's folder (2.38; the choice, 2026-11-03): the new folder asked, then what the files of the old one become — they go with it, or they are deleted. */
  static async moveFolder(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    if (!line.folder) return;
    const typed = await appPrompt(t("modelCacheDirPrompt", { host: line.name }),
      { value: line.folder, placeholder: "/mnt/hdd/llama-model-cache", confirmLabel: t("modelCacheDirNext") });
    const path = String(typed ?? "").trim();
    if (!path || path === line.folder) return;
    const how = await ModelCacheLine.carry({ line, title: t("modelCacheDirTitle"), detail: `${line.folder} → ${path}`, size: line.heldBytes, confirmLabel: t("modelCacheDirMove") });
    if (!how) return;
    await ModelCacheLine.sendFolder(line, "/api/topology/client-llama/cache-dir", { hostId, path, how }, t("modelCacheMoved", { host: line.name, dir: path }), refresh);
  }

  /** ✕ by a folder the operator chose for the cache: it goes back to the folder it lies in by itself, and what Caravan downloaded into the chosen one is deleted, after a question that names both. */
  static async removeFolder(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    if (!line.cacheChosen) return;
    const asked = await appConfirm(t("modelDiskCacheRemoveConfirm", { host: line.name, folder: line.folder, dir: line.ownFolder || "?", size: line.size(line.heldBytes),
                                                                      last: LastCopy.before(line.facts, "modelLastCopiesKeepFolder") }),
      { title: t("modelDiskCacheRemoveTitle"), confirmLabel: t("modelDiskRemove") });
    if (!asked) return;
    await ModelCacheLine.sendFolder(line, "/api/topology/client-llama/cache-dir", { hostId, path: "", how: "delete" }, t("modelCacheMoved", { host: line.name, dir: line.ownFolder || "?" }), refresh);
  }

  /** "Choose…" or "Change…" by the SSD cache: the folder asked, then — when the cells made something where they keep it now — whether it goes with them or is deleted. */
  static async chooseWork(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const work = line.work;
    if (!work) return;
    const typed = await appPrompt(t("modelDiskWorkPrompt", { host: line.name }),
      { value: work.chosen ? work.dir : "", placeholder: "/mnt/nvme/caravan/ssd-cache", confirmLabel: t("modelCacheDirNext") });
    const path = String(typed ?? "").trim();
    if (!path || (work.chosen && path === work.dir)) return;
    const how = await ModelCacheLine.carry({ line, title: t("modelDiskWorkTitle"), detail: `${work.dir} → ${path}`, size: line.workBytes, confirmLabel: t("modelCacheDirMove") });
    if (!how) return;
    await ModelCacheLine.sendFolder(line, "/api/topology/client-llama/cache-work", { hostId, path, how }, t("modelDiskWorkSet", { host: line.name, dir: path }), refresh);
  }

  /** ✕ by the SSD cache: what the cells made there is deleted, and the engines that need it do not start until another is chosen — said before, and done after a yes. */
  static async removeWork(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    if (!line.work?.chosen) return;
    const asked = await appConfirm(t("modelDiskWorkRemoveConfirm", { host: line.name, folder: line.work.dir, size: line.size(line.workBytes), last: LastCopy.before(line.facts, "modelLastCopiesKeepFolder") }),
      { title: t("modelDiskWorkRemoveTitle"), confirmLabel: t("modelDiskRemove") });
    if (!asked) return;
    await ModelCacheLine.sendFolder(line, "/api/topology/client-llama/cache-work", { hostId, path: "", how: "delete" }, t("modelDiskWorkRemoved", { host: line.name }), refresh);
  }

  /** "Name…" or "Change…" by the engine's own data folders (issue #258): the list asked, comma-separated; an empty list forgets them. Nothing is carried or deleted and no
   *  question of move or delete is asked: the folders are the engine's own, the caravan only shows and weighs them. */
  static async nameEngineData(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    if (!line.engineData) return;
    const now = line.engineDataDirs.map((row) => row.dir);
    const typed = await appPrompt(t("modelDiskEngineDataPrompt", { host: line.name }),
      { value: now.join(", "), placeholder: "~/Strata-data/mtp, ~/Strata-data/packs", confirmLabel: t("modelCacheDirNext") });
    if (typed === null || typed === undefined) return;
    const dirs = String(typed).split(/[,\n]/).map((path) => path.trim()).filter(Boolean);
    if (dirs.join("\n") === now.join("\n")) return;
    await ModelCacheLine.sendFolder(line, "/api/topology/client-llama/engine-data", { hostId, dirs }, t("modelDiskEngineDataSet", { host: line.name }), refresh);
  }

  /** A folder's change sent, what the scout did said, with the files of the library that stay in the folder it left, the page drawn again; a refusal said in the page's words
   *  — a folder that keeps the last copies of models — or in the scout's. */
  static async sendFolder(line, path, body, done, refresh) {
    try {
      const result = (await api(path, { method: "POST", body: JSON.stringify(body) }))?.result || {};
      LastCopy.say(ModelCacheLine.changedWords(result, done, line), result, (bytes) => line.size(bytes));
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** "Clear" was pressed: ask, naming how much goes and what becomes of the copies the library lacks, delete only after a yes, and name what stayed. */
  static async clear(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const asked = await appConfirm(t("modelCacheClearConfirm", { host: line.name, size: line.size(line.heldBytes), last: LastCopy.before(line.facts, "modelLastCopiesStay") }),
      { title: t("modelCacheClearTitle"), confirmLabel: t("modelCacheClear") });
    if (!asked) return;
    try {
      const result = (await api("/api/topology/client-llama/cache-clear", { method: "POST", body: JSON.stringify({ hostId }) }))?.result;
      LastCopy.say(ModelCacheLine.freedWords(result, line), result, (bytes) => line.size(bytes));
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** "Turn off…" was pressed. A machine that can read a model through the controller is asked nothing but the yes: no folder has to be mounted (the owner, 2026-11-02). One that cannot is asked where the
   *  library lies (libraryFor), and its scout looks at the folder first. The question names the folder as typed, what the scout found there, what a start will cost and what goes, and the cache turns
   *  off only after a yes. */
  static async turnOff(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const named = line.canThrough ? { path: "", seen: null } : await ModelCacheLine.libraryFor(line);
    if (!named) return;
    const library = named.path;
    const costs = t(library ? "modelCacheOffConfirm" : "modelCacheOffConfirmThrough", { host: line.name, size: line.size(line.heldBytes), last: LastCopy.before(line.facts, "modelLastCopiesStay") });
    const asked = await appConfirm(named.seen ? `${named.seen.words}\n\n${costs}` : costs,
      { title: t("modelCacheOffTitle"), ...(library ? { detail: library } : {}), confirmLabel: t("modelCacheTurnOff") });
    if (!asked) return;
    try {
      const answer = await api("/api/topology/client-llama/cache-off", { method: "POST", body: JSON.stringify({ hostId, off: true, library }) });
      const result = answer?.result || {};
      const said = library ? t("modelCacheIsOff", { host: line.name, library: result.library || library }) : t("modelCacheIsOffThrough", { host: line.name });
      LastCopy.say(`${said} · ${ModelCacheLine.freedWords(result, line)}`, result, (bytes) => line.size(bytes));
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** Where the library lies on a machine that cannot read a model through the controller (issue #119). One whose scout knows none is told so at once — with the cache off it would have nowhere to
   *  read models from — with the two ways there are: connect the library, or keep the cache on with its limit; the folder is asked only when the operator says he connected one. The question itself
   *  is LibraryFolder's: the folder looked at by the scout before it goes on. Resolves `{path, seen}`, or null when the operator stepped back. */
  static async libraryFor(line) {
    if (!line.library) {
      const limit = t(line.budgets ? "modelCacheBudgetLabel" : "modelCacheKeepLabel").replace(/[:：]\s*$/u, "");
      const connected = await appConfirm(t("modelCacheNoLibrary", { host: line.name, limit }),
        { title: t("modelCacheNoLibraryTitle"), danger: false, confirmLabel: t("modelCacheNameFolder"), cancelLabel: t("modelCacheKeepOn") });
      if (!connected) return null;
    }
    return LibraryFolder.ask(line, t("modelCacheDirNext"));
  }

  /** "Change…" by the library: nothing goes and nothing stops, so only where it lies is asked — and looked at by the scout first. The cache stays as it is. */
  static async nameLibrary(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const named = await LibraryFolder.ask(line, t("modelCacheLibrarySave"));
    const library = named?.path || "";
    if (!library || library === line.library) return;
    try {
      await api("/api/topology/client-llama/cache-off", { method: "POST", body: JSON.stringify({ hostId, off: line.off, library }) });
      toast(t("modelCacheLibraryIs", { host: line.name, library }));
    } catch (err) {
      toast(err.message);
    }
    await refresh();
  }

  /** Back from a mounted folder to the controller: nothing goes, so nothing is asked. */
  static async useThrough(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    try {
      await api("/api/topology/client-llama/cache-off", { method: "POST", body: JSON.stringify({ hostId, off: true, library: "" }) });
      toast(t("modelCacheIsOffThrough", { host: line.name }));
    } catch (err) {
      toast(err.message);
    }
    await refresh();
  }

  /** "Turn on": asked first, as Turn off is, with the cache's folder and its limit in the same window (the owner, 2026-11-03: "it turns on at once — show
   *  such a window, and let the folder and the limits be set in it"). A folder other than the present one takes the cache there first — what the old one
   *  still holds (a running cell's files outlive the turning off) is asked about as "Change…" asks, and an empty one is asked nothing — and a limit that
   *  changed is kept; then the cache turns on. A limit that is no limit is said, and nothing is sent; what the scout refuses is said in its words, and the
   *  cache stays as the scout left it. */
  static async turnOn(hostId, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    if (line.shared) {
      if (!await appConfirm(t("diskEnable", { host: line.name }), { title: t("modelCacheOnTitle"), confirmLabel: t("modelCacheTurnOn") })) return;
      try {
        await api("/api/topology/client-llama/cache-off", { method: "POST", body: JSON.stringify({ hostId, off: false }) });
        toast(t("modelCacheIsOn", { host: line.name }));
      } catch (err) { toast(err.message); }
      await refresh();
      return;
    }
    const fields = [{ key: "dir", label: t("modelCacheDirLabel"), value: line.folder, placeholder: "/mnt/ssd/llama-model-cache" }];
    if (line.budgets) {
      fields.push({ key: "budget", label: t("modelCacheBudgetLabel"), value: line.budgetGb ?? "", kind: "number", suffix: this.machine ? MachineSize.unit : t("modelCacheGb"),
                    placeholder: t("modelCacheBudgetUnset", { n: line.facts?.keep }) });
    }
    const answer = await appConfirmFields(t("modelCacheOnConfirm", { host: line.name }),
      { title: t("modelCacheOnTitle"), confirmLabel: t("modelCacheTurnOn"), danger: false, fields });
    if (!answer) return;
    const gb = !line.budgets || answer.budget === "" ? null : Number(answer.budget);
    if (gb !== null && !(Number.isInteger(gb) && gb >= 1)) {
      toast(t("modelCacheBudgetBad", { unit: BOARD_VIEW.isMachine ? MachineSize.unit : t("modelCacheGb") }));
      return;
    }
    const moves = !!answer.dir && answer.dir !== line.folder;
    const how = moves
      ? await ModelCacheLine.carry({ facts: line.facts, title: t("modelCacheDirTitle"), detail: `${line.folder} → ${answer.dir}`, size: line.heldBytes ?? 0, confirmLabel: t("modelCacheDirMove") })
      : null;
    if (moves && !how) return;
    const send = (path, body) => api(path, { method: "POST", body: JSON.stringify({ hostId, ...body }) });
    try {
      const moved = moves ? (await send("/api/topology/client-llama/cache-dir", { path: answer.dir, how }))?.result || {} : null;
      if (line.budgets && gb !== line.budgetGb) await send("/api/topology/client-llama/cache-budget", { budgetBytes: gb === null ? null : gb * ModelCacheLine.GIB });
      await send("/api/topology/client-llama/cache-off", { off: false });
      const on = t("modelCacheIsOn", { host: line.name });
      toast(moved ? ModelCacheLine.changedWords(moved, on) : on);
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** The delete button was pressed: ask, naming the files and the size the operator sees, and delete only if the files are still that size
   *  (the scout refuses otherwise, and nothing is deleted). */
  static async deleteForeign(hostId, refresh) {
    const node = ModelCacheLine.nodeOf(hostId);
    const line = ModelCacheLine.of(node);
    const foreign = line.foreign;
    if (!foreign) return;
    const asked = await appConfirm(t("modelCacheDeleteConfirm", { host: line.name, n: foreign.files, size: line.size(foreign.bytes) }),
      { title: t("modelCacheDeleteTitle"), detail: line.folders().replace(/\n/g, " · "), confirmLabel: t("deleteAction") });
    if (!asked) return;
    try {
      const answer = await api("/api/topology/client-llama/cache-delete-foreign",
        { method: "POST", body: JSON.stringify({ hostId, expectBytes: foreign.bytes }) });
      toast(ModelCacheLine.freedWords(answer?.result, line));
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** A quant's exact snapshot is confirmed; the scout checks it again before any file goes. The window says first what the library has of it: a person may delete the last copy of a model, but not
   *  without knowing it. */
  static async deleteWorkQuant(hostId, name, refresh) {
    const line = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const row = line.workInventory?.find((item) => item.name === name);
    if (!line.canDelete(row)) return;
    const snapshot = JSON.stringify([line.work.dir, line.work.disk?.mount, line.work.disk?.device, row]);
    const last = LastCopy.ofOne(await LastCopy.look(hostId, name), LastCopy.elsewhere(topology?.nodes, hostId, row));
    const asked = await appConfirm(t("cacheQuantDeleteConfirm", { name, size: line.size(row.bytes), last }).trim(),
      { title: t("cacheQuantDeleteTitle"), detail: row.files.join("\n"), confirmLabel: t("deleteAction") });
    if (!asked) return;
    const now = ModelCacheLine.of(ModelCacheLine.nodeOf(hostId));
    const current = now.workInventory?.find((item) => item.name === name);
    if (!now.canDelete(current) || snapshot !== JSON.stringify([now.work.dir, now.work.disk?.mount, now.work.disk?.device, current])) return;
    try {
      const answer = await api("/api/topology/client-llama/cache-work-delete", {
        method: "POST", body: JSON.stringify({ hostId, name, expectBytes: row.bytes, expectFiles: row.files }) });
      toast(ModelCacheLine.freedWords(answer?.result, line));
    } catch (err) { toast(err.message); }
    await refresh();
  }

  /** The node of the topology the page holds now. */
  static nodeOf(hostId) {
    return (topology?.nodes || []).find((n) => String(n.id) === String(hostId)) || null;
  }

  /** Wires the box and the button of every machine under `root` (the board binds again after each redraw). `refresh` draws what the
   *  controller holds now. */
  static bind(root, refresh) {
    root?.querySelectorAll("[data-work-inventory]").forEach((list) => {
      list.onclick = (event) => {
        const toggle = event.target.closest?.("[data-work-quant-toggle]");
        if (toggle) {
          event.stopPropagation();
          const key = toggle.dataset.workQuantToggle;
          if (ModelCacheLine.workQuantOpen.has(key)) ModelCacheLine.workQuantOpen.delete(key);
          else ModelCacheLine.workQuantOpen.add(key);
          refresh();
          return;
        }
        const button = event.target.closest?.("[data-work-quant-delete]");
        if (!button || button.disabled) return;
        event.stopPropagation();
        // The library is asked before the window opens: a second press meanwhile would open a second one.
        button.disabled = true;
        ModelCacheLine.deleteWorkQuant(list.dataset.workInventory, button.dataset.workQuantDelete, refresh).finally(() => { button.disabled = false; });
      };
    });
    root?.querySelectorAll("[data-cache-keep]").forEach((box) => {
      box.addEventListener("change", () => ModelCacheLine.setKeep(box, refresh));
    });
    root?.querySelectorAll("[data-cache-budget]").forEach((box) => {
      box.addEventListener("change", () => ModelCacheLine.setBudget(box, refresh));
    });
    root?.querySelectorAll("[data-cache-work-budget]").forEach((box) => {
      box.addEventListener("change", () => ModelCacheLine.setWorkBudget(box, refresh));
    });
    root?.querySelectorAll("[data-cache-dir]").forEach((btn) => {
      btn.addEventListener("click", (event) => {
        event.stopPropagation();
        ModelCacheLine.moveFolder(btn.dataset.cacheDir || "", refresh);
      });
    });
    for (const [hook, run] of [["cacheClear", ModelCacheLine.clear], ["cacheOff", ModelCacheLine.turnOff], ["cacheOn", ModelCacheLine.turnOn], ["cacheLibrary", ModelCacheLine.nameLibrary], ["cacheThrough", ModelCacheLine.useThrough],
                               ["cacheDirRemove", ModelCacheLine.removeFolder], ["cacheWork", ModelCacheLine.chooseWork], ["cacheWorkRemove", ModelCacheLine.removeWork],
                               ["engineData", ModelCacheLine.nameEngineData]]) {
      root?.querySelectorAll(`[data-${hook.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}]`).forEach((btn) => {
        btn.addEventListener("click", (event) => {
          event.stopPropagation();
          run(btn.dataset[hook] || "", refresh);
        });
      });
    }
    root?.querySelectorAll("[data-cache-delete-foreign]").forEach((btn) => {
      btn.addEventListener("click", (event) => {
        event.stopPropagation();
        ModelCacheLine.deleteForeign(btn.dataset.cacheDeleteForeign || "", refresh);
      });
    });
    // The off cache's fold (issue #61): the caret opens the compact line into the disk and the rows, or folds it back; the fold is kept across redraws.
    root?.querySelectorAll("[data-cache-fold]").forEach((btn) => {
      btn.addEventListener("click", (event) => {
        event.stopPropagation();
        const key = btn.dataset.cacheFold || "";
        if (ModelCacheLine.cacheOffOpen.has(key)) ModelCacheLine.cacheOffOpen.delete(key);
        else ModelCacheLine.cacheOffOpen.add(key);
        refresh();
      });
    });
  }
}
