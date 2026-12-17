import { CaravanIcon } from "./caravan-icons.js";
// The list at the left of /engines in variant А «Список и карточка» (issue #227, the owner's choice of 2026-11-21): the engines of the
// catalog in their groups — the caravan's own, the engines next to the cells that the user installs himself, the catalog's groups
// with no runner (EngineGroups.shelf) — found by a search and narrowed to one job of the jobs' vocabulary (model-jobs.js, not words of
// the page's own), each group in the operator's shared order. A row is the catalog's (EngineCatalogPage.rowHtml: the selection, the
// arrows, the drag); this class decides which rows stand where, what each says under its name (its jobs) and at its right (on how
// many machines it stands, EngineStanding — nothing while that is not known), and draws the search, the jobs and the groups.
//
// The groups «added, installed nowhere» and «in the catalog, not added yet» come with the state «added» (issue #224): an engine the
// catalog's row says is not added stands in the catalog, an added one on the machines or on none — and, while the machines are not read,
// in a group of its own that says only that it is added, never a guessed «nowhere». «＋ Add by link» heads the list for an admin
// (engine-add.js), and «How it works» beside it opens the window's guide (issue #254).
//
// The second round of #227 (the owner's choice of 2026-11-30): a row says its figure for every engine whose package a machine reports, its
// licence and a copy kept on the NAS beside its jobs, and under its figure the engine's state in a word — installing, a failed trial, a
// version past its pin, frozen, a machine aside — by the one rule the card's band says it in a sentence (EngineState.main). The count of
// the engine's comments (issue #343, 💬) stands with them, by EngineCommentCount.
import { EngineCommentCount } from "./engine-comment-count.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineNote } from "./engine-note.js";
import { EngineState } from "./engine-state.js";
import { lang, t } from "./i18n.js";
import { JOBS, JOB_LABELS } from "./model-jobs.js";
import { Button, Pill } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineList {
  /** The words of each group's head, by EngineGroups.SHELVES. */
  static SHELF_WORDS = { stands: "enginesGroupOwn", nowhere: "enginesGroupAdded", added: "enginesGroupAddedAll", catalog: "enginesGroupCatalog",
                         foreign: "enginesGroupForeign", group: "enginesGroupDictionary" };
  /** The word under a row's figure for each state of EngineState.main, and the tone of the Row's note. A machine aside says whether its
   *  version is one the package names past its pin. */
  static NOTES = { installing: ["enginesNoteInstalling", "busy"], failed: ["enginesNoteTrialFailed", "bad"], newer: ["enginesNoteNewer", "act"],
                   frozen: ["enginesNoteFrozen", ""], aside: ["enginesNoteAside", ""], asideNewer: ["enginesNoteAsideNewer", ""] };
  /** The most machines a row draws a mark for (`said`); past them the figure stands alone. */
  static DOTS = 6;

  /** `catalog`: the owner of the rows, the selection and the order (EngineCatalogPage); `runners`: the registry's rows the groups are told
   *  by; `standing`: an engine's id → where it stands on the fleet (EngineStanding); `anywhere`: an engine's id → whether it stands on any
   *  machine, null while that is not read (EngineStanding.anywhere); `installs`: an engine's id → `{n, m}`, the machines that hold a version
   *  of its package and the machines asked, null while not read (EngineInstalled.installs); `fleet`: an engine's id → every machine asked
   *  with what it says of the engine (EngineInstalled.fleet); `fleetState`: how far that reading got; `kept`: an engine's row → whether a
   *  copy of its version is kept on the NAS, null while not read (EngineCopyView.kept); `comments`: an engine's id → how many comments its
   *  feed holds as the page has read that feed, null while it has not (EngineComments.count) — the catalog row's own figure stands till then. */
  constructor({ catalog, runners = () => [], standing = () => null, anywhere = () => null, installs = () => null, fleet = () => [],
                fleetState = () => "asking", kept = () => null, comments = () => null } = {}) {
    Object.assign(this, { catalog, runners, standing, anywhere, installs, fleet, fleetState, kept, comments });
    this.query = ""; this.job = "";
  }

  rows() { return this.catalog.rows(); }

  /** Whether `row` stands in the list: it does the job chosen, and every word of the search is in its name, its id, its notes or its jobs. */
  matches(row) {
    if (this.job && !EngineGroups.jobs(row).includes(this.job)) return false;
    const words = this.query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return true;
    const said = [EngineGroups.label(row), row.id, EngineNote.of(row, t, lang) || "", EngineGroups.jobsSaid(row)].join("\n").toLocaleLowerCase();
    return words.every((word) => said.includes(word));
  }

  /** The groups that hold a row the search keeps, in their order, each with its rows in the shared order. A group with none is left out. */
  shelves() {
    const runners = this.runners();
    const kept = this.rows().filter((row) => this.matches(row));
    return EngineGroups.SHELVES.map((shelf) => ({ shelf, rows: kept.filter((row) => EngineGroups.shelf(row, runners, this.anywhere) === shelf) }))
      .filter((group) => group.rows.length);
  }

  /** What a row says at its right: a mark per machine and the figure — «○● 1/2» —, and the tooltip that says the figure in words and
   *  names the machines the engine stands on and the ones it does not (issue #255: «1 of 2» did not say what the two are). null while
   *  there is no figure — no report says the engine, or the machines are not read yet — and a row without a figure is drawn without one,
   *  not as «0 of 0». The marks: ● where it stands, ○ where it does not, the machines in the order of their names, so one column of marks
   *  is one machine down the whole list (#499: the words «on 1 of 2 machines» stood the same on 23 rows of 26, and their width cut the
   *  facts under the name of 10 of them). Past `DOTS` machines the figure goes alone: a row of a dozen marks is not read at a glance. */
  said(row) {
    const line = (key, names) => (names.length ? `${t(key)}: ${names.join(" · ")}` : "");
    const say = (n, m, on, not) => {
      const marks = [...on.map((name) => [name, CaravanIcon.html("active")]), ...not.map((name) => [name, CaravanIcon.html("missing")])].sort(([a], [b]) => a.localeCompare(b));
      const dots = marks.length && marks.length <= EngineList.DOTS ? `${marks.map(([, mark]) => mark).join("")} ` : "";
      return { dots, value: `${n}/${m}`,
               tip: [t("enginesOnMachines", { n, m }), line("enginesStandsOn", on), line("enginesStandsNot", not)].filter(Boolean).join("\n") };
    };
    const standing = this.standing(row.id);
    if (standing?.counted) {
      const on = [], not = [];
      for (const node of standing.nodes) (standing.stands(node) ? on : not).push(String(node?.name || node?.id || ""));
      return say(standing.count, standing.total, on, not);
    }
    // An engine no report says, counted by the versions of its package the machines hold (#227) — the band's own figure. None held is
    // the group «added, installed nowhere», not a «0 of 2» on every such row.
    const installs = this.installs(row.id);
    if (!installs?.n) return null;
    const holds = (one) => one.versions.some((version) => version.state === "installed");
    const fleet = this.fleet(row.id);
    return say(installs.n, installs.m, fleet.filter(holds).map((one) => String(one.machine)), fleet.filter((one) => !holds(one)).map((one) => String(one.machine)));
  }

  /** The word under a row's figure, `{text, tone}`: the engine's most pressing state (EngineState.main), null where it has none or its
   *  machines are not read. */
  note(row) {
    const main = EngineState.read(row, this.fleet(row.id), this.fleetState())?.main();
    if (!main) return null;
    const [key, tone] = EngineList.NOTES[main.kind === "aside" && main.newer ? "asideNewer" : main.kind];
    return { text: t(key), tone, icon: { installing: "pending", failed: "error", frozen: "frozen", newer: "newer" }[main.kind] };
  }

  /** What a row says under its name: its jobs, its licence, a copy kept on the NAS and how many comments the engine has — each only where
   *  it is said. A refusal to read the comments is long and leads the line (a figure that is last would be cut off, and the refusal must
   *  not be); the line's tip (`factsTip`) holds the whole of it. */
  facts(row) {
    const comments = this.commentCount(row);
    const rest = [EngineGroups.jobsSaid(row), row.license ? String(row.license) : "", this.kept(row) === true ? t("enginesFactCopy") : ""];
    return (comments.tip(t) ? [comments.fact(t), ...rest] : [...rest, comments.fact(t)]).filter(Boolean).join(" · ");
  }

  /** The whole line, where a refusal of the comments makes it too long for the row; "" otherwise. */
  factsTip(row) { return this.commentCount(row).tip(t) ? this.facts(row) : ""; }

  commentCount(row) { return EngineCommentCount.of(row, this.comments(row.id)); }

  /** «All» and a pill for each job some engine does, with how many do it; the job chosen stays offered when none does it any more. */
  pillsHtml() {
    const rows = this.rows();
    const pill = (job, text, count) => new Pill({ text, count, on: this.job === job,
      attrs: `data-engines-job="${escapeHtml(job)}" data-engines-focus="job:${escapeHtml(job || "all")}" data-t="engines-job-filter" data-t-id="${escapeHtml(job || "all")}"` }).html();
    const jobs = JOBS.map((job) => {
      const n = rows.filter((row) => EngineGroups.jobs(row).includes(job)).length;
      return n || this.job === job ? pill(job, t(JOB_LABELS[job]), n) : "";
    }).join("");
    return pill("", t("enginesJobAll"), rows.length) + jobs;
  }

  /** The groups and their rows; a search that keeps none says so. */
  rowsHtml() {
    const shelves = this.shelves();
    if (!shelves.length) return `<p class="engines-list-none" data-t="engines-list-none">${escapeHtml(t("enginesListNone"))}</p>`;
    return shelves.map(({ shelf, rows }) => {
      const head = `engines-group-${shelf}`;
      const items = rows.map((row, at) => {
        const said = this.said(row) || {};
        const note = this.note(row) || {};
        return this.catalog.rowHtml(row, {
          shelf, prev: rows[at - 1]?.id || "", next: rows[at + 1]?.id || "", facts: this.facts(row), factsTip: this.factsTip(row),
          dots: said.dots, noteIcon: note.icon, comments: this.commentCount(row).fact(t),
          value: said.value || "", valueTitle: said.tip || "", note: note.text || "", noteTone: note.tone || "" });
      }).join("");
      return `<section class="engines-group" data-t="engines-group" data-t-id="${shelf}" aria-labelledby="${head}">`
        + `<h2 class="engines-group-title" id="${head}">${escapeHtml(t(EngineList.SHELF_WORDS[shelf]))} <span class="ui-count">${rows.length}</span></h2>`
        + `<div class="ui-list">${items}</div></section>`;
    }).join("");
  }

  /** What of the rows moves with the machines' picture alone — a row's figure with the machines it names, and the group it stands in:
   *  the page redraws the rows when it changed, and leaves them be when not. The names belong to the key: the figure can stay «1 of 2»
   *  while the machine it counts changed. So do the state under the figure and the facts under the name (#227): the machines' installs
   *  the copies and the comments' count move them too. */
  rowsKey() {
    const runners = this.runners();
    return this.rows().map((row) => {
      const said = this.said(row);
      const note = this.note(row);
      return `${row.id}=${said?.dots ?? ""}${said?.value ?? ""}~${said?.tip ?? ""}@${EngineGroups.shelf(row, runners, this.anywhere)}!${note?.text ?? ""}+${this.facts(row)}`;
    }).join("|");
  }

  html() {
    const admin = this.catalog.admin();
    const hint = admin ? `<p class="engines-list-hint">${escapeHtml(t("enginesOrderHint"))}</p>` : "";
    // Beside the button, the window's guide (issue #254): the window opens at its first step with the guide over it.
    const add = admin ? `<div class="engines-add">${new Button({ kind: "main", icon: "plus", text: t("enginesAddLink"),
      attrs: 'data-engines-add-link data-engines-focus="add-link" data-t="engines-add-link"' }).html()}`
      + `${new Button({ kind: "quiet", icon: "book", text: t("engineAddGuideOpen"),
        attrs: 'data-engines-add-guide data-engines-focus="add-guide" data-t="engines-add-guide"' }).html()}</div>` : "";
    return `<aside class="engines-list" data-t="engines-list" aria-label="${escapeHtml(t("enginesListLabel"))}">${add}`
      + `<label class="engines-search"><span>${escapeHtml(t("enginesSearchLabel"))}</span>`
      + `<input type="search" data-engines-search data-engines-focus="search" data-t="engines-search" autocomplete="off" spellcheck="false"`
      + ` placeholder="${escapeHtml(t("enginesSearchPlaceholder"))}" value="${escapeHtml(this.query)}"></label>`
      + `<div class="engines-jobs" role="group" aria-label="${escapeHtml(t("enginesJobsLabel"))}" data-engines-jobs>${this.pillsHtml()}</div>`
      + this.catalog.messageHtml()
      + `<div class="engines-groups" data-engines-rows>${this.rowsHtml()}</div>`
      + `${this.catalog.addHtml()}${hint}</aside>`;
  }
}
