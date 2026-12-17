import { CaravanIcon } from "./caravan-icons.js";
// The dictionary's groups never supply executable runners. Every start still reads the real registry.
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { JOBS, JOB_LABELS } from "./model-jobs.js";
import { escapeHtml } from "./utils.js";

export class EngineGroups {
  /** Where an engine stands with the caravan — the groups of /engines' list (issue #227, variant А, the owner's choice of 2026-11-21;
   *  the states «added» and «in the catalog» are #224's), in their order: an engine added to the caravan that stands on the machines; one
   *  added that stands on none; one added whose standing is not read yet — the machines not read, or their reading failed —, which is
   *  said so and not guessed into either; an engine of the catalog not added yet; the engines next to the cells that the user installs
   *  himself; a catalog group with no runner behind it. */
  static SHELVES = ["stands", "nowhere", "added", "catalog", "foreign", "group"];

  /** Its name: the owner's, else the word of the caravan's dictionary, else a package's own words (#224) in the page's language, else
   *  its id. */
  static label(row) {
    return row.name || EngineWords.label(row, lang, t);
  }

  /** Whether `row` is an engine — a runner of the registry or a package added by link — and not a group of the catalog's parameters. */
  static engine(row) {
    return row?.registered === true || row?.package === "link";
  }

  // An engine row's standing: connected to the fleet, added by link, or a catalog entry only. One mark, read by the catalog and the
  // parameter columns.
  static status(row) {
    if (row.package === "link" && !row.registered) {
      return `<span class="engine-catalog-status is-connected">${CaravanIcon.html("linked")} ${escapeHtml(t("engineGroupLinked"))}</span>`;
    }
    return `<span class="engine-catalog-status${row.registered ? " is-connected" : ""}">${row.registered ? CaravanIcon.html("done") : CaravanIcon.html("unregistered")} ${escapeHtml(t(row.registered ? "engineGroupIntegration" : "engineGroupOnly"))}</span>`;
  }

  /** The group of engine `row` by the registry's `runners` (/api/state) and `anywhere` (an engine's id → whether it stands on any machine,
   *  null while that is not read — EngineStanding.anywhere): a catalog group is a group; a runner the registry marks as an engine next to
   *  the cells (`engineCell`: Ollama, LM Studio) is the user's to install; an engine the catalog's row says is not added stands in the
   *  catalog (a row of a controller of before the set, which says nothing of it, was the caravan's own then); an added one stands on the
   *  machines, on none, or where is not read yet. The registry and the rows say it, never the engine's name. */
  static shelf(row, runners, anywhere = () => null) {
    if (!EngineGroups.engine(row)) return "group";
    const runner = (Array.isArray(runners) ? runners : []).find((one) => one?.id === row.id);
    if (row.registered && runner?.engineCell === true) return "foreign";
    if (row.added === false) return "catalog";
    const stands = anywhere(row.id);
    return stands === true ? "stands" : stands === false ? "nowhere" : "added";
  }

  /** What engine `row` does, in the jobs' vocabulary (model-jobs.js), in its order: the words its package says (`jobs`, `engine.jobs`) — a
   *  package added by link (#224) and a package of the catalog alike (#363). A catalog group runs nothing, and a runner of no package (an
   *  engine whose models say their own jobs, a typed command) does no job the vocabulary can name: none, never a guessed chat. */
  static jobs(row) {
    if (!row?.registered && row?.package !== "link") return [];
    return JOBS.filter((job) => (Array.isArray(row.jobs) ? row.jobs : []).includes(job));
  }

  /** What engine `row` does, in the vocabulary's words, as its row of the list and its card say it: "" when it does no job named. */
  static jobsSaid(row) {
    return EngineGroups.jobs(row).map((job) => t(JOB_LABELS[job])).join(" · ");
  }

  /** Whether engine `row` has a column on /params: every engine added to the caravan, the user's own engines, every group of the
   *  catalog's parameters — and no engine of the catalog not added yet (the epic's decision: a column comes with adding, and goes with
   *  taking the engine out of the caravan). */
  static column(row) {
    return row?.added !== false;
  }

  static rows(catalog, registry) {
    const groups = Array.isArray(catalog) ? catalog : registry.map(row => ({
      id: row.id, registered: true, labelKey: row.labelKey, words: row.words, icon: row.icon, iconImage: row.iconImage,
    }));
    return groups.map(group => {
      const runner = registry.find(row => row.id === group.id) || null;
      return { ...group, registered: !!runner, runner, label: EngineGroups.label(group) };
    });
  }

  static href(page, engine = "") {
    const path = page === "engines" ? "/engines" : "/params";
    const query = new URLSearchParams();
    if (engine) query.set("engine", engine);
    const qs = query.toString();
    return qs ? `${path}?${qs}` : path;
  }
}
