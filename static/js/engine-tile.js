// One engine among the engine IDs a build can run by, as a tile with all its IDs in it (issue #748, the owner's «2 · Движок и его версии» of
// 2026-12-22): its mark and its name, at the right what it does, and under them a button an ID — the number, the version, «✓» and the day of one
// that started with the model — with its star beside it. The words that said the same on every card before («not marked», «may be picked and
// tried») are gone from the page: a button is called by all of it, so the hover and a screen reader still say whether an ID is marked.
//
// Two pages draw it: the build window (build-id-grid.js), where a press picks the ID (BuildTile), and a saved build's settings (settings-id-grid.js),
// where it tries one (SettingsTile). What an ID's button does, why it is shut and what else stands on it is the page's, a method each; how a tile
// is laid and how its words are put together is EngineTile's, once. The grid (engine-id-grid.js) decides which IDs stand in it and in what order.
// Both kinds stand in the module of the class they extend: the page's modules import one another in a ring, and a class that extends one of a module
// of the ring that has not run yet stops the page (scripts/test_js_boot.py).
import { BuildIdGrid } from "./build-id-grid.js";
import { EngineGroups } from "./engine-groups.js";
import { EngineIdGrid } from "./engine-id-grid.js";
import { EngineNote } from "./engine-note.js";
import { HostWords } from "./host-words.js";
import { lang, t } from "./i18n.js";
import { LaunchEngineVerdict } from "./launch-engine-verdict.js";
import { ModelFits } from "./model-fits.js";
import { SettingsIdGrid } from "./settings-id-grid.js";
import { escapeHtml } from "./utils.js";

export class EngineTile {
  /** `tile` is one engine of the grid (EngineIdGrid.html): `{ runner, name, mark, cards, shown }`, all its IDs and the ones its filter shows. `at` is
   *  what the page knows round it: the `grid`, its machine `host`, the engines' `catalog` its type is read from, the rows its note is read from
   *  (`notes`, else the catalog's), the model its stars mark (`model`, "" for none), whether the person may set marks (`editable`), and whether the
   *  marks were read (`marked`). */
  constructor(tile, at) {
    Object.assign(this, tile, at);
    this.known = EngineNote.rowOf(this.catalog, this.runner);
  }

  /** What the engine does, in the words of the jobs; "" for one that says none. */
  get kind() { return EngineGroups.jobsSaid(this.known); }

  /** What is said of the engine: the owner's note, or its own description (issue #52: read where the pointer is on the engine). */
  get note() { return EngineNote.of(EngineNote.rowOf(this.notes, this.runner) || this.known, t, lang); }

  // ── what a page says of its own ──

  /** Whether the owner blocked the engine for this model: all its IDs are shut by that alone. */
  get blocked() { return false; }

  /** Whether the engine picks its model itself and takes no file of the library. */
  get ownModel() { return false; }

  /** Why ID `card` cannot be taken; "" for one that can. A reason that is not the engine's — nobody read which are blocked — is `shut`'s. */
  why() { return ""; }

  /** Why the button of ID `card` is shut, in one of all the ways it can be. */
  shut(card) { return this.blocked ? t("engineTileBlocked") : this.why(card); }

  /** The button's hooks and the state it is in; the classes that say it to an eye; what stands after the version; the words for that. */
  attrs() { return ""; }
  looks() { return []; }
  tailHtml() { return ""; }
  adds() { return []; }

  /** What stands over the IDs beside the type: the build window's «⋯». `whys`: why its IDs cannot be taken, whole. */
  menuHtml() { return ""; }

  // ── the tile ──

  /** Why its IDs cannot be taken: the one reason of them all is the engine's, and stands alone; else each names its ID. */
  whys() {
    const said = this.cards.map((card) => this.why(card));
    return new Set(said).size === 1 ? said.slice(0, 1).filter(Boolean) : this.cards.map((card, at) => said[at] && `${card.key}: ${said[at]}`).filter(Boolean);
  }

  /** How ID `card` did with the model: started with it, on such a day, marked by a person, or not marked — as the row of facts says it (EngineStage). */
  static fitWords(fit) {
    const day = fit?.source === "auto" && fit.at !== null ? ModelFits.day(lang)(fit.at) : "";
    return day ? t("engineFactRan", { day }) : t(!fit ? "fitNone" : fit.source === "auto" ? "fitAuto" : "fitManual");
  }

  /** What the button of ID `card` is called: everything an eye reads off the tile, its frame and its signs, in words. A mark not read, or of a
   *  model that is kept none, is not «not marked». */
  called(card) {
    return [EngineIdGrid.said(card, t), this.kind, this.marked && this.model ? EngineTile.fitWords(card.fit) : "",
            EngineIdGrid.missing(card, this.host) ? t("engineIdsMissingOn", { machines: HostWords.nameOf(this.host) }) : "",
            ...this.adds(card), this.shut(card), this.ownModel ? t("machineBuildOwnWeights") : ""].filter(Boolean).join(" · ");
  }

  /** An ID: its button and its star, in the node the search hides. The number and the version read left to right in every language; the day of a run is a
   *  run of its own, read the way its language writes it: in Arabic, among them, its figures ran together, «2112/» (#772). */
  versionHtml(card) {
    const called = this.called(card), ran = card.fit?.source === "auto";
    const cls = ["engine-version", card.fit && "is-fit", EngineIdGrid.missing(card, this.host) && "is-off", ...this.looks(card)].filter(Boolean).join(" ");
    const day = ran && card.fit.at !== null ? ` <bdi>${escapeHtml(ModelFits.day(lang)(card.fit.at))}</bdi>` : "";
    return `<span class="engine-version-box"${this.grid.wordsAttr(card)}><button type="button" class="${cls}" ${this.attrs(card)} aria-label="${escapeHtml(called)}"`
      + ` title="${escapeHtml(EngineNote.join(called, this.note))}">${EngineIdGrid.labelHtml(card)} <bdi dir="ltr" class="engine-version-of">${escapeHtml(card.version || t("engineIdsNoVersion"))}</bdi>`
      + `${ran ? ` <span class="engine-version-ran">${ModelFits.signHtml("auto")}${day}</span>` : ""}${this.tailHtml(card)}</button>${EngineIdGrid.starHtml(this.model, card, { editable: this.editable, words: t })}</span>`;
  }

