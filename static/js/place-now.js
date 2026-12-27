// One drawing of the step «Place» (issue #753): what is known now of the places of one build, put together of the controller's answer (places-ask.js), the plan
// laid over it, what the library lacks of its model and who holds each place on the lanes. The stage draws it (launch-place-stage.js), and the path says its word.
//
// What a build takes and whether it goes are the answer's, never worked out here. While there is no answer the rows say the memory of each place and no more:
// where the build stands is then read off the lanes, and nothing is said to fit.
import { CellError } from "./cell-error.js";
import { Listing } from "./i18n-data.js";
import { errorWords, lang, t } from "./i18n.js";
import { LibraryLack } from "./library-lack.js";
import { MachineMap } from "./machine-head.js";
import { MachinePlan } from "./machine-placement.js";
import { CardShare } from "./memory.js";
import { OwnLine } from "./own-line.js";
import { PartPlace } from "./part-places.js";
import { PeakMark } from "./peak-mark.js";
import { PlaceRow } from "./place-rows.js";
import { CardRoom } from "./placement.js";

export class PlaceNow {
  /** @param step what outlives a drawing (place-step.js); `given`: `id` the build's key; `admin`; `engineOf` () → what it runs on (engine-step.js); `cell` the board's facts of
   *  it; `state` "none", "asking", "said" or "failed", with `answer` and `error`, what the controller said; `kept` its answer about the build with no plan over it;
   *  `node` the machine, `taken` () → who holds each place of it now (MachineMap.taken); `place` where the map lays the build (MachineMap.fit), `startable` the
   *  map's word on the start of its plan; `withheld` why nothing starts a saved build, in words (machine-build.js); `lack` what the library lacks of its model; `parts` its rows, null where nobody can name them (`partsWhy`, a key),
   *  `partsAsked` what the controller said of where they lie, `config` the build's own fields */
  constructor(step, given) {
    Object.assign(this, { step, builder: step.builder }, given);
    const { plan } = this.builder;
    this.plan = plan?.on && plan.cellId === this.id ? plan : null;
  }

  // ── the places ───────────────────────────────────────────────────────────────────────────────────────

  static idOf(said) { return said.place === "ram" ? "ram" : String(said.card); }

  /** Places in words: «GPU 0 and RAM». */
  static words(ids) { return Listing.of(lang).written(ids.map((id) => (id === "ram" ? "RAM" : `GPU ${id}`))); }

  /** What it runs on, asked by the first word that names it: the question may read the table of the engine IDs, and that draws the page once more. */
  get engine() { return this.runsOn ??= this.engineOf(); }
  /** The engine by the name of its card, and with the version the build runs on. */
  get engineName() { return this.engine.card?.named.engine || this.engine.name; }
  get engineSaid() { return [this.engineName, this.engine.card?.version].filter(Boolean).join(" "); }
  /** The setting that holds the share of a card the engine takes, "" for an engine that takes none. */
  get shareField() { return CardShare.fieldsOf(this.builder.row(this.engine.runner))?.share || ""; }

  /** The library lacks the model's file, or a part of it: nothing starts, whatever the memory. */
  get gone() { return LibraryLack.refuses(this.lack); }

  get rows() { return this.drawn ??= (this.answer?.places || this.bare()).map((said) => this.rowOf(said)); }

  rowOf(said) {
    // A place is counted without those that stop before the build starts there: the ones its plan stops, or the other one of its group «On demand».
    const id = PlaceNow.idOf(said), { answer, lack } = this, freed = !!said.freed, held = freed ? [] : this.held[id] || [];
    // Every process holds a little of the RAM: on its bar stand those who hold a part worth a name, and its hover says what is free.
    const others = held.filter((one) => one.cellId !== this.id && (id !== "ram" || one.gb * 1024 >= PlaceRow.PART_MIB));
    return new PlaceRow(said, { running: !!answer?.now?.running, freed, held: PlaceNow.names(held), who: PlaceNow.names(others), engine: this.engineName,
      gone: !this.gone ? "" : lack.state === "absent" ? t("placeStepNoFile") : LibraryLack.short(lack) });
  }

