import { CaravanIcon } from "./caravan-icons.js";
// The list at the left of /params (#649, mockup a5): the aliases under their groups, in the order the controller keeps — a row each: the
// type, the name, the mark «system» of an alias that holds a role, the alias ID in its own frame (a click copies it), and the engines the
// alias has a command for, each with its number. A search finds an alias by its name, its ID, its comment, its role and its command's
// words. The filter «System» shows the 34 roles instead of the groups: the roles with no alias first, each with the two ways to give one.
// The list holds what the operator narrowed it to — the search, the filter, the engine the address names (#760) —; the data, the chosen
// row and every write are the page's.
import { AliasCatalog } from "./alias-catalog.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineMark } from "./engine-mark.js";
import { IsolatedWords } from "./isolated-words.js";
import { Button, Icon, Seg } from "./ui-parts.js";
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

export class ParamsList {
  static FILTERS = ["all", "system"];
  /** The glyph and the words of each value type, in the order of the tiles. */
  static TYPES = [["number", "123", "paramsTypeNumber"], ["boolean", CaravanIcon.html("boolean"), "paramsTypeBoolean"], ["file", CaravanIcon.html("file"), "paramsTypeFile"], ["list", CaravanIcon.html("list"), "paramsTypeList"], ["text", "Aa", "paramsTypeText"]];

  constructor() {
    this.query = "";
    this.filter = "all";
    this.engine = "";                      // the engine whose aliases alone are shown (`/params?engine=<id>`); "" every engine's
    this.folded = new Set();               // group ids folded by the operator
  }

  static typeGlyph(type) { return ParamsList.TYPES.find(([id]) => id === type)?.[1] ?? "?"; }
  static typeName(type) { const row = ParamsList.TYPES.find(([id]) => id === type); return row ? t(row[2]) : type; }

  /** The ID as a row shows it: the whole of a short one, the head and «…» of a long one. */
  static shortId(id) { return id.length > 12 ? `${id.slice(0, 10)}…` : id; }

  /** Whether the list shows `alias`: the search finds it, and it has a command for the engine the list is narrowed to. */
  shows(catalog, alias) {
    return catalog.matches(alias, this.query) && (!this.engine || catalog.idsOf(alias).some((row) => row.engine === this.engine));
  }

  /** `key` said of the engine the list is narrowed to, by its name. */
  engineWords(key, engines) {
    return IsolatedWords.html(key, { name: EngineGroups.label(engines.find((row) => row.id === this.engine)) });
  }

  /** The head: the search, the filter, (for an administrator) the button of a new alias, and the engine the list is narrowed to. */
  headHtml({ catalog, engines, admin }) {
    const missing = catalog.roles.length - catalog.heldRoles;
    const seg = new Seg({ label: t("paramsFilterLabel"), options: [
      { text: t("paramsFilterAll"), count: catalog.aliases.length, on: this.filter === "all", attrs: 'data-alias-filter="all" data-t="alias-filter-all"' },
      { text: t("paramsFilterSystem"), count: `${catalog.heldRoles}/${catalog.roles.length}`, on: this.filter === "system", attrs: 'data-alias-filter="system" data-t="alias-filter-system"' },
    ] }).html();
    const add = admin ? new Button({ kind: "main", icon: "plus", text: t("paramsNewAlias"), attrs: 'data-alias-new="" data-t="alias-new"' }).html()
      + new Button({ kind: "quiet", icon: "plus", text: t("paramsGroupAdd"), attrs: 'data-params-group-add="" data-t="alias-group-add"' }).html() : "";
    const note = this.filter === "system" ? `<p class="params-list-note" data-t="alias-filter-note">${escapeHtml(t("paramsSystemNote", { held: catalog.heldRoles, total: catalog.roles.length, free: missing }))}</p>` : "";
    const engine = this.engine ? `<p class="params-list-note params-engine-only" dir="auto" data-t="params-engine-only" data-t-id="${escapeHtml(this.engine)}"><span>${this.engineWords("paramsEngineOnly", engines)}</span> `
      + `${new Button({ kind: "quiet", text: t("paramsEngineAll"), attrs: 'data-alias-engine-all="" data-t="params-engine-all"' }).html()}</p>` : "";
    return `<input type="search" class="params-search" data-alias-query="" value="${escapeHtml(this.query)}" placeholder="${escapeHtml(t("paramsSearch"))}" aria-label="${escapeHtml(t("paramsSearch"))}" data-t="alias-search">`
      + `<div class="params-list-tools">${seg}${add}</div>${engine}${note}`;
  }

