// What a machine offers a new assembly of an engine, by the trial of the version its assemblies start on there (issue #223), as the
// controller says it on each machine of the board (`engineGate`, rust/crates/admin/src/domain/trial_gate.rs — the one rule; this
// class only reads it): a version whose trial failed is not offered, an engine an engine ID names is offered as one of the program's (#721,
// #760), a package added by link that no ID names is offered once its version passed, and a version never tried is offered — the form's
// tab says it has no trial run yet. The form's runner tabs (llama-edit.js) and the machine's launch builder
// (machine-build.js, by topology-nodes.js) ask this one class, so the two cannot offer one engine two ways. The gate holds new assemblies
// back and nothing else: the runner a form is already on stays its own, and no running assembly is touched. A machine whose gates the
// controller could not read (`engineGateError`) says that, and offers as before: nothing is held back by a guess.
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";

export class TrialGate {
  /** The words of a gate's state, by its trial (`trial` of the controller's gate). */
  static WORDS = { failed: "trialGateFailed", refused: "trialGateRefused", untried: "trialGateUntried", unreadable: "trialGateUnreadable" };

  /** The gate of engine `id` on the machine record `host` (a host of the board's topology); null where the controller names none. */
  static of(host, id) {
    const gates = host?.engineGate;
    const gate = gates && typeof gates === "object" ? gates[id] : null;
    return gate && typeof gate === "object" && typeof gate.offered === "boolean" ? gate : null;
  }

  /** What runner `row` answers on `host` once its own rule (`avail`, `{ok, reasonKey}` of runnerAvailability) let it: held back, with
   *  the gate's words, where the gate does not offer it — unless it is the runner the form is already on (`current`), which a held-back
   *  tab would leave the form unable to show. */
  static takes(host, row, avail, current = false) {
    if (!avail?.ok) return avail;
    const gate = TrialGate.of(host, row?.id);
    if (!gate || gate.offered || current) return avail;
    return { ok: false, reason: TrialGate.words(host, row) };
  }

  /** The gate's words for runner `row` on `host`, for a tab's tip and a card's reason: why it is held back, that its version has no trial
   *  run yet, why its trial was refused; "" for a version that passed, and for a runner of no gate. */
  static words(host, row) {
    if (host?.engineGateError) return t("trialGateUnread", { why: String(host.engineGateError) });
    const gate = TrialGate.of(host, row?.id);
    if (!gate || gate.trial === "passed") return "";
    const engine = EngineWords.label(row, lang, t);
    const words = { engine, version: String(gate.version || "—"), why: String(gate.why || "—") };
    if (!gate.offered && gate.trial !== "failed") return t("trialGateLinked", words);
    return TrialGate.WORDS[gate.trial] ? t(TrialGate.WORDS[gate.trial], words) : t("trialGateUnreadable", words);
  }
}