  /** What holds memory of each place now. */
  get held() { return this.heldNow ??= this.taken(); }

  /** The largest other build that holds memory of these places now, undefined for none. */
  holderOf(ids) { return ids.flatMap((id) => this.held[id] || []).filter((one) => one.cellId && one.cellId !== this.id).sort((a, b) => b.gb - a.gb)[0]; }

  static names(held) { return [...new Set(held.map((one) => one.name))]; }

  /** Words that stand in the middle of a line elsewhere, as a sentence of their own. */
  static sentence(words) { return words.charAt(0).toLocaleUpperCase(lang) + words.slice(1); }

  /** The memory of each place as the machine last said it. */
  bare() {
    const { gpus = [], cpu } = this.node || {}, here = this.here || [], total = CardRoom.said(cpu?.ram?.totalGb), used = CardRoom.said(cpu?.ram?.usedGb);
    const at = (id) => here.length === 1 && here[0] === id;
    return [...gpus.map((gpu) => ({ place: "card", card: gpu.index, name: gpu.name, here: at(String(gpu.index)), totalMiB: CardRoom.said(gpu.memoryTotalMiB),
      freeMiB: CardRoom.said(gpu.memoryFreeMiB) ?? CardRoom.freeMiB(gpu) })),
      { place: "ram", here: at("ram"), totalMiB: total === null ? null : total * 1024, freeMiB: total === null || used === null ? null : Math.max(0, total - used) * 1024 }];
  }

  /** The answer about the build as it is kept: a plan over it does not change where it stands and what it takes there. */
  get now() { return (this.kept || this.answer)?.now || null; }

  /** Where the build stands, or would start as it is kept, by the places' ids; null while nobody can say. */
  get here() {
    const { now } = this;
    return now ? now.cards && (now.cards.length ? now.cards.map(String) : ["ram"]) : this.drawnAt;
  }

  get best() { return this.answer?.best ? PlaceNow.idOf(this.answer.best) : ""; }

  // ── the plan ─────────────────────────────────────────────────────────────────────────────────────────

  /** The plan moves a part of the model, and the build stays. */
  get part() { return this.plan?.part || null; }

  /** The controller's layout of what the plan lays; null while nobody said it. */
  get layout() {
    const { plan, builder } = this;
    return plan && !plan.part ? (plan.forecast || plan.train || builder.train?.place?.answer?.train)?.layout || null : null;
  }

  /** The place the plan lays the whole build at, by its id: "" for no plan, a part's, and one over several cards. */
  get planned() {
    const { plan, layout } = this;
    if (!plan || plan.part) return "";
    return !layout ? plan.destination : layout.cards.length > 1 ? "" : String(layout.primary ?? "ram");
  }

  /** The row of the place chosen. Of a plan that something stops for it tells a guest nothing: a guest's question knows no plan (places-ask.js PlaceQuestion.saved). */
  get plannedRow() { return (this.admin || !this.plan?.evict.length) && this.rows.find((row) => row.id === this.planned) || null; }

  /** Where the plan lays the build, in words. Over several cards, and before the rows are said, the plan's own figures tell whether a part of it goes to the RAM,
   *  and the map which cards its shares lie on. */
  get goes() {
    const row = this.answer && this.plannedRow;
    if (row) return PlaceNow.words([row.id, ...(row.sharesRam ? ["ram"] : [])]);
    const ids = this.planned ? [this.planned] : (this.layout?.cards || (this.place?.cards || []).map((card) => card.index)).map(String);
    return PlaceNow.words([...ids, ...(this.place?.verdict === "spill" && !ids.includes("ram") ? ["ram"] : [])]);
  }

  /** Where the plan moves a part of the model: `place` «RAM», `words` «the projector in RAM». */
  get partGoes() {
    const { part } = this, row = this.parts?.find((one) => one.part?.kind === part.kind), at = PartPlace.ofLane(part.target), card = `GPU ${at?.card}`;
    const [key, place] = { ram: ["placeStepPartRam", "RAM"], card: ["placeStepPartCard", card] }[at?.place] || ["placeStepPartDisk", ""], said = (name) => t(key, { part: name, place: card });
    return { place: place || said("").trim(), words: said(row?.words || part.words) };
  }

