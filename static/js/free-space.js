// What may go from the models' disk (#768): its files as models, and which assemblies need them. No screen here: the window (free-space-window.js) and the row «Models' disk»
// (disk-share.js) draw what this says, so a file is counted once and in one place, and the groups add up to the files.
//
// A model is what a person looks for: a name and an author, whatever variants and files of it are here. Its files that an assembly needs and its files that none needs are two
// different answers, so one model may stand in two groups — «a build, but of another variant» is exactly that.
import { LibraryPath } from "./library-path.js";

/** The files of one model that stand alike with the assemblies. `group` — which of FreeSpace.GROUPS; `key` — what its line of the list is called by. */
class DiskModel {
  constructor(group, place, rows) {
    Object.assign(this, { group, place, name: place.name, author: place.author, key: `${group === "needed" ? "needed:" : ""}${place.key}`, rows });
    this.variants = [...new Set(rows.map((row) => FreeSpace.place(row).variant).filter(Boolean))].sort();
    this.files = rows.map((row) => ({ path: row.path, label: FreeSpace.place(row).label, bytes: row.sizeBytes })).sort((a, b) => b.bytes - a.bytes);
    this.bytes = FreeSpace.sum(rows);
    // A model of which one file came today is not an old one: its age is its newest file's.
    this.ageDays = Math.max(0, Math.min(...rows.map((row) => Number(row.ageDays) || 0)));
    this.owners = [...new Set(rows.flatMap((row) => row.referencedBy || []))];
  }

  /** The model as those of its files alone that `ticks` has; null where it has none. */
  ticked(ticks) { const rows = this.rows.filter((row) => ticks.has(row)); return rows.length ? new DiskModel(this.group, this.place, rows) : null; }

  /** Whether the model answers to what a person looks for. */
  answers(words) { return `${this.name} ${this.author} ${this.variants.join(" ")}`.toLowerCase().includes(words); }
}

/** What a person ticked: files, each as it was at the press. A line of the list is a model, and what lies in it moves while the list stands open — a variant is downloaded, a folder
 *  grows —, so a tick is of the files: one that came later was never ticked, and one that is another by now is ticked no more. */
export class FreeTicks {
  constructor() { this.sizes = new Map(); }   // the path of a ticked file → its size then

  has({ path, sizeBytes }) { return this.sizes.has(path) && this.sizes.get(path) === sizeBytes; }

  /** The box over `models` was pressed: every file they have now is ticked, or none. */
  press(models, on) { for (const { path, sizeBytes } of models.flatMap((one) => one.rows)) if (on) this.sizes.set(path, sizeBytes); else this.sizes.delete(path); }

  /** How that box stands: "all" of their files, "some" or "none". */
  over(models) {
    const rows = models.flatMap((one) => one.rows), on = rows.filter((row) => this.has(row)).length;
    return !on ? "none" : on === rows.length ? "all" : "some";
  }

  /** The list was read again. A tick that holds no more goes for good: it would come back by itself with a file deleted and downloaded anew. */
  keep(space) {
    const still = new Set(space.spare(this).flatMap((one) => one.rows.map((row) => row.path)));
    for (const path of this.sizes.keys()) if (!still.has(path)) this.sizes.delete(path);
  }
}

export class FreeSpace {
  /** The groups in the order they are read: no assembly at all; an assembly, but of other files of the model; needed, so it stays. */
  static GROUPS = ["free", "other", "needed"];
  static SORTS = { big: (a, b) => b.bytes - a.bytes, old: (a, b) => b.ageDays - a.ageDays };

