// The most a build's runs held of the machine's memory (issue #712), drawn where the plan of the same build is: a second mark on the
// RAM and VRAM scales of the cell window (ram-plan.js asks, form.js draws), and the line of the build on the machine's page. The controller
// keeps the peak (`PeakKeep`, scout 2.78+) and says it as a block, `peak`: `{state, checked, ram: {mib, at, needMiB?, boundMiB?, fit?} | null,
// cards: [{card, mib, at, needMiB?, freeMiB?, fit?}] | null, warn}` — in the answer of /api/cell-ram-plan (with the weighing, for a start), in the
// start's answer, and on each row of /api/topology (without it: a row is no start).
//
// This file reads that block and says it in words. It never weighs a peak against a memory itself: whether it may not fit is `fit` and
// `warn` of the answer, the controller's own comparison; here are only the words for it. Absence is said as absence: a figure the scout did
// not read (`null`) is no figure here, never a nought; a build never measured whose engine has no rule of its own says «consumption unknown»;
// a build whose engine has a rule and never ran says nothing.
//
// A peak is a warning, never a refusal (the owner, 2026-12-19: «не запрещает, а просто предупреждает»): nothing here blocks a start.
import { CaravanIcon } from "./caravan-icons.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class PeakMark {
  /** How long a warning stays on the page, ms: a sentence with two figures and a date is read, not glanced at. */
  static TOAST_MS = 12000;

  /** The block the controller said, or null where it said none: a build with nothing to say draws nothing. */
  static of(block) {
    return block && typeof block === "object" && !Array.isArray(block) ? new PeakMark(block) : null;
  }

  constructor(block) {
    this.state = String(block.state ?? "");
    this.checked = block.checked === true;
    this.ram = PeakMark.figure(block.ram);
    this.cards = Array.isArray(block.cards) ? block.cards.map((card) => PeakMark.cardOf(card)).filter(Boolean) : null;
    this.said = block;
  }

  /** A figure of the block: its MiB and the second it was seen, or null for what is no figure (null, a word, a negative). */
  static figure(said) {
    const mib = said?.mib;
    if (typeof mib !== "number" || !Number.isFinite(mib) || mib < 0) return null;
    const at = typeof said.at === "number" && Number.isFinite(said.at) ? said.at : null;
    return { mib, at, calc: PeakMark.whole(said.calcMiB), need: PeakMark.whole(said.needMiB), bound: PeakMark.whole(said.boundMiB), free: PeakMark.whole(said.freeMiB),
             fit: typeof said.fit === "string" ? said.fit : "" };
  }

  static cardOf(said) {
    const figure = PeakMark.figure(said);
    const card = said?.card;
    return figure && Number.isInteger(card) ? { card, ...figure } : null;
  }

  static whole(value) {
    return typeof value === "number" && Number.isFinite(value) ? value : null;
  }

  /** What there is to draw: "peak" (a peak of these settings), "stale" (of settings that changed since: shown, and decides nothing),
   *  "unknown" (an engine that has no rule of its own and was never measured), or "" (nothing: its engine has a rule, or a state the page
   *  does not know — not a guess). */
  get kind() {
    const figures = this.ram !== null || (this.cards?.length ?? 0) > 0;
    if (this.state === "measured" && figures) return "peak";
    if (this.state === "stale" && figures) return "stale";
    return this.state === "unmeasured" && this.checked ? "unknown" : "";
  }

  /** Whether the controller said the build may not fit: the one fact a start is warned by. */
  get warns() {
    return this.said.warn === true;
  }

  /** What a start of the build is weighed by where its engine has no rule of its own for its memory (`checked`, the controller's word; #772): the most its runs held on
   *  each card, with the settings it has now. `{mib, asks: [{index, mib, weightsMib: null}]}` — a card each, as CellFit lays them —, or null: the engine has a rule, or no
   *  such run held a card. The RAM of a peak is no part of it: the kernel counts the pages of the model file there too (build-usage.js). */
  get ran() {
    const held = this.checked && this.kind === "peak" ? (this.cards ?? []).filter((card) => card.mib > 0) : [];
    return held.length ? { mib: held.reduce((sum, card) => sum + card.mib, 0), asks: held.map(({ card, mib }) => ({ index: String(card), mib, weightsMib: null })) } : null;
  }

  /** What a press of «forget» leaves: no figure, and its engine's «unknown» where it has no rule. A peak the controller said it
   *  forgot is no peak until the next run (`forget-peak`). */
  static forgotten(block) {
    return block ? { state: "unmeasured", checked: block.checked === true, ram: null, cards: null, warn: false } : block;
  }

  /** The one figure of a place: `"ram"`, or the cards (`[indexes]`, none named: every card the peak names). Null where it has none —
   *  a place the scout read nothing of is no place with a figure. */
  figureOf(place, indexes = null) {
    if (place === "ram") return this.ram;
    const held = (this.cards ?? []).filter((card) => !indexes || indexes.includes(card.card));
    if (!held.length) return null;
    return { mib: held.reduce((sum, card) => sum + card.mib, 0), at: PeakMark.latest(held.map((card) => card.at)) };
  }

  /** The latest of the seconds said; null where none is said. */
  static latest(moments) {
    const said = moments.filter((at) => typeof at === "number" && Number.isFinite(at));
    return said.length ? Math.max(...said) : null;
  }

  /** The second the peak was last seen to rise, of all its figures. */
  get at() {
    return PeakMark.latest([this.ram?.at, ...(this.cards ?? []).map((card) => card.at)]);
  }

  // ── words ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

  /** MiB as GiB to a tenth, in the page's language: «41,2». */
  static tenths(mib) {
    return Counting.of(lang).tenth(mib / 1024);
  }

  /** `value` (GiB, as text) with the page's unit: «41,2 ГиБ». */
  static size(value) {
    return t("ramSizeGiB", { value });
  }

  /** The GiB of a size that must not look smaller than it is («we need»): rounded up to a tenth. */
  static up(mib) {
    return Counting.of(lang).tenth(Math.ceil((mib * 10) / 1024) / 10);
  }

  /** The GiB of a room that must not look larger than it is («free»): rounded down to a tenth. So whenever the controller says a need is
   *  above a room, the two words differ on the screen: a need of 23 040 MiB over a room of 23 041 would be «23,0» and «23,0» if both were
   *  rounded as they come. */
  static down(mib) {
    return Counting.of(lang).tenth(Math.floor((mib * 10) / 1024) / 10);
  }

  /** The moment as the page says it: «17.12.2026 14:05», the machine's clock where the page runs; "" for a figure with no moment. */
  static when(at) {
    if (typeof at !== "number" || !Number.isFinite(at)) return "";
    const d = new Date(at * 1000);
    const two = (n) => String(n).padStart(2, "0");
    return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()} ${two(d.getHours())}:${two(d.getMinutes())}`;
  }

  /** The figures of the peak in a sentence of its own: «Peak of 17.12.2026 14:05: RAM 41,2 GiB, card 1 — 22,1 GiB.» — the hover of the
   *  mark and of the build's row. The cards go by their number. */
  title(extra = []) {
    const parts = [];
    if (this.ram) parts.push(t("peakTipRam", { size: PeakMark.size(PeakMark.tenths(this.ram.mib)) }));
    for (const card of this.cards ?? []) parts.push(t("peakTipCard", { card: String(card.card), size: PeakMark.size(PeakMark.tenths(card.mib)) }));
    const when = PeakMark.when(this.at);
    const lead = parts.length ? t(when ? "peakTip" : "peakTipNoDate", { when, parts: parts.join(", ") }) : "";
    return [lead, ...(this.kind === "stale" ? [t("peakTipStale")] : []), ...extra].filter(Boolean).join("\n");
  }

  /** The warning a start carries where the controller said the peak may not fit: one sentence for each place it may not fit — the memory
   *  by its need (the peak and its margin) against the bound the machine's report draws, a card by its need against its free memory, each
   *  with its peak and the moment it was seen. "" where nothing warns. */
  warnWords() {
    if (!this.warns || this.kind !== "peak") return "";
    const said = [];
    const ram = this.ram;
    if (ram?.fit === "above" && ram.need !== null && ram.bound !== null) {
      said.push(t("peakWarnRam", { need: PeakMark.size(PeakMark.up(ram.need)), bound: PeakMark.size(PeakMark.down(ram.bound)),
                                   peak: PeakMark.size(PeakMark.tenths(ram.mib)), when: PeakMark.when(ram.at) }));
    }
    for (const card of this.cards ?? []) {
      if (card.fit !== "above" || card.need === null || card.free === null) continue;
      said.push(t("peakWarnCard", { card: String(card.card), need: PeakMark.size(PeakMark.up(card.need)), free: PeakMark.size(PeakMark.down(card.free)),
                                    peak: PeakMark.size(PeakMark.tenths(card.mib)), when: PeakMark.when(card.at) }));
    }
    return said.join(" ");
  }

  // ── the scales of the cell window ─────────────────────────────────────────────────────────────────────────────────────────────

  /** The second mark of a scale and the line under it, for `place` (`"ram"`, or `"cards"` with the card numbers the scale is drawn over in
   *  `cards`). `scale`: `{totalGb, othersGb, calcMib}` — the pool's size, what others hold of it, and the plan's own figure for the place
   *  (`calcMib`, null where the plan says none: then no «calculated» is said, and no peak is compared with nothing). `{tick, line}`, each ""
   *  where there is nothing to draw. */
  scaleHtml(place, { totalGb, othersGb = 0, calcMib = null, cards = null } = {}) {
    const kind = this.kind;
    if (!kind) return { tick: "", line: "" };
    const figure = this.figureOf(place, cards);
    const calc = typeof calcMib === "number" && calcMib > 0 ? calcMib : null;
    const where = place === "ram" ? "ram" : "vram";
    if (kind === "unknown") {
      return { tick: "", line: this.#line(where, kind, [calc ? t("peakCalc", { gb: PeakMark.tenths(calc) }) : "", t("peakUnknown")], "") };
    }
    if (!figure) return { tick: "", line: "" };
    const below = kind === "peak" && calc !== null && figure.mib > calc;
    const state = below ? "below" : kind;
    const pos = (mib) => Math.max(0, Math.min(100, ((othersGb * 1024 + mib) / (totalGb * 1024)) * 100));
    const known = totalGb > 0;
    const tick = known
      ? (calc ? `<i class="aside-peak-tick is-calc" style="left:${pos(calc).toFixed(1)}%" aria-hidden="true"></i>` : "")
        + `<i class="aside-peak-tick is-peak is-${state}" style="left:${pos(figure.mib).toFixed(1)}%" aria-hidden="true"></i>`
      : "";
    const peak = t(kind === "stale" ? "peakLineStale" : "peakLine", { gb: PeakMark.tenths(figure.mib) });
    const extra = below ? [t(place === "ram" ? "peakTipBelowRam" : "peakTipBelow", { calc: PeakMark.size(PeakMark.tenths(calc)) })] : [];
    return { tick, line: this.#line(where, state, [calc ? t("peakCalc", { gb: PeakMark.tenths(calc) }) : "", peak], this.title(extra)) };
  }

  /** The answer of a start or restart said its peak may not fit (`block`, the answer's `peak`): the warning is said by `say` (the page's toast),
   *  long enough to read it, as a warning and not as a refusal. The start went all the same — the owner, 2026-12-19: «пусть не запрещает, а
   *  просто предупреждает». Any other action, and a start with no warning, say nothing. */
  static warn(block, action, say) {
    const words = ["start", "restart"].includes(action) ? PeakMark.of(block)?.warnWords() : "";
    if (words) say(words, "warn", PeakMark.TOAST_MS);
  }

  /** What the cell window draws of the peak, from the block the answer holds (null: none) and what the form knows of its plan: `ram` and
   *  `cards` — the options `peakScale` of the two pools (null where there is no block) —, and `warn`, the warning under both pools, or "".
   *  `ramPlan`: the plan's promise and need; `sizeGb`: the estimate of the cell's weights; `onCpu`; `cards`: the card numbers the VRAM pool is
   *  drawn over. The figure the plan says for a place is the one «calculated» is said by: the memory's whole need (weights, cache and
   *  buffers) or its promise, a card's the estimate; a figure the plan did not say is null, and no «calculated» is in the line. */
  static scales(block, { ramPlan = null, sizeGb = 0, onCpu = false, cards = null } = {}) {
    const mark = PeakMark.of(block);
    if (!mark) return { ram: null, cards: null, warn: "" };
    const ram = onCpu && sizeGb > 0 ? sizeGb * 1024 : (ramPlan?.need?.total > 0 ? ramPlan.need.total : ramPlan?.reserveMiB > 0 ? ramPlan.reserveMiB : null);
    const calc = !onCpu && sizeGb > 0 ? sizeGb * 1024 : null;
    const warning = mark.warnWords();
    return { ram: (scale) => mark.scaleHtml("ram", { ...scale, calcMib: ram }), cards: (scale) => mark.scaleHtml("cards", { ...scale, calcMib: calc, cards }),
             warn: warning ? `<div class="aside-peak-warn" data-peak-warn role="status">${CaravanIcon.html("warn")} ${escapeHtml(warning)}</div>` : "" };
  }

  /** The line under a scale: its words side by side, and its hover. */
  #line(where, state, words, title) {
    const text = words.filter(Boolean).join(" · ");
    const tip = title || (state === "unknown" ? t("peakTipUnknown") : "");
    return `<div class="aside-vram-plan aside-peak-line is-${state}" data-peak-line="${where}" data-t-state="${state}"`
      + `${tip ? ` title="${escapeHtml(tip)}"` : ""}>${escapeHtml(text)}</div>`;
  }

  // ── the row of the machine's page ───────────────────────────────────────────────────────────────────────────────────────────

  /** The words of the build's row: «peak 22,1 + 41,2 GiB» — the cards' sum, then the memory, as the size of the row is said — with the
   *  state of the peak, and its hover. `reservedMiB`: the memory the row's build is planned to take, where the page says it, else the figure the controller put beside the
   *  memory's peak (`ram.calcMiB`: the plan's, as the cell window calls it «calculated», I3); a peak above it is `below` — red — and none is red where none is said. Null where there is nothing to say. */
  rowWords(reservedMiB = null) {
    const kind = this.kind;
    if (!kind) return null;
    if (kind === "unknown") return { state: kind, text: t("peakUnknown"), title: t("peakTipUnknown") };
    const cards = this.figureOf("cards");
    const sum = [cards ? PeakMark.tenths(cards.mib) : "", this.ram ? PeakMark.tenths(this.ram.mib) : ""].filter(Boolean).join(" + ");
    const calc = typeof reservedMiB === "number" && reservedMiB > 0 ? reservedMiB : this.ram?.calc;
    const below = kind === "peak" && this.ram && calc > 0 && this.ram.mib > calc;
    const state = below ? "below" : kind;
    const extra = below ? [t("peakTipBelowRam", { calc: PeakMark.size(PeakMark.tenths(calc)) })] : [];
    const text = t(kind === "stale" ? "peakRowStale" : "peakRow", { sum: PeakMark.size(sum) });
    return { state, text, title: this.title(extra) };
  }

  /** The row's own markup — the words, and where there is a figure to forget, the button: «Forget peak» — kept by `cellId`. The wrapper
   *  stays in the row whatever the state, so the page writes it again in place when the peak changes (`data-machine-bench-peak`). */
  rowHtml(cellId, reservedMiB = null) {
    const words = this.rowWords(reservedMiB);
    const id = escapeHtml(String(cellId));
    if (!words) return `<span class="machine-peak-wrap" data-machine-bench-peak="${id}" data-peak-key="" data-machine-own hidden></span>`;
    const forget = this.kind === "unknown" ? ""
      : ` <button type="button" class="ui-btn ui-btn--quiet machine-peak-forget" data-machine-peak-forget="${id}" data-t="machine-peak-forget"`
        + ` data-t-id="${id}" title="${escapeHtml(t("peakForgetTip"))}">${escapeHtml(t("peakForget"))}</button>`;
    return `<span class="machine-peak-wrap" data-machine-bench-peak="${id}" data-peak-key="${escapeHtml(PeakMark.keyOf(words))}" data-machine-own>`
      + `<span class="machine-peak-row is-${words.state}" data-t="machine-bench-peak" data-t-id="${id}" data-t-state="${words.state}"`
      + ` title="${escapeHtml(words.title)}">${escapeHtml(words.text)}</span>${forget}</span>`;
  }

  /** What the row says, as one string: the live patch writes the row again only when it changed. */
  static keyOf(words) {
    return words ? [words.state, words.text, words.title].join("|") : "";
  }

  /** The row's markup of a block that may say nothing: the hidden wrapper stays, so that the live patch has a place to write into. */
  static rowOf(block, cellId, reservedMiB = null) {
    return (PeakMark.of(block) ?? new PeakMark({})).rowHtml(cellId, reservedMiB);
  }

  /** A build's peak in every place its row is drawn, written again whole where what it says changed — a run raised it, «Forget peak» took it,
   *  its build moved to another engine — and left alone where it did not, so a hover open on it is not closed by a reading. `server`: the
   *  build's row of the topology. Kept current by the machine page's live patch (machine-head.js MachineHeadLive). */
  static patch(root, server) {
    const cellId = String(server?.cellId ?? "");
    const key = PeakMark.keyOfBlock(server?.peak);
    for (const el of root?.querySelectorAll?.(`[data-machine-bench-peak="${cellId.replace(/["\\]/g, "\\$&")}"]`) || []) {
      if ((el.dataset?.peakKey ?? "") !== key) el.outerHTML = PeakMark.rowOf(server.peak, cellId);
    }
  }

  /** «Forget peak» pressed on a build's row: the controller forgets the build's peak (`forgetPeak(cellId)` answers the block the row holds
   *  now), and the row says so at once, in every place it is drawn — not at the next reading of the topology. No window asks first: the next
   *  run measures the peak again. A refusal is said in the controller's own words (`notify`), the row stays as it was, and nothing here
   *  starts, stops or chooses anything. */
  static async forget(el, { forgetPeak = async () => null, notify = () => {}, root = null } = {}) {
    const cellId = String(el?.dataset?.machinePeakForget || "");
    if (!cellId) return false;
    el.disabled = true;
    try {
      const block = await forgetPeak(cellId);
      for (const wrap of root?.querySelectorAll?.(`[data-machine-bench-peak="${cellId.replace(/["\\]/g, "\\$&")}"]`) || []) wrap.outerHTML = PeakMark.rowOf(block, cellId);
      return true;
    } catch (err) {
      el.disabled = false;
      notify(String(err?.message || err));
      return false;
    }
  }

  /** The press is heard on the document, once: `forgetPeak` asks the controller (main.js), `notify` says a refusal. The press chooses no row. */
  static bind(doc, { forgetPeak, notify }) {
    doc?.addEventListener?.("click", (e) => {
      const el = e.target?.closest?.("[data-machine-peak-forget]");
      if (!el) return;
      e.preventDefault?.();
      PeakMark.forget(el, { forgetPeak, notify, root: doc });
    });
  }

  /** The row's key of a block, as `rowOf` writes it in `data-peak-key`. */
  static keyOfBlock(block, reservedMiB = null) {
    return PeakMark.keyOf((PeakMark.of(block) ?? new PeakMark({})).rowWords(reservedMiB));
  }
}
