// Where a model of the caravan's library is shown in the caravan's own pages. The library lays a download out as
// <model>/<author>/<quant>/<file> — /hf names the folders so — and the models page (/models) and our Hugging Face page (/hf) are
// asked by those folders. One rule for the 🤗 on the models page's branches and the cell window's two links (1.3.660; the owner,
// 2026-10-26: "a link to the model in our storage, and to our page on HF").

/**
 * A model's path in the library, and what the caravan's pages are asked for it.
 *
 * A path of the machine's own disk ("/home/…") is not the library's: it says nothing of the folders the pages know, and gives no
 * link. Nor does a path that climbs out ("..").
 */
export class LibraryPath {
  /** A folder's name as Hugging Face spells a part of a repository's id: what /hf can be asked by. */
  static HF_ID = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;

  /** What /hf is asked for a branch of the library: an author's branch (`model`, `author`) is a repository, `<author>/<model>`,
   *  and /hf opens it; a model's branch (no author), its name, which finds every author's build. "" for a folder not laid out
   *  that way: "(root)", "·", a cache folder (`models--…`), the author "default". */
  static hfQuery(model, author = null) {
    const name = String(model ?? "");
    if (!LibraryPath.HF_ID.test(name) || name.startsWith("models--")) return "";
    if (author === null) return name;
    const who = String(author ?? "");
    return LibraryPath.HF_ID.test(who) && who !== "default" ? `${who}/${name}` : "";
  }

  /** @param ref the model's path as a cell's config names it (MODEL_FILE): relative to the library, "/"-separated. */
  constructor(ref) {
    const text = String(ref ?? "").trim();
    const parts = text.split("/").filter(Boolean);
    this.parts = text.startsWith("/") || parts.includes("..") ? [] : parts;
  }

  /** The model a path lies in: its top folder, what /models draws on the first level of its tree — "" for a file straight in the
   *  library, which names no model. The browser's copy of ModelNotes.model_of (rust/crates/admin/src/models/notes.rs), held by one table of cases. */
  model() {
    return this.parts.length > 1 ? this.parts[0] : "";
  }

  /** What a list of models calls a path: its model's folder, or the file itself when it lies straight in the library; "" for a path that
   *  is not the library's. */
  listed() {
    return this.model() || this.parts[0] || "";
  }

  /** The build a path lies in: its quant's folder, of a path laid out as /hf lays it; "" for another. */
  quant({ allowFolder = false } = {}) {
    if (allowFolder && this.parts.length === 3 && !/\.(gguf|bin|safetensors)$/i.test(this.parts[2])) return this.parts[2];
    return this.parts.length >= 4 ? this.parts[2] : "";
  }

  /** What the models page is asked for: the quant's folder of a path laid out as /hf lays it — every file of it, a GGUF of
   *  several parts and a model that is a folder alike — and the path itself when it is not; "" for none. */
  modelsQuery() {
    if (!this.parts.length) return "";
    return this.parts.length >= 3 ? `${this.parts.slice(0, 3).join("/")}/` : this.parts.join("/");
  }

  /** The repository on Hugging Face its folders name, or "". */
  hfRepo() {
    return this.parts.length >= 3 ? LibraryPath.hfQuery(this.parts[0], this.parts[1]) : "";
  }

  /** The two pages' addresses: {models, hf}, each "" when the path gives none. */
  links() {
    const models = this.modelsQuery();
    const hf = this.hfRepo();
    return { models: models ? `/models?q=${encodeURIComponent(models)}` : "", hf: hf ? `/hf?q=${encodeURIComponent(hf)}` : "" };
  }

  /** The library's GGUF file a cell's model field names, out of the models list's rows: the row whose path is the field's own, or
   *  its tail after a "/" — a machine's mount of the library ("/mnt/…/<model>/<author>/<quant>/<file>") names the same file. null
   *  for a name the list does not hold (an HF repo id, a file of another disk): absence stays outside, nothing is guessed (issue #3). */
  static ggufFile(model, rows) {
    const name = String(model ?? "").trim().replace(/\/+$/, "");
    if (!name) return null;
    return (rows || []).find((row) => row?.kind === "model" && row.path && (name === row.path || name.endsWith("/" + row.path))) || null;
  }

  /** The repository a Hugging Face cache folder holds, in the words an id is asked by: `models--author--name` is `author/name`,
   *  escaped as the hub escapes it — the server read the ids out of the same names until a cache of before stopped counting (#436). A
   *  shelf card and the size hover name such a build by what it holds (#168: the cache's housekeeping stood in the shelf in place
   *  of the model, and even named whole, `models--facebook--nllb-200-distilled-600M` is the folder's markup, not the model's
   *  name). "" for a name that is no cache folder. */
  static cacheRepo(name) {
    const parts = String(name ?? "").split("--");
    if (parts[0] !== "models" || parts.length < 3 || parts.slice(1).some((part) => !part)) return "";
    return `${parts[1]}/${parts.slice(2).join("--")}`;
  }
}