  /** Whether the plan may start: the map's word, and, while the plan's own is on its way, the row's, which says already that the start would be refused. */
  get canStart() { return this.startable && !this.gone && !(this.plan?.start === null && this.answer && this.plannedRow?.said.starts === false); }

  // ── what every build says of its size ────────────────────────────────────────────────────────────────

  /** Nobody said it yet, or nobody will. */
  get unsaid() { return this.state === "asking" ? { text: t("placeStepAsking"), state: "reading" } : { text: t("placeStepUnknown"), state: "unknown" }; }

  static fact(id, key, said) { return { id, word: t(key), state: "known", ...said }; }

  static gib(mib) { return t("trainGib", { n: PlaceRow.gib(mib) }); }

  /** What the build takes: on its card with its cache, or on the card and in the RAM where it keeps a part of itself there. `row`: the place it is said of. */
  sizeSaid({ sizeMiB, takesMiB, spillsMiB, ramMiB }, row = null) {
    const { byPeak, percent } = row?.said || {};
    if (!Number.isFinite(sizeMiB)) return this.unsaid;
    if (byPeak || Number.isFinite(percent)) return { text: `≈${PlaceNow.gib(sizeMiB)}`, tip: byPeak ? t("placeStepByPeak") : "" };
    if (ramMiB > 0 && !(spillsMiB > 0)) return PlaceNow.bothSaid(takesMiB, ramMiB);
    return { text: t("machineSizeExact", { gb: PlaceRow.gib(sizeMiB) }), tip: this.draftTip };
  }

  /** `n`: over how many cards. */
  static bothSaid(card, ram, n = 1) { return { text: ram > 0 ? t("placeStepSizeBoth", { n, card: PlaceRow.gib(card), ram: PlaceRow.gib(ram) }) : PlaceNow.gib(card) }; }

  /** The row a size is read off where the build stands at none of them: the place chosen, the best one, the first with a size. */
  get sized() {
    const known = this.rows.filter((row) => Number.isFinite(row.said.sizeMiB));
    return known.find((row) => row.id === this.planned) || known.find((row) => row.id === this.best) || known[0] || null;
  }

  /** The draft's own cache is in no figure. */
  get draftTip() {
    const draft = this.cell?.fit?.model?.draft;
    return draft ? t(draft.gb === null ? "machineSizeDraftUnknown" : "machineSizeDraftKv") : "";
  }

  /** An engine that takes a share of a card takes more than its model needs. */
  modelFact() {
    const row = this.rows.find((one) => Number.isFinite(one.said.modelMiB));
    return row && PlaceNow.fact("model", "placeStepFactModel", { text: PlaceNow.gib(row.said.modelMiB) });
  }

  /** Whether some other place takes the build: then it is worth dragging. */
  get movesElsewhere() { return this.state === "asking" || (this.state === "said" && this.rows.some((row) => !row.said.here && row.said.starts)); }

  // ── what is to be known first ────────────────────────────────────────────────────────────────────────

  /** The first of `NOTES` that is so: {id, tone, words, presses}, `presses` each {text, attrs}. */
  note(view) {
    for (const say of this.constructor.NOTES) {
      const said = this[say](view);
      if (said) return { id: say, tone: "", presses: [], ...said };
    }
    return null;
  }

  /** The machine or the controller did not answer, or the controller refused in words of its own. */
  static silent(error) { return !(error?.data?.key || error?.key) || (error.data || error).key === "engineMachineSilent"; }

  /** The place pressed last was not taken. */
  notLaid() {
    const refusal = this.step.choice.refusal;
    if (refusal?.cellId !== this.id) return null;
    const why = refusal.error?.data === null || refusal.error?.name === "TimeoutError" ? t("placeStepSayFailed") : errorWords(refusal.error);
    return { tone: "bad", words: t("placeStepSayNotLaid", { place: PlaceNow.words([refusal.place]), why }) };
  }

