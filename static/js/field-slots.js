import { MEMORY_CEILING_FIELD } from "./constants.js";
import { CellConfig } from "./cell-config.js";
import { $ } from "./utils.js";

/**
 * The fields of the llama.cpp tabs that another engine's build keeps as well, and where each stands (#730; the cache field since 1.3.512).
 *
 * The tabs sit in a block that a build of any engine other than llama.cpp, PrismML and ik_llama.cpp puts away (llama-edit.js
 * applyCellKindUI). A field that such an engine's build keeps must not go with them: it is ONE input with one value, moved between its home
 * in a tab and a slot of the build's own block («Поля сборки»), never a second input. The memory ceiling was kept by every engine and
 * shown by three: a person could not see the figure of a Basalt build that the start was using (issue #730). One table, so that the next
 * such field is a row and not another copy of the move.
 */
export class FieldSlots {
  /** `field`: the input's name; `slot`: the box that shows or hides; `into`: the element that holds the input there; `home`: the marker the
   *  input's place in its tab leaves; `at(row, nonLlama)`: whether the build's engine (its registry row) keeps the input in the slot. */
  static TABLE = [
    { field: "CACHE_RAM", slot: "conversationSlot", into: "conversationSlot", home: "conversationHome",
      at: (row, nonLlama) => nonLlama && CellConfig.carriesCache(row) },
    { field: MEMORY_CEILING_FIELD, slot: "ceilingSlot", into: "ceilingGrid", home: "ceilingHome", at: (row, nonLlama) => nonLlama },
  ];

  /** Each input to the slot of the engine that keeps it there, and back to its tab for the engine whose tabs show. */
  static place(pfx, row, nonLlama) {
    for (const one of FieldSlots.TABLE) {
      const [slot, into, home, input] = [one.slot, one.into, one.home, one.field].map((id) => $(pfx + id));
      if (!slot || !into || !home || !input) continue;
      const here = one.at(row, nonLlama);
      slot.style.display = here ? "" : "none";
      const field = input.closest(".field");
      if (here) into.append(field);
      else home.after(field);
    }
  }

  /** Before the tabs are drawn again: the slots let go of the inputs the last drawing moved (it makes new ones). */
  static clear(pfx) {
    for (const one of FieldSlots.TABLE) $(pfx + one.into)?.replaceChildren();
  }

  /** The marker the tab keeps where the input of `field` stands, so that it can come back; none for a field no slot keeps. */
  static homeFor(field, pfx) {
    const one = FieldSlots.TABLE.find((row) => row.field === field);
    if (!one || !$(pfx + one.slot)) return null;
    const home = document.createElement("span");
    home.id = pfx + one.home;
    home.hidden = true;
    return home;
  }
}