/**
 * A package's table of models as its runner's registry row carries it (`table`, #437; docs/engine-packages.md «Таблица моделей»): the
 * words its model field takes, each with the folder of the library it names. One reading for every package with a table — the model
 * picker's rows, what a pick writes into the runner's field, what a saved field shows in the picker, the kind of a folder, a launch's
 * model, a cell's name on the board and the weight its estimate reads (issue #440: whisper's sizes, NLLB's checkpoints and Moonshine's
 * languages each had code of their own, by the runner's id). The browser's copy of `ModelTable::choose`
 * (rust/crates/rules/src/model_table.rs), held to it by the program's lines of the same words (contract/runner_lines.json).
 */
export class ModelTable {
  /** The parts of the hub's cache a picker of before stored a cell's model inside (#319): the program reads them as its repository. */
  static CACHE_PARTS = ["snapshots", ".no_exist", "blobs", "refs"];

  /** The table of a runner's registry row, or null for a runner of none: no table, no rows, or no field its words go into. */
  static of(row) {
    return row?.table && Array.isArray(row.table.rows) && row.modelField ? new ModelTable(row) : null;
  }

  /** Whose folder `path` is, by the tables of the registry's rows (`runners`): `{runner, table, entry}` — the runner's row, its table and
   *  the row of the table the folder is; null for a path no table names, and for rows not read. */
  static owning(runners, path) {
    for (const runner of Array.isArray(runners) ? runners : []) {
      const table = ModelTable.of(runner);
      const entry = table?.at(path);
      if (entry) return { runner, table, entry };
    }
    return null;
  }

  /** The repository a field names inside the hub's cache, as a picker of before stored it (#319): `author/name/snapshots/…` is
   *  `author/name`; "" for any other word. */
  static repoInCache(word) {
    const [author, name, inside] = String(word ?? "").split("/");
    return author && name && ModelTable.CACHE_PARTS.includes(inside) ? `${author}/${name}` : "";
  }

  /** @param row the runner's registry row, with its `table` and its `modelField`. */
  constructor(row) {
    this.runner = row.id;
    this.field = row.modelField;
    this.name = String(row.table.name ?? "");
    this.default = String(row.table.default ?? "");
    this.anyCase = row.table.anyCase === true;
    this.unlistedVariant = String(row.table.unlistedVariant ?? "");
    this.rows = row.table.rows;
  }

  /** The row a word names — the default's for an empty word, in any case where the table reads so (`anyCase`); null for a word no
   *  row lists. */
  pick(word) {
    const said = String(word ?? "").trim() || this.default;
    const fold = (text) => String(text ?? "").toLowerCase();
    return this.rows.find((entry) => entry?.word === said)
      || (this.anyCase ? this.rows.find((entry) => fold(entry?.word) === fold(said)) : null) || null;
  }

  /** What the field's word names, as the program reads it: `{entry}` — a row, or, where the table takes one (`unlistedVariant`), a
   *  repository no row lists, in its folder by the library's rule `<name>/<author>/<variant>`; `{directory}` — a directory of the
   *  operator's own (`/`, `~` or `.` first), where the table takes repositories; null for a word the table refuses, which no start runs.
   *  A repository named inside the hub's cache is that repository. */
  choose(said) {
    const word = String(said ?? "").trim();
    const listed = this.pick(word);
    if (listed) return { entry: listed };
    if (!this.unlistedVariant) return null;
    if (/^[/~.]/.test(word)) return { directory: word };
    const repo = ModelTable.repoInCache(word) || word;
    const again = this.pick(repo);
    if (again) return { entry: again };
    const [author, name, ...rest] = repo.split("/");
    if (rest.length || !LibraryPath.HF_ID.test(author ?? "") || !LibraryPath.HF_ID.test(name ?? "")) return null;
    return { entry: { word: repo, label: repo, path: `${name}/${author}/${this.unlistedVariant}`, repo } };
  }

  /** The row whose folder `path` is; null for a path no row names — a repository no row lists among them: its folder is a checkpoint
   *  of the library like any other. */
  at(path) {
    const said = String(path ?? "").trim();
    return said ? this.rows.find((entry) => entry?.path === said) || null : null;
  }

  /** Whether the controller's library holds the folders of `word` whole: `onDisk` of /api/state lists such words by the runner's id.
   *  Words not read are no word held. */
  held(word, onDisk) {
    const words = onDisk?.[this.runner];
    if (!Array.isArray(words)) return false;
    const fold = (text) => (this.anyCase ? String(text ?? "").toLowerCase() : String(text ?? ""));
    return words.some((one) => fold(one) === fold(word));
  }
}
