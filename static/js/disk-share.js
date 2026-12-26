// What the models' disk is filled with, in four parts (#768): the files the assemblies need, those none needs, what is no model at all, and what is free. The row «Models' disk»
// draws it closed and open, and the window that frees the room draws it with what is ticked: one reading, so the three never say different figures of one disk.
import { t } from "./i18n.js";
import { SystemSizes } from "./system-sizes.js";
import { escapeHtml } from "./utils.js";

export class DiskShare {
  /** `disk`: the controller's measure of the folder's disk, GB; `space`: what lies on it (FreeSpace), or null while that is not known: then what is taken is one part. */
  constructor(disk, space) {
    this.free = Number(disk.freeGb) || 0;
    this.total = Number(disk.totalGb) || 0;
    this.used = Math.max(0, this.total - this.free);
    this.split = space !== null;
    this.need = space ? space.bytes("needed") / SystemSizes.BYTES : 0;
    this.spare = space ? space.bytes("free", "other") / SystemSizes.BYTES : 0;
    // The measures are of two moments and of two makers: what is left over is never less than nothing.
    this.other = Math.max(0, this.used - this.need - this.spare);
  }

  /** The parts, each with its words; `picked`: how much of what no assembly needs is ticked, GB. A part of nothing is not drawn. */
  parts(picked = 0) {
    const ticked = Math.min(picked, this.spare);
    const all = this.split
      ? [["need", this.need, "sysDiskNeed"], ["picked", ticked, "sysDiskPicked"], ["spare", this.spare - ticked, "sysDiskSpare"], ["other", this.other, "sysDiskOther"], ["free", this.free, "sysDiskFree"]]
      : [["other", this.used, "sysDiskTaken"], ["free", this.free, "sysDiskFree"]];
    return all.filter(([, gb]) => gb > 0).map(([id, gb, key]) => ({ id, gb, words: `${t(key)}: ${SystemSizes.gb(gb)}` }));
  }

  /** The disk as one bar; a screen reader reads its parts one after another. */
  bar(picked = 0) {
    const parts = this.parts(picked);
    return `<span class="disk-bar" role="img" aria-label="${escapeHtml(parts.map((one) => one.words).join(", "))}" data-t="system-disk-bar">`
      + `${parts.map((one) => `<i class="is-${one.id}" style="flex: ${Math.round(one.gb * 100) / 100} 1 0" title="${escapeHtml(one.words)}"></i>`).join("")}</span>`;
  }

  /** The parts one under another, each with its colour, its size and what it is. */
  legend() {
    const line = (id, key, gb, note = "") => `<li data-t="system-disk-part" data-t-id="${id}"><i class="disk-mark is-${id}" aria-hidden="true"></i><span>${escapeHtml(t(key))}</span><b>${escapeHtml(SystemSizes.gb(gb))}</b>`
      + `${note ? `<span class="sys-soft">${escapeHtml(t(note))}</span>` : ""}</li>`;
    const taken = this.split
      ? [line("need", "sysDiskNeed", this.need), line("spare", "sysDiskSpare", this.spare), line("other", "sysDiskOther", this.other, "sysDiskOtherAbout")] : [line("other", "sysDiskTaken", this.used)];
    return `<ul class="disk-legend">${[...taken, line("free", "sysDiskFree", this.free)].join("")}</ul>`;
  }
}
