import { CaravanIcon } from "./caravan-icons.js";
// The stage of the machine page's launch block (issue #104, the owner's form 2 «Путь сбоку» of 2026-11-14): the content of the node the
// path shows (launch-path.js), in a room of one height whatever it holds, so the page under the block never jumps between states. A
// node's content is drawn here, a node a method (`DRAW`), from what the builder decided (machine-build.js `MachineBuild.pathView`): the
// cards of a step in a grid with «✕ Clear the pick» above them where the old shelf swiped them sideways under arrows, the model's three
// texts as a list of rows where three columns held them (issue #276), the place with the card carried onto a lane, the plan and what it takes there, what a start
// still waits for. Nothing is decided here; the absence of each fact is said in its own words (launch-workspace.js, the builder's
// `noneWords` and `setsWords`), never drawn as an empty card.
import { t } from "./i18n.js";
import { LaunchWorkspace } from "./launch-workspace.js";
import { EngineGroups } from "./engine-groups.js";
import { QuantCarousel } from "./quant-carousel.js";
import { escapeHtml } from "./utils.js";

export class LaunchStage {
  /** The node shown → the method that draws it. A node nobody named draws the how-to, never another node's content. */
  static DRAW = { howto: "howHtml", model: "modelHtml", engine: "engineHtml", quant: "quantHtml", params: "paramsHtml", place: "placeHtml",
                  power: "powerHtml", talk: "talkHtml" };

  /** The stage's content for `view` (MachineBuild.pathView): `shown` names the node. */
  static html(view) {
    return LaunchStage[LaunchStage.DRAW[view.shown] || LaunchStage.DRAW.howto](view);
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

  /** The model: its facts — its repository, its work, the window it was trained for, its size, and the pages it opens on — and its three
   *  texts as a list of rows, each naming its own absence (launch-workspace.js `rows`). */
  static modelHtml(view) {
    const line = view.line;
    return `<div class="launch-stage-facts" data-t="machine-build-model" data-t-id="${escapeHtml(line.name)}">${view.modelFacts}${LaunchWorkspace.jumps(line)}</div>`
      + LaunchWorkspace.rows(line.name, view.notes);
  }

  /** The engines: every engine of the registry in a grid, the ones that run the model first; the other group under its own head, where an
   *  engine carried by a mouse is moved to (`data-engine-group`, machine-build.js `up`); the catalog's tile last. Under them the owner's
   *  note on the engine picked (issue #53), or that one is to be picked. */
  static engineHtml(view) {
    const b = view.builder;
    const cards = b.cards("engine");
    const main = cards.filter((card) => card.group !== "other");
    const other = cards.filter((card) => card.group === "other");
    const catalog = `<a href="${escapeHtml(EngineGroups.href("engines"))}" class="launch-stage-tile is-engine" data-launch-catalog data-t="machine-build-engine-catalog"`
      + ` aria-label="${escapeHtml(t("engineCatalogOpen"))}" title="${escapeHtml(t("engineCatalogOpen"))}"><span aria-hidden="true">${CaravanIcon.html("add")}</span><span>${escapeHtml(t("pathEngineCatalog"))}</span></a>`;
    // An empty main group is still where an engine is carried to: it says so.
    const lead = main.length ? main.map((card) => b.cardHtml(card)).join("") : `<span class="launch-stage-drop">${escapeHtml(t("launchGroupMain"))}</span>`;
    const words = [...(cards.length ? [] : [b.noneWords("engine")]), ...(view.line?.files?.length ? [] : [b.noneWords("quant")])];
    const id = b.picked.engine;
    const note = id ? LaunchWorkspace.enginePanel(id, view.engineRows, view.notes).html
      : `<p class="cw-empty" data-t="cell-engine-note" data-t-state="none">${escapeHtml(t("pathEngineNoteFirst"))}</p>`;
    // The engines that do not run the model fold under their head (the live page, 2026-11-15: fifteen dim cards took most of the stage under
    // the four real choices): the head says how many, a press opens them, each with its reason on its card, and the page keeps the choice
    // (`othersOpen`). Folded or not, the group is where an engine carried by a mouse is moved to (machine-build.js `up`).
    const open = !!b.othersOpen;
    const head = other.length
      ? `<button type="button" class="launch-stage-sub launch-stage-fold" data-build-others data-machine-own aria-expanded="${open}" data-t="machine-build-others"`
        + ` data-t-state="${open ? "open" : "shut"}">${escapeHtml(t("machineBuildUnavailable"))} · ${other.length} <span aria-hidden="true">${open ? CaravanIcon.html("down") : CaravanIcon.html("right")}</span></button>`
      : `<h4 class="launch-stage-sub">${escapeHtml(t("machineBuildUnavailable"))}</h4>`;
    const others = open || !other.length ? `<div class="launch-stage-grid">${other.map((card) => b.cardHtml(card)).join("")}</div>` : "";
    return `${LaunchStage.pickedHtml(view, "engine")}${LaunchStage.headHtml("bvEngineId", "pathEngineHint")}`
      + `<div class="launch-stage-grid" data-engine-group="main">${lead}${catalog}</div>`
      + `<div class="launch-stage-group${open ? " is-open" : ""}" data-engine-group="other">${head}${others}</div>`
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
    const hint = view.facts.group || !view.facts.planned ? "" : !view.facts.canStart ? "pathPlaceNoFitHint" : view.facts.admin ? "pathPlaceReadyHint" : "pathPlaceViewerHint";
    const estimate = view.estimate;
    return `<div class="launch-place"><div class="launch-place-cargo">${cargo}</div><div class="launch-place-plan">${fixed ? view.choice : ""}${none}${LaunchStage.groupHtml(view)}`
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
      + (view.facts?.group ? LaunchStage.groupHtml(view) : `<p class="launch-stage-note">${escapeHtml(t("pathPowerHint", { power: t("launchSafetyPower") }))}</p>`) + "</section>";
  }

  /** The talk of an assembly that does not run: there is nobody to talk to yet, and that is said. */
  static talkHtml() {
    return `<p class="launch-stage-empty-words" data-t="machine-build-talk" data-t-state="later">${escapeHtml(t("pathTalkLater"))}</p>`;
  }
}
