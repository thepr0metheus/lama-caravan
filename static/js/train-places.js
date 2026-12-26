import { AliasRoles } from "./alias-roles.js";
import { BuildAliasValues } from "./build-values.js";
import { CellDraft, CellFields } from "./cell-plan.js";
import { runnerRegistry } from "./llama-edit.js";
import { cellRunnerId } from "./model-jobs.js";

// The cards the train chose for the projector and the draft of a saved assembly (issue #750): `trainLayout` of its record, and for the draft the
// value of its role beside it. The settings have no field for them. The controller refuses a save whole when a place names a part the assembly
// lays on no card (`check_companions`, cards.rs), so a place stays with every change that leaves its part on a card, and goes with the part.
export class TrainPlaces {
  static KEY = "trainLayout";
  static PARTS = ["projector", "draft"];
  /** The fields that say where the model itself computes. The controller's own move of a model lets the places of its parts go too. */
  static MODEL = ["DEVICE", "N_GPU_LAYERS"];

  /** `next` — the record `saved` with a person's change over it — less the places it has nothing for. A change that says what the record says already moves
   *  nothing: somebody else may have picked the same card a moment before, and chosen the places beside it (#772). */
  static kept(saved, next) {
    const layout = next.config[TrainPlaces.KEY];
    if (!layout) return next;
    const other = cellRunnerId(saved.config) !== cellRunnerId(next.config);
    const moved = other || TrainPlaces.MODEL.some((field) => !BuildAliasValues.same(saved.config[field], next.config[field]));
    const was = TrainPlaces.read(saved), now = TrainPlaces.read(next);
    const gone = TrainPlaces.PARTS.filter((part) => Object.hasOwn(layout, part) && (moved || (was.onCard[part] && !now.onCard[part])));
    if (!gone.length && !other) return next;
    const without = (map, keys) => Object.fromEntries(Object.entries(map).filter(([key]) => !keys.includes(key)));
    const drafter = gone.includes("draft") && now.aliases && AliasRoles.holderOf(now.aliases.catalog, now.aliases.number, AliasRoles.DRAFT_DEVICE);
    // Another engine keeps other places under the same name: the list goes whole.
    return { ...next, config: { ...next.config, [TrainPlaces.KEY]: other ? {} : without(layout, gone) }, values: drafter ? without(next.values, [drafter.id]) : next.values };
  }

  /** Which parts the assembly of a record lays on a card, by the page's readings of its fields and of the roles of its values. */
  static read({ config, values, engineId }) {
    const runner = cellRunnerId(config);
    const aliases = values && BuildAliasValues.onPage(engineId, runner);
    const said = aliases ? { ...config, [AliasRoles.KEY]: AliasRoles.laidOf(aliases.catalog, aliases.number, values) } : config;
    const fields = CellFields.ofConfig(said, {}, runnerRegistry().find((row) => row.id === runner) || null);
    const draft = CellDraft.start(fields);
    return { aliases, onCard: { projector: fields.text("MMPROJ_FILE") !== "" && fields.checked("OFFLOAD_MMPROJ"), draft: draft.loads && draft.layers !== "0" } };
  }
}
