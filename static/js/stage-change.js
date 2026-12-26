// How a part of a saved build is changed, as a part of its step's card (issue #748, the owner's choice of 2026-12-22): one line that says what
// to do in the state the build is in, with the presses that do it — «Stop», the power switch's own press, and «Release», the lock's. It stands
// where a dashed line over the step named the two switches of the path. The engine's step draws it («Change the engine»), and the quant's (#749): the
// step says what is changed, the switches' states say the rest (launch-switch-state.js SwitchState).
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class StageChange {
  /** What is said while something has to end before the lock comes off, by the state of the power switch. */
  static WAITS = { running: "stageChangeRunning", starting: "stageChangeStarting", stopping: "stageChangeStopping", broken: "stageChangeBroken", retry: "stageChangeRetry",
                   unknown: "stageChangeUnknown" };

  /** The words, and why the lock is shut where it is: a stopped build is released into a draft; one that works, or may, is stopped first; one the
   *  lock never comes off by itself — it failed to start, it is a place kept for one — is changed in its settings, unless its engine keeps them. */
  static said({ fix, power }) {
    if (fix.live) return { words: t("stageChangeReady"), why: fix.why };
    const waits = StageChange.WAITS[power.state];
    if (waits) return { words: t(waits), why: [t(waits), fix.about].filter(Boolean).join("\n") };
    const words = t(fix.kept ? "bvShutEngine" : power.state === "failed" ? "stageChangeFailed" : "stageChangeInSettings", { step: t("machineBuildParams") });
    return { words, why: words };
  }

  /** The part for a card of stage-parts.js: `word` heads it, `fix` and `power` are the build's two switches. «Stop» stands only where the power
   *  switch stops: the same press starts a build that failed or is ready, and is not there at all where the board gives none. Where there is nothing
   *  to change to, `only` says so, and there is no press. */
  static part(word, { fix, power }, { only = "" } = {}) {
    const { words, why } = StageChange.said({ fix, power }), state = only ? "only" : fix.live ? "releasable" : power.state;
    const acts = () => `<span class="stage-acts">${power.stops ? StageChange.pressHtml(power, "power", t("moveStop")) : ""}${StageChange.pressHtml(fix, "fix", t("stageRelease"), why)}</span>`;
    return { mark: CaravanIcon.html("locked"), word, quiet: true, attrs: 'data-t="machine-build-part" data-t-id="change"',
      beside: `<span class="stage-change"><span data-t="machine-build-change-words" data-t-state="${escapeHtml(state)}">${escapeHtml(only || words)}</span>${only ? "" : acts()}</span>` };
  }

  /** A switch's press apart from the switch (issue #279), called by what it does (`word`): one that may be pressed carries the action the switch's own
   *  state hands in, one that may not is shut and says why in its hover. Nothing is decided here. */
  static pressHtml(state, kind, word, why = state.why) {
    return `<button type="button" class="launch-stage-switch is-${kind}" ${state.live ? state.attrs : "disabled"} data-machine-own`
      + ` title="${escapeHtml(why)}" data-t="machine-build-switch" data-t-id="${kind}" data-t-state="${escapeHtml(state.state)}">${escapeHtml(word)}</button>`;
  }
}