  unread() {
    if (this.state !== "failed") return null;
    const words = PlaceNow.silent(this.error) ? t("placeStepSayFailed") : t("placeStepSayRefused", { why: errorWords(this.error) });
    return { tone: "warn", words, presses: [{ text: t("placeStepAgain"), attrs: 'data-place-again data-t="machine-build-place-again"' }] };
  }

  /** The place whose shortage is worth a word: where the plan lays the build, else where it stands. */
  get tight() { return this.plan && !this.part ? this.plannedRow : this.rows.find((row) => row.said.here) || null; }

  static STEP(step, text) { return { text, attrs: `data-build-step="${step}" data-t="machine-build-place-step" data-t-id="${step}"` }; }

  /** An engine that takes its share of the card whatever the model: the share is what does not fit, and it is a setting. */
  share() {
    const row = this.tight || this.rows.find((one) => one.said.fit === "cardShort"), { starts, percent, fit, modelMiB, freeMiB } = row?.said || {};
    if (starts !== false || fit !== "cardShort" || !Number.isFinite(percent) || !(modelMiB < freeMiB) || !this.shareField) return null;
    return { tone: "warn", words: t("placeStepSayShare", { model: PlaceRow.gib(modelMiB), engine: this.engineName, percent: String(Math.round(percent)), field: this.shareField }),
      presses: [PlaceNow.STEP("params", t("placeStepToSettings"))] };
  }

  /** The RAM is short, and the largest build in it is what to stop. */
  ramHeld() {
    const { starts, fit, ramMiB, spillsMiB } = this.tight?.said || {};
    if (starts !== false || fit !== "ramShort") return null;
    const first = this.holderOf(["ram"]);
    if (!first) return null;
    const own = ramMiB > 0 && !(spillsMiB > 0), said = { cell: first.name, gb: PlaceRow.gib(first.gb * 1024), field: t("pmExpertsInRamGib") };
    return { tone: "warn", words: t(own ? "placeStepSayRamOr" : "placeStepSayRam", said), presses: own ? [PlaceNow.STEP("params", t("placeStepToSettings"))] : [] };
  }
}

/** A saved build: it stands at a place already, whether it runs there or would start there. */
export class SavedPlaces extends PlaceNow {
  static NOTES = ["notLaid", "failed", "unread", "noFile", "unconfirmed", "grouped", "code", "refused", "share", "ramHeld"];
  /** As much of the engine's own line as a note has room for. */
  static LINE = 160;

  get phase() { return MachineMap.phase(this.server); }
  /** It holds memory now: another place is a move, and it stops first. */
  get moves() { return MachinePlan.HOLDS.includes(this.phase); }
  get locked() { return true; }
  get head() { return this.moves ? "placeStepHeadRuns" : "placeStepHeadStart"; }
  /** The group «On demand» that starts it, {id, cards, on}: the group picks its place. */
  get group() { return this.answer?.group || null; }
  /** Why nothing starts it anywhere: the line of its engine ID is not reviewed, or no adapter takes the model's file (own-line.js). */
  get barred() { return OwnLine.refusalOf(this.server); }
  /** What keeps «Power» from starting it wherever it lies keeps the plan's start as well. */
  get canStart() { return !this.withheld && super.canStart; }

  /** Why the start «Power» would make is refused, by the controller's word on the plan, or on the build as it stands while the step is open: "" for want of room, else in words. null
   *  while nobody says that it would. The other one of a group «On demand» is named where the build goes once that one leaves the card, and only there: stopped for a build that has no
   *  room beside, it would be stopped for nothing. */
  get shut() {
    const said = this.plan ? this.plan.start : this.answer && this.now;
    if (said?.starts !== false) return null;
    if (said.refusal) return errorWords(said.refusal);
    const holder = this.group && this.stands?.starts && this.holderOf(this.here || []);
    return holder ? t("launchSafetyHeld", { cell: holder.name }) : "";
  }

