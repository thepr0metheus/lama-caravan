// Project the scout's inventory onto one physical lane. Keep the original shelf and drop targets intact.
import { Dating } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";
import { RackFace } from "./rack-face.js";

export class RackDisk {
  // Match the open file once across both shelves, even when the two disks have separate lanes.
  static lanes(shelves, cell, reserve) {
    const lanes = shelves.lanes();
    if (!lanes.length) return [];
    const line = shelves.line;
    const sources = new Map(line.shelves);
    const cached = sources.get("cache"), working = sources.get("work");
    const inventory = working?.inventory;
    const models = RackDisk.files(inventory, line.workModels, "models");
    const copies = line.off ? [] : RackDisk.files(cached.inventory, (line.copies?.files || []).map(name => ({name})), "cache");
    const incomplete = source => source?.partial && (line.shared || source.inventory !== null);
    const matches = [...models, ...copies].filter(file => file.name === cell?.libraryFile);
    const selected = matches.length === 1 ? matches[0] : null;
    const modelBytes = line.workModelsBytes ?? (working?.partial ? null : inventory?.reduce((n, row) => n + row.bytes, 0));
    return lanes.map(lane => {
      const work = lane.which === "work" || lane.shared;
      const cache = lane.which === "cache";
      const files = [...(work ? models : []), ...(cache ? copies : [])];
      if (lane.shared) {
        const cacheNames = new Set(copies.map(file => file.name));
        const duplicates = new Set(models.filter(file => cacheNames.has(file.name)).map(file => file.name));
        for (const file of files) {
          if (duplicates.has(file.name)) file.name = `${file.tone === "cache" ? line.folder : line.work.dir}/${file.name}`;
        }
      }
      const diskView = new RackDisk(lane, reserve, { files, models:work ? modelBytes : null, cacheBytes:cache ? cached.modelsBytes ?? line.heldBytes : null,
        partial:(work && incomplete(working)) || (cache && incomplete(cached)),
        found:files.includes(selected) ? selected : null, quant:cell?.quant });
      return { ...lane, diskView };
    });
  }

  constructor(lane, reserve, { files, models, cacheBytes, partial, found, quant }) {
    this.free = lane.freeBytes;
    this.files = files.sort((a,b) => (b.bytes ?? -1) - (a.bytes ?? -1));
    this.blocks = [];
    this.models = models;
    this.partial = partial;
    const source = found?.tone;
    const limit = source === "models" ? this.models : cacheBytes;
    const selected = found?.bytes > 0 && found.bytes <= limit ? found.bytes : 0;
    if (selected) {
      found.tone = "current";
      this.add("current", selected, quant || found.name.split("/").pop(), found.name);
    }
    const fromModels = source === "models" ? selected : 0;
    this.add("models", this.models - fromModels, t(fromModels ? "rackOtherModels" : "machineModelsTitle"));
    this.add("cache", cacheBytes - (source === "cache" ? selected : 0), t("machineShelfCache"));
    if (!lane.total) {
      this.blocks = [];
      return;
    }
    const used = lane.total * 2 ** 30 - lane.freeBytes;
    const rest = used - this.blocks.reduce((sum, block) => sum + block.value * 2 ** 30, 0);
    // Reports from different instants may disagree. Never paint copies over the free space.
    if (rest < -1) this.blocks = [];
    this.add("service", rest < -1 ? used : rest, t("machineShelfOtherShort"));
    this.add("free", Math.max(0, lane.freeBytes - reserve), t("rackFree"));
    this.add("reserve", Math.min(lane.freeBytes, reserve), t("rackSpare"));
  }

  // Only confirmed Unix seconds are dates. File times and the last attempt are not launch records.
  static state(fact) {
    if (fact?.inUse === true) return t("machineShelfInUse");
    const at = fact?.lastRun;
    return Number.isSafeInteger(at) && at > 0 && at <= 8640000000000 ? Dating.of(lang).date(at) : "";
  }

  static files(inventory, legacy, tone) {
    const sizes = new Map(legacy.map(row => [row.name, row.bytes]));
    if (!inventory) return legacy.map(({ name, bytes }) => ({ name, bytes:bytes ?? null, tone }));
    const files = [];
    for (const row of inventory) {
      const facts = row.byFile;
      const group = [row.inUse && t("machineShelfInUse"), row.complete === false && t("machineShelfPartial")].filter(Boolean).join(" · ");
      for (const name of row.files) {
        if (typeof name !== "string" || !name) continue;
        const fact = facts?.get(name);
        const size = facts ? fact?.bytes : row.files.length === 1 ? row.bytes : sizes.get(name);
        const bytes = Number.isFinite(size) && size >= 0 ? size : null;
        files.push({name, bytes, state:facts ? RackDisk.state(fact) : group, tone});
      }
    }
    return files;
  }

  add(tone, bytes, name, full = name) {
    if (!(bytes > 0)) return;
    this.blocks.push({tone, value: bytes / 2 ** 30, kind:"copy", name, title:full + " · " + RackFace.amount(bytes)});
  }

  /** The colours of the bar and what is free on the disk. Nothing for a disk nobody measured: its lane has no bar, and the warning there says
   *  why (#787). */
  legend() {
    if (!Number.isFinite(this.free)) return "";
    const keys = this.blocks.filter(block => ["current","models","cache"].includes(block.tone)).map(block => {
      const amount = block.tone === "models" ? " · " + RackFace.amount(block.value * 2 ** 30, false) : "";
      return `<span data-disk-tone="${block.tone}">${esc(block.name + amount)}</span>`;
    });
    return `<div class="rack-disk-key"><b>${esc(t("rackFree"))} · ${esc(RackFace.amount(this.free))}</b>${keys.join("")}</div>`;
  }

  table() {
    const warning = this.partial ? `<p>${esc(t("diskPartial"))}</p>` : "";
    const total = warning + (this.models == null ? "" : `<p>${esc(t("machineModelsTitle"))} · ${esc(RackFace.amount(this.models))}</p>`);
    if (!this.files.length) return total;
    const rows = this.files.map(file => `<tr data-disk-tone="${file.tone}"><td><bdi>${esc(file.name)}</bdi></td>`
      + `<td>${file.bytes == null ? "—" : esc(RackFace.amount(file.bytes))}</td><td>${esc(file.state || "—")}</td></tr>`).join("");
    return total + `<table><thead><tr><th>${esc(t("rackFile"))}</th><th>${esc(t("mdlColSize"))}</th><th>${esc(t("rackUse"))}</th></tr></thead><tbody>${rows}</tbody></table>`;
  }
}
