import { CaravanIcon } from "./caravan-icons.js";
// Where the machines keep the library's files (issue #252). Two faces of one controller answer, so they live together:
//
//   · the block under the places of /models — `MachineShelves`, from GET /api/model-places: every machine that keeps a shelf, its
//     folder, how full its disk is, how many models it holds and what the cells made there;
//   · the word on a model row — `ShelfWords`, from the `alsoOn` the controller puts on each row of /api/models/rows: which machines
//     say they hold this very file, in which folder, and what the copy weighs.
//
// The page never decides what counts as a copy of a file: the controller answers that (`rules::StorePath::lies_in`), and the row of a
// part of a split quant and the rename that follows that path are answered by the same reading. What is said here is only read.
//
// Absence has two shapes and they are drawn apart: an answer that did not come says so in words, and a machine that keeps no shelf is
// simply not in the answer — the controller leaves such a machine out rather than saying it holds nothing, because nothing was asked of it.
import { t } from "./i18n.js";
import { api, escapeHtml, fmtGb, fmtSpace } from "./utils.js";

/** One copy a machine says it holds, as `alsoOn` writes it. */
export class ShelfCopy {
  constructor(said, say = t) {
    this.c = said || {};
    this.say = say;
  }

  /** The machine's name, as the board names it. */
  host() {
    return String(this.c.host || this.c.hostId || "");
  }

  /** A machine can keep several copies, and two machines can share a display name. */
  hostId() {
    return this.c.hostId || this.host();
  }

  /** The folder the copy lies in: the shelf's folder, and the path inside the store the copy is a copy of. */
  folder() {
    return `${String(this.c.dir || "")}/${String(this.c.name || "")}`;
  }

  /** What it weighs, or "" when this shelf names its copies and does not weigh them — which is not a file of no size. */
  size() {
    return Number.isFinite(this.c.bytes) ? fmtGb(this.c.bytes) : "";
  }

  /** Whether the copy holds all the files its store's quant has: the word, or "" when the machine does not say. */
  state() {
    if (this.c.inUse === true) return this.say("mdlShelfInUse");
    if (this.c.complete === false) return this.say("mdlShelfPart");
    if (this.c.complete === true) return this.say("mdlShelfWhole");
    return "";
  }

  /** The shelf this copy lies on, in words the machine page already uses for it. */
  shelfWord() {
    return this.c.shelf === "work" ? this.say("modelDiskWorkLabel") : this.say("mdlPlaceCache");
  }

  /** One line of the tooltip: who, where, how much. */
  line() {
    return [`${this.host()} — ${this.shelfWord()}`, this.folder(), [this.size(), this.state()].filter(Boolean).join(" · ")].filter(Boolean).join("\n");
  }
}

/** The copies the controller named for the rows it sent: `path` → the machines that say they hold it. */
export class ShelfWords {
  constructor(byPath, asked) {
    this.byPath = byPath;
    this.asked = asked;
  }

  /** The words of one answer of /api/models/rows. Rows that did not come ask nothing: no row gets a word, rather than a row drawn as
   *  measured-and-alone. */
  static of(rows) {
    const models = (rows && rows.models) || null;
    const byPath = new Map();
    for (const row of models || []) {
      if (!row || !row.path || !Array.isArray(row.alsoOn)) continue;
      byPath.set(row.path, { copies: row.alsoOn.map((said) => new ShelfCopy(said)), cut: row.alsoCut === true });
    }
    return new ShelfWords(byPath, Boolean(models));
  }

  /** What one row says, or null when the answer said nothing about this file. */
  of(path) {
    return this.byPath.get(path) || null;
  }

  /** The row's chip: the machines that hold a copy, and the doubt when the answer was cut short. Nothing for a file no machine names —
   *  a row of a model that lies only here says nothing, which is what it is. */
  chip(path) {
    return ShelfWords.chipHtml(path, this.of(path));
  }

  /** The same mark on a model row or a repository row, in the words of that page. */
  static chipHtml(id, said, { say = t, hook = "models-shelf-copy", byHost = false } = {}) {
    if (!said) return "";
    const copies = byHost ? [...new Map(said.copies.map((copy) => [copy.hostId(), copy])).values()] : said.copies;
    const named = copies.map((copy) => copy.host()).filter(Boolean);
    const label = named.length > 1 ? `${named[0]} +${named.length - 1}` : (named[0] || "");
    const tip = said.copies.map((copy) => copy.line());
    if (said.cut) tip.push(say("mdlShelfCut"));
    if (!named.length && !said.cut) return "";
    return `<span class="mdl-shelf${named.length ? "" : " mdl-shelf--doubt"}" data-t="${hook}" data-t-id="${escapeHtml(String(id))}"`
      + ` title="${escapeHtml(tip.join("\n\n"))}">${CaravanIcon.html("machines")} ${escapeHtml(label || "?")}</span>`;
  }
}

