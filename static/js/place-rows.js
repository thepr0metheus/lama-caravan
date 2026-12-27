// The places of a machine for one build, a row a place: the cards by their numbers, then the RAM (issue #753, the owner's choice of 2026-12-27, «места
// строками»). A row says how much of the place is free, how this build stands there and what may be pressed. Every figure and every word for «it goes» or
// «it does not» is the controller's (POST /api/cell-places, places-ask.js): nothing is worked out here, and while nobody answered nothing is promised.
//
// A closed row and a warned one are two things (the owner, 2026-12-19: a peak of past runs «не запрещает, а просто предупреждает»). `starts` of the answer
// tells them apart: a start the machine refuses is said flatly and has no press, one that nobody refuses is said with «may» and has it.
import { CaravanIcon } from "./caravan-icons.js";
import { Counting, Listing } from "./i18n-data.js";
import { errorWords, lang, t } from "./i18n.js";
import { MachineMap } from "./machine-head.js";
import { MachineSize } from "./machine-size.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

/** One place: a row of the answer, or, before there is one, the memory of the place alone. Its figures are MiB. */
export class PlaceRow {
  /** What a build keeps in the RAM beside its card is named on the RAM's own row from this much: less is what any process holds. */
  static PART_MIB = 1024;

  /** The controller's word for how the build stands there → the method that says it. */
  static SAYS = { whole: "whole", spills: "spills", processor: "slow", ramShort: "ramLacks", cardShort: "cardLacks", unsized: "unsized", never: "never", runs: "runs" };

  /** Whether a part of a build lies in the RAM beside its card: what did not go on the card, or what its settings keep there. A peak of past runs tells no such
   *  part, and a build that runs has a little there always. */
  static sharesRam({ running, byPeak, spillsMiB, ramMiB }) { return running ? ramMiB >= PlaceRow.PART_MIB : !byPeak && (spillsMiB > 0 || ramMiB > 0); }

  /** Why it does not go there, in the few words a row has room for; any other refusal is said as it was said. */
  static WHY = { trainGpu: "placeStepWhyCard", trainFirst: "placeStepWhyFirst" };

  /** @param said the row; @param running whether the build runs now; @param freed whether others stop there before it starts; @param held what holds
   *  the place now, by name, and @param who of it but this build; @param engine the name of its engine; @param gone what the library lacks of its model, in a few words: nothing starts
   *  without it */
  constructor(said, { running = false, freed = false, held = [], who = held, engine = "", gone = "" } = {}) {
    Object.assign(this, { said, running, freed, held, who, engine, gone });
    this.id = said.place === "ram" ? "ram" : String(said.card);
  }

  get isRam() { return this.id === "ram"; }
  get name() { return this.isRam ? "RAM" : `GPU ${this.id}`; }
  get device() { return this.isRam ? "" : MachineMap.cardName(this.said.name); }

  /** A size as the lanes over the step write it, without its unit. */
  static gib(mib) {
    const gib = mib / 1024;
    return gib >= 100 ? String(Math.round(gib)) : MachineSize.figure(gib);
  }

  /** What the row answers: its words, the smaller ones under them, their tone, and what their hover adds. */
  get says() {
    const says = PlaceRow.SAYS[this.said.fit];
    return says ? this[says]() : { tone: "quiet", words: "", small: "" };
  }

  whole() {
    const { takesMiB, leavesMiB, ramMiB, byPeak } = this.said, takes = PlaceRow.gib(takesMiB);
    // The RAM of past runs counts the pages of the model's file too (peak-mark.js `ran`): it is no part the build keeps there.
    const small = ramMiB && !byPeak ? t("placeStepBoth", { card: takes, ram: PlaceRow.gib(ramMiB) }) : t("placeStepLeaves", { takes, left: PlaceRow.gib(leavesMiB) });
    return { tone: "good", words: t("placeStepWhole"), small, tip: byPeak ? t("placeStepByPeak") : "" };
  }

  spills() {
    const { takesMiB } = this.said;
    return { tone: "warn", words: t("machineFitSpill", { gb: PlaceRow.gib(this.inRam) }), small: t("placeStepSpillsMore", { takes: PlaceRow.gib(takesMiB) }) };
  }

