// The whole row of a model's quants on the machine page (issue #263, the owner: «все кванты в ряд от худшего к лучшему»; issue #268 drew
// that row as a carousel). The launch's «Квант» step — of a draft being built and of a saved assembly alike — shows every quant the model
// has, not only the files already downloaded: the ones the machine lacks stand in the same line, greyed. The row is ordered by the one
// table of bits (HfQuant, the same /quants and the cards' chips read), worst first, so the line and the axis above it never weigh a file
// differently. A name the table does not weigh stands among its own by nominal bits (issue #268), grey with a «?», not after the reference.
//
// Where the missing quants come from: the model's Hugging Face repository, read through the controller's existing /api/hf/files (the hub's
// tree, held five minutes in the controller's RAM). Nothing new is stored and no second quant rule is written — the library's builds are the
// files that are here, the hub's files are the files that exist, and the difference is the greyed part of the row. A model that names no
// repository has no hub to ask: its row is its downloaded files, and that is the truth, not an absence drawn as one.
//
// This object owns the reading (which repositories were asked, what answered, what failed) and the merge, so a page keeps one row across its
// drawings. The merge is pure and static: it is checked by value, apart from any page. The drawing of the line is QuantCarousel's; fetching a
// missing quant is /hf's own (the step's «download» opens /hf with the files ticked, issue #268 — no download is made here).
import { api } from "./utils.js";
import { HfQuant } from "./hf-repo-view.js";

// The repo and the quant are joined by a mark neither can carry (a repository id is «author/name», a quant a name of the one table):
// the pair is one key of the «download» button that opens /hf, read back apart by the first mark.
export const PAIR = "|";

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

  /** The whole row, worst first: the library's cards as they are (each with its own verdict — parts missing, a cut file, a failed load),
   *  then the quants the hub has but the library lacks, greyed. One quant is one place in the row: a quant the library holds is never also
   *  drawn as missing, and a quant two repositories offer is one greyed card (the first repository owns its files). The order is the one
   *  table's average bits, least first; a name the table does not weigh stands among its own by nominal bits (issue #268: UD-Q2_0 among the
   *  2-bit quants, not after BF16), still shown with a «?» — an absence of rank, named, not a file dropped to the end. A name nothing reads
   *  has no bits either and goes last. Pure: no page, no state, the same row on every drawing that asks. */
  static merge(cards, hfByRepo) {
    const here = new Set();
    const entries = [];
    for (const card of cards || []) {
      here.add(String(card.name || "").toUpperCase());
      entries.push({ here: true, card, quant: card.name, name: card.name, avg: HfQuant.avgBits(card.name), bits: HfQuant.bits(card.name), key: card.key });
    }
    const absent = new Map();
    for (const [repo, files] of Object.entries(hfByRepo || {})) {
      for (const file of files || []) {
        // Only the hub's own model files carry a quant (the controller's rule, issue #169); a companion or a quant-less file is no quant of the row.
        if (file.kind !== "model" || !file.quant) continue;
        const q = String(file.quant).toUpperCase();
        if (here.has(q)) continue;
        let group = absent.get(q);
        if (!group) { group = { quant: file.quant, repo, files: [], size: 0 }; absent.set(q, group); }
        // One quant is one place: the first repository that offers it owns its files, and a second repository's copy of the same quant is not
        // added to its weight — two copies of one file are not twice the file.
        if (group.repo !== repo) continue;
        group.files.push(file);
        group.size += Number(file.size) || 0;
      }
    }
    for (const group of absent.values()) {
      entries.push({ here: false, quant: group.quant, name: group.quant, avg: HfQuant.avgBits(group.quant), bits: HfQuant.bits(group.quant),
        key: `hf:${group.repo}:${group.quant}`, sizeGb: QuantRow.gb(group.size), files: group.files, repo: group.repo });
    }
    // Worst first by the one table's average; a name the table does not weigh falls back to its nominal bits, so it stands among its own
    // (issue #268). A name with neither has no place to stand and goes last. The sort is stable, so quants of one weight keep the order they
    // were given in — the library's own for the files that are here — and the row never shuffles equals.
    const weight = (entry) => entry.avg ?? (entry.bits > 0 ? entry.bits : Infinity);
    entries.sort((a, b) => weight(a) - weight(b));
    return entries;
  }

  /** Bytes to gigabytes, the library's own rule (the controller's size_gb: bytes / 2^30, rounded to two places) — a greyed card's weight
   *  is read by the same measure as a here card's, never a second one. */
  static gb(bytes) {
    return Math.round((Number(bytes) || 0) / 1073741824 * 100) / 100;
  }
}
