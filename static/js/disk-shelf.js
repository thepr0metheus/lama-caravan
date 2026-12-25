// A single searchable list, but one set of counters per confirmed volume.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";
import { DiskPlan } from "./disk-plan.js";
import { RackGauge } from "./rack-gauge.js";

export class DiskShelf {
  static views = new Map();

  constructor(owner) {
    this.owner = owner;
    this.line = owner.line;
    this.cache = owner.line.facts;
    this.work = owner.line.work;
    this.sources = this.line.shelves;
    this.state = DiskShelf.views.get(this.line.id) || { query: "", open: new Set() };
    DiskShelf.views.set(this.line.id, this.state);
  }

  static message(icon, words) {
    return `${CaravanIcon.html(icon)} <bdi>${esc(words)}</bdi>`;
  }

  static label(shelf) {
    return t(shelf === "work" ? "diskWork" : "modelCacheHead");
  }

  static size(bytes) {
    return DiskPlan.bytes(bytes) ? RackGauge.folderSize(bytes) : t("trainUnknown");
  }

  static sizeOf(values) {
    return values.every(DiskPlan.bytes) ? values.reduce((a, b) => a + b, 0) : null;
  }

  /** The copies of both folders, as each stands: the scout orders them and guards them by it. */
  get copies() {
    return this.sources.map(([, source]) => [source.partial, source.inventory?.map((group) => group.standing)]);
  }

  volumes() {
    const sets = [];
    for (const pair of this.sources) {
      const existing = sets.find((set) => DiskPlan.same(set[0][1].disk, pair[1].disk));
      if (existing) existing.push(pair);
      else sets.push([pair]);
    }
    return sets;
  }

  space(group) {
    const disk = group[0][1].disk;
    const names = group.map(([shelf]) => DiskShelf.label(shelf)).join(" · ");
    const caption = `<div class="ds-path"><bdi dir="ltr">${esc(disk?.mount || names)}</bdi> · <bdi>${esc(DiskShelf.size(disk?.totalBytes))}</bdi></div>`;
    const labels = group.length === 1 && disk?.mount ? esc(names) + " · " : "";
    const head = `<section data-disk-space="${esc(disk?.mount || "")}">${labels}${caption}`;
    if (!DiskPlan.measured(disk) || !disk.mount?.startsWith("/") || group.some(([, row]) => row.disk.totalBytes !== disk.totalBytes)) {
      return head + `<p class="mdisk-warn">${DiskShelf.message("warn", t("diskNoReading"))}</p></section>`;
    }
    const reserve = this.cache.reserveBytes;
    const free = disk.freeBytes;
    const available = RackGauge.room(free);
    const figures = [["rackFree", free], ["diskReserve", reserve], ["diskRoom", available]]
      .map(([key, value]) => `<div><small>${esc(t(key))}</small><strong>${esc(DiskShelf.size(value))}</strong></div>`).join("");
    const parts = group.map(([shelf, row]) => [shelf, DiskShelf.label(shelf), row.modelsBytes]);
    parts.push(["service", t("diskService"), DiskShelf.sizeOf(group.map(([, row]) => row.madeBytes))]);
    const occupied = DiskShelf.sizeOf(parts.map(([, , bytes]) => bytes));
    const known = occupied !== null && occupied <= disk.totalBytes - free;
    if (known && occupied < disk.totalBytes - free) parts.push(["other", t("modelDiskOthers"), disk.totalBytes - free - occupied]);
    parts.push(["reserve", t("diskReserve"), Math.min(reserve, free)], ["room", t("diskRoom"), available]);
    const bar = known ? `<div class="ds-bar" aria-hidden="true">${parts.map(([key, , bytes]) => `<i class="ds-${key}" style="flex:${bytes}"></i>`).join("")}</div>`
      : `<div class="mdisk-warn">${DiskShelf.message("warn", t("diskPartial"))}</div>`;
    const legend = parts.filter(([key]) => key !== "reserve" || free >= reserve).map(([key, label, bytes]) => `<span><i class="ds-${key}"></i>${esc(label)} <bdi>${esc(DiskShelf.size(bytes))}</bdi></span>`).join("");
    return head + `<div class="ds-numbers">${figures}</div>${bar}<div class="ds-key">${legend}</div></section>`;
  }

