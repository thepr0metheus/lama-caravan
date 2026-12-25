// What a machine does not offer a new assembly (issue #760): an engine whose package was added by link and that no engine ID names — nobody
// set it up for assemblies, and the first one made from the form would give it an ID by itself. The controller says it on each machine of the
// board (`engineGate`, rust/crates/admin/src/domain/engine_gate.rs — the one rule, the same on every machine; this class only reads it), and
// says nothing of the engines it holds nothing against. The form's runner tabs (llama-edit.js) and the machine's launch builder
// (machine-build.js, by machine-lane.js) ask this one class, so the two cannot offer one engine two ways. The gate holds new assemblies
// back and nothing else: the runner a form is already on stays its own, and no running assembly is touched. A machine whose gate the
// controller could not read (`engineGateError`) says that, and offers as before: nothing is held back by a guess.
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";

export class EngineGate {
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
    const gate = EngineGate.of(host, row?.id);
    if (!gate || gate.offered || current) return avail;
    return { ok: false, reason: EngineGate.words(host, row) };
  }

  /** The gate's words for runner `row` on `host`, for a tab's tip and a card's reason: why it is held back, or that the gate of the machine
   *  could not be read; "" for an engine the gate offers. */
  static words(host, row) {
    if (host?.engineGateError) return t("engineGateUnread", { why: String(host.engineGateError) });
    const gate = EngineGate.of(host, row?.id);
    if (!gate || gate.offered) return "";
    return t("engineGateLinked", { engine: EngineWords.label(row, lang, t), version: String(gate.version || "—") });
  }
}
