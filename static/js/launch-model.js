import { t } from "./i18n.js";
import { ModelTable } from "./library-path.js";

/** A builder's explicit file wins over the form's automatic runner/model following.
 * Engines with their own catalog cannot silently substitute their default weights for that file. */
export class LaunchModel {
  /** The cell's config that binds `file` to the engine of registry row `row`: the engine's field of its model names the file — or, for an
   *  engine whose package keeps a table of models (`table`: whisper's sizes, Moonshine's languages, NLLB's checkpoints), the word of the
   *  table's row whose library folder the file is (ModelTable, issue #440: three catalogs of the page's own until then). Throws where the
   *  engine cannot bind the file: it ignores the shared picker, keeps no tab, or the file is no folder of its table. */
  static config(config, row, file) {
    const field = row?.modelField;
    const fail = () => { throw new Error(t("launchModelBinding", { engine: row?.id || config.RUNNER })); };
    if (!field || row.sharedPicker === "ignored" || row.editorTab === false) return fail();
    const word = LaunchModel.word(row, file);
    if (!word) return fail();
    return { ...config, RUNNER: row.id, [field]: word };
  }

  /** The model the save and the check of a matched copy must agree on. An unknown folder has no word. */
  static word(row, file) {
    const table = ModelTable.of(row);
    return table ? table.at(file)?.word : file;
  }
}
