import { CaravanIcon } from "./caravan-icons.js";
// What the /hf page knows about repositories, and which of them it shows.
//
// HfRepoFacts is one repository: the search record, its file list, what of it
// is on disk, its benchmarks — and every fact derived from those (size, format,
// capabilities, scores), computed here and nowhere else. HfCatalog holds the
// search results and the favorites, the filters and the order, and answers
// "what does this tab show".
//
// No DOM here: the page renders what these classes answer, and the snapshot in
// scripts/test_js_hf_catalog.py pins the answers.
import { HfCopies } from "./hf-copies.js";
import { HfFormat } from "./hf-format.js";
import { hfT } from "./hf-text.js";

//: The number before "B" in a repository name, as a whole token: 27B, 0.6B.
const PARAMS_RE = /(?:^|[-_])(\d+(?:\.\d+)?)[Bb](?:[-_]|$)/;
//: File kinds in the order a file list shows them. What a file IS the server's rule says (`ModelListing::gguf_kind`, issue #169); these are
// the words it answers with, and a word the page does not know yet goes last, as a companion of the model it belongs to.
const KIND_ORDER = { model: 0, mmproj: 1, mtp: 2, vocab: 3, tokenizer: 4, vocoder: 5, engram: 6 };

// The size buckets of the filter. The ids are the values the page filters on
// and the test hooks name (docs/testability.md), never the labels. Each bucket
// runs up to the next one's start: a 9.5B model is in "≤9B", not in neither.
export const SIZE_BUCKETS = [
  { id: "all", label: () => hfT("sizeAll") },
  { id: "0-9", lo: 0, below: 10, label: () => "≤9B" },
  { id: "10-19", lo: 10, below: 20, label: () => "10–19B" },
  { id: "20-29", lo: 20, below: 30, label: () => "20–29B" },
  { id: "30-39", lo: 30, below: 40, label: () => "30–39B" },
  { id: "40-74", lo: 40, below: 75, label: () => "40–74B" },
  { id: "75+", lo: 75, below: Infinity, label: () => "75B+" },
];

// Capabilities in the order their chips stand. The tag is the name the API and
// the hooks use; the title says what it means in the page's language.
export const CAPABILITIES = [
  { id: "it", icon: CaravanIcon.html("instruct"), title: () => hfT("capTitleIt") },
  { id: "vision", icon: CaravanIcon.html("vision"), title: () => hfT("capTitleVision") },
  { id: "audio", icon: CaravanIcon.html("audio"), title: () => hfT("capTitleAudio") },
  { id: "mmproj", icon: CaravanIcon.html("projector"), title: () => hfT("capTitleMmproj") },
  { id: "mtp", icon: CaravanIcon.html("mtp"), title: () => hfT("capTitleMtp") },
  { id: "uncensored", icon: CaravanIcon.html("uncensored"), title: () => hfT("capTitleUncensored") },
];

export const SORT_KEYS = [
  { id: "downloads", label: () => hfT("sortDownloads") },
  { id: "likes", label: () => hfT("sortLikes") },
  { id: "params", label: () => hfT("sortSize") },
  { id: "date", label: () => hfT("colDate") },
  { id: "aa", label: () => hfT("sortAa") },
  { id: "olb", label: () => hfT("sortOlb") },
];

// One folder of a repository /hf downloads whole, as the answer of /api/hf/files names it (issue #441): a row of a package's table of
// models that lists the repository (#437) — the folder its runner reads, which the server names, with its files, or why the repository
// is no whole model by the table's rule — or the repository's safetensors checkpoint, whose folder the download makes of its format.
// A class, not the answer's object read where it is drawn: what a row is called and which row a button means is said once, here, and
// the card, the click and the question before the download read it from here.
export class HfCheckpoint {
  // The rows of an answer in the order the card draws them: the key `table`, then the safetensors checkpoint. No answer, no rows.
  static of(meta) {
    if (!meta) return [];
    const table = (meta.table || []).map((row) => new HfCheckpoint("table", row));
    return meta.safetensors ? [...table, new HfCheckpoint("safetensors", meta.safetensors)] : table;
  }

  constructor(kind, row) {
    this.kind = kind;
    this.row = row;
  }

  // Why the repository is no whole model by its table's rule; "" for a whole one.
  get error() {
    return String(this.row.error || "");
  }