  /** What stands at the right of the name: that the engine is blocked, why its IDs cannot be taken — either is read whole or to its second line,
   *  under the name where it does not fit beside it —, that it picks its model itself, or what it does, which is not there when it does not fit. */
  saidHtml(whys) {
    const [tone, words] = this.blocked ? ["blocked", t("engineTileBlocked")] : whys.length ? ["why", whys.join(" ")] : this.ownModel ? ["own", t("engineTileOwnModel")] : ["kind", this.kind];
    return words ? `<span class="engine-tile-said is-${tone}" data-t="engine-tile-said" data-t-id="${escapeHtml(this.runner)}" data-t-state="${tone}">${escapeHtml(words)}</span>` : "";
  }

  html() {
    const whys = this.whys(), refused = this.cards.every((card) => this.why(card)), state = this.blocked ? "blocked" : refused ? "refused" : "open";
    const cls = ["engine-tile", this.shown.some((card) => card.fit) && "is-fit", this.blocked && "is-blocked", (this.blocked || whys.length) && "is-why"].filter(Boolean).join(" ");
    const id = escapeHtml(this.runner);
    return `<div class="${cls}" role="group" aria-label="${escapeHtml(this.name)}" data-t="engine-tile" data-t-id="${id}" data-t-state="${state}">`
      + `<div class="engine-tile-head"${this.kind ? ` title="${escapeHtml(`${this.name} · ${this.kind}`)}"` : ""}><span class="engine-tile-name" data-t="engine-tile-name" data-t-id="${id}">`
      + `${this.mark ? `<span class="engine-tile-mark" aria-hidden="true">${this.mark}</span> ` : ""}<b>${escapeHtml(this.name)}</b></span>${this.saidHtml(whys)}</div>${this.menuHtml(whys)}`
      + `<div class="engine-tile-versions">${this.shown.map((card) => this.versionHtml(card)).join("")}</div></div>`;
  }
}

/** An engine of the build window: a press on an ID picks it, or carries it to the path; one that cannot be picked is shut, says why, and is not
 *  taken into the hand (MachineBuild `down`). */
export class BuildTile extends EngineTile {
  get blocked() { return this.cards.some((card) => card.unwanted); }

  get ownModel() { return this.cards.some((card) => card.ownModel); }

  why(card) { return card.refusal; }

  /** Nobody read which engines are blocked: every button is shut by that, and the line over the search says it once for them all. */
  shut(card) { return super.shut(card) || LaunchEngineVerdict.unread(this.builder); }

  picked(card) { return this.builder.picked.engine === card.key; }

  looks(card) { return ["is-engine", this.picked(card) && "is-on"]; }

  attrs(card) {
    const on = this.picked(card), key = escapeHtml(card.key);
    return `data-build-card="engine" data-build-key="${key}" data-t="machine-build-card" data-t-id="engine:${key}" data-t-state="${this.builder.constructor.cardState(card, on)}"`
      + ` aria-pressed="${on}"${card.ok ? "" : ' aria-disabled="true"'}`;
  }

  /** Its «⋯» (issue #748; the engine's own small window until then): the engine's parameters on /params, and the owner's block. */
  menuHtml(whys) {
    return BuildIdGrid.menuHtml(this.builder, this.cards[0], { hook: "engine-tile-menu", name: this.name, note: whys.join("\n"), items: [BuildIdGrid.paramsItem(this.runner)] });
  }
}

/** An engine of the picker: a press on an ID tries it, on the one the build is on closes the picker (CellSettings.pickId). Each ID says how many
 *  aliases have a command on it, the build's own that it is on it now, the one tried that it is a trial. An ID the build cannot be put on is shut,
 *  its reason whole on the tile: there is no menu here to read it in. */
export class SettingsTile extends EngineTile {
  get ownModel() { return this.cards.some((card) => SettingsIdGrid.offer(card.row).ownModel); }

  why(card) { return SettingsIdGrid.offer(card.row).why; }

  current(card) { return card.key === this.reading.number; }

  tried(card) { return card.key === this.trial; }

  /** What stands on an ID beside its number and version: the build is on it, or it is the one tried. */
  state(card) { return this.current(card) ? t("bvIdNow") : this.tried(card) ? t("bvIdTrial") : ""; }

  aliases(card) { return this.reading.catalog.aliases.filter((alias) => alias.commands?.[card.key]).length; }

  looks(card) { return [this.current(card) && "is-on", this.tried(card) && "is-trial"]; }

  attrs(card) {
    const why = this.why(card), on = this.current(card), key = escapeHtml(card.key);
    return `data-cell-settings-pick="${key}" data-t="${this.hook}" data-t-id="${escapeHtml(`${this.build}:${card.key}`)}" data-t-state="${on ? "current" : why ? "refused" : "offered"}"`
      + ` aria-pressed="${on}"${why ? " disabled" : ""}`;
  }

  tailHtml(card) {
    const state = this.state(card);
    return ` <span class="engine-version-count">${this.aliases(card)}</span>${state ? ` <small>${escapeHtml(state)}</small>` : ""}`;
  }

  adds(card) { return [t("bvIdAliases", { n: this.aliases(card) }), this.state(card)]; }
}
