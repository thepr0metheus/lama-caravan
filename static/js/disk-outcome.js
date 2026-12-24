// What a check of the space found, in words: whether the model fits and which copies go for it (#695), and which copies do not match the
// library, with what becomes of each (#763). The scout orders the copies and the controller says the word on each; nothing is decided here.
import { t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";
import { DiskPlan } from "./disk-plan.js";
import { DiskShelf } from "./disk-shelf.js";

export class DiskOutcome {
  // Why a copy goes out of its turn. One that goes by its turn has no word.
  static WHY = { partial: "cacheQuantIncomplete", other: "diskOtherFile", gone: "diskNoFile" };
  // What becomes of a copy that does not match the library. A word this page does not know reads as no certain answer.
  static FATE = { "goes-first": "diskGoesFirst", waits: "diskWaits", needed: "diskNeeded", moved: "diskMoved" };

  constructor(answer, shelf) {
    this.answer = answer;
    this.shelf = shelf;
  }

  // Each part keeps a direction of its own: beside Arabic words a number goes to the far end of the line, away from its GiB.
  static parts(parts) {
    return parts.map((part) => `<bdi>${part}</bdi>`).join(" · ");
  }

  static row(copy, words) {
    return `<li><bdi dir="ltr">${esc(copy.file)}</bdi> · ${DiskOutcome.parts([esc(DiskShelf.label(copy.shelf)), esc(DiskShelf.size(copy.bytes)), ...words])}</li>`;
  }

  static fate(copy) {
    const key = DiskOutcome.FATE[copy.word] || "diskUnsure";
    if (copy.inUse && (key === "diskGoesFirst" || key === "diskWaits")) return esc(t("diskProtected"));
    return esc(t(key)) + (key === "diskNeeded" ? `: <bdi dir="ltr">${esc(copy.neededBy.join(", "))}</bdi>` : "");
  }

  html() {
    const { possible, needBytes, requiredBytes, remainingBytes, missingBytes } = this.answer;
    const size = DiskShelf.size;
    const words = t(possible ? "diskFits" : "diskShort", { size:size(needBytes), required:size(requiredBytes), left:size(possible ? remainingBytes : missingBytes) });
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
    const rows = copies.map((copy) => DiskOutcome.row(copy, [esc(t(copy.library === "other" ? "diskOtherFile" : "diskNoFile")), DiskOutcome.fate(copy)])).join("");
    const title = DiskOutcome.parts([esc(t("diskUnpaired")), copies.length, esc(DiskShelf.size(DiskShelf.sizeOf(copies.map((copy) => copy.bytes))))]);
    return this.shelf.details("unpaired", title, `<ul>${rows}</ul>`);
  }

  // How many copies the list leaves out: read by their beginning only, or of which nobody can tell. Without it the list reads as whole.
  counted(field, key) {
    const n = this.answer[field];
    return DiskPlan.bytes(n) && n ? `<p class="mdisk-note">${DiskShelf.message("info", t(key, { n }))}</p>` : "";
  }
}