  get files() {
    return Array.isArray(this.row.files) ? this.row.files : [];
  }

  get totalSize() {
    return Number(this.row.totalSize) || 0;
  }

  // Whether the row downloads: a whole model, with its files.
  get whole() {
    return !this.error && this.files.length > 0;
  }

  // The folder the server names for a table's row; "" for a safetensors checkpoint, whose folder its format makes.
  get folder() {
    return String(this.row.folder || "");
  }

  // The format the answer names, or "": a table that lists files names none (the Qwen4 builds, #529), and then no badge says one.
  get format() {
    return this.row.format ? String(this.row.format) : "";
  }

  // What the row and the question before its download call it: its format, or the word of its runner's field where the answer names none.
  get name() {
    return this.format || String(this.row.word || "");
  }

  // Whether this is the row a button names: by its kind, and a table's row by its folder too.
  is(kind, folder) {
    return this.kind === kind && (kind !== "table" || this.folder === folder);
  }
}

export class HfRepoFacts {
  constructor(id) {
    this.id = id;
    this.record = { id };
    // null until the file list arrives: "no files" and "not loaded" are
    // different answers, and the capability filter must tell them apart.
    this.files = null;
    this.meta = null;
    this.filesError = "";
    this.localNames = null;
    this.localFiles = {};
    this.libraryFiles = {};
    this.checkpointFolders = [];
    this.folders = [];
    this.assemblies = {};
    this.tree = undefined;
  }

  merge(record) {
    for (const key of ["downloads", "likes", "createdAt", "pipelineTag", "tags"]) {
      if (record && record[key] !== undefined && record[key] !== "") this.record[key] = record[key];
    }
    return this;
  }

  setFiles(data) {
    this.files = [...(data.files || [])].sort((a, b) =>
      ((KIND_ORDER[a.kind] ?? 9) - (KIND_ORDER[b.kind] ?? 9)) || String(a.quant || "").localeCompare(String(b.quant || "")) || String(a.name).localeCompare(String(b.name)));
    // The rows of the packages' tables that list the repository (#437) stand under `table`, once (#438).
    this.meta = { lastModified: data.lastModified || "", safetensors: data.safetensors || null,
      table: Array.isArray(data.table) ? data.table : [], otherFiles: data.otherFiles || [], otherWeights: data.otherWeights || [] };
    this.filesError = "";
  }

  // The folders the repository downloads whole, as rows of its card (issue #441): none until the list arrives.
  get checkpoints() {
    return HfCheckpoint.of(this.meta);
  }

  // The row a button names by its kind and its folder, or null: a button that names no row downloads nothing.
  checkpoint(kind, folder) {
    return this.checkpoints.find((row) => row.is(kind, folder)) || null;
  }

  // Every file a box on the card can tick: the files the caravan reads, and the weights of a format it does not read (issue #483),
  // which download as they are. Empty until the list arrives.
  pickable() {
    return [...(this.files || []), ...((this.meta && this.meta.otherWeights) || [])];
  }

  // What we have of this repository: on this disk (localNames, localFiles) and
  // in the libraries a move carried files to (libraryFiles: name → one entry
  // per library, with its size and time). A safetensors checkpoint is a folder
  // with no file name to list: checkpointFolders names the folders that hold one.
  // `assemblies`: the names of those that need a copy, by the marks its row says (`ModelOwners.by`).
  setLocal(data) {
    this.localNames = new Set(data.localNames || []);
    this.localFiles = data.localFiles || {};
    this.libraryFiles = data.libraryFiles || {};
    this.checkpointFolders = data.checkpointFolders || [];
    this.folders = data.folders || [];
    this.assemblies = data.assemblies || {};
  }

  /** Our copies of a file on this disk, {copies, sure, meta}, or null for none (`HfCopies`): `meta` is the one held against Hugging Face's; `sure` is
   *  false where the repository has several files of this name and nothing tells which of them the copy is (issue #772). */
  here(file) {
    if (!this.localNames || !this.localNames.has(file.name)) return null;
    const local = this.localFiles[file.name];
    if (!HfCopies.shares(file)) return { copies: local?.copies || [], sure: true, meta: local };
    const found = HfCopies.of(file, this.pickable(), local?.copies || []);
    return found && { ...found, meta: HfCopies.shown(file, found.copies) };
  }