  /** The rows: groups with their aliases, or (filter «System») the roles. */
  rowsHtml({ catalog, engines, admin, selected }) {
    return this.filter === "system" ? this.rolesHtml({ catalog, engines, admin, selected }) : this.groupsHtml({ catalog, engines, admin, selected });
  }

  groupsHtml({ catalog, engines, admin, selected }) {
    if (catalog.empty) return `<p class="params-list-note" data-t="alias-list-empty">${escapeHtml(t("paramsListEmpty"))}</p>`;
    const searching = this.query.trim() !== "";
    const parts = catalog.groups.map((group) => {
      const rows = catalog.aliasesOf(group.id).filter((alias) => this.shows(catalog, alias));
      if ((searching || this.engine) && !rows.length) return "";
      const folded = !searching && this.folded.has(group.id);
      return this.groupHtml({ catalog, group, rows, folded, engines, admin, selected });
    }).join("");
    return parts || this.noneHtml(engines);
  }

  /** Nothing is left to show: the search found nothing, or no alias has a command for the engine the list is narrowed to. */
  noneHtml(engines) {
    const words = this.engine && !this.query.trim() ? this.engineWords("paramsEngineSilent", engines) : escapeHtml(t("paramsNoMatch"));
    return `<p class="params-list-note" dir="auto" data-t="alias-list-empty">${words}</p>`;
  }

  groupHtml({ catalog, group, rows, folded, engines, admin, selected }) {
    const name = catalog.groupName(group.id);
    const tools = admin
      ? `<button type="button" class="params-section-act" data-alias-new="${escapeHtml(group.id)}" title="${escapeHtml(t("paramsNewInGroup", { name }))}" aria-label="${escapeHtml(t("paramsNewInGroup", { name }))}" data-t="alias-group-new">${CaravanIcon.html("add")}</button>`
        + `<details class="params-group-menu"><summary aria-label="${escapeHtml(t("paramsGroupMenu"))}" data-t="alias-group-menu">${CaravanIcon.html("more")}</summary><div>`
        + `<button type="button" data-params-group-edit="${escapeHtml(group.id)}" data-t="alias-group-rename">${escapeHtml(t("paramsGroupEdit"))}</button>`
        + `<button type="button" data-params-group-delete="${escapeHtml(group.id)}" data-t="alias-group-delete">${escapeHtml(t("deleteAction"))}</button></div></details>`
      : "";
    const head = `<div class="params-group-head" ${admin ? `draggable="true" data-params-drag-group="${escapeHtml(group.id)}"` : ""} data-alias-drop-group="${escapeHtml(group.id)}" data-t="alias-group-head">`
      + `<button type="button" class="params-section-fold" data-alias-fold="${escapeHtml(group.id)}" aria-expanded="${!folded}" data-t="alias-group-fold">${escapeHtml(name)}<small>${rows.length}</small></button>${tools}</div>`;
    const body = folded ? "" : `<ul class="params-rows" data-alias-drop-end="${escapeHtml(group.id)}">${rows.map((alias) => this.rowHtml({ catalog, alias, engines, admin, selected })).join("")}</ul>`;
    return `<section class="params-section" data-alias-group="${escapeHtml(group.id)}" data-t="alias-group">${head}${body}</section>`;
  }

  /** One alias: its row, the same height wherever it stands. */
  rowHtml({ catalog, alias, engines, admin, selected }) {
    const chosen = alias.id === selected;
    const title = `${alias.comment}\n${alias.id}`;
    const pill = alias.role ? `<span class="params-system" title="${escapeHtml(AliasCatalog.roleName(alias.role))}" data-t="alias-system-mark">${escapeHtml(t("paramsSystemMark"))}</span>` : "";
    return `<li class="params-row" ${admin ? 'draggable="true"' : ""} data-alias-drag="${escapeHtml(alias.id)}" data-alias-drop="${escapeHtml(alias.id)}" data-t="alias-row" data-t-state="${chosen ? "selected" : "idle"}">`
      + `<button type="button" class="params-row-pick" data-alias-pick="${escapeHtml(alias.id)}" title="${escapeHtml(title)}" aria-current="${chosen}" data-t="alias-pick">`
      + `<span class="params-type" title="${escapeHtml(ParamsList.typeName(alias.template.type))}" aria-hidden="true">${ParamsList.typeGlyph(alias.template.type)}</span>`
      + `<span class="params-row-name">${escapeHtml(alias.name)}</span>${pill}</button>`
      + `<button type="button" class="params-id" data-alias-copy="${escapeHtml(alias.id)}" title="${escapeHtml(t("paramsCopyId"))}" data-t="alias-id-copy">${Icon.svg("copy", 12)}<code>${escapeHtml(ParamsList.shortId(alias.id))}</code></button>`
      + `<span class="params-engines-mark" data-t="alias-engines">${this.marksHtml(catalog, alias, engines)}</span></li>`;
  }

