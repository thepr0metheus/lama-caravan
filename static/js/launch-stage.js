import { CaravanIcon } from "./caravan-icons.js";
// The stage of the machine page's launch block (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14): the content of the node the
// path shows (launch-path.js), in a room of one height whatever it holds, so the page under the block never jumps between states. A
// node's content is drawn here, a node a method (`DRAW`), from what the builder decided (machine-build.js `MachineBuild.pathView`): a step
// of the build by its own module (launch-engine-stage.js, launch-quant-stage.js, launch-settings-step.js), the model's three texts as one
// card (issue #747), the place with the card carried onto a lane, the plan and what it takes there, what a start still waits for. Nothing is decided here; the absence of each fact is said in its own words (launch-workspace.js, the builder's
// `noneWords` and `setsWords`), never drawn as an empty card.
import { t } from "./i18n.js";
import { EngineStage } from "./launch-engine-stage.js";
import { QuantStage } from "./launch-quant-stage.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { ModelRating } from "./model-rating.js";
import { SettingsPaint } from "./settings-paint.js";
import { StageParts } from "./stage-parts.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class LaunchStage {
  /** The node shown → the method that draws it. A node nobody named draws the how-to, never another node's content. */
  static DRAW = { howto: "howHtml", model: "modelHtml", engine: "engineHtml", quant: "quantHtml", params: "paramsHtml", place: "placeHtml",
                  power: "powerHtml" };

  /** The stage's content for `view` (MachineBuild.pathView): `shown` names the node. */
  static html(view) {
    return LaunchStage[LaunchStage.DRAW[view.shown] || LaunchStage.DRAW.howto](view);
  }

  /** What scrolls of a drawn stage: the table of the Settings step, over the command and the bar of what is not applied (issues #652, #752), on a stage too
   *  small for that the whole step; the list under the facts of a saved assembly's Power step (issue #676); and of any other step the stage itself. Asked
   *  wherever the stage's scroll is kept or let go. */
  static scroller(stage) {
    const room = stage?.querySelector?.(SettingsPaint.ROOM);
    return room ? SettingsPaint.scroller(room) : stage?.querySelector?.("[data-stage-list]") || stage;
  }

  /** A step's head: its name and what it is for, in one line. */
  static headHtml(word, hint) {
    return `<div class="launch-stage-head"><b>${escapeHtml(t(word))}</b><span>${escapeHtml(t(hint))}</span></div>`;
  }

  /** What a step says beside its cards: which absence it is, each line by its hook. */
  static wordsHtml(kind, words) {
    return words.map((said, i) => `<p class="machine-build-none" data-t="machine-build-none" data-t-id="${kind}${i ? `-${i}` : ""}">${escapeHtml(said)}</p>`).join("");
  }

  /** With no model picked (issue #86, variant В): the three steps of a launch, and where a saved assembly is found. */
  static howHtml() {
    return `${LaunchWorkspace.howHtml()}<p class="launch-stage-note">${escapeHtml(t("pathHowSaved"))}</p>`;
  }

  /** The model (issue #747): the row of its facts — its author, its work, the window it was trained for, its size (machine-models.js `factsOf`)
   *  —, its mark, the same one its row of the list has, and the pages it opens on; under it the card of its three texts, each naming its own
   *  absence (launch-workspace.js `rows`). */
  static modelHtml(view) {
    const line = view.line;
    return StageParts.factsHtml(view.modelFacts, { attrs: `data-t="machine-build-model" data-t-id="${escapeHtml(line.name)}"`, end: LaunchWorkspace.jumps(line),
      more: line.rated ? ModelRating.buttonsHtml(line.name, line.mark, t, { hook: 'data-t="machine-build-rate"' }) : "" })
      + LaunchWorkspace.rows(line.name, view.notes);
  }

  /** The engine IDs (launch-engine-stage.js, issue #748): the facts of the one picked, how to choose, and the tiles of the engines. Under them what
   *  is missing: the IDs while the aliases are being read or were not, the model's files. */
  static engineHtml(view) {
    const b = view.builder, reader = b.aliasesRead();
    const words = [...(reader.data ? [] : [reader.unreadWords()]), ...(view.line?.files?.length ? [] : [b.noneWords("quant")])];
    return EngineStage.draftHtml(view) + LaunchStage.wordsHtml("engine", words);
  }

  /** The quants (launch-quant-stage.js, issue #749): the facts of the file picked, how to choose, and every file of the model as a bar. */
  static quantHtml(view) {
    return QuantStage.draftHtml(view);
  }

  /** The settings: the sets as tiles, the table, the launch command, and the bar of what is changed (launch-settings-step.js, issue #752). */
  static paramsHtml(view) { return view.builder.panel.html(); }

  /** The place: the assembly as a card carried onto a lane of the rack above (MachineDrag, under the builder's key, once it is locked), the
   *  plan's line with its Cancel (MachineMap.choiceHtml — the same line the live patch writes anew while a plan is laid), what to do while
   *  there is no plan, and what it takes where the plan lays it. The words of no plan stand after the plan's line, which hides them once it is
   *  a plan (launch-path.css), so the two never say two things while a drag lays one between two drawings. */
  static groupHtml(view) {
    const { group, admin } = view.facts;
    if (!group) return "";
    const enable = group.off && admin ? `<button type="button" data-enable-launch-group="${escapeHtml(group.id)}">${escapeHtml(group.label)}</button>` : "";
    return `<div class="launch-group" role="status">${escapeHtml(group.words)} ${escapeHtml(group.refusal || "")} ${enable}`
      + ` <button type="button" data-launch-models>${escapeHtml(t("pathToModels"))}</button></div>`;
  }

  /** What a placed launch waits for while its model's own Python code is not trusted (issue #703): the warning once, in the words of the
   *  drawing, with the one press that trusts it (LaunchTrust.press) — or, where no alias holds the trust, why there is no press. */
  static trustHtml(view) {
    const { trust } = view.facts;
    const press = trust.alias ? new Button({ kind: "main", text: t("pmTrustModelCode"), attrs: 'data-build-trust data-machine-own data-t="machine-build-trust-now"' }).html()
      : `<p>${escapeHtml(trust.why)}</p>`;
    return `<div class="launch-trust" data-t="machine-build-code-warning" data-t-state="${trust.alias ? "offered" : "no-holder"}"><p role="alert">${escapeHtml(trust.words)}</p>${press}</div>`;
  }

  static placeHtml(view) {
    const b = view.builder;
    const fixed = b.assembly.fixed;
    const key = escapeHtml(b.constructor.KEY);
    const facts = b.constructor.COLUMNS.map((kind) => `<span class="is-${kind}">${escapeHtml(b.held[kind] ? b.constructor.named(b.held[kind], b) : t(b.constructor.EMPTY[kind]))}</span>`)
      .join('<span aria-hidden="true"> · </span>');
    const lockFirst = t("pathPlaceLockFirst", { fix: t("launchSafetyFix") });
    const cargo = `<button type="button" class="launch-cargo${fixed ? " is-fixed" : ""}${view.on ? " is-on" : ""}"`
      + `${fixed ? ` data-machine-pick="${key}" aria-pressed="${!!view.on}" title="${escapeHtml(t("pathCargoHint"))}"` : ` disabled title="${escapeHtml(lockFirst)}"`}`
      + ` data-t="machine-build-cargo" data-t-id="${key}"><span class="launch-cargo-grip" aria-hidden="true">${CaravanIcon.html("grip")}</span>`
      + `<span class="launch-cargo-words"><strong>${escapeHtml(b.model)}</strong><span>${facts}</span></span></button>`;
    const none = `<p class="launch-place-none" data-t="machine-build-place" data-t-state="${fixed ? "unplaced" : "unlocked"}"><b>${escapeHtml(t("pathPlaceNone"))}</b>`
      + `<span>${escapeHtml(fixed ? t("pathPlaceDragHint") : lockFirst)}</span></p>`;
    const hint = view.facts.trust || view.facts.uncertainty || view.facts.group || !view.facts.planned ? "" : !view.facts.canStart ? "pathPlaceNoFitHint" : view.facts.admin ? "pathPlaceReadyHint" : "pathPlaceViewerHint";
    const estimate = view.estimate;
    return `<div class="launch-place"><div class="launch-place-cargo">${cargo}</div><div class="launch-place-plan">${fixed ? view.choice : ""}${none}${view.facts.trust ? LaunchStage.trustHtml(view) : LaunchStage.groupHtml(view)}`
      + `${hint ? `<p class="launch-place-hint" data-t="machine-build-place-hint" data-t-id="${hint}">${escapeHtml(t(hint, { power: t("launchSafetyPower") }))}</p>` : ""}</div></div>`
      + `<p class="launch-estimate" data-t="machine-build-estimate" data-t-state="${estimate.state}"><b>${escapeHtml(t("pathEstimate"))}</b>`
      + ` <span>${escapeHtml(estimate.words() || t("pathEstimateNone"))}</span></p>`;
  }

  /** The power of the assembly being built: what a start still waits for, a line a condition with its reason (launch-path-state.js
   *  PowerChecks), and how a start is made once every line is ticked. */
  static powerHtml(view) {
    const checks = view.checks;
    const rows = checks.rows.map((row) => `<li class="launch-check${row.ok ? " is-ok" : ""}" data-t="machine-build-check" data-t-id="${row.id}" data-t-state="${row.ok ? "ok" : "missing"}">`
      + `<span class="launch-check-mark" aria-hidden="true">${CaravanIcon.html(row.ok ? "done" : "missing")}</span><span><span class="launch-check-words">${escapeHtml(row.words)}</span>`
      + `${row.why ? `<span class="launch-check-why"> — ${escapeHtml(row.why)}</span>` : ""}</span></li>`).join("");
    return `<section class="launch-checks" data-t="machine-build-checks" data-t-state="${checks.ready ? "ready" : "waiting"}">`
      + `<b class="launch-stage-title">${escapeHtml(t("pathPowerTitle"))}</b><ul class="launch-check-list">${rows}</ul>`
      + (view.facts?.trust ? LaunchStage.trustHtml(view) : view.facts?.group ? LaunchStage.groupHtml(view) : `<p class="launch-stage-note">${escapeHtml(t("pathPowerHint", { power: t("launchSafetyPower") }))}</p>`) + "</section>";
  }
}