  /** The copies of a file in libraries, as `here` says them, or null for none. */
  inLibrary(file) { return HfCopies.of(file, this.pickable(), this.libraryFiles[file.name] || []); }

  /** The folders on this disk that the bin of a whole folder's row (`HfCheckpoint`) takes: the one its table names, or every folder that holds a safetensors
   *  checkpoint (issue #772). One that another path of the library leads to by a link is another model's too: it is no bin's here. */
  foldersOf(checkpoint) {
    const its = (one) => (checkpoint.kind === "table" ? one.path === checkpoint.folder : one.kind === checkpoint.kind);
    return this.folders.filter((one) => its(one) && !one.linkedFrom?.length);
  }

  /** The folders on this disk that no row of the card downloads, for a row of their own (issue #787): the repository is no whole model by its table's rule, or its file list was not read. */
  get rowlessFolders() {
    const rowed = this.checkpoints.filter((row) => row.whole).flatMap((row) => this.foldersOf(row));
    return this.folders.filter((one) => !one.linkedFrom?.length && !rowed.includes(one));
  }

  /** What goes from this disk with what the page calls `key`: a folder by its path, or a file (`HfCopies.key`) with every copy that is surely it. */
  copiesOf(key) {
    const folders = this.folders.filter((one) => one.path === key);
    if (folders.length) return folders;
    const file = (this.files || []).find((one) => HfCopies.key(one) === key), here = file && this.here(file);
    return file ? (here?.sure ? here.copies : []) : this.localFiles[key]?.copies || [];
  }

  /** What of it lies on this disk, as /api/models/unused says a list: every copy of every file of weights, one that Hugging Face does not show too, and the `assemblies` by their
   *  marks. The question about a folder names the `files` that lie in it (`DeletionPlan`, issue #772): a GGUF of a person's own goes with the folder, and nothing downloads it again. */
  get onDisk() {
    return { files: Object.values(this.localFiles).flatMap((file) => file.copies || []), assemblies: this.assemblies };
  }

  /** Whether a download of `file` into the folder `dir` writes over a copy on this disk. */
  writesOver(file, dir) {
    if (!HfCopies.shares(file)) return !!this.localNames && this.localNames.has(file.name);
    return (this.localFiles[file.name]?.copies || []).some((copy) => copy.path === `${dir}/${file.name}`);
  }

  get author() {
    return this.id.includes("/") ? this.id.split("/")[0] : "unknown";
  }

  get model() {
    return this.id.split("/").pop();
  }

  get downloads() {
    return Number(this.record.downloads) || 0;
  }

  get likes() {
    return Number(this.record.likes) || 0;
  }

  // A count as the page shows it, or "—" when no answer has carried it: a
  // repository opened by its exact id before Hugging Face answered has none,
  // and a zero would read as a repository nobody downloads.
  countLabel(key) {
    const value = this.record[key];
    return value === undefined || value === null ? "—" : HfFormat.count(value);
  }

  // The size in billions, read off the name. Outside 0.1–10000 it is a version
  // or a date, not a size, and the answer is "unknown".
  get params() {
    const match = this.model.match(PARAMS_RE);
    if (!match) return null;
    const n = parseFloat(match[1]);
    return n >= 0.1 && n <= 10000 ? n : null;
  }

  get paramsLabel() {
    const n = this.params;
    return n === null ? "" : `${n}B`;
  }

  get bucket() {
    const n = this.params;
    if (n === null) return null;
    const hit = SIZE_BUCKETS.find((b) => b.id !== "all" && n >= b.lo && n < b.below);
    return hit ? hit.id : null;
  }

  get kinds() {
    return this.files ? new Set(this.files.map((f) => f.kind)) : null;
  }

  get modality() {
    return [String(this.record.pipelineTag || ""), ...(this.record.tags || [])].join(" ").toLowerCase();
  }

  has(cap) {
    const kinds = this.kinds;
    switch (cap) {
      case "it": return /[-_]it[-_/]|[-_]it-gguf|[-_]it$/i.test(this.id);
      case "uncensored": return /uncensored|heretic|abliterat|unfiltered|unrestricted/i.test(this.id);
      case "vision": return !!(kinds && kinds.has("mmproj")) || /image-text-to-text|any-to-any|\bvision\b|\bvlm\b|multimodal/.test(this.modality);
      case "audio": return /audio-text-to-text|any-to-any|automatic-speech-recognition|\baudio\b/.test(this.modality);
      case "mmproj":
      case "mtp": return !!(kinds && kinds.has(cap));
      default: return false;
    }
  }