  status(row) {
    if (row.used) return "cacheQuantInUse";
    if (row.loading) return "cacheQuantLoading";
    if (row.held) return "diskHeld";
    if (row.inUse) return "diskProtected";
    if (row.used === null) return "noData";
    if (row.complete === false) return "cacheQuantIncomplete";
    if (row.complete && row.loading === false && row.held === false && row.inUse === false) return "cacheQuantReady";
    return "noData";
  }

  row({ shelf, row }, answer) {
    const name = esc(row.name);
    const model = esc(row.name.split("/")[0]);
    const order = answer?.candidates.slice(0, answer.removeCount).flatMap((candidate, i) =>
      candidate.shelf === shelf && row.files?.includes(candidate.file) ? [i + 1] : []) || [];
    const remove = this.owner.admin && shelf === "work" && this.line.canDelete(row)
      ? `<button type="button" class="ui-btn ui-btn--quiet" data-work-quant-delete="${name}">${esc(t("deleteAction"))}</button>` : "";
    const pick = `<button class="mdisk-quant-pick" type="button" data-machine-model-choose="${model}" data-t="machine-model-choose" data-t-id="${model}" aria-pressed="${model === esc(this.owner.picked)}"><bdi dir="ltr">${name}</bdi></button>`;
    const files = (row.files || []).map((path) => `<code dir="ltr">${esc(path)}</code>`).join("");
    const count = row.totalFiles > 1 && DiskPlan.bytes(row.completeFiles) ? t("cacheQuantProgress", {done:row.completeFiles, total:row.totalFiles}) : "";
    const status = order.length ? t("diskOrder", { n: order.join(", ") }) : t(this.status(row));
    const progress = !row.complete && row.totalFiles > 0 && Number.isFinite(row.progressParts)
      ? `<progress max="${row.totalFiles}" value="${row.progressParts}" aria-label="${esc(t("cacheQuantParts"))}"></progress>` : "";
    const detail = `<div class="ds-detail">${pick}${esc(count)}${progress}${files}${remove}</div>`;
    const key = shelf + "/" + row.name;
    return this.details(key, `<bdi dir="ltr">${name}</bdi><span><i class="ds-${shelf}"></i>${esc(DiskShelf.label(shelf))}</span>`
      + `<bdi>${esc(DiskShelf.size(row.bytes))}</bdi><span>${esc(status)}</span>`, detail, "ds-row" + (row.used ? " ds-used" : ""));
  }

  remember(part) {
    const key = part.dataset.diskPart;
    if (part.open) this.state.open.add(key);
    else this.state.open.delete(key);
  }

  details(key, title, body, style = "ds-extra") {
    return `<details class="${style}" data-disk-part="${esc(key)}"${this.state.open.has(key) ? " open" : ""}><summary>${title}</summary>${body}</details>`;
  }

  list(answer = null) {
    const rows = [], notes = [];
    for (const [shelf, source] of this.sources) {
      const inventory = source.inventory;
      const listed = !source.partial ? DiskShelf.sizeOf(inventory.map((row) => row.bytes)) : null;
      const missing = DiskPlan.bytes(source.modelsBytes) && listed !== null ? source.modelsBytes - listed : null;
      const label = DiskShelf.label(shelf);
      if (missing === null || missing < 0) notes.push(DiskShelf.message("warn", `${label} · ${t("diskPartial")}`));
      else if (missing) notes.push(DiskShelf.message("info", `${label} · ${t("diskUnlisted")} · ${DiskShelf.size(missing)}`));
      for (const row of inventory || []) rows.push({ shelf, row });
    }
    const query = this.state.query.trim().toLowerCase();
    const found = rows.filter(({row, shelf}) => [row.name, DiskShelf.label(shelf), ...row.files || []].some((s) => s.toLowerCase().includes(query)));
    found.sort((a, b) => Number(b.row.used === true) - Number(a.row.used === true));
    const body = found.map((item) => this.row(item, answer)).join("");
    return { count: `${found.length} / ${rows.length}`, body: body + notes.map((note) => `<p class="mdisk-note">${note}</p>`).join("") };
  }

