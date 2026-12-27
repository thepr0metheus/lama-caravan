// The two buttons of a file's row on /models that write over the file a cell runs from — "fetch new" with the build on Hugging Face, "revert" with the kept one. Each asks
// first, and the question says what is lost. They used to act on the click: a mis-click on "fetch new" with no previous build kept replaced a working model for good.
import { appConfirm } from "./dialogs.js";
import { t } from "./i18n.js";
import { fetchQuestion, freshRowOf, StagedPosts } from "./staged-fetch.js";
import { api, escapeHtml, fmtGb, toast } from "./utils.js";

export class ModelsStaged {
  /** What each asks the caravan for. */
  static GET = "/api/models/staged/download";
  static REVERT = "/api/models/staged/revert";

  /** `fresh()`: the watcher's report the list was drawn from; `refresh()` reads the list again; `drawn()` draws it from the last answers. */
  constructor(page) {
    this.page = page;
    this.posts = new StagedPosts({ api, toast, drawn: page.drawn });
  }

  /** The button that waits for the caravan is shut and says so, whatever has the list drawn meanwhile (issue #787). */
  word(endpoint, path) { return this.posts.word(`${endpoint} ${path}`); }

  getHtml(path) {
    const starting = this.word(ModelsStaged.GET, path);
    return `<button class="mdl-mini get" type="button" data-t="models-staged-download" data-staged-get="${escapeHtml(path)}" title="${escapeHtml(t("mdlStagedGetTip"))}"${starting ? " disabled" : ""}>`
      + `${escapeHtml(starting || t("mdlStagedGet"))}</button>`;
  }

  /** The previous build is no longer on Hugging Face: there is nowhere to get it back from except this copy. So the button shows while the copy exists, with its size beside
   *  it: that is the cost of the decision, and freeing the space is the operator's too. */
  revertHtml(path, bytes) {
    const applying = this.word(ModelsStaged.REVERT, path);
    return `<button class="mdl-mini prev" type="button" data-t="models-staged-revert" data-staged-prev="${escapeHtml(path)}" title="${escapeHtml(t("mdlStagedPrevTip"))}"${applying ? " disabled" : ""}>`
      + `${applying ? escapeHtml(applying) : `${escapeHtml(t("mdlStagedPrev"))} · ${fmtGb(bytes || 0)}`}</button>`;
  }

  /** What a press on `target` starts, null where it is neither button. */
  pressed(target) {
    const get = target.closest?.("[data-staged-get]")?.dataset.stagedGet, prev = target.closest?.("[data-staged-prev]")?.dataset.stagedPrev;
    if (get) return this.act(ModelsStaged.GET, get, "mdlStagedStarting", this.getQuestion(get));
    return prev ? this.act(ModelsStaged.REVERT, prev, "mdlStagedApplying", ModelsStaged.revertQuestion(prev)) : null;
  }

  async act(endpoint, path, word, { text, opts }) {
    await this.posts.run([`${endpoint} ${path}`], t(word), () => appConfirm(text, opts), async () => {
      // The job is accepted — from here the page's one poller takes over showing it. The page does not remember its own job: there can be several at once, and
      // remembering just one would crowd out the rest (that is exactly what used to erase the first download's progress).
      if (await this.posts.post(endpoint, path)) await this.page.refresh();
    });
  }

  /** Which file, how big the build that replaces it is, and whether the build on disk now survives: it is kept as the previous one only when the watch setting says so. */
  getQuestion(path) {
    const fresh = this.page.fresh();
    return fetchQuestion(path, freshRowOf(fresh, path) || {}, !!fresh?.watch?.keepPrev, t, fmtGb);
  }

  /** The newer file is deleted — it can always be fetched again. */
  static revertQuestion(path) {
    return {
      text: t("mdlStagedPrevConfirm", { name: path.split("/").pop() }),
      opts: { title: t("mdlStagedPrevTitle"), confirmLabel: t("mdlStagedPrev"), danger: true, scene: "change" },
    };
  }
}
