// The «Engine ID» step of the launch block (issue #748, the owner's choice of 2026-12-22): the row of facts over it and one card under it. A saved
// build's card has the versions of its engine on the machine, the engine's note, how the engine is changed; a new one's, a line that says how to
// choose or the note of the engine picked, and the tiles of the engines (build-id-grid.js). It is drawn of the parts the Model step made
// (stage-parts.js, issue #747) from what the build stands on (engine-step.js EngineStep); nothing is decided here, and what is not known says so
// in its own words.
import { BuildIdGrid } from "./build-id-grid.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { EngineTile } from "./engine-tile.js";
import { HostWords } from "./host-words.js";
import { t } from "./i18n.js";
import { LaunchEngineVerdict } from "./launch-engine-verdict.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { ModelFits } from "./model-fits.js";
import { StageChange } from "./stage-change.js";
import { StageParts } from "./stage-parts.js";
import { escapeHtml } from "./utils.js";
import { VersionOrder } from "./version-order.js";

export class EngineStage {
  /** A saved build's step (`view`: MachineBuild.cellView). */
  static savedHtml(view) {
    const step = view.nodes.engine, { builder: b } = view;
    const note = step.runner && EngineStage.notePart(view, step.runner);
    return EngineStage.factsHtml(step, { builder: b, via: view.details?.via || "", end: EngineStage.endsHtml(EngineStage.paramsHtml(step.runner)) })
      + StageParts.cardHtml([EngineStage.versionsPart(step, b.host), note, StageChange.part(t("stageChangeEngine"), view)].filter(Boolean), 'data-t="machine-build-engine-card"');
  }

  /** A new build's step (`view`: MachineBuild.pathView): the same row, with the ways to undo the pick at its end, and the card of a line and the
   *  tiles. A pick changes the words of the row and of the line, never their height: no tile moves under the hand. While the IDs are not read there
   *  is nothing to choose from, and no card. */
  static draftHtml(view) {
    const { builder: b } = view, step = view.nodes.engine;
    const row = b.picked.engine ? EngineStage.factsHtml(step, { builder: b, end: EngineStage.endsHtml(EngineStage.paramsHtml(step.runner), EngineStage.emptyHtml(b), step.card && BuildIdGrid.menuHtml(b, step.card, { hook: "machine-build-engine-menu", id: step.number, name: step.name })) })
      : StageParts.factsHtml([{ id: "engine", word: t("bvEngineId"), text: t("engineFactNone"), state: "none" }], { attrs: 'data-t="machine-build-engine-facts" data-t-id=""' });
    if (!b.aliasesRead().data) return row;
    return row + StageParts.cardHtml([EngineStage.linePart(view), { body: b.ids.html(view.engineRows), attrs: 'data-t="machine-build-part" data-t-id="ids"' }], 'data-t="machine-build-engine-card"');
  }

  /** The line over the tiles: why none can be picked now (`shutPart`); the note of the engine picked, or its own description; else how to choose
   *  (BuildIdGrid.hint). */
  static linePart(view) {
    const { builder: b } = view;
    return EngineStage.shutPart(b) || (b.runner ? EngineStage.notePart(view, b.runner, { open: b.ids.opened === b.runner })
      : EngineStage.saidPart("machine-build-engine-hint", "said", b.ids.hint()));
  }

  /** The note of the engine `runner` (LaunchWorkspace.enginePart), with what the builder knows of the engines' catalog: an engine only its ID names has its note there. */
  static notePart(view, runner, line = null) {
    const { builder: b } = view;
    return LaunchWorkspace.enginePart(runner, view.engineRows, view.notes, { editable: !!b.admin?.(), line, catalog: b.engineCatalog, failed: b.read === "failed" });
  }

  /** The line of a new build's step while nothing can be picked in it: the launch is locked, and how it is unlocked; nobody read which engines are
   *  blocked for the model — said here once, with the press that asks again where the asking failed. null where the choice is open. The quant's step
   *  has the same one (launch-quant-stage.js). */
  static shutPart(b) {
    if (b.assembly.fixed) return EngineStage.saidPart("machine-build-locked", "locked", t("pathLockedNote", { fix: t("launchSafetyFix") }));
    const unread = LaunchEngineVerdict.unread(b), failed = b.read === "failed";
    return unread ? EngineStage.saidPart("machine-build-engine-hint", failed ? "unread" : "reading", unread, failed ? `<button type="button" class="stage-press" data-launch-retry data-t="machine-build-engine-retry" data-t-id="line">${escapeHtml(t("cloudTryAgain"))}</button>` : "") : null;
  }

  static saidPart(hook, state, words, press = "") {
    return { beside: `<span data-t="${hook}" data-t-state="${state}">${escapeHtml(words)}</span>${press}`, attrs: 'data-t="machine-build-part" data-t-id="line"' };
  }

