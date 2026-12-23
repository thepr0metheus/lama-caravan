// The config a launch is started with, assembled from the launch's own data (machine-build.js, main.js launchConfig).
//
// The new-cell wizard that used to live here — "+ Add model" / "New cell" and its three-step window (add-model.js, 1.3.638, the owner's
// variant А/А2 of 2026-10-25) — was removed whole on the owner's word of 2026-11-12 (issue #11). What the launch builder still needs is not a
// window: a machine, a model file, a runner and the fields a launch set wrote make the cell — and until issue #198 the only way to say what
// that cell would be saved with was to fill the cell editor's form for it, hidden, and read the config back out of its inputs. The form of one
// cell was held by the edits of another, so a Start could be refused because a window nobody had opened was dirty (the fill asked `mayFill` of
// it, and lost); a cell's config was whatever the page's DOM happened to hold. Issue #198 moved the rules out of those inputs (cell-config.js,
// cell-defaults.js), and this module assembles by them, from data: the defaults a new cell of that machine is opened with, what the model pick
// writes beside the model, the fields of the set over them, and the runner's own answer of where its model stands. The same rules the form
// writes its Save with — one home for each, no form open.
import { AliasRoles } from "./alias-roles.js";
import { AdviceValues, AdviceWrites, AliasCatalogReader, BuildAliasValues, PlannedBuild } from "./build-values.js";
import { NewCellDefaults } from "./cell-defaults.js";
import { CellConfig, ModelCompanions, ModelPick } from "./cell-config.js";
import { t } from "./i18n.js";
import { LaunchModel } from "./launch-model.js";
import { OwnLine } from "./own-line.js";
import { modelsByPath } from "./form.js";
import { runnerRegistry } from "./llama-edit.js";
import { state } from "./state.js";

/**
 * A cell not made yet: what it is saved with when it runs the launch's file on the launch's engine, on the launch's machine.
 *
 * `launch` is what the builder holds (machine-build.js `launch`): its machine, engine and file, and the settings the launch runs with
 * (`fields`; `values` and `under` by alias ID, LaunchValues) — no cellId and no port, both of which a cell that runs has and a cell to be
 * has not. {config, view, cacheModels, values, skipped, unplaced, build}, or null when no machine, file or engine is named, or the engine is none the
 * caravan knows: the builder has no opinion a runner's row does not give it. `values`, `skipped` and `unplaced` are LaunchValues's; `view` is the
 * config with the role words of the values laid on it (AliasRoles.KEY), for the readers of a role — the start's checks, the memory
 * ceiling —, never saved; `build` is the cell to be as the plan's Start saves it (build-values.js PlannedBuild.made) — its values where
 * it keeps them, its config else.
 *
 * A cell to be on an engine ID that starts from alias commands keeps beside its values only the fields the controller names for such a
 * build (`serviceOnly`; #651 step 5.4c, the remainder's R2): the caravan's table of defaults is llama.cpp's form, and where values make
 * the line, a field of an alias is a second word for what a value says — the release before reads it at a rollback (the coordinator's
 * acceptance of item 4: a new build starts there without a window, slots or a KV cache). A launch of a saved build's own card keeps that
 * build's fields as they are (`exact`).
 */
export class LaunchConfig {
  /** The real parts, read at call time (the board's modules import one another in a ring). A test gives its own. */
  static deps() {
    return {
      runners: () => runnerRegistry(),
      rowOf: (path) => modelsByPath().get(path),
      artifactOf: (path) => (state.artifacts || []).find((one) => one.path === path),
      // What the controller itself runs with: the form opens a new cell from these where the cell's own config says nothing.
      defaults: () => state.config || {},
      // The aliases of the engine ID a new cell of `runner` is put on — the one the launch names (`said`, the build window's pick, issue
      // #720) while it is of that engine, else its engine's first — where the advice the pick writes by itself goes (build-values.js
      // AdviceWrites), the fields of their roles named by `row`, the runner's registry row; null while the page has not read them
      // (main.js launchConfig reads them first).
      aliases: (runner, row, said = "") => AdviceWrites.aliasesOf(said, runner, row),
      // The stand-in of the registry's row for a launch on engine ID `said` of an engine the registry has no row of, where that ID starts
      // by its own line (own-line.js OwnLine, #721): the controller starts the build by the line. null for any other ID.
      ownRow: (runner, said) => OwnLine.rowOf(AliasCatalogReader.PAGE.data, said, runner),
    };
  }

