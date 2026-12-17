// Whether a runner can be picked for a library-file launch.
// One with no tab in the cell editor (an engine of its own, as Ollama) and one
// that takes nothing from the model list (sharedPicker "ignored": a voice engine
// that fetches its own weights, a command) runs no model of it — offered, a
// voice clone stood among the runners of a 70B chat model (2026-10-26). The
// new-cell wizard's runner step (add-model.js) and the launch builder of a
// machine's page (machine-build.js) allow a pick by this one rule. Since
// 2026-11-09 the builder also shows the refused engines, dimmed with a reason. A module of its own
// and a light one: the machine page's modules read no cell editor.
export class RunnerOffer {
  /** Architecture declarations are preferred, with engine id as a stable tie break. */
  static byPreference(a, b, aId = a.id, bId = b.id) {
    const priority = Number(!!b.preferred) - Number(!!a.preferred);
    if (priority || !a.preferred) return priority;
    return aId < bId ? -1 : Number(aId > bId);
  }

  static offered(row) {
    return !!row && row.editorTab !== false && row.sharedPicker !== "ignored";
  }
}