  /** The facts of what the build stands on (`step`, EngineStep.of): the ID with the engine's mark and name, its version, what the engine does,
   *  that the machine lacks the version, how the ID did with this model — or that the engine picks its model itself —, and the address an engine
   *  answers at (`via`). What is not read yet says so; what the ID does not have — a version, a type — is not there. */
  static factsHtml(step, { builder: b, via = "", end = "" }) {
    const { card, unread } = step, known = { state: "known" };
    const waits = { text: t(unread === "reading" ? "engineFactReading" : "engineFactUnread"), tip: b.aliasesRead().unreadWords(), state: unread };
    const facts = [
      { id: "engine", word: t("bvEngineId"), text: [card?.named.label || step.number, step.name].filter(Boolean).join(" · ") || step.words, state: step.done ? "known" : "none",
        html: step.done ? [card ? EngineIdGrid.labelHtml(card) : EngineStage.latin(step.number), step.mark && `<span class="stage-fact-mark">${step.mark}</span>`, escapeHtml(step.name)].filter(Boolean).join(" ") : "" },
      step.done && { id: "version", word: t("engineIdsColVersion"), cut: true, ...(unread ? waits : { text: card?.version || "", html: EngineStage.latin(card?.version), ...known }) },
      { id: "job", word: t("modelFactJob"), text: step.kind, cut: true, ...known },
      card && EngineIdGrid.missing(card, b.host) && { id: "host", word: t("engineFactHost", { host: HostWords.nameOf(b.host) }), text: t("engineFactHostNone"), tone: "bad", ...known },
      step.done && EngineStage.fitFact(step, b, waits),
      { id: "address", word: t("consumerConnectAddress"), text: via, html: EngineStage.latin(via), ...known },
    ];
    return StageParts.factsHtml(facts, { attrs: `data-t="machine-build-engine-facts" data-t-id="${escapeHtml(step.number)}"`, end });
  }

  /** How the ID did with the model: the mark its star shows (engine-id-grid.js) — started with it, on such a day, or marked by a person — or that
   *  there is none; marks not read are not «not marked». An engine that takes no file of the library picks its model itself, and that stands here
   *  instead. A file that lies straight in the library is kept no marks for, and has no such fact. */
  static fitFact(step, b, waits) {
    if (step.ownModel) return { id: "model", word: t("pathNodeModel"), text: t("engineFactOwnModel"), tip: t("machineBuildOwnWeights"), tone: "warn", state: "known" };
    if (!b.ids.model()) return null;
    const fact = { id: "fit", word: t("engineFactFit") }, read = b.ids.reading();
    if (step.unread) return { ...fact, ...waits };
    if (read !== "read") return { ...fact, text: t(read === "reading" ? "engineFactReading" : "engineFactUnread"), state: read };
    const { card } = step, words = EngineTile.fitWords(card?.fit);
    if (!card) return null;
    return card.fit ? { ...fact, text: words, html: `${ModelFits.signHtml(card.fit.source)} ${escapeHtml(words)}`, tone: card.fit.source === "auto" ? "good" : "", state: "known" }
      : { ...fact, text: words, state: "none" };
  }

  /** What stands at the row's end: its links and its presses, the ones there are. */
  static endsHtml(...ends) {
    const all = ends.filter(Boolean).join("");
    return all && `<div class="stage-ends">${all}</div>`;
  }

  /** The engine's parameters on /params, for the engine of the build: the link its window had (issue #651). It opens in this tab, and the launch
   *  being built is there when the person comes back (machine-build.js `rememberReturn`). */
  static paramsHtml(runner) {
    if (!runner) return "";
    return `<a class="stage-link" href="${escapeHtml(EngineGroups.href("parameters", runner))}" data-launch-catalog title="${escapeHtml(t("launchJumpParamsHint"))}"`
      + ` data-t="machine-build-engine-params" data-t-id="${escapeHtml(runner)}"><span aria-hidden="true">${CaravanIcon.html("params")}</span> <b>${escapeHtml(t("launchJumpParams"))}</b></a>`;
  }

  /** The press that takes what a step picked out of the launch («Clear the pick»), while the launch may be changed: neither locked nor starting. */
  static emptyHtml(builder, kind = "engine") {
    return builder.editable() ? `<button type="button" class="stage-link" data-build-empty="${kind}" data-machine-own title="${escapeHtml(t("machineBuildEmptyIt"))}" data-t="machine-build-empty" data-t-id="${kind}">`
      + `<span aria-hidden="true">${CaravanIcon.html("close")}</span> <b>${escapeHtml(t("machineBuildEmptyIt"))}</b></button>` : "";
  }

  /** The versions of the build's engine that stand on its machine, the newest first, its own said so: only when there are two or more — one is said
   *  by the facts. They are seen here, not picked: how the engine is changed is the last part's. */
  static versionsPart(step, host) {
    const cards = VersionOrder.newestFirst(step.cards.filter((card) => card.runner === step.runner && card.onHost));
    if (cards.length < 2) return null;
    const rows = cards.map((card) => {
      const own = card.key === step.number;
      return `<li class="engine-version${own ? " is-on" : ""}" data-t="machine-build-version" data-t-id="${escapeHtml(card.key)}" data-t-state="${own ? "own" : "other"}">`
        + `${EngineIdGrid.labelHtml(card)} ${EngineStage.latin(card.version)}${own ? ` <small>${escapeHtml(t("engineVersionOwn"))}</small>` : ""}</li>`;
    }).join("");
    return { mark: CaravanIcon.html("engines"), word: t("engineVersionsOn", { engine: step.name, host: HostWords.nameOf(host) }), quiet: true,
             beside: `<ul class="engine-versions">${rows}</ul>`, attrs: 'data-t="machine-build-part" data-t-id="versions"' };
  }

  /** Words that read left to right in every language of the page: a number, a version, an address. */
  static latin(words) {
    return words ? `<bdi dir="ltr">${escapeHtml(words)}</bdi>` : "";
  }
}