  get press() { return this.admin && !this.group && !this.barred && !this.builder.plan?.busy && (this.moves || MachineMap.groupOf(this.phase) === "bench"); }
  get drags() { return this.admin && !this.group && !this.gone && !!(this.moves ? this.cell.stop : this.cell.launch) && this.movesElsewhere; }

  /** Where the lanes draw it, or the map lays it, while the controller has not said. A plan lays it elsewhere, and tells nothing of where it stands. */
  get drawnAt() {
    const held = Object.entries(this.held).filter(([, blocks]) => blocks.some((one) => one.cellId === this.id)).map(([id]) => id), cards = held.filter((id) => id !== "ram");
    if (held.length) return cards.length ? cards : held;
    if (this.plan || this.moves || !this.place) return null;
    return this.place.cards?.length ? this.place.cards.map((card) => String(card.index)) : this.place.verdict === "ram" ? ["ram"] : null;
  }

  get stands() { return (this.kept || this.answer)?.places.find((said) => said.here) || null; }

  /** Where it is, in words, with the RAM where a part of it lies there. */
  get standsWords() {
    const { now, here } = this, byPeak = !!(this.kept || this.answer)?.places.some((said) => said.byPeak);
    return PlaceNow.words([...here, ...(now && !here.includes("ram") && PlaceRow.sharesRam({ ...now, byPeak }) ? ["ram"] : [])]);
  }

  // ── the facts ────────────────────────────────────────────────────────────────────────────────────────

  facts() { return [this.placeFact(), this.sizeFact(), this.ramFact(), this.peakFact(), this.modelFact()].filter(Boolean); }

  placeFact() {
    const { here, moves, stands } = this, said = (more) => PlaceNow.fact("place", moves ? "placeStepFactRuns" : "placeStepHere", more);
    if (!here) return said(this.unsaid);
    if (stands?.fit === "cardShort" && !stands.starts) return said({ text: t("placeStepNoPlace"), tone: "bad" });
    if (moves || this.group) return said({ text: this.standsWords });
    return said({ text: this.standsWords, tip: here.length > 1 ? t("placeStepPairTip") : this.goesByPower ? t("placeStepHereTip", { power: t("launchSafetyPower") }) : "" });
  }

  /** Whether «Power» would start it where it stands, as far as anybody said. */
  get goesByPower() { return MachineMap.groupOf(this.phase) === "bench" && !this.gone && !this.barred && this.now?.starts !== false; }

  sizeFact() {
    const { now, stands } = this, said = (more) => PlaceNow.fact("size", this.moves ? "placeStepFactHolds" : "placeStepFactTakes", more);
    if (!now) return said(this.unsaid);
    if (now.running) return said(!Number.isFinite(now.takesMiB) ? this.unsaid : now.cards?.length ? PlaceNow.bothSaid(now.takesMiB, now.ramMiB, now.cards.length) : { text: PlaceNow.gib(now.takesMiB) });
    // A build kept over two cards that no calculation knows has no size of its own: it is said by a place that has one.
    return said(Number.isFinite(now.sizeMiB) ? this.sizeSaid(now, stands && new PlaceRow(stands)) : this.sized ? this.sizeSaid(this.sized.said, this.sized) : this.unsaid);
  }

  ramFact() {
    const { now } = this;
    return now && !now.running && now.spillsMiB > 0 ? PlaceNow.fact("ram", "placeStepFactRam", { text: PlaceNow.gib(now.spillsMiB + (now.ramMiB || 0)), tone: "warn" }) : null;
  }

  /** The most its runs held, on the cards and in the RAM, and a way to forget it: a build that changed since is measured anew by its next run. */
  peakFact() {
    const mark = PeakMark.of(this.server.peak), said = (more) => PlaceNow.fact("peak", "placeStepFactPeak", more);
    if (!["peak", "stale"].includes(mark?.kind)) return this.step.forgot === this.id ? said({ text: t("placeStepForgotten"), state: "none" }) : null;
    return said({ text: PeakMark.size([mark.figureOf("cards"), mark.ram].filter(Boolean).map(({ mib }) => PeakMark.tenths(mib)).join(" + ")), tip: mark.title(), forget: this.admin });
  }

