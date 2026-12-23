// The whole row of a model's files on the machine page (issue #263, the owner: «все кванты в ряд от худшего к лучшему»; since issue #749 the
// row is bars, quant-bars.js). The launch's «Quant» step — of a draft being built and of a saved assembly alike — shows every file the model
// has, not only the ones already downloaded. One file is one entry, by its own name (quant-file.js): the machine's folder and the hub's word
// for its quant may differ. The row is ordered by the one table of bits (HfQuant, the same /quants reads), worst first. A name the table does
// not weigh stands among its own by nominal bits (issue #268), not after the reference.
//
// Where the files the machine lacks come from: the model's Hugging Face repositories, read through the controller's existing /api/hf/files (the
// hub's tree, held five minutes in the controller's RAM). Nothing new is stored and no second quant rule is written — the library's builds are
// the files that are here, the hub's files are the files that exist. A model that names no repository has no hub to ask: its row is its
// downloaded files, and that is the truth, not an absence drawn as one.
//
// This object owns the reading (which repositories were asked, what answered, what failed) and the merge, so a page keeps one row across its
// drawings. The merge is pure and static: it is checked by value, apart from any page. Fetching a file is /hf's own (the step's «Download» opens
// /hf with the files ticked, issue #268 — no download is made here).
import { api } from "./utils.js";
import { HfQuant } from "./hf-repo-view.js";
import { LibraryPath } from "./library-path.js";
import { ModelSources } from "./model-sources.js";
import { QuantFile } from "./quant-file.js";

export class QuantRow {
  /** `ask` is the page's way to the controller (api by default), injected so the reading is checked without a network. `redraw` is called
   *  when an answer lands, so the page draws the row again. */
  constructor({ ask = api, redraw = () => {} } = {}) {
    this.ask = ask; this.redraw = redraw;
    // repo -> { state: "" | "asking" | "read" | "failed", files: [] | null, pending: Promise | null }.
    this.repos = new Map();
  }

  /** Ask for the model's repositories that were not asked yet. Idempotent: a repository already asked — being read, read, or failed — is not
   *  asked again, so a drawing that happens every tick costs one hub read per repository (the controller holds the answer five minutes). A
   *  failed read is said, not hammered: the row is the files that are here until the page is opened anew. Each answer redraws the page; the
   *  pending mark is cleared on every way out, a refusal included. */
  ensure(repos) {
    for (const repo of repos || []) {
      const id = String(repo || "").trim();
      if (!id || this.repos.has(id)) continue;
      const entry = { state: "asking", files: null, pending: null };
      this.repos.set(id, entry);
      entry.pending = Promise.resolve()
        .then(() => this.ask(`/api/hf/files?repo=${encodeURIComponent(id)}`))
        .then((answer) => {
          if (!answer?.ok || !Array.isArray(answer.files)) throw new Error("not the hub's answer");
          entry.state = "read"; entry.files = answer.files;
        })
        .catch(() => { entry.state = "failed"; entry.files = null; })
        .finally(() => { entry.pending = null; this.redraw(); });
    }
  }

  /** The files of the repositories that answered, by repository: a repository still asked or failed contributes nothing — its quants are
   *  unknown, and the reading's state (`stateOf`) is what says so, not an empty list drawn as «no other quants». */
  readFiles(repos) {
    const out = {};
    for (const repo of repos || []) {
      const rec = this.repos.get(String(repo || "").trim());
      if (rec?.state === "read") out[repo] = rec.files;
    }
    return out;
  }

  /** The reading's own state across the model's repositories: "none" — the model names no repository, there is no hub to ask; "asking" —
   *  an answer is still on its way; "failed" — a repository did not answer (the row is the files that are here, and the note says the hub
   *  was not reached); "read" — every repository answered. */
  stateOf(repos) {
    const ids = (repos || []).map((r) => String(r || "").trim()).filter(Boolean);
    if (!ids.length) return "none";
    const recs = ids.map((id) => this.repos.get(id));
    if (recs.some((r) => !r || r.state === "asking" || r.state === "")) return "asking";
    if (recs.some((r) => r.state === "failed")) return "failed";
    return "read";
  }

  /** The repositories whose files are the model's: every one its own files name, and what the list says of it (`line`, machine-models.js `lines`). */
  static sources(line) { return ModelSources.named([...ModelSources.of(line?.files), ...(line?.sources || [])]); }

  /** The repositories that did not answer. */
  silent(repos) { return repos.filter((repo) => this.repos.get(repo)?.state === "failed"); }

  /** The files the repositories offer, in the repositories' order, each once a repository: its parts are one file and their sizes one size — known
   *  only where every part says its own —, and a copy of it in another folder adds nothing. Only the hub's model files with a quant in their name
   *  are files of the row (the controller's rule, issue #169): a companion, a file of no quant and the n-gram table (#272) are none. */
  static offered(hfByRepo) {
    return Object.entries(hfByRepo || {}).flatMap(([repo, files]) => {
      const own = new Map();
      for (const { kind, quant, path, size } of files || []) {
        if (kind !== "model" || !quant) continue;
        const file = new QuantFile(path);
        const offer = own.get(file.key) || { repo, quant, file, bytes: 0, known: true, parts: new Set() };
        own.set(file.key, offer);
        if (offer.parts.has(file.part)) continue;
        offer.parts.add(file.part);
        offer.bytes += Number(size) || 0;
        offer.known &&= Number(size) > 0;
      }
      return [...own.values()];
    });
  }

