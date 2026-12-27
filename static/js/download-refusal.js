// Why a download of /hf did not begin. A place where another running download writes a different file (#793) is said in the language of the page, with both files;
// any other refusal, in the words of the controller.
import { hfText } from "./hf-text.js";
import { initLanguage, t } from "./i18n.js";

export class DownloadRefusal {
  /** The words of a refused `answer` for the row of its job. */
  static async words({ code, place, first, second, error }) {
    if (code !== "place-taken") return error || "unknown";
    await initLanguage(hfText.lang);
    return t("downloadPlaceTaken", { place, first, second });
  }
}