  // ── what is to be known first ────────────────────────────────────────────────────────────────────────

  /** Its last start failed: when, and what it died of (cell-error.js), with the last lines of its log in the hover. */
  failed({ facts: { lastStop } }) {
    if (this.phase !== "error") return null;
    const { friendly, raw } = CellError.fell(this.server), line = String(raw || "").trim().split("\n")[0], cut = line.length > SavedPlaces.LINE ? `${line.slice(0, SavedPlaces.LINE)}…` : line;
    const why = [friendly, cut].filter(Boolean).join(": ");
    return { tone: "bad", words: Number.isFinite(lastStop?.at) ? t("placeStepSayFell", { when: lastStop.written(false), why }) : t("placeStepSayFellOnce", { why }), tip: CellError.blockTitle(this.server) };
  }

  noFile() {
    if (!this.gone || this.moves) return null;
    return { tone: "warn", words: this.lack.state === "absent" ? t("placeStepSayNoFile") : PlaceNow.sentence(LibraryLack.words(this.lack)), presses: this.admin ? [PlaceNow.STEP("quant", t("placeStepFetch"))] : [] };
  }

  /** The model stands over several cards, and nobody confirmed that this version of the engine starts so. */
  unconfirmed() {
    const { now, moves } = this, n = now?.cards?.length;
    return !moves && n > 1 && !now.confirmed ? { tone: "warn", words: t("placeStepSayTwo", { n, engine: this.engineSaid }) } : null;
  }

  /** The start would be refused for a reason that is not the memory of a place. */
  refused() {
    const why = this.barred || (this.now?.refusal ? errorWords(this.now.refusal) : "");
    return why && !this.moves && !this.group ? { tone: "bad", words: PlaceNow.sentence(why) } : null;
  }

  grouped() {
    const { group } = this;
    if (!group) return null;
    const cards = PlaceNow.words(group.cards.map(String));
    if (group.on) return { words: t("placeStepSayGroupOn", { cards }) };
    return { tone: "warn", words: t("placeStepSayGroupOffOwn", { cards }), presses: !this.admin ? []
      : [{ text: t("pathEnableGroup"), main: true, attrs: `data-od-enable="${this.id}" data-od-group="${group.id}" data-t="machine-build-place-group"` }] };
  }

  code({ facts }) { return !this.moves && facts.code?.refused ? { tone: "warn", words: facts.codeWords, presses: [PlaceNow.STEP("params", t("placeStepToSettings"))] } : null; }

  // ── the word in the path ─────────────────────────────────────────────────────────────────────────────

  /** `said`: the map's own words on it, for a step that is shut or not answered yet. */
  value(said) {
    const { plan, stands, moves } = this;
    if (plan) return this.goesValue();
    if (this.state === "failed") return { words: t("placeStepNotCounted") };
    if (this.state !== "said" || !this.now) return { words: said, done: moves };
    if (this.gone && !moves) return { words: t("machineFitUnknown") };
    const closed = stands && !stands.starts, words = stands && {
      spills: () => t("machineFitSpill", { gb: PlaceRow.gib(stands.spillsMiB + (stands.ramMiB || 0)) }), unsized: () => t("machineFitUnsized", { index: stands.card }),
      ramShort: () => closed && t("placeStepNoRam"), cardShort: () => closed && t("placeStepNoPlace"), never: () => t("placeStepNever") }[stands.fit]?.();
    // A start that is refused for something else than the place is no fault of the place.
    const short = ["ramShort", "cardShort", "never"].includes(stands?.fit);
    return { words: words || (this.here ? this.standsWords : t("machineFitUnknown")), done: moves, bad: !moves && short && !stands.starts };
  }

  goesValue() {
    // What keeps it from any start is no fault of the place.
    const { plan, canStart } = this, bad = !canStart && !this.withheld;
    if (plan.part) return { words: t("placeStepPathPart", { place: PlaceNow.words(this.here || []), part: this.partGoes.words }), bad, next: canStart };
    // What does not go in is said; a place the engine does not take is only named.
    if (bad && !plan.start?.refusal) return { words: t("pathPlaceTooSmall", { where: this.goes }), bad };
    return { words: `→ ${this.goes}`, bad, next: canStart };
  }
}

