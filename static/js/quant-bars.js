// The files of a model as bars (issue #749, the owner's choice of 2026-12-22, «3 · Столбики»): one file is one bar, the worst quality at the left,
// the best at the right, as high as the file is large. Dashed lines over them are the memory of the machine's cards in the same scale
// (quant-scale.js). A file on the machine is filled and has «✓» under it; one that is not stands in a dashed frame with «download» under it. Bars
// of one grade share a coloured line with its words. The row replaced a ribbon of cards under an axis of dots (issue #268), of which six were seen
// at once and none said its size.
//
// A new build's bar is a press: a file on the machine is picked by it, or carried to the path; one that is not whole, or not there, is only
// looked at. A saved build's bars are seen, not pressed. A bar carries all of its look on itself — the copy of it under the hand (machine-build.js
// `lift`) lies outside the block. Nothing is decided here: the files are quant-row.js's, the words quant-said.js's; where the row stands is
// quant-place.js's.
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { LibraryLack } from "./library-lack.js";
import { QuantSaid } from "./quant-said.js";
import { QuantScale } from "./quant-scale.js";
import { escapeHtml } from "./utils.js";

export class QuantBars {
  /** @param files the files, worst first (QuantSaid). @param shown the one picked, looked at, or the saved build's own; null for none.
   *  @param saved whether the build is saved. @param cards the machine's cards (`{ name, gib }`). @param stage the key of the launch the row is drawn
   *  for: its place is kept by it. @param stateOf a file's state as the builder's cards say it (MachineBuild.cardState). */
  constructor({ files, shown = null, saved = false, cards = [], stage = "", stateOf }) {
    Object.assign(this, { files, shown, saved, stage, stateOf });
    this.scale = new QuantScale(files.map((file) => ({ gib: file.entry.sizeGb, reference: file.tone === "ref" })), cards);
  }

  html() {
    const bands = [];
    for (const file of this.files) {
      if (bands.at(-1)?.[0].tone === file.tone) bands.at(-1).push(file); else bands.push([file]);
    }
    const cls = ["launch-quant", this.files.some((file) => file.prefix && file.entry.twin) && "is-double"].filter(Boolean).join(" ");
    const focus = this.saved ? ` tabindex="0" role="group" aria-label="${escapeHtml(t("machineBuildQuant"))}" data-t="launch-quant-viewport" data-t-id="${escapeHtml(this.stage)}"` : "";
    return `<div class="${cls}" dir="ltr" data-quant-carousel data-stage-key="${escapeHtml(this.stage)}" data-machine-own data-t="launch-quant-row">${QuantBars.arrowHtml(-1, "quantRowScrollWorse", "previous")}`
      + `<div class="launch-quant-chart">${this.linesHtml()}<div class="launch-quant-viewport" data-quant-viewport${focus}><div class="launch-quant-track">${bands.map((band) => this.bandHtml(band)).join("")}</div></div></div>`
      + `${QuantBars.arrowHtml(1, "quantRowScrollBetter", "right")}</div>`;
  }

  static arrowHtml(way, word, icon) {
    return `<button type="button" class="launch-quant-arrow" data-quant-arrow="${way}" data-t="launch-quant-arrow" data-t-id="${way < 0 ? "worse" : "better"}" title="${escapeHtml(t(word))}" aria-label="${escapeHtml(t(word))}">`
      + `<span aria-hidden="true">${CaravanIcon.html(icon)}</span></button>`;
  }

  /** The lines of memory, each with its words, or that the smallest card stands above the chart. A line whose words found no room (quant-place.js
   *  `captions`) says them in its hover. */
  linesHtml() {
    const line = (words, cls, style) => `<div class="launch-quant-line${cls}"${style} title="${escapeHtml(words)}" data-t="launch-quant-line"><span dir="auto">${escapeHtml(words)}</span></div>`;
    return `<div class="launch-quant-lines">${this.scale.lines.map(({ gib, words }) => line(words, "", ` style="bottom:${this.scale.height(gib)}%"`)).join("")}`
      + `${this.scale.above ? line(this.scale.above, " is-above", "") : ""}</div>`;
  }

