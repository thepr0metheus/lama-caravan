import { CaravanIcon } from "./caravan-icons.js";
// The stage of the machine page's launch block (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14): the content of the node the
// path shows (launch-path.js), in a room of one height whatever it holds, so the page under the block never jumps between states. A
// node's content is drawn here, a node a method (`DRAW`), from what the builder decided (machine-build.js `MachineBuild.pathView`): the
// cards of a step in a grid with «✕ Clear the pick» above them where the old shelf swiped them sideways under arrows, the model's three
// texts as one card (issue #747), the place with the card carried onto a lane, the plan and what it takes there, what a start
// still waits for. Nothing is decided here; the absence of each fact is said in its own words (launch-workspace.js, the builder's
// `noneWords` and `setsWords`), never drawn as an empty card.
import { t } from "./i18n.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { ModelRating } from "./model-rating.js";
import { QuantCarousel } from "./quant-carousel.js";
import { StageParts } from "./stage-parts.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class LaunchStage {
  /** The node shown → the method that draws it. A node nobody named draws the how-to, never another node's content. */
  static DRAW = { howto: "howHtml", model: "modelHtml", engine: "engineHtml", quant: "quantHtml", params: "paramsHtml", place: "placeHtml",
                  power: "powerHtml", talk: "talkHtml" };

  /** The stage's content for `view` (MachineBuild.pathView): `shown` names the node. */
  static html(view) {
    return LaunchStage[LaunchStage.DRAW[view.shown] || LaunchStage.DRAW.howto](view);
  }

  /** What scrolls of a drawn stage: the list of a saved assembly's settings, which stands over the bar of what is not applied (issue #652), or the
   *  stage itself. Asked wherever the stage's scroll is kept or let go. */
  static scroller(stage) {
    return stage?.querySelector?.("[data-stage-list]") || stage;
  }

  /** A step's head: its name and what it is for, in one line. */
  static headHtml(word, hint, selection = null) {
    const slot = selection === null ? "" : `<div class="launch-stage-selection">${selection}</div>`;
    return `<div class="launch-stage-head"><b>${escapeHtml(t(word))}</b>${slot}<span>${escapeHtml(t(hint))}</span></div>`;
  }

  /** What stands in a step's place, over its cards, with the press that empties it (the old ✕ on the rail): only while the assembly may be
   *  changed. Locked, the step says how to change it instead; nothing picked says nothing — the cards are the choice. The press says what
   *  it does to the pick — «Clear the pick», «Убрать выбор» — and never "place" or "free up space" (issue #132): «4 · Place» is another node
   *  of the path, and «Free up space…» opens the disk clean-up; in Russian it read «Освободить место», the clean-up's words exactly. */
  static pickedHtml(view, kind) {
    const b = view.builder;
    if (b.assembly.fixed) {
      return `<p class="launch-stage-locked" data-t="machine-build-locked">${escapeHtml(t("pathLockedNote", { fix: t("launchSafetyFix") }))}</p>`;
    }
    const card = b.picked[kind] ? b.held[kind] : null;
    // A quant the machine lacks, viewed (issue #268): it is the step's selection though no file stands in the build — name it with the same
    // press that lets it go (`empty("quant")` clears the view). Nothing absent is locked or started; this line only says what is looked at.
    if (kind === "quant" && !card && b.quantView && b.editable()) {
      return `<div class="launch-stage-picked"><span>${escapeHtml(t("pathPicked"))} <b>${escapeHtml(b.quantViewName)}</b></span>`
        + `<button type="button" class="launch-stage-empty" data-build-empty="quant" data-machine-own data-t="machine-build-empty" data-t-id="quant">`
        + `<span aria-hidden="true">${CaravanIcon.html("close")}</span> ${escapeHtml(t("machineBuildEmptyIt"))}</button></div>`;
    }
    if (!card || !b.editable()) return "";
    const name = escapeHtml(kind === "engine" ? view.nodes.engine.words : b.constructor.named(card, b));
    const title = kind === "params" ? ` title="${name}"` : "";
    return `<div class="launch-stage-picked"><span${title}>${escapeHtml(t("pathPicked"))} <b>${name}</b></span>`
      + `<button type="button" class="launch-stage-empty" data-build-empty="${kind}" data-machine-own data-t="machine-build-empty" data-t-id="${kind}">`
      + `<span aria-hidden="true">${CaravanIcon.html("close")}</span> ${escapeHtml(t("machineBuildEmptyIt"))}</button></div>`;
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

  /** The engine IDs (issue #720, the owner's variant Б): one grid of every engine ID with an engine (engine-id-grid.js) — the ones the model
   *  is marked for first, a search, three filters, a star on each card —, each card the builder's (`cardHtml`). While the aliases are not
   *  read there is no grid, and which absence that is is said: reading, or failed. Under them the owner's note on the engine picked (issue
   *  #53), or that one is to be picked. */
  static engineHtml(view) {
    const b = view.builder;
    const reader = b.aliasesRead();
    const grid = reader.data ? b.ids.grid.html(b.cards("engine"), { host: b.host, words: t, card: (card) => b.cardHtml(card) }) : "";
    const words = [...(reader.data ? [] : [reader.unreadWords()]), ...(view.line?.files?.length ? [] : [b.noneWords("quant")])];
    const id = b.runner;
    const note = id ? LaunchWorkspace.enginePanel(id, view.engineRows, view.notes).html
      : `<p class="cw-empty" data-t="cell-engine-note" data-t-state="none">${escapeHtml(t("pathEngineNoteFirst"))}</p>`;
    return `${LaunchStage.pickedHtml(view, "engine")}${LaunchStage.headHtml("bvEngineId", "pathEngineHint")}${grid}`
      + `${LaunchStage.wordsHtml("engine", words)}<div class="launch-stage-note" data-t="machine-build-engine-note">${note}</div>`;
  }

  /** The quants: the whole line of the model's quants, worst first (issue #263), drawn as the owner's carousel (issue #268, «Микс A2») —
   *  a dot-axis of quality on top, equal-width short cards in a line you scroll sideways below, and one line naming the selected quant with
   *  the single «download» for one the machine lacks (it opens /hf, no auto-download). The drawing is QuantCarousel's; the row it reads is
   *  the builder's (`quantRowView`), the same one a saved assembly shows. */
  static quantHtml(view) {
    const b = view.builder;
    const cards = b.cards("quant");
    return `${LaunchStage.pickedHtml(view, "quant")}${LaunchStage.headHtml("machineBuildQuant", "pathQuantHint")}`
      + QuantCarousel.html(view, { pressable: true })
      + LaunchStage.wordsHtml("quant", cards.length ? [] : [b.noneWords("quant")]);
  }

  /** The settings: the sets offered for the engine picked — the maker's, a draft, the caravan's defaults, the saved ones, the cells' — in a
   *  grid, what became of the saved sets, and under them the room the settings panel is mounted in (launch-settings.js LaunchSettingsPanel:
   *  the values, their sources, the command). No engine picked: a set belongs to its engine, and that is said. */
  static paramsHtml(view) {
    const b = view.builder;
    const head = LaunchStage.headHtml("machineBuildParams", "pathParamsHint", LaunchStage.pickedHtml(view, "params"));
    if (!b.picked.engine) return head + LaunchStage.wordsHtml("params", [b.noneWords("params"), ...b.setsWords()]);
    const cards = b.cards("params");
    return `${head}<div class="launch-stage-grid is-sets">${cards.map((card) => b.cardHtml(card)).join("")}</div>`
      + LaunchStage.wordsHtml("params", [...(cards.length ? [] : [b.noneWords("params")]), ...b.setsWords()])
      + '<div class="launch-workspace-params" data-launch-workspace-params></div>';
  }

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

  /** The talk of an assembly that does not run: there is nobody to talk to yet, and that is said. */
  static talkHtml() {
    return `<p class="launch-stage-empty-words" data-t="machine-build-talk" data-t-state="later">${escapeHtml(t("pathTalkLater"))}</p>`;
  }
}
