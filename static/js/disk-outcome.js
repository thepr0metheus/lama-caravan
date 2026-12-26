// What a check of the space found, in words: whether the model fits and which copies go for it (#695), and which copies do not match the
// library, with what becomes of each (#763). The scout orders the copies and the controller says the word on each; nothing is decided here.
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";
import { DiskPlan } from "./disk-plan.js";
import { DiskShelf } from "./disk-shelf.js";
import { ModelOwners } from "./model-owners.js";

export class DiskOutcome {
  // Why a copy goes out of its turn. One that goes by its turn has no word.
  static WHY = { partial: "cacheQuantIncomplete", other: "diskOtherFile", gone: "diskNoFile" };
  // What becomes of a copy that does not match the library. A word this page does not know reads as no certain answer.
  static FATE = { "goes-first": "diskGoesFirst", waits: "diskWaits", needed: "diskNeeded", moved: "diskMoved" };

  /** `answer` of the scout, told of the disk as `shelf` has it now; `held` is the shelf the page held when it asked, `name` says an assembly's mark by its name. */
  constructor(answer, shelf, { held = shelf, name = (mark) => mark } = {}) {
    const reported = (at) => at.sources.find(([, source]) => DiskPlan.same(source.disk, answer.disk))?.[1].disk.freeBytes;
    this.answer = answer;
    this.shelf = shelf;
    this.name = name;
    // The scout measured the disk for its answer, so that reading is newer than the report the page held; the next report is newer still. What lacks is
    // reckoned by the scout's own rule (`ModelFetcher::missing`, rust/crates/scout/src/models/reservations.rs).
    this.free = reported(shelf) === reported(held) ? answer.disk.freeBytes : reported(shelf);
    this.lacks = answer.needBytes ? Math.max(0, answer.needBytes + answer.reserveBytes - this.free) : 0;
  }

  // How many copies go to free `bytes`, in the scout's order; null when all of them are not enough.
  taken(bytes) {
    const { candidates } = this.answer;
    let count = 0, freed = 0;
    while (freed < bytes && count < candidates.length) freed += candidates[count++].bytes;
    return freed < bytes ? null : count;
  }

  /** Whether the answer still says how it is: the room that lacks now takes the copies it took then, or is out of reach as it was (#772). */
  get holds() {
    return DiskPlan.bytes(this.free) && this.taken(this.lacks) === this.taken(this.answer.requiredBytes);
  }

  // Each part keeps a direction of its own: beside Arabic words a number goes to the far end of the line, away from its GiB.
  static parts(parts) {
    return parts.map((part) => `<bdi>${part}</bdi>`).join(" · ");
  }

  static row(copy, words) {
    return `<li><bdi dir="ltr">${esc(copy.file)}</bdi> · ${DiskOutcome.parts([esc(DiskShelf.label(copy.shelf)), esc(DiskShelf.size(copy.bytes)), ...words])}</li>`;
  }

  fate(copy) {
    const key = DiskOutcome.FATE[copy.word] || "diskUnsure";
    if (key === "diskNeeded") return this.needed(copy.neededBy);
    return [esc(t(copy.inUse && (key === "diskGoesFirst" || key === "diskWaits") ? "diskProtected" : key))];
  }

  // Who a copy stays for: the assemblies by their names, two of one name said once, and the controller's own launch config, which is none of them (#772).
  needed(marks) {
    const { cells, ownConfig } = new ModelOwners(marks), names = [...new Set(cells.map(this.name))], said = [];
    if (names.length) said.push(`${esc(t("diskNeeded"))}: <bdi dir="ltr">${esc(names.join(", "))}</bdi>`);
    if (ownConfig) said.push(esc(t("diskNeededByConfig")));
    return said;
  }

  html() {
    const { possible, needBytes, candidateBytes } = this.answer;
    const size = DiskShelf.size;
    const left = possible ? this.free + candidateBytes - needBytes : this.lacks - candidateBytes;
    const words = t(possible ? "diskFits" : "diskShort", { size:size(needBytes), required:size(this.lacks), left:size(left) });
    return DiskShelf.message(possible ? "done" : "warn", words) + this.going() + this.unpaired() + this.counted("alike", "diskAlike") + this.counted("unknown", "diskUntold");
  }

  going() {
    const { candidates, possible } = this.answer;
    if (!candidates.length) return "";
    const why = (copy) => DiskOutcome.WHY[copy.why] ? [esc(t(DiskOutcome.WHY[copy.why]))] : [];
    const rows = candidates.map((copy) => DiskOutcome.row(copy, why(copy))).join("");
    return this.shelf.details("order", esc(t(possible ? "diskRemoval" : "diskCounted")), `<ol>${rows}</ol>`);
  }

  // A scout of before says nothing of such copies.
  unpaired() {
    const copies = this.answer.unpaired || [];
    if (!copies.length) return "";
    const rows = copies.map((copy) => DiskOutcome.row(copy, [esc(t(copy.library === "other" ? "diskOtherFile" : "diskNoFile")), ...this.fate(copy)])).join("");
    const title = DiskOutcome.parts([esc(t("diskUnpaired")), copies.length, esc(DiskShelf.size(DiskShelf.sizeOf(copies.map((copy) => copy.bytes))))]);
    return this.shelf.details("unpaired", title, `<ul>${rows}</ul>`);
  }

  // How many copies the list leaves out: read by their beginning only, or of which nobody can tell. Without it the list reads as whole.
  counted(field, key) {
    const n = this.answer[field];
    return DiskPlan.bytes(n) && n ? `<p class="mdisk-note">${DiskShelf.message("info", t(key, { n }))}</p>` : "";
  }
}