  /** `rows`: the files and the model folders of the disk, as GET /api/models/unused says them. */
  constructor(rows) {
    this.rows = rows;
    const places = new Map();
    for (const row of rows) {
      const place = FreeSpace.place(row);
      if (!places.has(place.key)) places.set(place.key, { ...place, needed: [], spare: [] });
      // Only a file the controller says no assembly needs may go: one it cannot tell of stays.
      places.get(place.key)[row.referenced === false ? "spare" : "needed"].push(row);
    }
    this.models = [...places.values()].flatMap((place) => [
      place.spare.length && new DiskModel(place.needed.length ? "other" : "free", place, place.spare),
      place.needed.length && new DiskModel("needed", place, place.needed),
    ].filter(Boolean));
  }

  /** Whose a path of the library is: <model>/<author>/<variant>/<file>, and a model that is a folder has no file after it. What a shorter path does not say is "". */
  static place(row) {
    const { parts } = new LibraryPath(row.path), folder = row.kind ? parts : parts.slice(0, -1), [name = "", author = "", variant = ""] = folder;
    const label = parts.slice(Math.min(2, parts.length - 1)).join("/");
    return { name: name || parts.at(-1) || row.path, author, variant, label: label || row.path, key: `${name || row.path}/${author}` };
  }

  static sum(rows) { return rows.reduce((bytes, row) => bytes + (Number(row.sizeBytes) || 0), 0); }

  /** How much the files of a group take, or of those the assemblies need and of those they do not. */
  bytes(...groups) { return this.models.filter((one) => groups.includes(one.group)).reduce((sum, one) => sum + one.bytes, 0); }

  /** The models of a group that answer to `find`, in the order `sort`; two alike stand by their names. */
  list(group, { find = "", sort = "big" } = {}) {
    const words = find.trim().toLowerCase();
    return this.models.filter((one) => one.group === group && (!words || one.answers(words))).sort((a, b) => FreeSpace.SORTS[sort](a, b) || a.name.localeCompare(b.name));
  }

  /** What of `ticks` may go: the models, each as its ticked files alone, the biggest first. A file an assembly has come to need since it was ticked is not among them. */
  spare(ticks) { return this.models.map((one) => (one.group === "needed" ? null : one.ticked(ticks))).filter(Boolean).sort(FreeSpace.SORTS.big); }
}

/** Who needs a model's files, by what the board's picture says of the assemblies. */
export class DiskOwners {
  /** The controller's own launch settings among the owners: no assembly, and no machine. */
  static OWN = "legacy";

  /** `nodes`: the machines of GET /api/topology; `space`: what lies on the disk. */
  constructor(nodes, space) {
    this.hosts = new Map(nodes.map((node) => [node.id, node.name || node.id]));
    this.runs = new Map(nodes.flatMap((node) => (node.servers || []).map((one) => [one.cellId, String(one.modelPath || "")])));
    this.places = [...new Map(space.rows.map((row) => { const place = FreeSpace.place(row); return [place.key, place]; })).values()].filter((place) => place.author);
  }

  /** The model an assembly runs, among those of the disk; null where its path names none of them. A path is the library's own, or its place on the machine's disk. */
  runsOf(cell) {
    const path = `/${this.runs.get(cell) || ""}/`;
    return this.places.find((place) => path.includes(`/${place.name}/${place.author}/`)) || null;
  }

  /** What to say of the files of `model`: how many assemblies need them and on which machines; which other models' assemblies — a draft or a projector is read by a model
   *  that is not its own —; and whether the controller's own settings do. */
  of(model) {
    const cells = model.owners.filter((one) => one !== DiskOwners.OWN).map((one) => { const at = one.lastIndexOf(":"); return { host: one.slice(0, at), cell: one.slice(at + 1) }; });
    const mine = [], others = new Set();
    for (const one of cells) {
      const runs = this.runsOf(one.cell);
      if (runs && !(runs.name === model.name && runs.author === model.author)) others.add(runs.name); else mine.push(one);
    }
    return { builds: mine.length, hosts: [...new Set(mine.map(({ host }) => this.hosts.get(host) || host))], models: [...others].sort(), own: model.owners.includes(DiskOwners.OWN) };
  }
}