  maintenance() {
    const disk = this.owner;
    const work = this.work;
    const folder = work?.chosen ? disk.row({ testName:"node-cache-work", label:t("diskWork"), value:disk.path(work.dir),
      buttons:disk.button(t("modelCacheDirChange"), "node-cache-work-set", "cache-work", t("diskPolicy"))
        + disk.removeButton("node-cache-work-remove", "cache-work-remove", t("modelDiskWorkRemoveHelp")) }) : "";
    const amounts = this.sources.map(([shelf, source]) => `<p>${esc(DiskShelf.label(shelf))} · ${esc(DiskShelf.size(source.modelsBytes))} · ${esc(t("diskService"))} ${esc(DiskShelf.size(source.madeBytes))}</p>`).join("");
    return this.details("folders", esc(t("diskFolders")), amounts + disk.headHtml() + (this.line.off ? disk.readsRow() : disk.folderRow())
      + disk.foreignRow() + folder + `<p>${esc(t(this.line.workSpins ? "modelDiskWorkHdd" : "modelDiskWorkFast"))}</p>`);
  }

  engines() {
    if (!this.line.engineData) return "";
    const dirs = this.line.engineDataDirs;
    const otherDisk = (row) => row.disk?.mount?.startsWith("/") && this.sources.every(([, source]) =>
      source.disk?.mount?.startsWith("/") && !DiskPlan.same(row.disk, source.disk));
    const body = dirs.map((row) => {
      const disk = row.disk;
      const other = otherDisk(row);
      const place = disk?.mount ? `<bdi dir="ltr">${esc(disk.mount)}</bdi> · ${esc(DiskShelf.size(disk.totalBytes))}` : DiskShelf.message("warn", t("diskNoReading"));
      return `<p>${other ? esc(t("diskOtherVolume")) + " · " : ""}${place}${this.owner.path(row.dir)}${esc(row.exists ? DiskShelf.size(row.bytes) : t("modelDiskEngineDataGone"))}</p>`;
    }).join("");
    const change = this.owner.button(t(dirs.length ? "modelCacheDirChange" : "modelDiskEngineDataName"), "node-engine-data-set", "engine-data", t("modelDiskEngineDataHelp"));
    const label = dirs.length && dirs.every(otherDisk) ? " · " + esc(t("diskOtherVolume")) : "";
    return this.details("engines", esc(t("modelDiskEngineDataLabel")) + label + " · " + esc(DiskShelf.size(this.line.engineData.bytes)),
      (body || esc(t("modelDiskEngineDataUnset"))) + change);
  }

  html() {
    const id = this.owner.id;
    const list = this.list();
    const choose = this.owner.admin ? `<button type="button" class="ui-btn ui-btn--quiet" data-t="disk-choose" data-t-id="${id}" data-disk-choose>${esc(t("diskChoose"))}</button>` : "";
    return `<div class="disk-shelf" data-disk-host="${id}">${choose}<div data-disk-options></div>`
      + `<div data-disk-volumes>${this.volumes().map((group) => this.space(group)).join("")}</div>`
      + (!this.work?.chosen ? `<p class="mdisk-warn">${DiskShelf.message("warn", t("diskWork"))} · ${esc(t("diskNoTarget"))}</p>` : "")
      + this.owner.movingRow() + this.owner.errorRow()
      + `<div class="ds-outcome"><div data-disk-result aria-live="polite">${DiskShelf.message("info", t("diskPolicy"))}</div>`
      + (this.owner.admin ? `<button type="button" class="ui-btn ui-btn--quiet" data-t="disk-check" data-t-id="${id}" data-disk-check>${esc(t("diskCheck"))}</button>` : "") + "</div>"
      + `<div class="ds-head"><strong>${esc(t("diskAll"))} <small data-disk-count>${list.count}</small></strong>`
      + `<input type="search" data-t="disk-search" data-t-id="${id}" data-disk-search autocomplete="off" value="${esc(this.state.query)}" aria-label="${esc(t("diskSearch"))}" placeholder="${esc(t("diskSearch"))}"></div>`
      + `<div data-work-inventory="${id}">${list.body}</div>${this.maintenance()}${this.engines()}</div>`;
  }
}
