// Whether a runner takes a kind of companion (the projector, the draft) at all — the question the form and a model pick ask before they put a
// saved companion right (cell-config.js ModelPick, form.js drawModelPickers). A module of its own and a light one: it reads the runner's
// registry row and nothing else, and names no engine: the row says which files the engine reads.
//
// One that takes none has no companion to put right. Basalt's line is the port, the window, the cache and the pack; the file a saved build
// holds in SPEC_DRAFT_MODEL_FILE is the build's own, and the form that blanked it by itself made the build another build to the controller
// (its peak "stale", and the next Save wrote the blank into the build; issue #712).
export class CompanionTaking {
  /**
   * Whether the runner takes the companion kept in `field` (MMPROJ_FILE, SPEC_DRAFT_MODEL_FILE). The row's own list of the fields whose files the
   * engine reads (`modelFiles`, the package's `models.model_files`) says it; so does a runner that names the field itself (`ownCompanions`), a
   * package whose start line names it (`start.fields`) and a llama.cpp config (`llamaConfig`). A row that lists no files (vLLM's folder, a
   * command) or no row at all does not say it takes none: the companion is put right as before.
   */
  static takes(runner, field) {
    const files = runner?.modelFiles;
    if (!runner || !Array.isArray(files) || !files.length) return true;
    return runner.llamaConfig === true || [files, runner.ownCompanions, runner.start?.fields].some((list) => (list || []).includes(field));
  }
}
