// How a part of a saved build is changed, as a part of its step's card (issue #748, the owner's choice of 2026-12-22): one line that says what
// to do in the state the build is in, with the presses that do it — «Stop», the power switch's own press, and «Release», the lock's. It stands
// where a dashed line over the step named the two switches of the path. The engine's step draws it («Change the engine»), the quant's takes it
// next (#749): the step says what is changed, the switches' states say the rest (launch-switch-state.js SwitchState).
import { CaravanIcon } from "./caravan-icons.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class StageChange {
  /** What is said while something has to end before the lock comes off, by the state of the power switch. */
  static WAITS = { running: "stageChangeRunning", starting: "stageChangeStarting", stopping: "stageChangeStopping", broken: "stageChangeBroken", retry: "stageChangeRetry",
                   unknown: "stageChangeUnknown" };

  /** The words, and why the lock is shut where it is: a stopped build is released into a draft; one that works, or may, is stopped first; one the
   *  lock never comes off by itself — it failed to start, it is a place kept for one — is changed in its settings. */
  static said({ fix, power }) {
    if (fix.live) return { words: t("stageChangeReady"), why: fix.why };
    const waits = StageChange.WAITS[power.state];
    if (waits) return { words: t(waits), why: [t(waits), fix.about].filter(Boolean).join("\n") };
    const words = t(power.state === "failed" ? "stageChangeFailed" : "stageChangeInSettings", { step: t("machineBuildParams") });
    return { words, why: words };
  }

  /** The part for a card of stage-parts.js: `word` heads it, `fix` and `power` are the build's two switches. «Stop» stands only where the power
   *  switch stops: the same press starts a build that failed or is ready, and is not there at all where the board gives none. */
  static part(word, { fix, power }) {
    const { words, why } = StageChange.said({ fix, power });
    return { mark: CaravanIcon.html("locked"), word, quiet: true, attrs: 'data-t="machine-build-part" data-t-id="change"',
      beside: `<span class="stage-change"><span data-t="machine-build-change-words" data-t-state="${escapeHtml(fix.live ? "releasable" : power.state)}">${escapeHtml(words)}</span>`
        + `<span class="stage-acts">${power.stops ? StageChange.pressHtml(power, "power", { word: t("moveStop"), lit: false }) : ""}${StageChange.pressHtml(fix, "fix", { word: t("stageRelease"), why })}</span></span>` };
  }

  /** A switch's press apart from the switch (issue #279): one that may be pressed carries the action the switch's own state hands in, one that may
   *  not is shut and says why in its hover. A press called by the switch's name wears its light (`lit`), one called by what it does has none.
   *  Nothing is decided here. */
  static pressHtml(state, kind, { word = state.label, why = state.why, lit = state.on } = {}) {
    return `<button type="button" class="launch-stage-switch is-${kind}${lit ? " is-on" : ""}" ${state.live ? state.attrs : "disabled"} data-machine-own`
      + ` title="${escapeHtml(why)}" data-t="machine-build-switch" data-t-id="${kind}" data-t-state="${escapeHtml(state.state)}">${escapeHtml(word)}</button>`;
  }
}
