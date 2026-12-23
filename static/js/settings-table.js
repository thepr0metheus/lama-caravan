import { t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { SettingsRow } from "./settings-row.js";
import { Icon } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

// The table of the «Settings» step (issue #752): one row a setting, by groups. «Главное» leads it, then what is set — or all there is —, by the groups of
// /params or by where a value came from, and at its end the switches that are off. Each setting stands in it once. What a row is and does is the row's
// (settings-row.js); how the person has the table open is kept by its host (settings-view.js).
export class SettingsTable {
  /** Where the values of a new build came from, as the groups under «Главное» say it, in their order. */
  static SOURCES = [["edit", "bvGroupEdited"], ["set", "bvGroupSet"], ["caravan", "bvGroupCaravan"]];

  /** `rows`: a SettingRow each, in the order of /params; `main`: which of them lead (settings-main.js); `view`: a SettingsView; `catalog`: names the groups;
   *  `sources`: whether the set ones stand by their source; `lost`: `{ name, value, why }` of what a set has and the launch does not take; `unplaced`:
   *  `{ flag, value, why }` of an advice no setting takes; `lists`: the ids of those whose variants stood as a list when last measured; `star(row)`,
   *  `hooks`: the host's; `adds`: whether this person may make an alias; `key`, `number`, `trained`: the build, its engine ID, the model's window. */
  constructor({ rows, main, view, catalog, sources = false, lost = [], unplaced = [], lists = new Set(), star, hooks, adds = false, key, number = "", trained = 0 }) {
    Object.assign(this, { rows, main, view, catalog, sources, lost, unplaced, lists, star, hooks, adds, key, number, trained });
  }

  /** Whether every word searched is in a row: in its name, its comment or its command — a flag is a word of it. */
  static matches(row, words) {
    const { command, alias } = row;
    const said = [alias.name, alias.comment, ...(command?.words || []), ...(command?.on || []), ...(command?.off || []), ...Object.values(command?.places || {}).flat()].join(" ").toLowerCase();
    return words.split(/\s+/).every((word) => said.includes(word));
  }

  /** Whether the search has a row: with no search, any. */
  finds(row) { return !this.view.searched || SettingsTable.matches(row, this.view.searched); }

  /** The place of a row under «Главное»: "off" for a switch that is off among the set ones, else its source or its group on /params. The row under the
   *  hand keeps the one it had. */
  placeOf(row) {
    const { view } = this;
    if (view.stays?.id === row.id) return view.stays.place;
    if (view.all) return `group ${row.alias.group}`;
    if (row.off) return "off";
    return this.sources ? `from ${SettingsTable.SOURCES.some(([from]) => from === row.from) ? row.from : "edit"}` : `group ${row.alias.group}`;
  }

  /** The rows under «Главное» by their places: a map from place to rows, in the order the places stand. */
  places() {
    const { rows, view, main } = this;
    const under = rows.filter((row) => (view.searched || !main.has(row.id)) && (view.all || row.said || view.stays?.id === row.id));
    const order = [...(this.sources ? SettingsTable.SOURCES.map(([from]) => `from ${from}`) : []), ...new Set(rows.map((row) => `group ${row.alias.group}`)), "off"];
    const found = Map.groupBy(under, (row) => this.placeOf(row));
    return new Map(order.filter((place) => found.has(place)).map((place) => [place, found.get(place)]));
  }

  html() {
    const { view, main } = this, places = this.places();
    const lead = view.searched ? [] : main.of(this.rows);
    const found = !view.searched || this.rows.some((row) => this.finds(row));
    const groups = [...places].filter(([place]) => place !== "off").map(([place, rows]) => this.groupHtml(place, rows)).join("");
    return (lead.length ? this.sectionHtml("main", t("cwSettingsMain"), lead.map((row) => new SettingsRow(row, main.meaning(row.id), this).html()).join("")) : "")
      + (view.searched ? "" : this.missedHtml("lost", "bvGroupLost", this.lost))
      + groups + (found && (lead.length || places.size) ? "" : this.nothingHtml())
      + (view.searched ? "" : this.missedHtml("unplaced", "bvGroupUnplaced", this.unplaced))
      + (places.has("off") ? this.offHtml(places.get("off")) : "");
  }

  groupHtml(place, rows) {
    const [kind, id] = [place.slice(0, place.indexOf(" ")), place.slice(place.indexOf(" ") + 1)];
    const name = kind === "from" ? t(SettingsTable.SOURCES.find(([from]) => from === id)[1]) : this.catalog.groupName(id);
    return this.sectionHtml(id, name, rows.map((row) => this.rowHtml(row)).join(""), { place, away: !rows.some((row) => this.finds(row)) });
  }

  /** A row the search does not find is put away and not taken out: the rows stay the same ones while the words are typed. */
  rowHtml(row) { return new SettingsRow(row, null, this, { away: !this.finds(row) }).html(); }

  /** A group: its name, which stays at the top while its rows go under it, and its rows. */
  sectionHtml(id, name, body, { head = "", away = false, place = id } = {}) {
    return `<section class="setting-group is-${id === "main" || id === "off" || id === "lost" || id === "unplaced" ? id : "plain"}${away ? " is-away" : ""}" role="group" aria-label="${escapeHtml(name)}"`
      + ` data-in-place="${escapeHtml(place)}" data-setting-place="${escapeHtml(place)}" ${this.hooks.group(id)}><p class="setting-group-head">${head || escapeHtml(name)}</p>${body}</section>`;
  }

  /** The switches that are off: their names, or — unfolded — their rows. A name unfolds them and brings its row under the hand. */
  offHtml(rows) {
    const { view } = this, name = t("bvGroupOff");
    const head = `<button type="button" class="setting-fold" data-setting-fold="offs" aria-expanded="${view.offs}">${escapeHtml(name)} <i>${rows.length}</i>${Icon.svg(view.offs ? "up" : "down", 11)}</button>`;
    const one = (row) => `<button type="button" class="${row.advised ? "is-advised" : ""}" data-setting-show="${escapeHtml(row.id)}" title="${escapeHtml(row.advised ? `${row.tip} ${t("bvAdvice", { v: row.words(row.advice) })}` : row.tip)}">`
      + `<bdi>${escapeHtml(row.alias.name)}</bdi></button>`;
    return this.sectionHtml("off", name, view.offs ? rows.map((row) => this.rowHtml(row)).join("") : `<p class="setting-names">${rows.map(one).join("")}</p>`, { head });
  }

  /** What does not get into the launch, or never could: its name, its value and why, and for an advice no setting takes the way to make one. */
  missedHtml(id, word, missed) {
    if (!missed.length) return "";
    const add = id === "unplaced" && this.adds ? this.addHtml() : "";
    const rows = missed.map(({ name, value, why }) => `<div class="setting-row is-missed" ${this.hooks.missed(id)}>${Icon.svg("warn", 14)}<b class="sr-name" title="${escapeHtml(name)}"><bdi>${escapeHtml(name)}</bdi></b>`
      + `<div class="sr-field"><span class="sf-said" title="${escapeHtml(value)}"><bdi>${escapeHtml(value)}</bdi></span></div><span class="sr-note" title="${escapeHtml(why)}">${escapeHtml(why)}</span>${add}</div>`).join("");
    return this.sectionHtml(id, t(word), rows, { head: `${escapeHtml(t(word))} <i>${missed.length}</i>` });
  }

  /** No row at all: nothing is set, or nothing is found — a setting that is not there is made on /params. */
  nothingHtml() {
    const { view } = this;
    if (!view.searched) return `<p class="setting-nothing">${escapeHtml(t("bvNothingSet"))}</p>`;
    return `<p class="setting-nothing" role="status">${IsolatedWords.html("bvNothingFound", { words: view.query.trim() })}${this.adds ? ` ${this.addHtml()}` : ""}</p>`;
  }

  /** The engine has no setting to show: said so, and the one thing to do about it stands at the end of the line. */
  noneHtml(engine) {
    return `<p class="setting-nothing" role="status"><span>${escapeHtml(t("bvNoSettings", { engine }))}</span>${this.adds ? this.addHtml("ui-btn", Icon.svg("add", 13)) : ""}</p>`;
  }

  /** The way to make a setting: on /params. */
  addHtml(look = "setting-press", icon = "") {
    return `<a class="${look}" href="/params" ${this.hooks.add ?? ""} title="${escapeHtml(t("bvAddAliasTip"))}">${icon}${escapeHtml(t("bvAddAlias"))}</a>`;
  }
}