  get sharesRam() { return !this.isRam && PlaceRow.sharesRam({ ...this.said, running: this.said.fit === "runs" }); }

  /** What of the build lies in the RAM beside this card: what did not go on the card, and what its settings keep there. */
  get inRam() { return (this.said.spillsMiB || 0) + (this.said.ramMiB || 0); }

  slow() {
    const { takesMiB, byPeak } = this.said;
    return { tone: "warn", words: t("placeStepSlow"), small: t("placeStepSlowMore", { takes: PlaceRow.gib(takesMiB) }), tip: byPeak ? t("placeStepByPeak") : "" };
  }

  /** The figures of a shortage: what is missing, what is needed, and what there is. The last two differ, and are never written alike. */
  get gap() {
    const { needMiB, shortMiB } = this.said, room = needMiB - shortMiB;
    const size = PlaceRow.gib(needMiB) === PlaceRow.gib(room) ? (mib) => Counting.of(lang).hundredth(mib / 1024) : PlaceRow.gib;
    return { gb: PlaceRow.gib(shortMiB), need: size(needMiB), room: size(room) };
  }

  ramLacks() {
    const { starts, takesMiB, spillsMiB } = this.said, gap = this.gap, takes = PlaceRow.gib(takesMiB ?? 0);
    const key = this.isRam ? ["placeStepShort", "placeStepMay"] : ["placeStepShortRam", "placeStepMayRam"];
    if (starts) return { tone: "warn", words: t(key[1], gap), small: t("placeStepMayPeak", gap) };
    const small = this.isRam ? t("placeStepShortNeeds", gap) : t(spillsMiB > 0 ? "placeStepShortRamSpills" : "placeStepShortRamNeeds", { ...gap, takes });
    return { tone: "bad", words: t(key[0], gap), small };
  }

  cardLacks() {
    const { starts, takesMiB, percent, byPeak } = this.said, gap = this.gap, share = percent === null || percent === undefined ? null : String(Math.round(percent));
    // An engine that takes whatever is free says only the least it starts on.
    if (takesMiB === null) return { ...(starts ? { tone: "warn", words: t("placeStepMay", gap) } : { tone: "bad", words: t("placeStepNone") }), small: t("placeStepNeedsLeast", gap) };
    if (!starts) return { tone: "bad", words: t("placeStepNone"), small: t(share ? "placeStepNoneShare" : "placeStepNoneNeeds", { ...gap, percent: share }) };
    const small = share ? t("placeStepMayShare", { ...gap, percent: share, engine: this.engine })
      : t(byPeak ? "placeStepMayPeak" : "placeStepMayLayers", gap);
    return { tone: "warn", words: t("placeStepMay", gap), small };
  }

  unsized() {
    return { tone: "quiet", words: t("placeStepUnsized"), small: this.gone || t("placeStepFirstStart") };
  }

  /** A part of the build may lie where the whole of it cannot. */
  never() {
    const { partMiB, refusal } = this.said, key = PlaceRow.WHY[refusal?.key];
    const why = key ? t(key, { engine: refusal.params?.engine || this.engine }) : errorWords(refusal);
    if (this.holdsPart) return { tone: "quiet", words: t("placeStepPart", { gb: PlaceRow.gib(partMiB) }), small: t("placeStepPartWhy", { why }) };
    return { tone: "quiet", words: t("placeStepNever"), small: why };
  }

  get holdsPart() { return this.isRam && this.said.fit === "never" && this.said.partMiB >= PlaceRow.PART_MIB; }

  runs() {
    const { takesMiB, ramMiB } = this.said, small = () => (this.isRam ? t("placeStepHoldsHere", { gb: PlaceRow.gib(takesMiB) })
      : ramMiB ? t("placeStepRunsBoth", { card: PlaceRow.gib(takesMiB), ram: PlaceRow.gib(ramMiB) }) : t("placeStepRunsCard", { card: PlaceRow.gib(takesMiB) }));
    return { tone: "good", words: t("placeStepRuns"), small: Number.isFinite(takesMiB) ? small() : "" };
  }