  /** How many places the engines of a row have. A row is one narrow line shared with the name, the label «system» and the ID, so the icons
   *  have a number of places, not the room that is left: an alias with more engines than that shows one place less and says the rest as «+N»
   *  (issue #666: ten icons took the whole line and the name of «Context window» was 0 px wide). */
  static MARK_SLOTS = 4;

  /** The icon of each engine the alias has a command for, with the number of its engine ID under it; beyond the places, «+N» with the rest in its hover. */
  marksHtml(catalog, alias, engines) {
    const rows = catalog.idsOf(alias), whole = rows.length <= ParamsList.MARK_SLOTS;
    const shown = whole ? rows : rows.slice(0, ParamsList.MARK_SLOTS - 1), rest = rows.slice(shown.length);
    const marks = shown.map((row) => {
      const mark = EngineMark.of(engines, row.engine || "", "", { unnamed: row.number });
      return `<span class="params-mark" title="${escapeHtml(catalog.label(row.number))}" data-t="alias-engine-mark">${mark.html()}<sub>${escapeHtml(row.number.replace(/^E/, ""))}</sub></span>`;
    }).join("");
    const more = rest.length ? `<span class="params-more" title="${escapeHtml(rest.map((row) => catalog.label(row.number)).join(", "))}" data-t="alias-engines-more">+${rest.length}</span>` : "";
    return marks + more;
  }

  /** The roles: a role with no alias first — it has a command for no engine, so a list narrowed to one has none of them —, then the roles
   *  held, each with its alias. */
  rolesHtml({ catalog, engines, admin, selected }) {
    const free = this.engine ? [] : catalog.roles.filter((role) => !role.holder), held = catalog.roles.filter((role) => role.holder);
    const freeRows = free.filter((role) => this.roleMatches(role.id)).map((role) => {
      const buttons = admin
        ? `<span class="params-role-acts"><button type="button" data-alias-role-assign="${escapeHtml(role.id)}" data-t="alias-role-assign">${escapeHtml(t("paramsRoleAssign"))}</button>`
          + `<button type="button" data-alias-new-role="${escapeHtml(role.id)}" data-t="alias-role-new">${CaravanIcon.html("add")} ${escapeHtml(t("paramsNewAlias"))}</button></span>` : "";
      return `<li class="params-role-free" data-t="alias-role-free" title="${escapeHtml(AliasCatalog.roleDoes(role.id))}"><span class="params-row-name">${escapeHtml(AliasCatalog.roleName(role.id))}</span>`
        + `<small>${escapeHtml(t("paramsRoleNone"))}</small>${buttons}</li>`;
    }).join("");
    const heldRows = held.map((role) => catalog.alias(role.holder)).filter((alias) => alias && this.shows(catalog, alias))
      .map((alias) => this.rowHtml({ catalog, alias, engines, admin, selected })).join("");
    return (freeRows ? `<h3 class="params-role-head">${escapeHtml(t("paramsRolesFree", { count: free.length }))}</h3><ul class="params-rows">${freeRows}</ul>` : "")
      + (heldRows ? `<h3 class="params-role-head">${escapeHtml(t("paramsRolesHeld", { count: held.length }))}</h3><ul class="params-rows">${heldRows}</ul>` : "")
      || this.noneHtml(engines);
  }

  roleMatches(role) {
    const words = this.query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const hay = `${role} ${AliasCatalog.roleName(role)} ${AliasCatalog.roleDoes(role)}`.toLowerCase();
    return words.every((word) => hay.includes(word));
  }
}