  // Whether "does not have it" is an answer yet. The file kinds, and vision
  // through an mmproj file, are only known once the file list is in.
  knows(cap) {
    return this.files !== null || !["mmproj", "mtp", "vision"].includes(cap);
  }

  capabilities() {
    return CAPABILITIES.filter((c) => this.has(c.id)).map((c) => c.id);
  }

  // The artifact format, best effort: tags, then the checkpoint in the file
  // list, then the name. "" when nothing says.
  get format() {
    const tags = (this.record.tags || []).map((x) => String(x).toLowerCase());
    if (tags.includes("gguf")) return "GGUF";
    const st = this.meta && this.meta.safetensors;
    if (st && st.format) return st.format;
    if (tags.includes("mlx")) return "MLX";
    const up = this.id.toUpperCase();
    if (up.endsWith("-GGUF") || up.includes("-GGUF-")) return "GGUF";
    for (const hint of ["NVFP4", "MXFP4", "AWQ", "GPTQ", "AUTOROUND", "FP8", "W4A16", "BNB"]) {
      if (up.includes(hint) || tags.includes(hint.toLowerCase())) return hint;
    }
    return tags.includes("safetensors") ? "ST" : "";
  }

  // Created for a search record; for a favorite saved without one, the newest
  // file date is the best date there is.
  get date() {
    return this.record.createdAt || (this.meta && this.meta.lastModified) || "";
  }

  get localCount() {
    return this.localNames ? this.localNames.size : 0;
  }

  // A shelf can name the same folder for several parts of one quant. Show that copy once on the repository row.
  get shelves() {
    const copies = new Map();
    let cut = false;
    for (const name of this.localNames || []) {
      const file = this.localFiles[name];
      if (!file || !Array.isArray(file.alsoOn)) continue;
      for (const copy of file.alsoOn) {
        copies.set(JSON.stringify([copy.hostId, copy.shelf, copy.dir, copy.name]), copy);
      }
      cut ||= file.alsoCut === true;
    }
    return { copies: [...copies.values()], cut };
  }

  // Whether anything of this repository is on this disk to verify: a GGUF file
  // or a checkpoint folder. The list's "files on disk" count stays GGUF files.
  get verifiable() {
    return this.localCount > 0 || this.checkpointFolders.length > 0;
  }

  get libraryCount() {
    return Object.keys(this.libraryFiles || {}).length;
  }

  // The libraries holding any file of this repository, by name, each once.
  get libraryNames() {
    const names = Object.values(this.libraryFiles || {}).flat().map((copy) => copy.store && copy.store.name).filter(Boolean);
    return [...new Set(names)];
  }
}

export class HfCatalog {
  constructor(bench) {
    this.bench = bench;
    this.repos = new Map();
    this.resultIds = [];
    this.favoriteIds = [];
    this.keptFavoriteIds = [];   // the list the controller gave or took last: a press it does not take goes back to it
    this.searched = false;
    this.tab = "results";
    this.size = "all";
    this.caps = new Set();
    this.mask = "";
    this.sortKey = "downloads";
    this.sortDir = "desc";
  }

  repo(id) {
    let facts = this.repos.get(id);
    if (!facts) {
      facts = new HfRepoFacts(id);
      this.repos.set(id, facts);
    }
    return facts;
  }

  setResults(records) {
    this.searched = true;
    this.resultIds = (records || []).filter((r) => r && r.id).map((r) => this.repo(r.id).merge(r).id);
  }

  setFavorites(records) {
    this.favoriteIds = this.keptFavoriteIds = (records || []).filter((r) => r && r.id).map((r) => this.repo(r.id).merge(r).id);
  }

  isFavorite(id) {
    return this.favoriteIds.includes(id);
  }

  // A new favorite goes first. Returns the list as the server stores it.
  toggleFavorite(id) {
    this.favoriteIds = this.isFavorite(id) ? this.favoriteIds.filter((x) => x !== id) : [id, ...this.favoriteIds];
    return this.favoritesPayload();
  }

