// "fetch new": the one rule for writing the build on Hugging Face over the copy on this disk (issue #266 brought it to /hf;
// /models has had it since the staged buttons). Two pages ask the same question and post the same endpoint, so the question and
// the post live here once — a page supplies its own words (t), its own figure formatter (bytes) and its own transport (api).
//
// The question says what is lost: the current build survives as the previous one only when the watch setting keeps it, and the
// dialog is dangerous exactly when it does not. A mis-click on "fetch new" with no previous build kept once replaced a working
// model for good, so nothing is posted before the question is answered yes.
//
// The rules are functions: pure, without state — the pages own the dialog and the poller. What is being asked of the caravan is `StagedPosts`.
// Pinned by scripts/test_js_staged_fetch.py (check_oop_contract.py's whitelist).
import { agreed } from "./utils.js";

/** The saved watcher report's row for a path, or null: the report keeps its files by repository, then by path. */
export function freshRowOf(fresh, path) {
  for (const repo of Object.values((fresh && fresh.repos) || {})) {
    if (repo.files && repo.files[path]) return repo.files[path];
  }
  return null;
}

/** The report's KEY for a repository's file, or null. The staged download takes the key the report files its rows under — the
 *  library-relative path — while /hf knows the file by its path inside the HF repository, and the two differ (the disk layout
 *  adds the quant's folder). The row names its file and its repository, so the key is found by them, not guessed from the path.
 *  Two files of one repository may have one name (issue #772): the row is the one whose `remotePath` is `path`. The watcher's row of a copy nobody
 *  can tell from its namesakes says an empty one, and is neither's. A row of a repository Hugging Face did not list says none, only why: it is found by the
 *  name, and the server refuses to fetch by it. */
export function reportKeyFor(fresh, repoId, name, path = "") {
  let before = null;
  for (const [repoKey, repo] of Object.entries((fresh && fresh.repos) || {})) {
    for (const [key, row] of Object.entries((repo && repo.files) || {})) {
      if (!row || row.name !== name || (row.repo || repoKey) !== repoId) continue;
      if (!path || row.remotePath === path) return key;
      if (row.remotePath === undefined) before ??= key;
    }
  }
  return before;
}

/** Before "fetch new": which file, how big the build that replaces it is, and whether the build on disk now survives. */
export function fetchQuestion(path, row, kept, t, bytes) {
  return {
    text: t("mdlStagedGetConfirm", { name: path.split("/").pop(), size: bytes(row?.remoteSize || 0) })
      + `\n\n${t(kept ? "mdlStagedGetKept" : "mdlStagedGetLost")}`,
    opts: { title: t("mdlStagedGetTitle"), confirmLabel: t("mdlStagedGet"), danger: !kept, scene: "change" },
  };
}

/** The staged buttons of one page that wait for the caravan, by the names the page gives them. The pressed button alone used to say that it was busy: any drawing put a new one in
 *  its place, and that one looked free and asked the question again (issue #787). A page draws its buttons by `word`. */
export class StagedPosts {
  /** `api(url, {method, body})` and `toast` are the page's own; `drawn` draws its buttons again. */
  constructor({ api, toast, drawn }) { Object.assign(this, { api, toast, drawn }); this.waiting = new Map(); }

  /** What the button `name` says instead of its own word, shut, while the caravan is asked; "" for a free one. */
  word(name) { return this.waiting.get(name) || ""; }

  /** One press on the button that goes by `names`: `ask` says whether a person agrees, then `work` runs with the button saying `word`. A second press meanwhile does nothing. */
  async run(names, word, ask, work) {
    if (names.some((name) => this.waiting.has(name))) return;
    const say = (words) => { for (const name of names) this.waiting.set(name, words); };
    say("");
    try {
      if (!(await ask())) return;
      say(word);
      this.drawn();
      await work();
    } finally {
      const told = names.some((name) => this.waiting.get(name));   // after a «no» nothing has changed on the screen, and the keys stay on the button
      for (const name of names) this.waiting.delete(name);
      if (told) this.drawn();
    }
  }

  /** Posts one file to `endpoint`: the caravan's answer once it takes the job, null for a refusal, which the page's toast says. */
  async post(endpoint, file) {
    try {
      return agreed(await this.api(endpoint, { method: "POST", body: { file } }));
    } catch (err) {
      this.toast(String(err.message || err));
      return null;
    }
  }
}