  static of(launch, deps = LaunchConfig.deps()) {
    const parts = LaunchConfig.parts(launch, deps);
    if (!parts) return null;
    const { file, runner } = launch;
    const { row, model, aliases, pick } = parts;

    // The fields a new cell of that machine is opened with: the caravan's defaults, the panel's own words, and the cache folder of a machine
    // that is not the controller's. The form writes exactly these into its inputs (remote-cells.js fillCellForm).
    let values = { ...NewCellDefaults.PANEL, ...NewCellDefaults.form(deps.defaults()),
                   LLAMA_MODELS_DIR: NewCellDefaults.REMOTE_MODELS_DIR };
    // What the model pick writes beside the model — the alias, the projector, the draft and the speculation (the rule of the form's pick).
    const { writes } = pick({ values }, (advice) => new AdviceWrites(advice, aliases));
    values = { ...values, ...writes };
    // The set's fields over them, each written as CellForm.set writes it into an input (a box written no value says nothing of it).
    for (const [field, value] of Object.entries(launch.fields || {})) values = CellConfig.write(values, field, value);

    // An explicit path can be on the scout, but a catalogued override must be compatible just as in the form.
    if (runner === "strata" && values.SPEC_DRAFT_MODEL_FILE) {
      const companions = new ModelCompanions(model, file, row, deps.rowOf);
      if (!companions.keeps("draft", values.SPEC_DRAFT_MODEL_FILE)) values.SPEC_DRAFT_MODEL_FILE = companions.suggestedDraft();
    }

    // The config as the form's Save reads it, and the runner's own answer of where its model stands (the engine, the field, the carrier's word).
    // The launch's model is in its field before the reading too: what a cell keeps may hang on its model, as the Loop switch of a Qwen4
    // build does (#547) — read with the controller's default model in the field, a launch of a build lost its Loop.
    const named = LaunchModel.config({ ...values, RUNNER: runner }, row, file);
    const made = LaunchModel.config(CellConfig.of(named, deps.runners()), row, file);
    const said = LaunchValues.of(launch, aliases, pick);
    const config = said.values && !launch.exact ? LaunchConfig.serviceOnly(made, aliases) : made;
    const view = said.values ? { ...config, [AliasRoles.KEY]: AliasRoles.laidOf(aliases.catalog, aliases.number, said.values) } : config;
    return { config, view, cacheModels: NewCellDefaults.CACHE_MODELS, values: said.values, skipped: said.skipped, unplaced: said.unplaced,
             build: PlannedBuild.made({ config, values: said.values, aliases, row, cell: launch.name || file, engineId: aliases?.number || "" }) };
  }

  /** `config` with only the fields the controller names for a build on values of the engine ID of `aliases` (BuildAliasValues
   *  `serviceFields`): its model's files, the service part of its line, the caravan's own. The config as it is where the ID names none. */
  static serviceOnly(config, aliases) {
    const only = aliases?.serviceFields;
    return only ? Object.fromEntries(Object.entries(config).filter(([field]) => only.has(field))) : config;
  }

  /** What the caravan sets at a new start of `launch` (#651 step 5.4d: the card «По умолчанию», mock-up variant 3, the coordinator's
   *  mail): the values that start sends less the launch's own — the caravan's defaults (`launch.under`) and what the
   *  model pick writes —, by the start's own computation (LaunchValues), on the engine ID the cell is put on. `{ state, id, values }`:
   *  "values" with the values by alias ID, {} where the caravan sets none; "fields" where the ID starts from its fields — no alias value
   *  is set —; "unread" while the aliases are not read; "none" for a launch with no machine, file or engine the caravan knows. */
  static caravan(launch, deps = LaunchConfig.deps()) {
    const parts = LaunchConfig.parts(launch, deps);
    if (!parts) return { state: "none", id: "", values: {} };
    const { aliases, pick } = parts;
    if (!aliases) return { state: "unread", id: "", values: {} };
    if (!aliases.fromCommands) return { state: "fields", id: aliases.number, values: {} };
    return { state: "values", id: aliases.number, values: LaunchValues.of({ ...launch, exact: false, values: {} }, aliases, pick).values };
  }

