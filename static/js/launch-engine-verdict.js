import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { t } from "./i18n.js";
import { ModelFits } from "./model-fits.js";
import { OwnLine } from "./own-line.js";
import { RunnerOffer } from "./runner-offer.js";

/** What the build window says of one engine ID's card (issue #720, the owner's variant Б; #721): whether it may be picked, and why not.
 *  A card is refused only by what the controller refuses as well, each saying why: an engine the registry lacks and no line of its ID
 *  starts, a line the controller refuses a start by now (own-line.js OwnLine), the owner's block of the engine for this model (unread:
 *  not known to be allowed), and the machine's trial gate of its version (#223). None is refused for the model's file: the engine finds
 *  out at its start, and its log says it (the dropped refusals of #720). */
export class LaunchEngineVerdict {
  /** @param builder the build window (machine-build.js MachineBuild): its registry rows, the owner's choices, the engines' catalog. */
  constructor(builder) {
    this.builder = builder;
  }

  /** Card `card` of EngineIdGrid.cards with the window's verdict on it. */
  of(card) {
    const b = this.builder;
    const runner = b.row(card.runner);
    // An engine ID with its own line starts by the line, its engine a row of the registry or not (#719); the controller says whether a
    // start on it goes now and why not (#721), and a card it refuses says why in those words.
    const line = OwnLine.of(card.row);
    const row = runner || line?.row() || null;
    const catalog = (Array.isArray(b.engineCatalog) ? b.engineCatalog : []).find((group) => group?.id === card.runner) || null;
    const mark = EngineMark.from(runner || catalog);
    const choice = row ? b.engineState(b.model, card.runner) : "";
    const gate = row ? b.drawn.runners.gate(row) : { ok: false };
    const unwanted = choice === "blocked";
    // The machine's trial gate says why in its own words (#223); an engine that takes no file of the library (RunnerOffer: its own
    // weights, or an engine of its own) is not refused — it says so.
    const gated = gate.ok ? "" : gate.reason || t(gate.reasonKey || "machineBuildCannotRun");
    const why = !row ? t("engineGroupNoLaunch") : line && !line.starts ? line.why() : unwanted ? t("machineBuildUnwanted")
      : choice === "unread" ? t(b.read === "failed" ? "machineBuildEnginesUnread" : "machineBuildEnginesReading")
        : gated || (RunnerOffer.offered(row) ? "" : t("machineBuildOwnWeights"));
    // The engine is named as the catalog names it — the owner's own name first (EngineGroups.label) — and found by it too.
    const named = { ...card.named, engine: String(catalog?.name || "") || card.named.engine };
    // The owner's block of an engine for a model is kept by the registry's engines (domain/runner_presets.rs): one the registry has no
    // row of is never blocked, and its card offers no block (`blockable`).
    return { ...card, named, words: ModelFits.words(card.row, named), kind: "engine", name: named.engine, note: EngineNote.of(catalog || runner, t),
             mark: mark.glyph, markHtml: mark.html(), registered: !!row, blockable: !!runner, unwanted, why,
             ok: !!row && (!line || line.starts) && choice === "allowed" && gate.ok };
  }
}