  /** How much of the place there is to have. In the RAM the controller keeps a reserve for the machine itself, and says what is left past it. */
  get freeWords() {
    const { totalMiB, freeMiB, roomMiB } = this.said;
    if (!(totalMiB > 0) || !Number.isFinite(freeMiB)) return t("placeStepFreeUnsaid");
    const has = Number.isFinite(roomMiB), key = this.freed ? "placeStepFreed" : has ? "placeStepRoom" : "placeStepFree";
    return t(key, { free: PlaceRow.gib(has ? roomMiB : freeMiB), total: PlaceRow.gib(totalMiB) });
  }

  /** Who holds the place, or, of the RAM, what is kept of what is free. */
  get tip() {
    const bar = this.bar();
    if (!bar) return "";
    if (bar.kept > 0) return t("placeStepKept", { free: PlaceRow.gib(this.said.freeMiB), kept: PlaceRow.gib(bar.kept) });
    return this.held.length ? t("placeStepUsed", { used: PlaceRow.gib(this.said.totalMiB - this.said.freeMiB), who: PlaceRow.names(this.held) }) : "";
  }

  static names(held) { return Listing.of(lang).written(held); }

  /** What stands on its bar, from the left: what others hold, this build, and what of it does not go in — drawn from `from`, the place's end or the end of
   *  what may be had of the RAM. `lack`: the shortage of the RAM where the build stands on a card. Null for a place whose memory nobody said. */
  bar(lack = null) {
    const { fit, starts, percent, totalMiB: end, freeMiB, roomMiB, takesMiB, spillsMiB, shortMiB, partMiB } = this.said;
    if (!(end > 0) || !Number.isFinite(freeMiB)) return null;
    const room = this.isRam && Number.isFinite(roomMiB) ? Math.min(roomMiB, freeMiB) : freeMiB, kept = freeMiB - room;
    const held = (this.isRam && this.running ? partMiB : fit === "runs" ? takesMiB : 0) || 0;
    const used = Math.max(0, end - freeMiB - held), past = (over, from) => ({ used, own: room, over, from, kept, end });
    if (this.isRam && (lack || fit === "ramShort")) return past(lack ? lack.shortMiB : shortMiB, used + room);
    if (fit === "cardShort" && !(starts && percent)) return past(shortMiB, end);
    const own = held || (this.holdsPart ? partMiB : takesMiB) || 0;
    return { used, own, over: fit === "spills" ? spillsMiB : 0, from: end, kept, end };
  }
}

/** All the places of the machine in one part of the step's card: its name, what the colours mean, the rows. */
export class PlaceRows {
  /** How far past its largest place the scale goes for what does not fit, and the room left at its end. */
  static LONGEST = 1.5;
  static SPARE = 1.01;

  /** @param rows the places (PlaceRow); @param state "said", "asking", "failed" or "none", whether anybody answered of this build; @param head the
   *  name of the part, a key; @param best the place to advise, by its id; @param planned the place chosen; @param busy the place whose plan is on its
   *  way; @param press whether a place may be chosen at all, and @param moves whether that moves a build that runs; @param cancel the attributes of the
   *  press that takes the choice back; @param key the build's own key */
  constructor({ rows, state = "said", head, best = "", planned = "", busy = "", press = false, moves = false, cancel = "", key = "" }) {
    Object.assign(this, { rows, state, head, best, planned, busy, press, moves, cancel, key });
    const here = rows.find((row) => row.said.here && !row.isRam);
    this.bars = new Map(rows.map((row) => [row.id, row.bar(here?.said.fit === "ramShort" ? here.said : null)]));
  }

  html() {
    const legend = [["used", "placeStepKeyUsed", true], ["own", "placeStepKeyOwn", this.drawn("own")], ["over", "placeStepKeyOver", this.drawn("over")]]
      .filter(([, , shown]) => shown).map(([id, key]) => `<span><i class="is-${id}" aria-hidden="true"></i>${escapeHtml(t(key))}</span>`).join("");
    return `<section class="stage-part place-rows" data-t="machine-build-part" data-t-id="places"><div class="place-title"><b>${escapeHtml(t(this.head))}</b>`
      + `<span class="place-marks">${legend}</span></div><ul>${this.rows.map((row) => this.rowHtml(row)).join("")}</ul></section>`;
  }

  drawn(part) { return [...this.bars.values()].some((bar) => bar?.[part] > 0); }

