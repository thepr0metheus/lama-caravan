// The foot of the step «Place» while a plan is laid (issue #753): where the build goes and whether it goes in, what stops for it, what the plan changes in the
// start command, and the presses. «Cancel» takes the plan back. The start of a saved build is the plan's own (machine-plan.js MachinePlanStart): the same
// question «Power» asks, and nothing starts without the answer. A new build is started by «Power», and the foot says so.
import { BuildLineSources } from "./build-values.js";
import { Listing } from "./i18n-data.js";
import { errorWords, lang, t } from "./i18n.js";
import { MachineMap } from "./machine-head.js";
import { PlaceNow } from "./place-now.js";
import { PlaceRow } from "./place-rows.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class PlacePlan {
  /** @param now the step as it is drawn (place-now.js), with a plan in it; @param facts what waits of a new build's start (machine-build.js `draftFacts`) */
  constructor(now, facts = {}) {
    Object.assign(this, { now, facts, plan: now.plan, builder: now.builder, saved: now.id !== now.builder.constructor.KEY });
  }

  html() {
    const { now, plan } = this, id = escapeHtml(now.id), starts = this.saved && now.admin, open = starts && !!now.step.unfolded.command;
    const command = starts ? new Button({ kind: "quiet", text: t(open ? "placeStepCommandHide" : "placeStepCommand"),
      attrs: `aria-expanded="${open}" data-place-fold="command" data-machine-own data-t="machine-build-place-command-fold"` }).html() : "";
    const cancel = new Button({ text: t("placeStepCancel"), disabled: plan.busy, attrs: `data-machine-plan-cancel="${id}" data-machine-own data-t="machine-build-place-cancel" data-t-id="${id}"` }).html();
    const start = starts ? new Button({ kind: "main", text: this.startWords(), disabled: !now.canStart || plan.busy,
      attrs: `data-machine-plan-start="${id}" data-machine-own data-t="machine-build-place-start" data-t-id="${id}"` }).html() : "";
    return `<div class="place-plan" data-t="machine-build-place-plan" data-t-id="${id}" data-t-state="${this.refused() ? "refused" : now.canStart ? "ready" : "waiting"}">`
      + `<p>${this.wordsHtml()}</p><span class="place-plan-acts">${command}${cancel}${start}</span>${open ? this.commandHtml() : ""}</div>`;
  }

  // ── the words ────────────────────────────────────────────────────────────────────────────────────────

  wordsHtml() {
    const [where, ...rest] = this.words();
    return `<b>${escapeHtml(where)}</b>${rest.map((words) => ` ${escapeHtml(words)}`).join("")}`;
  }

  /** The sentences of the foot, the place first. What holds the start back from everybody stands before the word on who may start at all. */
  words() {
    const { now, plan, saved } = this, place = plan.part ? now.partGoes.words : now.goes;
    return [t(saved ? "placeStepPlanOf" : "placeStepPlanPlace", { place }), this.stops(), ...this.verdict(), !now.admin ? t("placeStepPlanViewer") : saved ? "" : this.waits()].filter(Boolean);
  }

  stops() {
    const { evict } = this.plan, cells = evict.map((id) => MachineMap.nameOf(this.builder.drawn.cells.get(String(id)), id));
    return evict.length ? t("placeStepPlanStops", { n: evict.length, cells: Listing.of(lang).written(cells) }) : "";
  }

  /** Whether it goes in. The controller's word on the start is the first (`plan.start`, which may be of what a row of the place does not see: the rest of the
   *  machine's memory, the engine's own rule); until it comes, the row of the place tells. */
  verdict() {
    const { now, plan } = this, row = now.plannedRow, refused = this.refused();
    if (refused) return refused;
    if (plan.part) return [this.left()];
    const moves = now.moves ? t("placeStepPlanMoves") : "";
    // What stops frees its memory: the row says what is free then, and the foot what has to stop.
    if (plan.evict.length) return [moves];
    return [row && now.answer ? this.fits(row) : this.fitsBy(now.place?.verdict), moves];
  }

  refused() {
    const { now, plan: { start } } = this, row = now.plannedRow;
    if (now.withheld) return [t("placeStepPlanRefused", { why: now.withheld })];
    if (start || !(now.answer && row?.said.starts === false)) return PlacePlan.refusalOf(start, now.planned === "ram");
    return PlacePlan.refusalOf({ [row.said.fit === "cardShort" ? "card" : "ram"]: row.said.fit === "never" ? null : row.said, refusal: row.said.refusal }, row.isRam);
  }

  /** Why the machine would refuse the start the controller speaks of (`start`), in sentences; null where it would not, or nothing was said. */
  static refusalOf(start, onRam) {
    if (!start || start.starts) return null;
    const { ram, card, refusal } = start, other = t("placeStepPlanOther"), gb = (lack) => ({ gb: PlaceRow.gib(lack.shortMiB) });
    if (card) return [t("placeStepPlanShort", gb(card)), other];
    if (ram) return [t(onRam ? "placeStepPlanShort" : "placeStepPlanShortRam", gb(ram)), other];
    return [t("placeStepPlanRefused", { why: errorWords(refusal) })];
  }

  /** Why the start of a saved build is held back right before anything stops for it, in words; "" where it goes on. `preview` asks the controller once more (place-preview.js):
   *  the question may have stood long. A start it would refuse is not made, and without a word of it nobody is stopped: a neighbour, or this build where it runs. One that
   *  stops nobody goes on as before, for the start itself answers then (#753). */
  static async heldBack(plan, preview) {
    const { start, error } = await preview.startSaid();
    if (start) return (PlacePlan.refusalOf(start, plan.destination === "ram") || []).join(" ");
    return plan.leaving().length ? t("placeStepStopUnsaid", { why: PlaceNow.silent(error) ? t("placeStepSayFailed") : errorWords(error) }) : "";
  }

  fits(row) {
    const { fit, byPeak, takesMiB, leavesMiB, ramMiB, shortMiB } = row.said, gb = (mib) => PlaceRow.gib(mib);
    return { whole: () => (ramMiB > 0 && !byPeak ? t("placeStepPlanBoth", { card: gb(takesMiB), ram: gb(ramMiB) }) : t("placeStepPlanWhole", { left: gb(leavesMiB) })),
      spills: () => t("placeStepPlanSpills", { gb: gb(row.inRam) }), processor: () => t("placeStepPlanSlow"), unsized: () => t("placeStepPlanUnsized"),
      cardShort: () => t("placeStepPlanMay", { gb: gb(shortMiB) }),
      ramShort: () => t(row.isRam ? "placeStepPlanMay" : "placeStepPlanMayRam", { gb: gb(shortMiB) }) }[fit]?.() || "";
  }

  /** Over several cards the rows tell nothing, and the plan's own figures do. That nobody weighed the places is the note's to say, and no unknown size. */
  fitsBy(verdict) {
    const { now, plan } = this;
    if (verdict === "spill") return t("placeStepPlanSpills", { gb: PlaceRow.gib(now.place.ramGb * 1024) });
    return verdict === "unknown" && now.answer && !plan.checking ? t("placeStepPlanUnsized") : "";
  }

  /** A part of the model moves: how much more of the place is free then. */
  left() {
    const at = (answer) => answer?.places.find((said) => said.here), after = at(this.now.answer), before = at(this.now.kept);
    if (!Number.isFinite(after?.leavesMiB) || !Number.isFinite(before?.leavesMiB)) return "";
    return t("placeStepPlanLeft", { place: PlaceNow.words([PlaceNow.idOf(after)]), after: PlaceRow.gib(after.leavesMiB), before: PlaceRow.gib(before.leavesMiB) });
  }

  /** What starts a new build. While something else is to be done first, the note over the places says it. */
  waits() {
    const { now, facts } = this;
    return now.canStart && !facts.group && !facts.trust ? t("placeStepPlanPower", { power: t("launchSafetyPower") }) : "";
  }

  /** The start names the place, without what of the build goes to the RAM. */
  startWords() {
    const { now, plan } = this, ids = plan.part ? now.here || [] : now.planned ? [now.planned] : (now.layout?.cards || []).map(String);
    if (ids.length === 1 && ids[0] === "ram") return t(now.moves ? "placeStepRestartRam" : "placeStepStartRam");
    return t(now.moves ? "placeStepRestartOn" : "placeStepStartOn", { place: PlaceNow.words(ids) });
  }

  // ── what changes in the command ──────────────────────────────────────────────────────────────────────

  commandHtml() {
    const { now, plan, builder: b } = this, kept = b.keptBuild(now.server, now.id), engineId = String(now.server.engineId || "");
    // The aliases are being read: what the build starts by is not known yet.
    const said = !kept ? { state: "asking", lines: [] } : now.step.command.of({ config: kept.config, values: kept.values, engineId }, this.laid(kept, engineId), b.host);
    const words = { asking: () => PlaceNow.sentence(t("partLineAsking")), failed: () => PlaceNow.sentence(t("partLineFailed")), refused: () => BuildLineSources.refusalWords(said.refusal) }[said.state]
      || (() => (said.lines.length ? "" : t("placeStepCommandSame")));
    const code = (word) => `<code dir="ltr">${escapeHtml(word)}</code>`, side = (name, word) => (word === null ? `${code(name)} ${escapeHtml(t("placeStepCommandUnset"))}` : code(word));
    return `<div class="place-command" data-t="machine-build-place-command" data-t-state="${said.state}">${escapeHtml(words())}`
      + `${said.lines.map(({ name, before, after }) => `<span>${side(name, before)} → ${side(name, after)}</span>`).join("")}</div>`;
  }

  /** The build as the plan's start would save it. */
  laid(kept, engineId) {
    const { config, values, engineId: number } = this.plan.forecast || this.plan.train || kept.laid(this.plan.fields);
    return { config, values, engineId: number || engineId };
  }
}
