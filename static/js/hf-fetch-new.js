// "fetch new" of a row on /hf, beside a ⇪ (issue #266): the same question and the same staged download /models uses, so updating one file needs no tick-and-run of the
// general download. The question's size is the HF build's own — the repository's facts hold it; the post takes the key the watcher report files the row under (the disk
// path, not the HF path), and a file the report does not know is refused by the server with its own words.
import { HfFormat } from "./hf-format.js";
import { hfT } from "./hf-text.js";
import { fetchQuestion, reportKeyFor, StagedPosts } from "./staged-fetch.js";

export class HfFetchNew {
  /** `getJson`, `postJson`, `toast`: the page's own; `catalog`: its repositories; `downloads`: its jobs; `confirm` asks in its window; `drawn` draws the repository again. */
  constructor(page) {
    this.page = page;
    this.posts = new StagedPosts({ api: (url, { body }) => page.postJson(url, body), toast: page.toast, drawn: page.drawn });
  }

  /** What the button of a file is held by while the caravan is asked: two repositories may have files of one path. */
  static held(id, path) { return `${id} ${path}`; }

  /** What the button of file `path` of repository `id` says instead of its own word, shut, while the caravan is asked; "" for a free one. */
  word(id, path) { return this.posts.word(HfFetchNew.held(id, path)); }

  /** The files `paths` of repository `id` are fetched anew. The progress is the downloads dock's: a job joins it by the ID the server answers with, and the look at the server's
   *  list that follows is for the partials, one of which the job may have taken up (issue #787). */
  async run(id, paths) {
    if (!paths.length) return;
    const { catalog, downloads } = this.page, files = catalog.repo(id).files || [], fileOf = (path) => files.find((f) => f.path === path) || {};
    let fresh = null;
    const ask = async () => {
      fresh = await this.page.getJson("/api/models/freshness").catch(() => null);
      const kept = !!(fresh && fresh.watch && fresh.watch.keepPrev);
      const { text, opts } = fetchQuestion(paths[0], { remoteSize: fileOf(paths[0]).size }, kept, hfT, HfFormat.bytes);
      return this.page.confirm(opts.title, paths.length > 1 ? `${text}\n${hfT("hfFetchNewMore", { n: paths.length })}` : text, opts.confirmLabel, opts.danger);
    };
    await this.posts.run(paths.map((path) => HfFetchNew.held(id, path)), hfT("mdlStagedStarting"), ask, async () => {
      for (const path of paths) {
        const key = reportKeyFor(fresh, id, fileOf(path).name || path.split("/").pop(), path) || path;
        const job = await this.posts.post("/api/models/staged/download", key);
        if (!job) return;
        downloads.attach({ jobId: job.jobId, title: id, repoId: id, paths: [key], state: "starting" });
      }
      await downloads.adopt();
    });
  }
}
