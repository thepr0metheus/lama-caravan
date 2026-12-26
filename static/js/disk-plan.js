// #695. A preview specifies the files the start needs, never the files to evict.
// AssemblyParts expands the engine's fields. Only the scout can order and protect copies.
import { ModelCacheLine } from "./model-cache.js";
import { AssemblyParts } from "./assembly-parts.js";
import { OwnLine } from "./own-line.js";

export class DiskPlan {
  constructor(source) {
    Object.assign(this, source);
    // The ID's command takes only its own model. Only a group can put it on the work shelf (#756).
    this.runner = OwnLine.of(source)?.row() || source.runner;
    this.reason = "diskUnknownParts";
  }

  static bytes(value) {
    return Number.isSafeInteger(value) && value >= 0;
  }

  static measured(disk) {
    return DiskPlan.bytes(disk?.freeBytes) && DiskPlan.bytes(disk?.totalBytes) && disk.totalBytes > 0 && disk.freeBytes <= disk.totalBytes;
  }

  // As in Space::same, neither a capacity nor a common directory prefix identifies a volume.
  static same(a, b) {
    return !!a?.mount?.startsWith("/") && a.mount === b?.mount && !(a.device && b.device && a.device !== b.device);
  }

  static relative(file) {
    return typeof file === "string" && file.includes("/") && !file.split("/").some((part) => !part || part === "." || part === "..");
  }

  sizes() {
    const assembly = AssemblyParts.of(this);
    const fields = assembly.fields;
    if (!fields || !this.file || this.config?.[this.runner.modelField || fields[0]] !== this.file) return null;
    // The controller can supply these from a model table on save. An unsaved
    // selection with missing companions has no complete list of paths yet.
    if (this.runner.ownCompanions?.some((field) => !this.config[field])) return null;
    const pieces = assembly.list();
    if (!pieces?.length) return null;
    const sizes = new Map();
    for (const part of pieces) {
      const row = assembly.rowOf(this.config[part.field]);
      if (!row || row.dir || part.file.trim() !== part.file || !DiskPlan.relative(part.file) || !DiskPlan.bytes(row.size) || !row.size) return null;
      const bytes = part.kind === "section" ? row.size : part.bytes;
      if (!DiskPlan.bytes(bytes) || !bytes || (sizes.has(part.file) && sizes.get(part.file) !== bytes)) return null;
      if (part.kind === "split" && part.index === 1) {
        const group = pieces.filter((p) => p.field === part.field);
        if (row.path !== part.file || (row.partsFound != null && row.partsFound !== part.count) || AssemblyParts.total(group) !== row.size) return null;
      }
      sizes.set(part.file, bytes);
    }
    return sizes;
  }

  // Inventory sizes are per group. They prove the size of a file only in a one-file group.
  missing(target, sizes) {
    // Inspect every original row, never just the subset fit to display.
    if (target.partial || !Array.isArray(target.inventory) || target.inventory.some(row => !ModelCacheLine.group(row) || !DiskPlan.bytes(row.bytes))) return null;
    if (DiskPlan.bytes(target.modelsBytes) && target.inventory.reduce((sum, row) => sum + row.bytes, 0) > target.modelsBytes) return null;
    const copies = target === this.line.facts ? this.line.copies : null;
    let needed = 0;
    for (const [file, bytes] of sizes) {
      const stem = file.replace(/\.[^/.]+$/, "");
      const partial = new Set([file + ".tmp", file + ".part", stem + ".tmp", stem + ".part", file.replace(/[^/]+$/, ".$&.caravan.tmp")]);
      const matches = target.inventory.filter((row) => row.files?.some((path) => path === file || partial.has(path)));
      if (matches.length) {
        const row = matches[0];
        if (matches.length !== 1 || row.files.length !== 1 || row.files[0] !== file || row.loading !== false || row.complete !== true || row.bytes !== bytes) return null;
      } else {
        if (target === this.line.facts && (!copies || copies.more || copies.files.some((path) => file === path || file.startsWith(path + "/")))) return null;
        needed += bytes;
      }
    }
    return DiskPlan.bytes(needed) ? needed : null;
  }

  request() {
    const work = this.runner?.workFolder === true || this.group === true;
    const target = work ? this.line.work : this.line.facts;
    if (!this.line.shared || !target?.dir || this.line.moving || (work ? !target.chosen : this.group === null || !this.line.switches || this.line.off || this.cacheModels !== true)) {
      this.reason = "diskNoTarget";
      return null;
    }
    const other = work ? this.line.facts : this.line.work;
    const conflict = DiskPlan.same(target.disk, other?.disk) && other.disk.totalBytes !== target.disk.totalBytes;
    if (conflict || !DiskPlan.measured(target.disk) || !target.disk.mount?.startsWith("/")) {
      this.reason = "diskNoReading";
      return null;
    }
    const sizes = this.sizes();
    if (!sizes) return null;
    const needBytes = this.missing(target, sizes);
    if (needBytes === null) {
      this.reason = "diskUnknownCopy";
      return null;
    }
    return { hostId: this.line.id, how: "preview", path: target.disk.mount, shelf: work ? "work" : "cache", needBytes, files: [...sizes.keys()] };
  }

  accepts(answer, request) {
    const target = request.shelf === "work" ? this.line.work : this.line.facts;
    if (answer?.ok !== true || !DiskPlan.same(target.disk, answer.disk) || !DiskPlan.measured(answer.disk)
        || answer.disk.totalBytes !== target.disk.totalBytes || answer.reserveBytes !== this.line.facts.reserveBytes || answer.needBytes !== request.needBytes
        || ![answer.requiredBytes, answer.candidateBytes, answer.removeCount, answer.missingBytes].every(DiskPlan.bytes)
        || !Array.isArray(answer.candidates) || answer.candidates.some((row) => !["work", "cache"].includes(row?.shelf)
          || !row.file || typeof row.file !== "string" || !DiskPlan.bytes(row.bytes)
          || (row.shelf === request.shelf && request.files.includes(row.file)))) return false;
    if (new Set(answer.candidates.map((row) => row.shelf + "/" + row.file)).size !== answer.candidates.length) return false;
    if (answer.candidates.reduce((sum, row) => sum + row.bytes, 0) !== answer.candidateBytes) return false;
    if (answer.possible === false) return answer.removeCount === 0 && answer.missingBytes > 0 && answer.remainingBytes === null;
    return answer.possible === true && answer.missingBytes === 0 && DiskPlan.bytes(answer.remainingBytes) && answer.removeCount === answer.candidates.length;
  }
}