/** A build being assembled: it has no place until one is chosen, and nothing is counted before it is locked. */
export class DraftPlaces extends PlaceNow {
  static NOTES = ["notLaid", "unlocked", "trust", "unread", "grouped", "share", "ramHeld", "trusted"];

  get now() { return null; }
  get here() { return null; }
  get moves() { return false; }
  get head() { return "placeStepHeadNew"; }
  get press() { return this.admin && this.locked && !this.builder.plan?.busy; }
  get drags() { return this.locked && !this.gone && (!this.admin || this.movesElsewhere); }

  facts() {
    const { plan, sized } = this, planned = plan && !plan.part;
    const size = !this.locked && this.admin ? { text: t("placeStepAfterLock"), state: "none" } : sized ? this.sizeSaid(sized.said, sized) : this.unsaid;
    return [PlaceNow.fact("place", "pathNodePlace", planned ? { text: this.goes } : { text: t("placeStepNotChosen"), state: "none" }), PlaceNow.fact("size", "placeStepFactTakes", size), this.modelFact()].filter(Boolean);
  }

  /** Nothing is counted for a guest, whatever the build: what holds its start back from everybody is said first. */
  note(view) {
    const said = super.note(view), viewer = t("placeStepSayViewer");
    if (this.admin) return said;
    return said ? { ...said, words: `${said.words} ${viewer}` } : { id: "viewer", tone: "", words: viewer, presses: [] };
  }

  unlocked() { return this.locked ? null : { words: [t("placeStepSayLock"), ...(this.admin ? [t("placeStepSayLockMore")] : [])].join(" ") }; }

  /** The same build is kept already, and a group «On demand» starts it. */
  grouped({ facts: { grouped: group } }) {
    if (!group || group.asking) return null;
    const cards = group.cards ? PlaceNow.words(group.cards.map(String)) : "", models = { text: t("pathToModels"), attrs: 'data-launch-models data-t="machine-build-place-models"' };
    if (group.off === false) return { words: t("placeStepSayGroupOn", { cards }), presses: [models] };
    const enable = group.off && this.admin ? [{ text: group.label, main: true, attrs: `data-enable-launch-group="${group.id}" data-t="machine-build-place-group"` }] : [];
    return { tone: "warn", words: [group.off ? t("placeStepSayGroupOff", { cards }) : group.words, group.refusal].filter(Boolean).join(" "), presses: [models, ...enable] };
  }

  /** The model starts code of its own, and the start waits for the person's trust, whatever is counted of the places. */
  trust({ facts: { trust } }) {
    return trust ? { tone: "warn", words: [trust.words, trust.alias ? "" : trust.why].filter(Boolean).join(" "),
      presses: trust.alias ? [{ text: t("pmTrustModelCode"), main: true, attrs: 'data-build-trust data-t="machine-build-trust-now"' }] : [] } : null;
  }

  /** Once the trust is given it is said, where nothing else is to be. */
  trusted() { return this.plan && this.builder.trust.code().state === "trusted" ? { words: t("placeStepSayTrusted", { engine: this.engineName }) } : null; }

  /** `facts` of the draft; `next`: whether the place is the step to take now. */
  value(facts, next) {
    if (!this.locked) return { words: t("pathPlaceAfterLock"), dim: true };
    if (!this.plan) return { words: t("placeStepChoose"), next };
    // A check on its way takes nothing back, a size nobody knows is said by the row of the place, and nothing is weighed for a guest (`note`). A start the
    // controller refuses wherever there is room is no fault of the place.
    if (this.plan.checking || !this.admin || facts.refused) return { words: this.goes };
    if (facts.uncertainty && this.plannedRow?.said.fit !== "unsized") return { words: facts.uncertainty };
    return facts.canStart ? { words: this.goes || t("machineFitUnknown"), done: true } : { words: t("pathPlaceTooSmall", { where: this.goes }), bad: true };
  }
}
