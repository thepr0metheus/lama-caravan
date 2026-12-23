import { CellFields } from "./cell-plan.js";
import { dirtyOptionalToggles } from "./constants.js";
import { syncCompanionMuting, syncToggleLabel } from "./form.js";
import { $ } from "./utils.js";

/**
 * The box of the build form that its engine answers for while the build says nothing: where the reader of pictures lies (#758). llama.cpp and
 * PrismML are told by the caravan to keep it on the processor, a fork added by link is told nothing and puts it on the card, and the form
 * drew both as the first. Which it is, the engine's registry row says (`optionalOn`), read by the page's one rule of a box (CellFields.toggle).
 */
export class EngineBoxes {
  /** Draws it for the engine of `row`: another engine, another answer. A box the build states is left as it stands. */
  static draw(pfx, row) {
    const box = $(`${pfx}OFFLOAD_MMPROJ`);
    if (!box || dirtyOptionalToggles.has("OFFLOAD_MMPROJ")) return;
    box.checked = CellFields.toggle("OFFLOAD_MMPROJ", {}, row);
    syncToggleLabel(box);
    syncCompanionMuting(pfx);
  }
}
