import { BoardEngines } from "./board-engines.js";
import { CellName } from "./cell-name.js";
import { t } from "./i18n.js";
import { OwnLine } from "./own-line.js";
import { LibraryPath } from "./library-path.js";
import { usesLlamaConfig } from "./llama-edit.js";
import { MachineMap } from "./machine-head.js";
import { escapeHtml } from "./utils.js";

/** How the cell is named and found: its name, its library path, its storage signature and the name its buttons carry. */
export class CellLabel {
  constructor(card) {
    const { _runner, _scfg, engineRunner, isCmdCell, linkRow, vllmArt } = card.make;
    const { cellId, named, picks } = card;
    const { isReserved } = card.life;
    const shownName = named.shown;
    // What a place that must name the cell says when nothing else names it: the cell's id (its aria label, its window's title).
    const cellTitle = named.title;
    // What opens the cell's full details (openNodeServerDetail): the card's model block and the window's "⋯" alike.
    const detailAttrs = `data-node-detail="${escapeHtml(cellId)}" data-cell-id="${escapeHtml(cellId)}"`;
    // Where the cell's model is in the caravan's own pages — the models page on its folder, our HF page on its repository (the
    // owner, 2026-10-26: "a link to the model in our storage, and to our page on HF"), by its path in the library as its runner's
    // model field names it (LibraryPath). A word of a package's table of models resolves to the folder of its row (CellName.tableRef).
    // An engine's cell, a command and
    // a cell with no model have none.
    // The same path names the repository the machine's page writes on the cell's card (the owner, 2026-10-27: "on the cells
    // themselves, in small print, ISTA-DASLab and Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF"): one reading for the link and the words.
    // A saved line names its own model field even when the registry has no row for its engine.
    const line = OwnLine.of(card.s);
    // The settings' own word of the model: one in every state of the cell. The record's `modelPath` is not — it is this word while the cell
    // stands and the file's place on that disk once it is started.
    const modelWord = String(_scfg[line ? line.row().modelField : linkRow?.modelField || "MODEL_FILE"] ?? "").trim();
    const libraryRef = line ? new LibraryPath(modelWord) : named.tableRef
      || (engineRunner || isCmdCell || isReserved || !(usesLlamaConfig(_runner) || linkRow?.sharedPicker === "source") ? null
        : new LibraryPath(modelWord));
    // The model's storage signature (issue #16, the owner: «производитель/модель … еще и квант пиши»), computed once for every label of the cell:
    // the path its model is known by — its runner's field (libraryRef: a folder of its table of models among them), a vLLM checkpoint's folder
    // (vllmArt), a vLLM GGUF file of the models list (vllmFile). A model the library does not hold stays outside: nothing is invented for it
    // (issue #3). Issue #440: the cache of before a whisper size lay in (`whisper`) stood in for its folder; it is no row of the list since #436.
    const heldRef = libraryRef || (vllmArt && BoardEngines.isVllm(_runner) ? new LibraryPath(vllmArt.path) : null)
      || (named.vllmFile ? new LibraryPath(named.vllmFile.path) : null);
    const nameFacts = { name: isReserved ? t("topologyReservedCellLabel") : shownName, ...CellName.storage(libraryRef, heldRef) };
    const fullName = MachineMap.fullName(nameFacts, cellId);
    const fullBase = MachineMap.fullBase(nameFacts, cellId);
    // The name the card's body shows travels with the ▶, ⏹ and ✕ attributes — the line's switch has no card around it to read the
    // name from, and a confirm that said only a port would say nothing now. On a machine's page (`picks`) it is the name that page shows the
    // cell by, its storage signature (issue #102: there the stop asked of «Qwen3.8-Flash-Next-UD», the delete of «Shockem/…-Basalt · IQ3_XXS»
    // and the start of «Qwen3.8-…-Basalt · IQ3_XXS» — one cell, three names); on the board, the card's own. A cell with no model yet keeps
    // the card's name: its page name is a placeholder's word («Reserved cell»), and a question by that word would name no cell — one that
    // shows no name at all is asked about by its id (CellButton).
    const askedName = picks && shownName && !isReserved ? fullName : shownName;
    const nameAttr = askedName ? ` data-node-cell-model="${escapeHtml(askedName)}"` : "";
    Object.assign(this, { askedName, cellTitle, detailAttrs, fullBase, fullName, heldRef, libraryRef, modelWord, nameAttr, shownName });
  }
}
