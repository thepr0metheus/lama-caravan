// What a row of /hf says of the copy on this disk, and the bins: how the copy stands against Hugging Face's build, "fetch new" beside one that differs, the copy in a
// library, and the bin over what lies here. Rendering only, each from what it is given: the repository's view (hf-repo-view.js) knows the facts, and the page the state.
import { CaravanIcon } from "./caravan-icons.js";
import { HfFormat } from "./hf-format.js";
import { HfStanding } from "./hf-standing.js";
import { hfT } from "./hf-text.js";
import { DIFFERS } from "./model-freshness.js";
import { escapeHtml } from "./utils.js";

export class HfDiskCell {
  // Where we have the file and how it stands against HF: this disk first, then
  // 📚 for a library's copy — with the word only when this disk has none.
  // `fetchPaths`: the paths of this row whose copy differs from HF — beside the ⇪ stands "fetch new", the same button /models
  // has (issue #266), so the operator need not tick the row and run the general download to update one file. While the caravan is asked
  // the button is shut and says so (`state.fetching`), whatever has the page drawn meanwhile (issue #787).
  static html(fresh, library, fetchPaths, state) {
    const cls = HfStanding.tone;
    const parts = [];
    if (fresh) {
      parts.push(`<span class="hfp-fresh ${cls(fresh)}${fresh.verified ? " is-verified" : ""}" title="${escapeHtml(HfStanding.title(fresh))}">`
        + `${HfStanding.html(fresh)}</span>`);
      if (fetchPaths.length && DIFFERS.includes(fresh.state)) {
        const word = fetchPaths.map((path) => state.fetching?.(path)).find(Boolean);
        parts.push(`<button type="button" class="hfp-fetch-new" data-act="fetch-new" data-paths="${escapeHtml(JSON.stringify(fetchPaths))}"`
          + ` data-t="hf-fetch-new" data-t-id="${escapeHtml(fetchPaths[0])}" title="${escapeHtml(hfT("mdlStagedGetTip"))}"${word ? " disabled" : ""}>${escapeHtml(word || hfT("mdlStagedGet"))}</button>`);
      }
    }
    if (library) {
      const title = `${hfT("inLibrary", { places: library.places.join(", ") })}\n${HfStanding.title(library)}`;
      parts.push(`<span class="hfp-fresh hfp-in-lib ${cls(library)}" data-t="hf-file-in-library" title="${escapeHtml(title)}">`
        + `${CaravanIcon.html("library")} ${HfStanding.html(library, !!fresh)}</span>`);
    }
    return parts.join(" ");
  }

  // The bin of a row, over what of it lies on this disk, `names` as the page calls each (`copiesOf`); none for none. While one of them is being
  // deleted (`state.deleting`) the bin is off, with the mark of work on it, whatever has the page drawn meanwhile (issue #772).
  static binHtml(names, state, says = hfT("deleteLocalTitle"), shut = "") {
    if (!names.length) return "";
    const busy = names.some((name) => state.deleting?.has(name)), off = busy ? " disabled" : shut && ' aria-disabled="true"';
    return `<button type="button" class="hfp-icon-btn${busy ? " btn-busy" : ""}" data-act="delete" data-names="${escapeHtml(JSON.stringify(names))}" data-t="hf-file-delete" data-t-id="${escapeHtml(names[0])}" title="${escapeHtml(shut || says)}" aria-label="${escapeHtml(shut ? `${says}. ${shut}` : says)}"${off}>${CaravanIcon.html("delete")}</button>`;
  }

  // The bin of a folder names it. While a download writes into the folder the bin is off, and pressed all the same it says why: a phone has no hover.
  static folderBinHtml(folders, state) {
    return HfDiskCell.binHtml(folders, state, `${hfT("deleteWord")}: ${folders.join(", ")}`, folders.some((path) => state.landing?.(path)) ? hfT("deleteLanding") : "");
  }

  // A folder of the repository that lies on this disk has its bin whatever Hugging Face says of the files: where no row downloads it, a row says its place, its size and holds the bin (issue #787).
  static rowlessFoldersHtml(facts, state) {
    return facts.rowlessFolders.map((folder) => `<div class="hfp-checkpoint" data-t="hf-folder-on-disk" data-t-id="${escapeHtml(folder.path)}">`
      + `<span class="hfp-checkpoint-name">${escapeHtml(`${hfT("colDisk")}: ${folder.path}`)}</span><span class="hfp-num">${escapeHtml(HfFormat.bytes(folder.sizeBytes))}</span>`
      + `<span class="hfp-checkpoint-acts">${HfDiskCell.folderBinHtml([folder.path], state)}</span></div>`).join("");
  }
}
