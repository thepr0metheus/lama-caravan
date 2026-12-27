// «Parts of the assembly» under the places of the step «Place» (issue #753): what the model is made of, a row a part — what it is, its file, its size, where the
// file lies, where the part lies in memory and whether it moves apart from the build. A few parts stand open; many are folded into one line that names the
// largest of them and the sum.
//
// The rows are part-places.js PartRows, and what a press or a drag of one does is machine-plan.js MachineDrag's. Nothing is counted here but sums of sizes that
// were said: a size nobody knows is a dash in its row, and then there is no sum.
import { CaravanIcon } from "./caravan-icons.js";
import { Counting, Listing } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { MachineSize } from "./machine-size.js";
import { PartPlace, PartRows } from "./part-places.js";
import { Button } from "./ui-parts.js";
import { escapeHtml } from "./utils.js";

export class PlaceParts {
  /** As many parts and more are folded. */
  static MANY = 5;
  /** How many of them the folded line names. */
  static NAMED = 3;
  /** A section smaller than this reads as 0,0 in the sum: it stands behind «N more». */
  static SMALL = 0.05 * 2 ** 30;

  /** What each file field of an engine holds. A field with no word here is named as the config names it. */
  static WORDS = { MODEL_FILE: "partModel", MMPROJ_FILE: "partProjector", SPEC_DRAFT_MODEL_FILE: "partDraft", STRATA_ENGRAM_FILE: "partEngram", STRATA_META_FILE: "partMeta" };

  /** @param rows the parts, null where nobody can name them, and then @param why says it, a key; @param asked what the controller said of where they lie:
   *  "said", "asking", "failed", "" while nobody asks it; @param config the build's own, whose field a rule read; @param memory whether to say where a part
   *  lies in memory; @param moves whether a part may be moved here at all; @param train whether it is taken off the train, as a new build's is: then the
   *  caravan's advice has no press here; @param planned the part a plan moves, {kind, goes}; @param note what is counted in none of them; @param gone whether the library lacks the build's file; @param unfolded what the
   *  person opened or folded, {parts, small}; @param key the build's own key */
  constructor({ rows, why = "", asked = "", config = {}, memory = false, moves = false, train = false, planned = null, note = "", gone = false, unfolded = {}, key = "" }) {
    Object.assign(this, { rows, why, asked, config, memory, moves, train, planned, note, gone, unfolded, key });
  }

  get open() { return this.unfolded.parts ?? this.rows.length < PlaceParts.MANY; }

  /** A pack is one file of many sections: its table names no file and no place of a section, for nobody says one. */
  get pack() { return this.rows.every((row) => row.file?.kind === "section"); }

  html() {
    const { rows } = this, state = !rows ? "unknown" : !rows.length ? "none" : this.open ? "open" : "folded";
    const press = rows?.length ? new Button({ kind: "quiet", text: t(this.open ? "placeStepPartsHide" : "placeStepPartsShow"), label: `${t(this.open ? "placeStepPartsHide" : "placeStepPartsShow")}: ${t("partsTitle")}`,
      attrs: `aria-expanded="${this.open}" data-place-fold="parts" data-machine-own data-t="machine-build-place-parts-fold"` }).html() : "";
    return `<section class="stage-part place-parts" data-t="machine-build-part" data-t-id="parts" data-t-state="${state}"><div class="place-title"><b>${escapeHtml(t("partsTitle"))}</b>`
      + `<span class="place-parts-line" data-t="machine-build-place-parts-line">${escapeHtml(this.line())}</span>${press}</div>${state === "open" ? this.tableHtml() : ""}</section>`;
  }

  // ── the line ─────────────────────────────────────────────────────────────────────────────────────────

  line() {
    const { rows, note } = this;
    if (!rows) return t(this.why);
    if (!rows.length) return t("partsNone");
    const asked = { asking: "partsPlanAsking", failed: "partsPlanFailed" }[this.asked], said = asked && this.moves ? t(asked) : "";
    return [...(this.open ? [] : this.largest()), this.sum(), note, said].filter(Boolean).join(" · ");
  }