  /** The entry of a file the library holds: its card as it is, called by its folder. Where it is fetched from, whole or the rest of it, is its own
   *  repository (`repo`), and `pick` is the quant as that repository spells it: /hf ticks files by that word, not by the folder's. */
  static held(card, offers) {
    const file = new QuantFile(card.key), repo = new LibraryPath(card.key).hfRepo();
    const offer = offers.find((one) => one.repo === repo && one.file.key === file.key);
    return { here: true, card, key: card.key, name: card.name, file, sizeGb: card.sizeGb || null, repo, pick: offer?.quant || HfQuant.fromName(file.name) || card.name };
  }

  /** The whole row, worst first, an entry a file: the library's cards, each with its own verdict (parts missing, a file cut short, a failed load),
   *  then the files the hub has and the library lacks — one that two repositories offer is the first one's. `twin` is what tells an entry from
   *  another of its quant's name. The order is the one table's average bits, least first; a name the table does not weigh stands among its own by
   *  nominal bits (issue #268), and one with neither has no place and goes last. The sort is stable, so the row never shuffles equals. Pure: no
   *  page, no state, the same row on every drawing that asks. */
  static merge(cards, hfByRepo) {
    const offers = QuantRow.offered(hfByRepo), here = (cards || []).map((card) => QuantRow.held(card, offers));
    const taken = new Set(here.map((entry) => entry.file.key));
    const absent = offers.filter(({ file }) => !taken.has(file.key) && taken.add(file.key)).map(({ repo, quant, file, bytes, known }) =>
      ({ here: false, card: null, key: `hf:${repo}:${file.key}`, name: quant, file, sizeGb: known ? QuantRow.gb(bytes) : null, repo, pick: quant }));
    const entries = QuantRow.toldApart([...here, ...absent].map((entry) => ({ ...entry, avg: HfQuant.avgBits(entry.name), bits: HfQuant.bits(entry.name) })));
    const weight = (entry) => entry.avg ?? (entry.bits > 0 ? entry.bits : Infinity);
    return entries.sort((a, b) => weight(a) - weight(b));
  }

  /** The entry of the file `key` names, wherever it lies by now: one fetched since is known by its path in the library, one deleted there by the
   *  repository's key (`merge`), and its own name is what the two share. That very key first — two authors may have a file of one name. null where the
   *  row has no such file. */
  static find(entries, key) {
    const name = /^hf:[^:]*:(.*)$/.exec(key)?.[1] ?? new QuantFile(key).key;
    return (name && (entries.find((entry) => entry.key === key) || entries.find(({ file }) => file.key === name))) || null;
  }

  /** The entries with what tells each from another of its quant's name: the words their files' names differ by (QuantFile.apart), and the author
   *  where the names are one — two authors' files of one name in one folder. "" for an entry whose quant's name is its own. */
  static toldApart(entries) {
    const quant = (entry) => String(entry.name).toUpperCase();
    return entries.map((entry) => {
      const group = entries.filter((one) => quant(one) === quant(entry));
      const double = group.some((one) => one !== entry && one.file.key === entry.file.key);
      const words = QuantFile.apart(group.map((one) => one.file.title))[group.indexOf(entry)];
      return { ...entry, twin: group.length < 2 ? "" : [words, double && ModelSources.author(entry.repo)].filter(Boolean).join(" · ") };
    });
  }

  /** The files of `model` whose first part the library lacks, each as a build of parts missing (machine-models.js MachineModels.build), out of the
   *  library's rows. The list of models knows a split file by its first part and drops the later ones, so without this such a file would be drawn
   *  as one of which nothing is here. */
  static headless(rows, model) {
    const groups = new Map();
    for (const row of rows || []) {
      if (!model || row?.kind !== "model" || new LibraryPath(row.path).listed() !== model) continue;
      const file = new QuantFile(row.path);
      groups.set(file.place, [...(groups.get(file.place) || []), { row, file }]);
    }
    return [...groups.values()].filter((group) => group.every(({ file }) => file.part > 1)).map((group) => {
      const [{ row, file: { parts } }] = group, found = group.length;
      return { file: row.path, format: row.format ?? null, gb: null, parts, found, partsMissing: true, broken: false, lack: { state: "parts", found, parts }, failures: [], customCode: null };
    });
  }

  /** The files of a model the library has no row of while the machine starts from copies of its own (issue #170), each as a build under that verdict, its size
   *  the hub's. A name in the machine's cache (`copies`) does not say whether the file is the model's or a companion's: Hugging Face does, and so does a
   *  saved build that runs it (`fileOf`: the file of a build's record). A split file is named by its first part, as a record names it. */
  copied(line, { cells, copies = [] }, fileOf) {
    const offers = QuantRow.offered(this.readFiles(QuantRow.sources(line)));
    const offer = (path) => offers.find(({ repo, file }) => repo === new LibraryPath(path).hfRepo() && file.key === new QuantFile(path).key);
    const here = new Set((line?.builds || []).map(({ file }) => new QuantFile(file).key));
    const runs = (line?.launches || []).filter((server) => cells.get(String(server.cellId))?.lack?.state === "cached").map(fileOf);
    const held = copies.filter((path) => line && new LibraryPath(path).listed() === line.name && new QuantFile(path).part === 1 && !here.has(new QuantFile(path).key) && offer(path));
    return [...new Set([...runs, ...held])].map((file) => ({ file, gb: offer(file)?.known ? QuantRow.gb(offer(file).bytes) : null, lack: { state: "cached" }, failures: [], customCode: null }));
  }

  /** Bytes to gigabytes, the library's own rule (the controller's size_gb: bytes / 2^30, rounded to two places) — a file of the hub is weighed by
   *  the same measure as a file of the library, never a second one. */
  static gb(bytes) {
    return Math.round((Number(bytes) || 0) / 1073741824 * 100) / 100;
  }
}
