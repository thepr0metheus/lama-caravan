// The block «Engine IDs» of /engines (#649, #719, #760): one table, a row an engine ID — its engine, its version, how many assemblies and commands it has, the
// machines without the version. Any row opens (EngineIdDetail draws what stands in it) and stays open until a person shuts it. The field in the head finds rows by
// what they say and by the note on their engine (EngineIdFind). Over the table stands the strip of the moves (EngineMovesView). Whatever was not read is said in
// words: there is no empty table without them. The block is written over itself where it stands (EnginesPage.paint), so its markup keeps one order and names its
// rows by `data-in-place`.
import { EngineIdRefusal } from "./alias-refusal.js";
import { CaravanIcon } from "./caravan-icons.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdFind } from "./engine-id-find.js";
import { EngineIdLabel } from "./engine-id-label.js";
import { EngineIds } from "./engine-ids.js";
import { EngineMark } from "./engine-mark.js";
import { EngineNote } from "./engine-note.js";
import { lang, t } from "./i18n.js";
import { Badge, Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class EngineIdsView {
  /** A block with no strip over its table (#760): a bare one in a snapshot. */
  static NO_STRIP = { html: () => "", hiddenHtml: () => "" };

  /** The hook of each act on a row, written whole so the registry of hooks finds it. */
  static HOOKS = { offers: "engine-ids-offers", name: "engine-ids-name", reassign: "engine-ids-reassign", delete: "engine-ids-delete" };

  /** `ids`: EngineIds; `engine`: an engine's id → its row of the catalogue, `{ id }` where it has none; `detail`: a row → what it holds opened, as markup;
   *  `strip`: EngineMovesView. */
  constructor(ids, { engine = (id) => ({ id }), detail = () => "", strip = EngineIdsView.NO_STRIP } = {}) {
    Object.assign(this, { ids, engine, detail, strip });
  }

  html() {
    const { ids } = this, { folded } = ids, title = escapeHtml(t("engineIdsTitle")), found = this.found();
    const fold = new Button({ kind: "icon", icon: folded ? "right" : "down", label: t(folded ? "engineIdsFoldOpen" : "engineIdsFoldShut"),
      attrs: `data-engine-ids-act="fold" aria-expanded="${!folded}" data-engines-focus="engine-ids-fold" data-t="engine-ids-fold"` }).html();
    const add = ids.admin() && ids.known ? new Button({ kind: "main", icon: "plus", text: t("engineIdsNew"), attrs: 'data-engine-ids-act="new" data-engines-focus="engine-ids-new" data-t="engine-ids-new"' }).html() : "";
    // «Поставить движок» (#714): the words for an agent that installs an engine; they do not wait for the list, nothing in them is of it.
    const install = ids.admin() ? new Button({ kind: "plain", icon: "plus", text: t("engineIdsInstall"), attrs: 'data-engine-ids-act="install" data-engines-focus="engine-ids-install" data-t="engine-ids-install"' }).html() : "";
    return `<section class="engine-ids${folded ? " is-folded" : ""}" id="engine-ids" data-t="engine-ids" data-t-state="${ids.state}" data-t-fold="${folded ? "folded" : "open"}" aria-label="${title}">`
      + `<div class="engine-ids-head">${fold}<h2>${title}</h2>${this.countHtml(found)}${this.stripped && !folded ? this.strip.hiddenHtml() : ""}${this.findHtml()}${install}${add}</div>`
      + (folded ? "" : `<div class="engine-ids-body">${this.bodyHtml(found)}</div>`) + `</section>`;
  }

  /** Whether there is a table to look at. */
  get listed() { return this.ids.known && this.ids.rows.length > 0; }

  /** Whether the strip stands over the table: its buttons are an administrator's. */
  get stripped() { return this.listed && this.ids.admin(); }

  /** The rows the search finds, each with `hit` — the piece of the note it was found by, as markup, or "" —, and whether anything is looked for: all of them
   *  where nothing is, or the table is folded away. */
  found() {
    const search = new EngineIdFind(this.ids.folded ? "" : this.ids.query);
    return { asked: search.asked, rows: this.ids.rows.map((row) => ({ row, hit: search.hit(this.says(row)) })).filter(({ hit }) => hit !== null) };
  }

  /** What a row is found by. */
  says(row) {
    const engine = this.engine(row.engine);
    return { number: row.number, own: [row.number, row.name, this.engineName(row), row.resolvedVersion, EngineGroups.jobsSaid(engine)].filter(Boolean), note: EngineNote.of(engine, t, lang) };
  }

  engineName(row) { return row.engine ? EngineGroups.label(this.engine(row.engine)) : t("paramsEngineNone"); }

  /** How many rows there are, or are found. It stands with no words too: a reader of the screen hears them come, and what follows it in the head keeps its place. */
  countHtml({ asked, rows }) {
    const all = this.ids.rows.length, words = !this.ids.known ? "" : asked ? t("engineIdsFound", { n: rows.length, all }) : t("engineIdsSub", { n: all });
    return `<small role="status" data-t="engine-ids-count">${escapeHtml(words)}</small>`;
  }

  /** The one search field. What is typed in it is the element's own: the page writes it there when it stands anew (EnginesPage.paint). */
  findHtml() {
    return this.listed && !this.ids.folded ? `<input type="search" class="engine-ids-find" data-engine-ids-find data-engines-focus="engine-ids-find" data-t="engine-ids-find" autocomplete="off" spellcheck="false"`
      + ` placeholder="${escapeHtml(t("engineIdsFindHint"))}" aria-label="${escapeHtml(t("engineIdsFind"))}">` : "";
  }

  bodyHtml({ asked, rows }) {
    const { ids } = this;
    const note = (state, words, { more = "", alert = "" } = {}) => `<p class="engine-ids-note" data-t="engine-ids-note" data-t-state="${state}"${alert} dir="auto">${escapeHtml(words)}${more}</p>`;
    if (ids.state === "asking") return note("reading", t("engineIdsReading"));
    const unread = ids.error ? note(ids.known ? "unread" : "failed", `${t("engineIdsUnread")} ${ids.error}`, { alert: ' role="alert"' }) : "";
    if (!ids.known) return unread;
    const over = unread + (ids.refused ? new EngineIdRefusal(ids.refused).html('data-t="engine-ids-refusal"') : "") + (this.stripped ? this.strip.html() : "");
    if (!ids.rows.length) return over + note("empty", t("engineIdsEmpty"));
    if (!rows.length) return over + note("nothing", t("engineIdsFindNone"), { more: ` ${new Button({ kind: "quiet", text: t("engineIdsFindClear"), attrs: 'data-engine-ids-act="clear" data-t="engine-ids-find-clear"' }).html()}` });
    return `${over}<div class="engine-ids-table" role="table" aria-label="${escapeHtml(t("engineIdsTitle"))}" data-t="engine-ids-table">${this.headHtml()}${rows.map(({ row, hit }) => this.rowHtml(row, hit, asked)).join("")}</div>`
      + `<div class="engine-ids-foot"><span>${t("engineIdsFoot1", {}, true)}</span><span>${escapeHtml(t("engineIdsFoot2"))}</span></div>`
      + `<div class="engine-ids-foot" data-t="engine-ids-number-note"><span>${escapeHtml(t("engineIdsFoot3"))}</span></div>`;
  }

  /** «Assemblies» has a short word beside it: the narrow table shows that one (engines.css). */
  headHtml() {
    const say = (key) => (key ? escapeHtml(t(key)) : ""), builds = `<span class="engine-ids-long">${say("engineIdsColAssemblies")}</span><span class="engine-ids-short">${say("engineIdsColAssembliesShort")}</span>`;
    const columns = [["at", ""], ["id", say("engineIdsColId")], ["engine", say("engineIdsColEngine")], ["version", say("engineIdsColVersion")], ["num", builds], ["num is-commands", say("engineIdsColCommands")],
      ["missing", say("engineIdsColMissing")], ["acts", ""]];
    return `<div class="engine-ids-hd" role="row">${columns.map(([cls, words]) => `<span role="columnheader" class="engine-ids-${cls}">${words}</span>`).join("")}</div>`;
  }

  /** `hit`: the piece of the note the row was found by; `asked`: whether a search picks the rows. Then none is dragged: those it goes between are not in sight. */
  rowHtml(row, hit, asked) {
    const number = escapeHtml(row.number), open = this.ids.isOpen(row), drag = this.ids.admin() && !asked;
    const toggle = `data-engine-ids-act="toggle" data-engine-ids-id="${number}"`, cell = (cls, words, more = "") => `<span role="cell" class="engine-ids-${cls}"${more}>${words}</span>`;
    const arrow = new Button({ kind: "icon", icon: open ? "down" : "right", label: t(open ? "engineIdsRowShut" : "engineIdsRowOpen", { id: row.number }),
      attrs: `${toggle} aria-expanded="${open}" data-engines-focus="engine-ids-toggle:${number}" data-t="engine-ids-toggle" data-t-id="${number}"` }).html();
    const grip = drag ? `<span class="engine-ids-grip" title="${escapeHtml(t("engineIdsGrip"))}" aria-hidden="true">${CaravanIcon.html("grip")}</span>` : "";
    return `<div class="engine-ids-row${open ? " is-open" : ""}" role="rowgroup" data-in-place="${escapeHtml(row.rowId)}" data-engine-id-drop="${number}" data-t="engine-ids-row" data-t-id="${number}" data-t-state="${open ? "open" : "shut"}">`
      + `<div class="engine-ids-line" role="row" ${toggle}${drag ? ` draggable="true" data-engine-id-drag="${number}"` : ""}>${cell("at", grip + arrow)}${cell("id", new EngineIdLabel(row).html())}${cell("engine", this.engineHtml(row))}`
      + `${cell("version", this.versionHtml(row))}${cell("num", Number(row.assemblies) || 0, ` data-unit="${escapeHtml(t("engineIdsColAssembliesShort"))}" data-t="engine-ids-assemblies"`)}${cell("num is-commands", Number(row.commands) || 0, ' data-t="engine-ids-commands"')}`
      + `${cell("missing", this.missingHtml(row))}${cell("acts", this.actsHtml(row, number))}</div>`
      + (hit ? `<div class="engine-ids-hit" role="row"><p role="cell" aria-colspan="8" dir="auto" data-t="engine-ids-hit">${hit}</p></div>` : "")
      // A control in it that goes with a drawing and has no name of its own — a switch of the board's — leaves the keyboard to the arrow.
      + (open ? `<div class="engine-ids-detail" role="row" data-engines-focus="engine-ids-toggle:${number}" data-t="engine-ids-detail"><div role="cell" aria-colspan="8">${this.detail(row)}</div></div>` : "") + `</div>`;
  }

  /** The engine by its mark and its name. Its note stands over them while the mouse is there (EngineTip). */
  engineHtml(row) {
    const name = escapeHtml(this.engineName(row));
    return row.engine ? `<span class="engine-ids-face" data-engine-tip="${escapeHtml(row.engine)}"><span class="engine-ids-mark" aria-hidden="true">${EngineMark.from(this.engine(row.engine)).html()}</span><span class="engine-ids-name">${name}</span></span>` : name;
  }

  /** The version of an ID with what stands beside it: the rule it is chosen by, its own launch line, the commands an agent offered. */
  versionHtml(row) {
    const exact = row.version?.kind === "exact", offered = EngineIds.offered(row), absent = EngineIdsView.missing(row);
    // Where the table is narrow the column of the machines is not there, and this stands for it: before the rule, which has less to say.
    const gone = absent ? ` <span class="engine-ids-gone">${new Badge({ tone: "bad", text: t("engineIdsMissingOn", { machines: absent }) }).html()}</span>` : "";
    const version = row.resolvedVersion ? `<code>${escapeHtml(row.resolvedVersion)}</code>${gone} ${new Badge({ tone: exact ? "act" : "good", text: t(exact ? "engineIdsRuleExact" : "engineIdsRulePackage"),
      attrs: `data-t="engine-ids-rule" data-t-state="${exact ? "exact" : "package"}"` }).html()}` : `<span class="engine-ids-none">${escapeHtml(t("engineIdsNoVersion"))}</span>`;
    return `${version}${this.launchBadgeHtml(row)}`
      + (offered ? `<span class="eid-offered" data-t="engine-ids-offered" data-t-id="${escapeHtml(row.number)}">${escapeHtml(t("engineIdsOffered", { n: offered }))}</span>` : "");
  }

  /** What an engine ID with its own launch line starts by (#719). */
  launchBadgeHtml(row) {
    if (!row.launch) return "";
    const { adapter } = row.launch, state = !adapter ? "own" : adapter.ready ? "ready" : "unready";
    const words = { own: () => t("engineIdsLaunchOwn"), ready: () => t("engineIdsLaunchAdapterRev", { n: adapter.current }), unready: () => t("engineIdsLaunchAdapterUnready") }[state]();
    return ` <span class="ui-badge eid-launch-badge${state === "unready" ? " is-busy" : ""}" data-t="engine-ids-launch-badge" data-t-id="${escapeHtml(row.number)}" data-t-state="${state}">${escapeHtml(words)}</span>`;
  }

  /** The machines without the version of an ID, by name; "" where every one has it, or it has no version. */
  static missing(row) { return row.resolvedVersion ? (row.missingMachines || []).map((one) => one.name || one.hostId).join(", ") : ""; }

  missingHtml(row) {
    const names = EngineIdsView.missing(row), say = (state, cls, words, more = "") => `<span class="engine-ids-${cls}"${more} data-t="engine-ids-missing" data-t-state="${state}">${escapeHtml(words)}</span>`;
    // An ID with no version has nothing to be missing from a machine: a dash, never «on every machine».
    if (!row.resolvedVersion) return say("na", "none", "—");
    return names ? say("some", "miss", t("engineIdsMissingOn", { machines: names }), ` title="${escapeHtml(t("engineIdsMissingTitle"))}"`) : say("none", "ok", t("engineIdsMissingOk"));
  }

  actsHtml(row, number) {
    if (!this.ids.admin()) return "";
    const act = (kind, key, act) => new Button({ kind, text: t(key), label: `${t(key)} ${row.number}`, attrs: `dir="auto" data-engine-ids-act="${act}" data-engine-ids-id="${number}" data-engines-focus="engine-ids-${act}:${number}" data-t="${EngineIdsView.HOOKS[act]}" data-t-id="${number}"`, disabled: !!this.ids.busy }).html();
    return `${EngineIds.offered(row) ? act("main", "engineIdsOffersTake", "offers") : ""}${act("plain", "engineIdsName", "name")}${act("plain", "engineIdsReassign", "reassign")}${act("danger", "engineIdsDelete", "delete")}`;
  }
}