  sum() {
    const { rows } = this, total = PartRows.total(rows), unsized = rows.filter((row) => row.bytes === null);
    if (total !== null) return rows.length > 1 ? t("partsTotal", { size: MachineSize.compact(total / 2 ** 30) }) : "";
    return this.open ? "" : t("placeStepPartsUnsized", { parts: Listing.of(lang).written(unsized.map((row) => this.nameOf(row))) });
  }

  /** The largest parts with their sizes, and how many more there are. The unit stands once, after the last figure. */
  largest() {
    const sized = this.rows.filter((row) => row.bytes !== null).sort((a, b) => b.bytes - a.bytes), named = sized.slice(0, PlaceParts.NAMED).filter((row) => row.bytes >= PlaceParts.SMALL);
    const rest = this.rows.filter((row) => row.bytes !== null && !named.includes(row)), left = rest.reduce((sum, row) => sum + row.bytes, 0);
    const gib = (bytes) => MachineSize.figure(bytes / 2 ** 30), size = (bytes) => t("trainGib", { n: gib(bytes) }), counted = left >= PlaceParts.SMALL;
    const words = named.map((row, i) => `${this.nameOf(row)} ${i === named.length - 1 && !counted ? size(row.bytes) : gib(row.bytes)}`);
    return rest.length ? [...words, [t(this.pack ? "placeStepMoreSections" : "placeStepMoreParts", { n: rest.length }), counted ? size(left) : ""].filter(Boolean).join(" ")] : words;
  }

  /** What a part is: a section of a pack, a part of a split file, what its field holds, or the name the controller gives it. */
  nameOf(row) {
    const { file } = row;
    if (!file || row.kind !== "file") return row.words;
    if (file.kind === "section") return file.section;
    const key = PlaceParts.WORDS[file.field], words = key ? t(key) : file.field;
    return file.kind === "split" ? t("partSplit", { i: file.index, n: file.count }) : words;
  }

  // ── the table ────────────────────────────────────────────────────────────────────────────────────────

  /** The columns of the table: the class of its cells, its head, and what a row says there. */
  get columns() {
    const lies = ["where", "partsHeadWhere", (row) => this.whereHtml(row)], size = ["size", "partsHeadSize", (row) => (row.bytes === null ? "—" : escapeHtml(MachineSize.file(row.bytes)))];
    if (this.pack) return [["name", "placeStepColSection", (row) => this.nameHtml(row)], size, lies];
    return [["name", "partsHeadPart", (row) => this.nameHtml(row)], ["file", "placeStepColFile", (row) => this.fileHtml(row)], size, lies,
      ...(this.memory && this.rows.some((row) => row.part?.now) ? [["memory", "partsHeadMemory", (row) => this.memoryHtml(row)]] : []),
      ...(this.moves && this.asked === "said" ? [["move", "placeStepColMove", (row) => this.moveHtml(row)]] : [])];
  }

  tableHtml() {
    const { columns, rows } = this, small = this.pack ? rows.filter((row) => row.bytes !== null && row.bytes < PlaceParts.SMALL) : [];
    const shown = small.length > 1 && !this.unfolded.small ? rows.filter((row) => !small.includes(row)) : rows;
    const cell = (role, id, inner) => `<span role="${role}" class="is-${id}">${inner}</span>`;
    const head = `<div role="row" class="place-part is-head">${columns.map(([id, key]) => cell("columnheader", id, escapeHtml(t(key)))).join("")}</div>`;
    const more = small.length > 1 ? new Button({ kind: "quiet", text: t(this.unfolded.small ? "placeStepPartsHide" : "placeStepSmallSections", { n: small.length, size: t("trainGib", { n: Counting.of(lang).figure(0.05) }) }),
      attrs: `aria-expanded="${!!this.unfolded.small}" data-place-fold="small" data-machine-own data-t="machine-build-place-parts-small"` }).html() : "";
    return `<div class="place-parts-table${this.pack ? " is-pack" : ""}" style="--rest:${columns.length - 2}" role="table" aria-label="${escapeHtml(t("partsTitle"))}" data-t="machine-build-place-partlist">${head}`
      + `${shown.map((row) => `<div role="row" class="place-part${this.planned?.kind === row.part?.kind && this.planned ? " is-planned" : ""}" data-t="machine-build-place-part" data-t-id="${escapeHtml(row.key)}" data-t-state="${escapeHtml(row.where.state)}">`
        + `${columns.map(([id, , said]) => cell("cell", id, said(row))).join("")}</div>`).join("")}</div>${more}`;
  }