  // Only what is known travels: a count nobody reported is left out rather
  // than saved as zero over the numbers the next answer will bring.
  favoritesPayload() {
    return this.favoriteIds.map((id) => {
      const r = this.repo(id).record;
      const out = { id };
      for (const key of ["downloads", "likes"]) if (r[key] !== undefined && r[key] !== null) out[key] = Number(r[key]) || 0;
      for (const key of ["createdAt", "pipelineTag", "tags"]) if (r[key] !== undefined) out[key] = r[key];
      return out;
    });
  }

  ids(tab = this.tab) {
    return tab === "favorites" ? this.favoriteIds : this.resultIds;
  }

  // Everything the background loaders should fetch: favorites and results,
  // each once.
  allIds() {
    return [...new Set([...this.favoriteIds, ...this.resultIds])];
  }

  score(facts, key) {
    const scores = (this.bench && this.bench.scores(facts.id)) || {};
    return typeof scores[key] === "number" ? scores[key] : null;
  }

  // One tab as it is shown. What a filter could not check is not shown as a
  // match: a repository with no size in its name is hidden by a size filter,
  // and one whose files are not in yet by a capability filter — and the view
  // says how many of each it hid.
  view(tab = this.tab) {
    const ids = this.ids(tab);
    const items = [];
    let hiddenNoSize = 0;
    let unchecked = 0;
    for (const id of ids) {
      const facts = this.repo(id);
      if (!this.passesMask(facts)) continue;
      if (this.size !== "all") {
        if (facts.bucket === null) { hiddenNoSize += 1; continue; }
        if (facts.bucket !== this.size) continue;
      }
      const caps = this.capsVerdict(facts);
      if (caps === "unknown") { unchecked += 1; continue; }
      if (caps === "no") continue;
      items.push(facts);
    }
    return { items: this.sorted(items), total: ids.length, hiddenNoSize, unchecked };
  }

  passesMask(facts) {
    return !this.mask || facts.id.toLowerCase().includes(this.mask.toLowerCase());
  }

  // "yes" when any chosen capability is there, "no" when all of them are known
  // to be absent, "unknown" when one of them cannot be told yet.
  capsVerdict(facts) {
    if (!this.caps.size) return "yes";
    const chosen = [...this.caps];
    if (chosen.some((c) => facts.has(c))) return "yes";
    return chosen.every((c) => facts.knows(c)) ? "no" : "unknown";
  }

  // How many each size chip would show, under the other filters.
  sizeCounts(tab = this.tab) {
    const counts = Object.fromEntries(SIZE_BUCKETS.map((b) => [b.id, 0]));
    for (const id of this.ids(tab)) {
      const facts = this.repo(id);
      if (!this.passesMask(facts) || this.capsVerdict(facts) !== "yes") continue;
      counts.all += 1;
      if (facts.bucket) counts[facts.bucket] += 1;
    }
    return counts;
  }

  // Each capability with how many repositories of the tab have it, under the
  // other filters. A capability nobody has gets no chip — unless it is chosen,
  // so it can still be unchosen.
  capCounts(tab = this.tab) {
    const out = [];
    for (const cap of CAPABILITIES) {
      let n = 0;
      for (const id of this.ids(tab)) {
        const facts = this.repo(id);
        if (!this.passesMask(facts)) continue;
        if (this.size !== "all" && facts.bucket !== this.size) continue;
        if (facts.has(cap.id)) n += 1;
      }
      if (n || this.caps.has(cap.id)) out.push({ ...cap, count: n });
    }
    return out;
  }

  // Stable: equal values keep the order the server gave.
  sorted(items) {
    const dir = this.sortDir === "asc" ? 1 : -1;
    const value = (facts) => {
      switch (this.sortKey) {
        case "likes": return facts.likes;
        case "params": return facts.params ?? -1;
        case "date": return facts.date;
        case "aa": return this.score(facts, "aa_intelligence") ?? -1;
        case "olb": return this.score(facts, "open_llm_avg") ?? -1;
        default: return facts.downloads;
      }
    };
    return items.map((facts, i) => [facts, i]).sort(([a, i], [b, j]) => {
      const va = value(a);
      const vb = value(b);
      if (va < vb) return -dir;
      if (va > vb) return dir;
      return i - j;
    }).map(([facts]) => facts);
  }
}