  /** What a launch is assembled from: the engine's registry row — or the stand-in of its engine ID's own line (`ownRow`, #721) —, the
   *  model's row, the aliases of the engine ID the cell is put on — the launch's own (`engineId`) while it is of its engine — (null
   *  while unread), and `pick` (current, places) → what the model pick writes over `current`, advice placed by `places` (ModelPick.writes
   *  for the launch's model). null where no machine, file or engine is named, or the engine is none the caravan knows nor starts by a line. */
  static parts(launch, deps) {
    const { host, file, runner } = launch || {};
    if (!host || !file || !runner) return null;
    const row = deps.runners().find((one) => one.id === runner) || deps.ownRow?.(runner, String(launch.engineId || "")) || null;
    if (!row) return null;
    const model = deps.rowOf(file);
    const aliases = deps.aliases ? deps.aliases(runner, row, String(launch.engineId || "")) : null;
    const pick = (current, places) => ModelPick.writes({ model: file, row: model, runner: row, rowOf: deps.rowOf, artifact: deps.artifactOf(file),
                                                         current, places });
    return { row, model, aliases, pick };
  }
}

/**
 * The values by alias ID a cell not made yet is saved with, on the engine ID it is put on — its engine's first —, where that ID starts
 * from its values (#651 step 5.4c, the coordinator's order of 2026-12-13, point 1). Beside them go the service fields of the launch
 * (LaunchConfig `serviceOnly`), not the fields of its aliases: the caravan's defaults are said here, as values (the remainder's R2).
 *
 * Layered as the fields of the launch are: the caravan's defaults under all (`launch.under`, machine-build.js `launchValues`); over them
 * what the model pick writes beside the model, by the form's rule on values (form.js FormSpeculation) — the words of the roles of its draft,
 * each into the value of the alias that holds the role (BuildAliasValues.placeRoles), and the depth of its advice (AdviceValues) —; over
 * all the launch's own values (`launch.values`: the set's card and the operator's edits). A launch of exact settings keeps its own values
 * and no other, as MachineBuild.kept keeps its fields. Each value goes as the controller keeps it (BuildAliasValues.stored), and only where
 * the ID's aliases take it (BuildAliasValues.values).
 *
 * What is not sent is named (`skipped`, the words of the page), never dropped: a value of the launch's own whose alias has no command on
 * the ID or whose template refuses its word; a role of the pick no alias holds there, or whose holder refuses its word
 * (AliasRoles.unwritten); an advice of the pick the rule does not place (AdviceWrites.said) — these two alone are `unplaced`: no setting's row
 * says them (#752). The caravan's defaults the ID does not take
 * are no one's words: they are not sent, and the line of the ID's commands shows what is. `values` is null and nothing is named where the
 * ID starts from its fields, and while the aliases are not read: the build is saved by its fields alone and stays on them, for a save
 * translates none of them (the review's finding 1 on !1149).
 */
export class LaunchValues {
  /** `launch` the builder's; `aliases` of the ID the cell is put on (a BuildAliasValues), null while unread; `pick` (current, places) →
   *  what the model pick writes over `current` with advice placed by `places` (ModelPick.writes for the launch's model). */
  static of(launch, aliases, pick) {
    if (!aliases?.fromCommands) return { values: null, skipped: [], unplaced: [] };
    const id = aliases.number;
    const own = BuildAliasValues.stored(launch?.values);
    let layered = {};
    const unplaced = [];
    if (!launch?.exact) {
      const under = BuildAliasValues.stored(launch?.under);
      const said = pick({ values: under }, (advice) => new AdviceValues(advice, aliases));
      const roles = aliases.placeRoles(said.roles);
      layered = BuildAliasValues.written(BuildAliasValues.written(under, roles.writes), said.advised);
      unplaced.push(...AliasRoles.unwritten(roles, id, t).map((one) => one.words), ...said.unplaced.map((one) => AdviceWrites.said(one, id)));
    }
    const skipped = [...unplaced];
    const { values, refused } = aliases.values(BuildAliasValues.written(layered, own));
    for (const [alias, word] of Object.entries(own)) {
      if (word === "" || Object.hasOwn(values, alias)) continue;
      const why = refused[alias] ? t(refused[alias].key, refused[alias]) : t("bvNoCommand");
      skipped.push(t("launchValueSkipped", { id, alias: aliases.catalog.alias(alias)?.name || alias, word: String(word), why }));
    }
    return { values, skipped, unplaced };
  }
}
