import { t } from "./i18n.js";
import { OwnLine } from "./own-line.js";
import { RunnerOffer } from "./runner-offer.js";

/** What the build window says of one engine ID (issue #720, the owner's variant Б; #721): whether it may be picked, and why not. An ID is refused
 *  only by what the controller refuses as well, each saying why: an engine the registry lacks and no line of its ID starts, a line the controller
 *  refuses a start by now (own-line.js OwnLine), the owner's block of the engine for this model (unread: not known to be allowed), and the
 *  machine's gate of the engine (#223, #760). None is refused for the model's file: the engine finds out at its start, and its log says it (the
 *  dropped refusals of #720). */
export class LaunchEngineVerdict {
  /** @param builder the build window (machine-build.js MachineBuild): its registry rows, the owner's choices. */
  constructor(builder) {
    this.builder = builder;
  }

  /** Why no engine can be picked while the owner's blocks are not known: they are being read, or were not; "" once they are. It is no engine's own
   *  reason, so it is said once, over the search of the grid (launch-engine-stage.js). */
  static unread(builder) {
    return builder.warnings !== null ? "" : t(builder.read === "failed" ? "machineBuildEnginesUnread" : "machineBuildEnginesReading");
  }

  /** Card `card` of EngineIdGrid.cards with the window's verdict on it: `ok`, whether it may be picked; `refusal`, why it cannot be by itself, the
   *  engine or the ID; `unwanted`, that the owner blocked its engine; `ownModel`, that its engine picks its model itself. */
  of(card) {
    const b = this.builder;
    const runner = b.row(card.runner);
    // An engine ID with its own line starts by the line, its engine a row of the registry or not (#719); the controller says whether a
    // start on it goes now and why not (#721), and a card it refuses says why in those words.
    const line = OwnLine.of(card.row);
    const row = runner || line?.row() || null;
    const choice = row ? b.engineState(b.model, card.runner) : "";
    const gate = row ? b.drawn.runners.gate(row) : { ok: false };
    // The machine's gate says why in its own words (engine-gate.js).
    const refusal = !row ? t("engineGroupNoLaunch") : line && !line.starts ? line.why() : gate.ok ? "" : gate.reason || t(gate.reasonKey || "machineBuildCannotRun");
    // The owner's block of an engine for a model is kept by the registry's engines (domain/runner_presets.rs): one the registry has no
    // row of is never blocked, and its tile offers no block (`blockable`). An engine that takes no file of the library (RunnerOffer: its own
    // weights, or an engine of its own) is not refused — it says so.
    return { ...card, kind: "engine", name: card.named.engine, blockable: !!runner, unwanted: choice === "blocked", refusal, ownModel: !!row && !RunnerOffer.offered(row),
             ok: choice === "allowed" && !refusal };
  }
}
