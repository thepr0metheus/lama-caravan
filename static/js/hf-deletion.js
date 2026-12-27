// Files and folders deleted from /hf: the bin of a row asks the one question and goes through the one door of /models (model-deletion.js), every copy of each named.
import { hfT, hfText } from "./hf-text.js";
import { initLanguage } from "./i18n.js";
import { ModelDeletion } from "./model-deletion.js";

export class HfDeletion {
  /** The states of a job that writes no more. */
  static ENDED = ["done", "error"];

  /** `catalog`: the repositories of the page; `downloads`: its jobs; `confirm` asks in its window; `refresh(id)` reads again what of a repository lies on the
   *  disk; `drawn` draws the repository again; `root()`: what it is drawn in; `toast` says a word that passes by. */
  constructor(page) { this.page = page; this.held = new Map(); }

  /** The files of repository `id` that are being deleted, as the page calls them (`HfCopies.key`). They are kept here, not on the bin that was pressed: any drawing puts a new bin in its place,
   *  and the new one looked free and asked the question again while the files were going (issue #772). */
  going(id) { return this.held.get(id) || new Set(); }

  /** Whether a download under way writes the file `path` or into the folder `path`, one that is paused too: what it has brought would go with the folder, and the rest come into no whole model (issue #772);
   *  and there is nothing to fetch anew where the new build is on its way (#787). */
  landing(path) {
    const inside = (place) => place === path || place.startsWith(`${path}/`);
    return this.page.downloads.jobs.some((job) => !HfDeletion.ENDED.includes(job.state) && job.paths.some(inside));
  }

  hold(id, names, on) {
    const going = new Set(this.going(id));
    for (const name of names) going[on ? "add" : "delete"](name);
    this.held.set(id, going);
    this.page.drawn();
  }

  /** The files a repository's page calls `names` go, or its folders, by their paths; asked from `bin`. First the page reads what may have changed since it opened: who names each, which
   *  downloads run, and the language it speaks. */
  async run(id, names, bin) {
    if (!names.length || names.some((name) => this.going(id).has(name))) return;
    const { catalog, downloads, confirm, toast } = this.page, refresh = () => this.page.refresh(id), hold = (on) => this.hold(id, names, on), back = this.keyboard(bin);
    const show = async ({ head, lines, paths }, ok, danger) => {
      const [title, ...rest] = [head, ...lines].filter(Boolean);
      // The one folder that goes is named in the first line.
      const said = await confirm(title, paths.filter((path) => !lines[0]?.includes(path)).join("\n"), ok, danger, { lines: rest, notice: !danger });
      back();
      return said;
    };
    const deletion = new ModelDeletion({
      hold, refresh, toast,
      rows: () => names.flatMap((name) => catalog.repo(id).copiesOf(name)),
      list: () => catalog.repo(id).onDisk,
      ask: (question) => show(question, hfT("deleteWord"), true),
      tell: (notice) => show(notice, notice.ok, false),
      failed: (error) => toast(hfT("deleteFailed", { err: error.message })),
    });
    hold(true);
    await Promise.all([refresh(), downloads.adopt(), initLanguage(hfText.lang)]);
    hold(false);
    if (names.some((name) => this.landing(name))) toast(hfT("deleteLanding"));
    else await deletion.run();
    back();
  }

  /** What gives the keyboard back to `bin` once a window or a drawing has taken it, or, the bin gone with what it deleted, to what else its row offers. */
  keyboard(bin) {
    const row = bin?.parentElement?.closest("[data-t-id]")?.dataset;
    return () => {
      const root = this.page.root(), at = root.ownerDocument?.activeElement;
      if (!row || (at && at !== root.ownerDocument.body)) return;
      const now = [...root.querySelectorAll("[data-t-id]")].find((one) => one.dataset.t === row.t && one.dataset.tId === row.tId);
      (now?.querySelector('[data-act="delete"]') || now?.querySelector("button:not([disabled]), input:not([disabled])"))?.focus();
    };
  }
}