  /** One scale for every place: a bar twice as long is twice the memory. */
  get scale() {
    const bars = [...this.bars.values()].filter(Boolean), end = Math.max(...bars.map((bar) => bar.end));
    return Math.min(end * PlaceRows.LONGEST, Math.max(end, ...bars.map((bar) => bar.from + bar.over)) * PlaceRows.SPARE);
  }

  rowHtml(row) {
    const { id } = row, fit = this.state === "said" ? row.said.fit : this.state, says = this.saysOf(row), advised = this.best === id && this.planned !== id;
    const cls = [row.said.here && "is-here", this.planned === id && "is-planned"].filter(Boolean).join(" ");
    const badge = advised ? ` <i class="place-best">${escapeHtml(t("placeStepBest"))}</i>` : "";
    return `<li class="place-row${cls && ` ${cls}`}" data-t="machine-build-place-row" data-t-id="${id}" data-t-state="${fit}">`
      + `<div class="place-name"><b>${escapeHtml(row.name)}</b>${row.device ? ` <span>${escapeHtml(row.device)}</span>` : ""}</div>`
      + `<div class="place-memory">${this.barHtml(row)}<span class="place-free">${escapeHtml(row.freeWords)}</span></div>`
      + `<div class="place-says is-${says.tone}"${says.tip ? ` title="${escapeHtml(says.tip)}"` : ""}>${says.words ? `<b><span>${escapeHtml(says.words)}</span>${badge}</b>` : ""}`
      + `${says.small ? `<span>${escapeHtml(says.small)}</span>` : ""}</div><div class="place-act">${this.actHtml(row)}</div></li>`;
  }

  saysOf(row) {
    if (this.state === "said") return row.says;
    if (this.state === "none") return { tone: "quiet", words: "", small: "" };
    return this.state === "asking" ? { tone: "quiet", words: t("placeStepAsking"), small: t("placeStepAskingMore") } : { tone: "quiet", words: t("placeStepFailed"), small: "" };
  }

  barHtml(row) {
    const bar = this.bars.get(row.id), tip = row.tip;
    if (!bar) return "";
    const share = (mib) => `${(100 * mib / this.scale).toFixed(2)}%`;
    const piece = (cls, from, width, inner = "") => (width > 0 ? `<i class="is-${cls}" style="--x:${share(from)};--w:${share(width)}">${inner}</i>` : "");
    return `<span class="place-bar"${tip ? ` role="img" aria-label="${escapeHtml(tip)}" title="${escapeHtml(tip)}"` : ' aria-hidden="true"'}>${piece("all", 0, bar.end)}`
      + `${piece("kept", bar.end - bar.kept, bar.kept)}${piece("used", 0, bar.used, row.who.length ? `<em>${escapeHtml(PlaceRow.names(row.who))}</em>` : "")}${piece("own", bar.used, bar.own)}`
      + `${piece("over", bar.from, Math.min(bar.over, this.scale - bar.from))}<i class="is-end" style="--x:${share(bar.end)}"></i></span>`;
  }

  /** The one press of a place. It chooses, and starts nothing: the start stands in the plan's line under the rows, or is the power switch. */
  actHtml(row) {
    const { id, name } = row, attrs = `data-machine-own data-t="machine-build-place-lay" data-t-id="${id}"`;
    if (this.planned === id) {
      return new Button({ text: t("placeStepPicked"), icon: "done", label: `${t("placeStepPicked")}: ${name}`, title: t("placeStepPickedTip"),
        attrs: `aria-pressed="true" ${this.cancel} ${attrs}`, disabled: !this.cancel }).html();
    }
    if (row.said.here) return this.moves ? "" : `<span class="place-here">${escapeHtml(t("placeStepHere"))}</span>`;
    if (!this.press || this.state !== "said" || !row.said.starts || row.gone || row.said.fit === "runs") return "";
    const words = t(this.moves ? "placeStepMove" : "placeStepLay");
    return new Button({ kind: this.best === id && !this.planned ? "main" : "plain", text: words, label: `${words}: ${name}`, disabled: !!this.busy,
      attrs: `aria-pressed="false"${this.busy === id ? ' aria-busy="true"' : ""} data-place-lay="${id}" data-place-build="${escapeHtml(this.key)}" ${attrs}` }).html();
  }
}