  /** A name may be longer than its column: whole in the hover. */
  nameHtml(row) {
    const name = escapeHtml(this.nameOf(row));
    return `<span title="${name}">${name}</span>`;
  }

  fileHtml(row) {
    const name = row.small || PartRows.name(row.path);
    return `<bdi${row.path ? ` title="${escapeHtml(row.path)}"` : ""}>${escapeHtml(name || "—")}</bdi>`;
  }

  /** Where its file lies: on a shelf of the machine, in the library, outside both; no file there at all; or nobody said. */
  whereHtml(row) {
    const { state } = row.where;
    if (this.gone && row.bytes === null) return `<span class="is-bad">${escapeHtml(t("placeStepPartNoFile"))}</span>`;
    if (state === "shelves") return escapeHtml(row.where.shelves.map((shelf) => PartPlace.shelf(shelf)).join(" + "));
    return escapeHtml(t({ library: "partWhereLibrary", outside: "partWhereOutside" }[state] || "partWhereUnknown"));
  }

  /** A place of a part as the rows over it are named. */
  static placed({ place, card }, shelves = []) { return place === "ram" ? "RAM" : PartPlace.words(place, card, shelves); }

  memoryHtml(row) {
    const now = row.part?.now;
    if (!now) return `<span class="is-unknown">${escapeHtml(t("placeStepPartUnsaid"))}</span>`;
    const by = row.nowWords(this.config).by;
    return `${escapeHtml(PlaceParts.placed(now, row.shelves))}${now.by === "rule" ? ` <small title="${escapeHtml(by)}">${escapeHtml(t("partByRule"))}</small>` : ""}`;
  }

  /** How the part moves apart from the build: where the plan takes it, what the caravan advises, with its press, the grip it is dragged by; or that it goes with
   *  the build, and why. A grip that is dragged is no press of the stage's own (machine-plan.js MachineDrag.OWN). */
  moveHtml(row) {
    const id = escapeHtml(row.key), key = escapeHtml(this.key), { part } = row, kind = !part ? "" : escapeHtml(this.train ? `train:${part.aliasId || part.kind}` : part.kind);
    if (this.planned && this.planned.kind === row.part?.kind) return `<b data-t="machine-build-place-part-planned" data-t-id="${id}">→ ${escapeHtml(this.planned.goes)}</b>`;
    const advice = this.train ? null : row.advice();
    if (advice?.press) {
      const said = row.part.recommend, words = { ram: "placeStepPartRam", card: "placeStepPartCard" }[said.place] || "placeStepPartDisk";
      return `<span title="${escapeHtml([advice.why, advice.title].filter(Boolean).join("\n"))}">${CaravanIcon.html("recommend")} ${escapeHtml(t(words, { part: "", place: `GPU ${said.card}` }).trim())}</span> `
        + new Button({ text: t("partLay"), title: t("partLayHint"), attrs: `data-part-lay="${key}" data-part-kind="${kind}" data-part-place="${escapeHtml(advice.press)}" data-machine-own data-t="machine-build-place-part-lay" data-t-id="${id}"` }).html();
    }
    if (row.movable) {
      return `<span class="place-part-grip" data-machine-part="${key}" data-machine-part-kind="${kind}" title="${escapeHtml(t("partGripHint"))}" data-t="machine-build-place-part-grip" data-t-id="${id}">`
        + `${CaravanIcon.html("grip")} ${escapeHtml(t("placeStepPartGrip"))}</span>`;
    }
    const why = part ? part.stillWords() : t("partMovesWithAssembly");
    return `<span class="is-unknown" title="${escapeHtml(why)}" data-t="machine-build-place-part-lock" data-t-id="${id}">${escapeHtml(t("partMovesWithAssemblyShort"))}</span>`;
  }
}