/** The shelves the machines report: the block under the places of /models. */
export class MachineShelves {
  constructor(places, error) {
    this.places = places;
    this.error = error || "";
  }

  /** Ask the controller. Its answer never wakes a machine: it reads what the machines last reported. */
  static async load() {
    try {
      const res = await api("/api/model-places");
      return new MachineShelves((res && res.places) || [], "");
    } catch (err) {
      return new MachineShelves(null, String((err && err.message) || err));
    }
  }

  /** Nothing was asked. */
  static blank() {
    return new MachineShelves(null, "");
  }

  /** Whether the answer has not come yet: a page that has its own heading for this block keeps the heading back until there is something
   *  under it — a heading over a bare "…" names a block of shelves that has no shelves to show. */
  pending() {
    return this.places === null && !this.error;
  }

  /** The block, in words: a machine's shelves, their folders, and what lies on them. */
  html() {
    // An answer that failed is said before anything else: drawn as an empty block it would read as «the machines were asked and keep nothing».
    if (this.error) return `<p class="muted" data-t="models-places-error">${escapeHtml(this.error)}</p>`;
    if (this.places === null) return `<p class="muted">…</p>`;
    if (!this.places.length) return `<p class="muted" data-t="models-places-none">${escapeHtml(t("mdlPlacesNone"))}</p>`;
    return this.places.map((place) => this.machineHtml(place)).join("");
  }

  machineHtml(place) {
    const shelves = (place.shelves || []).map((shelf) => this.shelfHtml(place, shelf)).join("");
    return `<div class="mdl-machine" data-t="models-machine-places" data-t-id="${escapeHtml(String(place.hostId))}">`
      + `<span class="mdl-machine-name"><span aria-hidden="true">${CaravanIcon.html("machines")}</span> ${escapeHtml(String(place.host || place.hostId))}</span>${shelves}</div>`;
  }

  shelfHtml(place, shelf) {
    const copies = shelf.copies || [];
    const made = shelf.made || [];
    const disk = shelf.disk || {};
    const tip = [
      ...copies.slice(0, 12).map((said) => new ShelfCopy({ ...said, host: place.host || place.hostId }).line()),
      copies.length > 12 ? t("mdlShelfMore", { n: String(copies.length - 12) }) : "",
      shelf.copiesMore === true ? t("mdlShelfCut") : "",
    ].filter(Boolean).join("\n\n");
    const figures = [];
    if (Number.isFinite(shelf.modelsBytes)) figures.push(fmtGb(shelf.modelsBytes));
    if (Number.isFinite(disk.freeBytes) && Number.isFinite(disk.totalBytes)) {
      figures.push(t("storeFree", { free: fmtSpace(disk.freeBytes), total: fmtSpace(disk.totalBytes) }));
    }
    return `<div class="mdl-shelf-row"${tip ? ` title="${escapeHtml(tip)}"` : ""}>`
      + `<code class="mdl-shelf-path" dir="ltr">${escapeHtml(String(shelf.dir || ""))}</code>`
      + `<span class="mdl-shelf-name">${escapeHtml(shelf.word === "work" ? t("modelDiskWorkLabel") : t("mdlPlaceCache"))}</span>`
      + `<span class="c">${escapeHtml(figures.join(" · "))}</span>`
      + `${this.madeHtml(shelf, made)}</div>`;
  }

  /** What the cells made on this shelf — and nothing when they made nothing: «made by assemblies 0.00 GB» on a shelf that has no packs is a
   *  figure that asks to be noticed. The shelf's own figure is used when it says one: a list of folders cut short sums to less than the shelf
   *  holds, and the smaller sum would name a smaller disk eater than there is. The "+" is the machine's word that its folders are not all. */
  madeHtml(shelf, made) {
    const sum = Number.isFinite(shelf.madeBytes) ? shelf.madeBytes : made.reduce((a, row) => a + (row.bytes || 0), 0);
    if (!made.length && !(sum > 0)) return "";
    return `<span class="mdl-shelf-made">${escapeHtml(t("mdlShelfMade", { size: fmtGb(sum) }))}${shelf.madeMore === true ? " +" : ""}</span>`;
  }
}