  /** The bars of one grade beside one another, over the grade's line and its words. */
  bandHtml(files) {
    const [{ tone, grade }] = files;
    return `<div class="launch-quant-band is-${tone || "none"}" style="--n:${files.length}" data-t="launch-quant-band" data-t-id="${tone || "none"}"><div class="launch-quant-bars">${files.map((file) => this.barHtml(file)).join("")}</div>`
      + `<div class="launch-quant-band-words"><span>${escapeHtml(grade || t("quantNoGrade"))}</span></div></div>`;
  }

  barHtml(file) {
    const { entry } = file, on = file === this.shown, gib = entry.sizeGb, bad = ["parts", "broken"].includes(file.state);
    const height = this.scale.height(gib);
    const state = file.state === "absent" ? "absent" : this.stateOf(entry.card, on);
    const cls = ["launch-quant-bar", `is-${file.tone || "none"}`, `is-${file.state}`, file.shut && "is-shut", on && "is-on", on && this.saved && "is-own"].filter(Boolean).join(" ");
    const over = [file.prefix, entry.twin].filter(Boolean).map((words) => `<small>${escapeHtml(words)}</small>`).join("");
    const inner = `<span class="launch-quant-plot">${height === null ? "" : `<span class="launch-quant-fill${this.scale.cuts(gib) ? " is-cut" : ""}" style="height:${height}%"></span>`}</span>`
      + `<span class="launch-quant-over">${over}</span><b>${escapeHtml(file.base)}</b><span class="launch-quant-size${bad ? " is-bad" : ""}" dir="auto">${escapeHtml(QuantBars.underWords(file))}</span>`;
    const attrs = `class="${cls}"${this.saved ? "" : QuantBars.pressAttrs(file)} data-quant-key="${escapeHtml(entry.key)}" data-quant-file="${escapeHtml(entry.file.key)}"${file.whole ? " data-quant-whole" : ""} data-machine-own data-t="machine-build-card" data-t-id="${escapeHtml(`quant:${entry.key}`)}" data-t-state="${state}"`
      + ` title="${escapeHtml(file.line)}" aria-label="${escapeHtml(file.line)}"`;
    return `<div class="launch-quant-slot">${this.saved ? `<span role="img" ${attrs}${on ? ' aria-current="true"' : ""}>${inner}</span>`
      : `<button type="button" ${attrs} aria-pressed="${on}">${inner}</button>`}<span class="launch-quant-mark">${this.markHtml(file, on)}</span></div>`;
  }

  /** What a press on a new build's bar does: puts a whole file into the build, shows one that is not; nothing where the bar is shut. */
  static pressAttrs({ entry, whole, shut }) {
    if (shut) return ' aria-disabled="true"';
    return whole ? ` data-build-card="quant" data-build-key="${escapeHtml(entry.key)}"` : ` data-quant-focus="${escapeHtml(entry.key)}" data-quant-name="${escapeHtml(entry.name)}"`;
  }

  /** What stands under the quant's name: the size, or why the file is no file to start. */
  static underWords({ state, lack, figure }) {
    return state === "parts" ? t("quantPartsShort", { found: String(lack.found), parts: String(lack.parts) }) : state === "broken" ? t("quantCutShort") : figure;
  }

  /** What stands under the bar: that it is the saved build's (in a word that fits a bar of 54 px in every language), that its last load failed, that it is
   *  on the machine, or where it is fetched. The link is skipped by the keyboard in a new build — the card's first line has the press for the file looked at —, and not in a saved one. */
  markHtml(file, on) {
    if (on && this.saved) return `<b class="launch-quant-own">${file.held ? CaravanIcon.html("done") : ""}<span>${escapeHtml(t("quantOwn"))}</span></b>`;
    if (file.state === "failed") return `<b class="launch-quant-failed" title="${escapeHtml(LibraryLack.short(file.lack))}" aria-hidden="true">!</b>`;
    if (file.whole) return `<span class="launch-quant-here" aria-hidden="true">${CaravanIcon.html("done")}</span>`;
    if (!file.href) return "";
    const words = t("quantFetchTip", { act: file.fetch, quant: file.name });
    return `<a class="launch-quant-fetch" href="${escapeHtml(file.href)}" data-launch-catalog${this.saved ? "" : ' tabindex="-1"'} data-t="launch-quant-fetch" data-t-id="${escapeHtml(file.entry.key)}"`
      + ` title="${escapeHtml(words)}" aria-label="${escapeHtml(words)}"><span aria-hidden="true">${CaravanIcon.html("download")}</span></a>`;
  }
}
