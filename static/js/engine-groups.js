// A row of the catalogue of engines (GET /api/engine-catalog), as every page names it: what it is called, whether it is an engine at all, what it does, and the way to
// it. The dictionary's groups never supply executable runners. Every start still reads the real registry.
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { JOBS, JOB_LABELS } from "./model-jobs.js";

export class EngineGroups {
  /** Its name: the owner's, else the word of the caravan's dictionary, else a package's own words (#224) in the page's language, else
   *  its id. */
  static label(row) {
    return row.name || EngineWords.label(row, lang, t);
  }

  /** Whether `row` is an engine — a runner of the registry or a package added by link — and not a group of the catalog's parameters. */
  static engine(row) {
    return row?.registered === true || row?.package === "link";
  }

  /** What engine `row` does, in the jobs' vocabulary (model-jobs.js), in its order: the words its package says (`jobs`, `engine.jobs`) — a
   *  package added by link (#224) and a package of the catalog alike (#363). A catalog group runs nothing, and a runner of no package (an
   *  engine whose models say their own jobs, a typed command) does no job the vocabulary can name: none, never a guessed chat. */
  static jobs(row) {
    if (!EngineGroups.engine(row)) return [];
    return JOBS.filter((job) => (Array.isArray(row.jobs) ? row.jobs : []).includes(job));
  }

  /** What engine `row` does, in the vocabulary's words: "" when it does no job named. */
  static jobsSaid(row) {
    return EngineGroups.jobs(row).map((job) => t(JOB_LABELS[job])).join(" · ");
  }

  static href(page, engine = "") {
    const path = page === "engines" ? "/engines" : "/params";
    const query = new URLSearchParams();
    if (engine) query.set("engine", engine);
    const qs = query.toString();
    return qs ? `${path}?${qs}` : path;
  }
}
