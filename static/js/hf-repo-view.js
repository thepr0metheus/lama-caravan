import { CaravanIcon } from "./caravan-icons.js";
// The repository on the right of /hf: its header, its files, what goes with
// the chosen quant, the weights of a format the caravan does not read, the
// model tree and everything else in the repository.
//
// Quants are grouped by bit depth, best first; the parts of a split quant
// (-00001-of-00002 …) are one row, because nobody wants half of a model. The
// low ones (2- and 3-bit and below) sit folded. The companions — projectors and
// MTP heads — are their own table, and the ones that go with the chosen quant
// are marked: every mmproj, and the MTP whose own quant, read off its file
// name, is nearest in rank. The server gives companion files no quant at all,
// which is why reading it off the list never worked: every MTP ranked the
// same and the first one always won.
//
// Rendering only: the page owns the state and the requests.
import { DIFFERS, compareLocalFile, freshMark } from "./model-freshness.js";
import { escapeHtml } from "./utils.js";
import { HfFormat, hfT, hfText } from "./hf-text.js";
import { HfDownloads } from "./hf-downloads.js";
import { ModelFits } from "./model-fits.js";
const QUANT_RANK = {
  IQ1_S: 0.5, IQ1_M: 0.6,
  IQ2_XXS: 1, IQ2_XS: 1.2, IQ2_S: 1.4, IQ2_M: 1.6,
  Q2_K: 2, Q2_K_S: 2, Q2_K_L: 2.1, Q2_K_XL: 2.2, Q2_K_XXL: 2.3,
  IQ3_XXS: 2.5, IQ3_XS: 2.6, IQ3_S: 2.8, IQ3_M: 3,
  Q3_K_S: 3, Q3_K_M: 3.3, Q3_K_L: 3.6, Q3_K_XL: 3.8, Q3_K_XXL: 3.9,
  IQ4_XS: 3.8, IQ4_NL: 4,
  Q4_0: 4, Q4_1: 4.1, Q4_K_S: 4.2, Q4_K_M: 4.5, Q4_K_L: 4.8, Q4_K_XL: 4.9, Q4_K_XXL: 4.95,
  Q5_0: 5, Q5_1: 5.1, Q5_K_S: 5, Q5_K_M: 5.3, Q5_K_L: 5.6, Q5_K_XL: 5.8, Q5_K_XXL: 5.9,
  Q6_K: 6, Q6_K_L: 6.3, Q6_K_XL: 6.5,
  Q8_0: 8, Q8_K_XL: 8.5,
  F16: 15, BF16: 16, F32: 32,
};
//: The float formats and their precision. They are not quants compressed to fewer bits: they are the file
//: every quant is measured against, which is why the quality band names them the reference by what they
//: are, not by a number (issue #274). The one table of what a float's name weighs.
const FLOAT_BITS = { F16: 16, BF16: 16, F32: 32 };
//: The floor, in AVERAGE bits per weight, of each quality band, worst first (issue #274, item 5: «оценка
//: качества расходится с битами»). Keyed by what the weights actually weigh, because the digit in a name is
//: a family's label, not a measurement: Q3_K_XL and IQ4_XS both weigh 3.8 and were told apart — one was
//: called a first choice, the other not — and the bands' own ranges overlapped (0.5–3.9 against 3.8–4.95).
//: The top band has no ceiling: what weighs 8 and up is near-lossless, and above it stand the float formats,
//: which are the reference by what they are; a ceiling here would be a guess about a number nobody weighs.
const BAND_FLOORS = [["quantsQualityLow", 0], ["quantsQualityMid", 3.5], ["quantsQualityHigh", 5], ["quantsQualityTop", 8]];
//: The base schemes a file's name may carry — the word-for-word mirror of contract/hf_quant.json's `quants`
//: (scripts/check_quant_rule.py holds the two equal). The dictionary IS the rule (issue #217): the pattern below is
//: built from these words, not written beside them. The old pattern knew no UD- while the dictionary's names did, and
//: Q4_K_XL and UD-Q4_K_XL — different quants until a hash proves otherwise (#178) — stood as one label. A form the
//: dictionary does not know is an absence (""), never a guess. The browser cannot embed the file the way the server
//: does (HubMemory::quant_of), so the mirror stands here and the guard, not trust, keeps it the dictionary's.
const QUANT_BASES = [
  "IQ1_S", "IQ1_M", "IQ2_XXS", "IQ2_XS", "IQ2_S", "IQ2_M",
  "Q2_K", "Q2_K_S", "Q2_K_L", "Q2_K_XL", "Q2_K_XXL", "Q2_0",
  "IQ3_XXS", "IQ3_XS", "IQ3_S", "IQ3_M",
  "Q3_K_S", "Q3_K_M", "Q3_K_L", "Q3_K_XL", "Q3_K_XXL",
  "IQ4_XS", "IQ4_NL",
  "Q4_0", "Q4_1", "Q4_K_S", "Q4_K_M", "Q4_K_L", "Q4_K_XL", "Q4_K_XXL",
  "Q5_0", "Q5_1", "Q5_K_S", "Q5_K_M", "Q5_K_L", "Q5_K_XL", "Q5_K_XXL",
  "Q6_K", "Q6_K_L", "Q6_K_XL",
  "Q8_0", "Q8_K_XL",
  "PQ2_0", "PTQ1_0", "NVFP4", "MXFP4",
  "F16", "BF16", "F32"
];
//: Vendor prefixes that stand before a base scheme, joined by a dash — the mirror of the contract's `prefixes`
//: (UD = Unsloth Dynamic, issue #72). The chip's word and the legend's explanation ride with the prefix: QuantName
//: reads them here, and no other file keeps a prefix list of its own.
const PREFIXES = [
  { text: "UD", word: "quantsWordUD", help: "quantsTokUD" },
];
//: The quant inside a file name, built from the dictionary's two lists: a base, a known prefix and a dash before it
//: optional, longest base first, every word escaped, case aside. The server builds its pattern the same way
//: (QuantRule, asked by HubMemory::quant_of); contract/hf_quant.json is the one table both copies are run against.
const QUANT_ESCAPE = (word) => word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
const QUANT_PREFIX_PART = PREFIXES.length ? `(?:${PREFIXES.map((p) => QUANT_ESCAPE(`${p.text}-`)).join("|")})?` : "";
const QUANT_IN_NAME_RE = new RegExp(
  `\\b(${QUANT_PREFIX_PART}(?:${[...QUANT_BASES].sort((a, b) => b.length - a.length).map(QUANT_ESCAPE).join("|")}))\\b`, "i");
//: The tail the parts of a split GGUF carry ("-00003-of-00006"): no part of the quant, which is why it is cut off before
//: the name is read (HubMemory::quant_of). contract/hf_quant.json is the one table both copies are run against.
const SHARD_TAIL_RE = /-\d{5}-of-\d{5}(?=\.gguf$)/i;
//: How bad a copy's standing is: a row of parts shows its worst part.
const FRESH_ORDER = { size: 3, date: 3, unknown: 2, same: 1 };
//: What a verify of a checkpoint can find besides a file that matches, worst first, with the
//: word that counts it. A file the hub gave no hash for ("size-only") matched by size, which is
//: not a match: it is counted apart and the mark stays a "?".
const CHECKPOINT_FINDINGS = [["differs", "ckDiffers"], ["wrong-size", "ckWrongSize"], ["missing", "ckMissing"],
  ["unreadable", "ckUnreadable"], ["size-only", "ckSizeOnly"]];
//: The findings that say the copy is not what the hub has.
const CHECKPOINT_WRONG = ["differs", "wrong-size", "missing"];
//: How many file names a copy's tooltip lists for one finding before it says "…".
const CHECKPOINT_NAMES = 8;

export class HfQuant {
  // The vendor prefixes the dictionary knows, with the reading's words (QuantName's chips and legend ask here).
  static prefixes() {
    return PREFIXES;
  }

  // The name without its vendor prefix (UD-IQ4_XS → IQ4_XS): the base scheme the bits table knows, so a prefixed quant is
  // weighed as its base (issue #73). A name with no known prefix is itself. Uppercase, as the bits table reads it. The one
  // home of the prefix rule: QuantName delegates here, beside the vocabulary that carries the prefixed labels (issue #217).
  static base(quant) {
    const q = String(quant || "").toUpperCase();
    const dash = q.indexOf("-");
    if (dash > 0 && PREFIXES.some((p) => p.text === q.slice(0, dash))) return q.slice(dash + 1);
    return q;
  }

  // Unknown quants rank above the "low" line: better shown than hidden. A prefixed quant ranks as its base.
  static rank(quant) {
    if (!quant) return 5;
    const q = HfQuant.base(quant);
    if (QUANT_RANK[q] !== undefined) return QUANT_RANK[q];
    for (const [re, value] of [[/^IQ1_/, 0.6], [/^IQ2_/, 1.5], [/^IQ3_/, 2.8], [/^Q2_/, 2], [/^Q3_/, 3.5], [/^IQ4_/, 3.9]]) {
      if (re.test(q)) return value;
    }
    return 5;
  }

  //: Which quality band a quant stands in — the one verdict the caravan makes about its weights, and the only
  //: place it is made (scripts/check_quant_band.py holds the pages and the chips to asking here). By the
  //: AVERAGE bits the table above holds, not by the digit in the name (issue #274). "" for a name the table
  //: weighs nothing for: no verdict is said, rather than one guessed from the nearest number.
  static band(quant) {
    const q = HfQuant.base(quant);
    if (FLOAT_BITS[q] !== undefined) return "quantsQualityRef";
    const avg = HfQuant.avgBits(q);
    if (avg == null) return "";
    return BAND_FLOORS.filter(([, floor]) => avg >= floor).pop()[0];
  }

  //: A quant that loses too much to be a first choice — the low band, the same verdict the page's Band column
  //: says. It used to be a regex over the letters of a name, beside the numbers that say it (issue #274):
  //: /hf dimmed and folded by the letters, /quants wrote a word by the digit, and the two disagreed at 3.8.
  static isLow(quant) {
    return HfQuant.band(quant) === "quantsQualityLow";
  }

  static bits(quant) {
    const q = HfQuant.base(quant);
    if (FLOAT_BITS[q] !== undefined) return FLOAT_BITS[q];
    if (q === "NVFP4" || q === "MXFP4") return 4;
    const match = q.match(/^I?Q(\d)/);
    return match ? Number(match[1]) : 0;
  }

  // The average bits per weight the rank table holds (Q4_K_S 4.2, IQ4_XS 3.8…) — the one table
  // /quants prints and the one the quality band is keyed by. A prefixed quant is weighed as its base (issue #73);
  // a base the table does not know is null, an absence, not a zero. The float formats are their own precision:
  // the rank's F16 number is an order, not a depth.
  static avgBits(quant) {
    const q = HfQuant.base(quant);
    if (FLOAT_BITS[q] !== undefined) return FLOAT_BITS[q];
    return QUANT_RANK[q] ?? null;
  }

  // Every quant the table knows, in its order: low bits first, full precision last.
  static known() {
    return Object.keys(QUANT_RANK);
  }

  static fromName(name) {
    const match = QUANT_IN_NAME_RE.exec(String(name || "").replace(SHARD_TAIL_RE, ""));
    return match ? match[0].toUpperCase() : "";
  }
}

export class HfRepoView {
  // The repository's files, shaped for the page: quant rows grouped by bits,
  // companions, and model files with no quant at all.
  static shape(facts) {
    const files = facts.files || [];
    const rows = new Map();
    const loose = [];
    const companions = [];
    for (const f of files) {
      // A companion is any file the server's rule does not call a model (#169: the page kept its own list of three kinds, and the
      // tokenizer of LFM2.5-Audio, which the library has hidden since #146, stood here as a model with a Q8_0 badge of its own).
      if (f.kind !== "model") { companions.push(f); continue; }
      if (!f.quant) { loose.push(f); continue; }
      if (!rows.has(f.quant)) rows.set(f.quant, { quant: f.quant, files: [] });
      rows.get(f.quant).files.push(f);
    }
    const quants = [...rows.values()].map((row) => {
      row.files.sort((a, b) => String(a.name).localeCompare(String(b.name)));
      row.size = row.files.reduce((sum, f) => sum + (Number(f.size) || 0), 0);
      row.rank = HfQuant.rank(row.quant);
      row.bits = HfQuant.bits(row.quant);
      row.low = HfQuant.isLow(row.quant);
      row.date = row.files.map((f) => f.date || "").sort().pop() || "";
      return row;
    }).sort((a, b) => (b.rank - a.rank) || (b.size - a.size));
    const groups = [];
    for (const row of quants) {
      let group = groups.find((g) => g.bits === row.bits);
      if (!group) {
        group = { bits: row.bits, rows: [] };
        groups.push(group);
      }
      group.rows.push(row);
    }
    groups.sort((a, b) => b.bits - a.bits);
    // A shelf of quants is folded away as "not a first choice" only when EVERY quant of it loses too much.
    // It used to be folded by a bit-depth number of its own, LOW_BITS, written beside the table: the whole
    // 3-bit shelf went away while Q3_K_XL stands on it at 3.8 average bits — a first choice by the very
    // numbers the shelf is sorted by (issue #274). A shelf with one honest row in it is shown; that row's
    // own marker is what says it loses. (The line that used to move a low row down to the low shelf could
    // not fire: a row the letters called low never had more than 3 bits by those same letters.)
    for (const group of groups) group.low = group.rows.length > 0 && group.rows.every((row) => row.low);
    return { groups, loose, companions };
  }

  // What goes with the chosen quants: every mmproj, and the one MTP nearest in
  // rank to the best chosen quant. Nothing chosen, nothing marked.
  static recommended(facts, pickedQuants) {
    const files = facts.files || [];
    if (!pickedQuants.length) return new Set();
    const target = Math.max(...pickedQuants.map((q) => HfQuant.rank(q)));
    let best = Infinity;
    let bestRank = -Infinity;
    let mtp = null;
    for (const f of files) {
      if (f.kind !== "mtp") continue;
      const rank = HfQuant.rank(HfQuant.fromName(f.name));
      const diff = Math.abs(rank - target);
      // Equally near: the better head, since a draft that is too coarse costs
      // accepted tokens and one that is too fine only costs a few megabytes.
      if (diff < best || (diff === best && rank > bestRank)) {
        best = diff;
        bestRank = rank;
        mtp = f.path;
      }
    }
    const out = new Set(files.filter((f) => f.kind === "mmproj").map((f) => f.path));
    if (mtp) out.add(mtp);
    return out;
  }

  // How our copy of one file stands against HF: a hash result wins over the
  // size-and-date guess.
  static fresh(facts, file, verified) {
    const meta = (facts.localFiles || {})[file.name];
    const check = verified && verified[file.name];
    if (check) {
      const state = { same: "same", differs: "size", unknown: "unknown", unreadable: "unknown" }[check.state] || "unknown";
      return { state, detail: compareLocalFile(meta, file).detail, verified: check.state };
    }
    return compareLocalFile(meta, file);
  }

  static freshTitle(fresh) {
    const d = fresh.detail || {};
    const ours = `${hfT("freshOurs")}: ${d.localSize ? HfFormat.bytes(d.localSize) : "?"}${d.localDate ? ` · ${d.localDate}` : ""}`;
    const theirs = `${hfT("freshTheirs")}: ${d.remoteSize ? HfFormat.bytes(d.remoteSize) : "?"}${d.remoteDate ? ` · ${d.remoteDate}` : ""}`;
    let head;
    if (fresh.verified) {
      head = { same: hfT("verifiedSame"), differs: hfT("verifiedDiffers"), unknown: hfT("verifiedUnknown"), unreadable: hfT("verifiedUnreadable") }[fresh.verified] || hfT("verifiedUnknown");
    } else {
      head = { size: hfT("freshSize"), date: hfT("freshDate"), unknown: hfT("freshUnknown"), same: hfT("freshSame") }[fresh.state] || "";
    }
    return `${head}\n${ours}\n${theirs}`;
  }

  static freshWord(state) {
    if (state === "size" || state === "date") return hfT("freshWordDiffers");
    if (state === "unknown") return hfT("freshWordUnknown");
    return hfT("freshWordSame");
  }

  // The colour class of a standing: another build is amber, whatever made it so.
  static freshClass(fresh) {
    return fresh.state === "size" || fresh.state === "date" ? "is-differs" : `is-${fresh.state}`;
  }

  // How one copy of a checkpoint stands after a verify, or null while it says nothing yet: a
  // copy still being read has counts that would read as a whole one. The mark follows the worst
  // finding, whatever its kind: a file that is missing and a file that differs both mean "not
  // what HF has". A copy with nothing wrong but something not proved by hash ("size-only",
  // "unreadable") is a "?", never a "✓".
  static copyCheck(copy) {
    const summary = (copy && copy.summary) || {};
    if (!summary.files || summary.pending) return null;
    const rows = copy.files || {};
    const parts = [{ state: "same", text: hfT("ckSame", { n: Number(summary.same) || 0, total: summary.files }), names: [] }];
    for (const [state, key] of CHECKPOINT_FINDINGS) {
      if (summary[state] > 0) parts.push({ state, text: hfT(key, { n: summary[state] }), names: Object.keys(rows).filter((path) => rows[path].state === state) });
    }
    const wrong = CHECKPOINT_WRONG.some((state) => summary[state] > 0);
    const unproven = summary.unreadable > 0 || summary["size-only"] > 0;
    const folder = String(copy.folder || "");
    return { folder, label: folder.split("/").pop(), state: wrong ? "size" : unproven ? "unknown" : "same", parts };
  }

  // The worst standing among the local parts of one row decides the row.
  static rowFresh(facts, row, verified) {
    let worst = null;
    for (const f of row.files) {
      if (!facts.localNames || !facts.localNames.has(f.name)) continue;
      const fresh = HfRepoView.fresh(facts, f, verified);
      if (!worst || (FRESH_ORDER[fresh.state] || 0) > (FRESH_ORDER[worst.state] || 0)) worst = fresh;
    }
    return worst;
  }

  // A copy in a library — a move carried it to a NAS share — held against
  // Hugging Face the same way as ours: by size and day. The first library's
  // copy is compared; the places name every library holding one.
  static libraryFresh(facts, file) {
    const copies = facts.inLibrary(file.name);
    if (!copies.length) return null;
    return { ...compareLocalFile(copies[0], file), places: copies.map((copy) => copy.store.name) };
  }

  // A row of parts in libraries: the worst part's standing, every library named.
  static rowLibraryFresh(facts, row) {
    let worst = null;
    const places = new Set();
    for (const f of row.files) {
      const fresh = HfRepoView.libraryFresh(facts, f);
      if (!fresh) continue;
      fresh.places.forEach((place) => places.add(place));
      if (!worst || (FRESH_ORDER[fresh.state] || 0) > (FRESH_ORDER[worst.state] || 0)) worst = fresh;
    }
    return worst ? { ...worst, places: [...places] } : null;
  }

  // Whether we already have a file, and where: "disk" (this one), "library" (one a move carried it to) or null. A copy that is the
  // build HF has now, or whose standing cannot be told (a "?"), is not downloaded again: the box on it stays empty and shut (the
  // owner, 2026-10-18: "do not let the box be ticked on files that are already downloaded here, so as not to download them twice").
  // A copy that differs from HF's — by size, by date or by a verify, the ⇪ — is the one case left: a newer build can still be
  // downloaded over it, after the page's question.
  static haveIt(facts, file, verified) {
    const settled = (fresh) => !!fresh && !DIFFERS.includes(fresh.state);
    if (facts.localNames && facts.localNames.has(file.name) && settled(HfRepoView.fresh(facts, file, verified))) return "disk";
    return settled(HfRepoView.libraryFresh(facts, file)) ? "library" : null;
  }

  // The parts of a row still to get: the ones we do not have, or have in another build.
  static rowOpen(facts, row, verified) {
    return row.files.filter((f) => !HfRepoView.haveIt(facts, f, verified));
  }

  // A row is chosen when it has parts left to get and every one of them is ticked: a row we have whole is never chosen.
  static rowOn(facts, row, picked, verified) {
    const open = HfRepoView.rowOpen(facts, row, verified);
    return open.length > 0 && open.every((f) => picked.has(f.path));
  }

  // The words on a shut box: where the copy is. This disk comes first, as it does in the column beside the box.
  static haveNote(facts, files, verified) {
    if (files.some((f) => HfRepoView.haveIt(facts, f, verified) === "disk")) return hfT("onDiskNoPick");
    const places = new Set(files.flatMap((f) => (HfRepoView.libraryFresh(facts, f) || { places: [] }).places));
    return hfT("inLibraryNoPick", { places: [...places].join(", ") });
  }

  // `comments` draws the owner's comment on the repository's model (HfComments), under its name. `fits` reads the marks of the engine IDs,
  // their table, the registry rows, the picker and who may change them (issue #720) — a live reading of the page's: a mark kept since is drawn.
  constructor({ bench, catalog, comments, fits = () => ({ fits: null, ids: null, runners: [], picker: null, editable: false }) }) {
    this.bench = bench;
    this.catalog = catalog;
    this.comments = comments;
    this.fits = fits;
  }

  // state: { picks: Set of paths, lowOpen: Set of bits, benchOpen, treeOpen,
  //          otherOpen, verify: { running, pct } | null, verified: {name: {state}},
  //          loading, error }
  html(facts, state) {
    if (!facts) return `<div class="hfp-empty">${escapeHtml(hfT("selectRepo"))}</div>`;
    const head = this.headHtml(facts, state);
    if (state.error) return `${head}<div class="hfp-error">${escapeHtml(state.error)}</div>`;
    if (!facts.files) return `${head}<div class="hfp-empty">${escapeHtml(hfT("loading"))}</div>`;
    // The full benchmark panel scrolls with the files: in the sticky header a
    // panel of five groups would cover the files it is meant to explain.
    const panel = state.benchOpen ? this.bench.panelHtml(facts.id) : "";
    return `${head}<div class="hfp-repo-body">${panel}${this.checkpointHtml(facts, state)}${this.filesHtml(facts, state)}`
      + `${this.otherWeightsHtml(facts, state)}${this.cardsHtml(facts, state)}</div>`;
  }

  headHtml(facts, state) {
    const fav = this.catalog.isFavorite(facts.id);
    const hasLocal = facts.verifiable;
    const verifyLabel = state.verify && state.verify.running
      ? (state.verify.pct ? hfT("verifyPct", { pct: state.verify.pct }) : hfT("verifyRunning")) : hfT("verifyBtn");
    const verify = hasLocal
      ? `<button type="button" class="hfp-btn" data-act="verify" data-t="hf-verify" title="${escapeHtml(hfT("verifyTitle"))}"${state.verify && state.verify.running ? " disabled" : ""}>${escapeHtml(verifyLabel)}</button>`
      : "";
    const meta = [`${CaravanIcon.html("downloads")} ${facts.countLabel("downloads")}`, `${CaravanIcon.html("like-count")} ${facts.countLabel("likes")}`];
    if (facts.paramsLabel) meta.push(`<b class="hfp-params">${escapeHtml(facts.paramsLabel)}</b>`);
    // Created, when the search said so; a favorite saved without it would
    // only repeat the "updated" date beside it.
    if (facts.record.createdAt) meta.push(`<span title="${escapeHtml(facts.record.createdAt)}">${escapeHtml(hfText.ago(facts.record.createdAt))}</span>`);
    if (facts.meta && facts.meta.lastModified) {
      meta.push(`<span title="${escapeHtml(facts.meta.lastModified)}">${escapeHtml(hfT("updatedAgo", { ago: hfText.ago(facts.meta.lastModified) }))}</span>`);
    }
    return `<header class="hfp-repo-head">`
      + `<div class="hfp-line"><h2 class="hfp-repo-name">${this.nameHtml(facts)}</h2>`
      + `<button type="button" class="hfp-star${fav ? " is-on" : ""}" data-act="star" data-t="hf-repo-star" aria-pressed="${fav}" title="${escapeHtml(hfT(fav ? "favRemove" : "favAdd"))}" aria-label="${escapeHtml(hfT(fav ? "favRemove" : "favAdd"))}">${fav ? CaravanIcon.html("favorite") : CaravanIcon.html("favorite-add")}</button>`
      + `<span class="grow"></span>${verify}</div>`
      + this.comments.html(facts.id, "repo")
      + this.enginesHtml(facts)
      + `<div class="hfp-repo-sub"><span class="hfp-meta">${meta.join(`<span class="hfp-dot">·</span>`)}</span>${this.badgesHtml(facts)}</div>`
      + this.bench.stripHtml(facts.id, !!state.benchOpen)
      + `</header>`;
  }

  // The engine IDs the repository's model is marked for (issue #720, model-fits.js): a chip a mark with its ×, and «+ Engine ID» with its
  // picker; a viewer sees the chips alone. A reading that brought no table of engine IDs draws nothing; the marks are kept by the model's
  // folder, the same the list's chips, /models and a machine's page read.
  enginesHtml(facts) {
    const { fits, ids, runners, picker, editable } = this.fits(), model = HfDownloads.modelOf(facts.id);
    const html = ModelFits.editHtml(model, ModelFits.of(fits, model), ids, runners, hfT, { language: hfText.lang, day: ModelFits.day(hfText.lang), picker, hook: "hf-fits", editable });
    return html ? `<div class="hfp-engine-row">${html}</div>` : "";
  }

  nameHtml(facts) {
    return facts.id.includes("/")
      ? `<span class="hfp-author">${escapeHtml(facts.author)}/</span>${escapeHtml(facts.model)}`
      : escapeHtml(facts.id);
  }

  badgesHtml(facts) {
    const out = [];
    if (facts.format) out.push(`<span class="hfp-badge is-fmt">${escapeHtml(facts.format)}</span>`);
    const labels = { it: `${CaravanIcon.html("instruct")} it`, vision: `${CaravanIcon.html("vision")} vision`, audio: `${CaravanIcon.html("audio")} audio`, mmproj: `${CaravanIcon.html("projector")} mmproj`, mtp: `${CaravanIcon.html("mtp")} mtp`, uncensored: `${CaravanIcon.html("uncensored")} uncensored` };
    for (const cap of facts.capabilities()) out.push(`<span class="hfp-badge is-${cap}">${labels[cap]}</span>`);
    return `<span class="hfp-badges">${out.join("")}</span>`;
  }

  // A safetensors checkpoint is one artifact: the whole folder downloads
  // together into <model>/<author>/<FORMAT>/. After a verify, one line per copy
  // on the disk says how it stands — a count of each finding, not a row per file:
  // a checkpoint has dozens of small files, and the names go in the tooltip.
  // A row of a package's table of models that lists the repository (#437, issue #441) is one folder too, the one its runner reads — a
  // Whisper model's CTranslate2 folder, an NLLB checkpoint (#228), a Qwen4 build of Strata's table (#529): the server names it
  // (`folder`), and says why when the repository is no whole model by the table's rule. The row and its button carry the folder.
  checkpointHtml(facts, state = {}) {
    const verified = (state.verifiedCheckpoints || []).map((copy) => this.copyCheckHtml(copy)).join("");
    return facts.checkpoints.map((checkpoint) => this.downloadFolderHtml(checkpoint)).join("") + verified;
  }

  downloadFolderHtml(checkpoint) {
    if (checkpoint.error) return `<p class="hfp-note">${escapeHtml(checkpoint.error)}</p>`;
    if (!checkpoint.whole) return "";
    const table = checkpoint.kind === "table";
    const folder = table ? ` data-folder="${escapeHtml(checkpoint.folder)}"` : "";
    // A table that lists files names no format: no badge then, and the row is called by the word of its runner's field.
    const badge = checkpoint.format ? `<span class="hfp-badge is-fmt">${escapeHtml(checkpoint.format)}</span>` : "";
    const title = hfT("stTitle", { format: table ? checkpoint.name : checkpoint.kind, n: checkpoint.files.length });
    return `<div class="hfp-checkpoint" data-t="hf-checkpoint" data-t-id="${escapeHtml(table ? checkpoint.folder : checkpoint.kind)}">`
      + badge
      + `<span class="hfp-checkpoint-name">${escapeHtml(title)}</span>`
      + `<span class="hfp-num">${escapeHtml(HfFormat.bytes(checkpoint.totalSize))}</span><span class="grow"></span>`
      + `<button type="button" class="hfp-btn" data-act="checkpoint" data-kind="${checkpoint.kind}"${folder} data-t="hf-checkpoint-download" aria-label="${escapeHtml(`${hfT("a11yDownloadCheckpoint")}: ${checkpoint.name}`)}">${CaravanIcon.html("download")} ${escapeHtml(hfT("a11yStartDownload"))}</button></div>`;
  }

  copyCheckHtml(copy) {
    const check = HfRepoView.copyCheck(copy);
    if (!check) return "";
    const more = (names) => names.slice(0, CHECKPOINT_NAMES).join(", ") + (names.length > CHECKPOINT_NAMES ? ", …" : "");
    const title = [check.folder, ...check.parts.filter((part) => part.names.length).map((part) => `${part.text}: ${more(part.names)}`)].join("\n");
    const mark = `<span class="hfp-fresh ${HfRepoView.freshClass(check)} is-verified">${freshMark(check)}</span>`;
    return `<p class="hfp-note" data-t="hf-checkpoint-verified" data-t-id="${escapeHtml(check.folder)}" title="${escapeHtml(title)}">`
      + `${mark} ${escapeHtml(check.label)} · ${escapeHtml(check.parts.map((part) => part.text).join(" · "))}</p>`;
  }

  filesHtml(facts, state) {
    const shape = HfRepoView.shape(facts);
    if (!shape.groups.length && !shape.loose.length && !shape.companions.length) {
      return facts.checkpoints.length ? "" : `<div class="hfp-empty">${escapeHtml(hfT("noGguf"))}</div>`;
    }
    const picked = new Set(state.picks || []);
    const pickedQuants = shape.groups.flatMap((g) => g.rows).filter((row) => HfRepoView.rowOn(facts, row, picked, state.verified)).map((row) => row.quant);
    const rec = HfRepoView.recommended(facts, pickedQuants);
    let body = "";
    for (const group of shape.groups) {
      const open = !group.low || (state.lowOpen && state.lowOpen.has(group.bits));
      if (group.low) {
        const names = group.rows.map((r) => r.quant).join(", ");
        body += `<tr class="hfp-bits is-low"><td colspan="7"><button type="button" class="hfp-fold" data-act="low" data-bits="${group.bits}" data-t="hf-low-toggle" data-t-id="${group.bits}" aria-expanded="${open}">`
          + `${open ? CaravanIcon.html("down") : CaravanIcon.html("right")} ${escapeHtml(hfT("bitsLow", { n: group.bits || "?", count: group.rows.length }))}`
          + `${open ? "" : ` <span class="hfp-fold-names">${escapeHtml(names)}</span>`}</button></td></tr>`;
      } else {
        body += `<tr class="hfp-bits"><td colspan="7">${escapeHtml(hfT("bitsGroup", { n: group.bits || "?" }))}</td></tr>`;
      }
      if (open) body += group.rows.map((row) => this.quantRowHtml(facts, row, picked, state)).join("");
    }
    if (shape.loose.length) {
      body += `<tr class="hfp-bits"><td colspan="7">${escapeHtml(hfT("noQuantGroup"))}</td></tr>`;
      body += shape.loose.map((f) => this.fileRowHtml(facts, f, picked, rec, state)).join("");
    }
    let html = shape.groups.length || shape.loose.length ? this.tableHtml(body) + this.quantHelpHtml() : "";
    if (shape.companions.length) {
      const note = pickedQuants.length ? hfT("companionsFor", { quant: pickedQuants.join(", ") }) : hfT("companionsPick");
      html += `<div class="hfp-sect"><span>${escapeHtml(hfT("companionsTitle"))}</span><em>· ${escapeHtml(note)}</em></div>`;
      html += this.tableHtml(shape.companions.map((f) => this.fileRowHtml(facts, f, picked, rec, state)).join(""), false);
      html += `<p class="hfp-note">${escapeHtml(hfT("companionsWhere"))}</p>`;
      if (!shape.groups.length && !shape.loose.length) html += this.quantHelpHtml();
    }
    return html;
  }

  // The way to the page that reads a quant's name aloud (issue #17): it stands right under the
  // codes it explains, and under the companions when they are the only files.
  quantHelpHtml() {
    return `<p class="hfp-note hfp-quants-help"><a class="hfp-link" href="/quants" data-t="hf-quants-help">${escapeHtml(hfT("quantsHelpLink"))}</a></p>`;
  }

  tableHtml(body, head = true) {
    const cols = `<colgroup><col class="c-check"><col class="c-quant"><col class="c-file"><col class="c-size"><col class="c-disk"><col class="c-date"><col class="c-del"></colgroup>`;
    const thead = head ? `<thead><tr><th></th><th>${escapeHtml(hfT("colQuant"))}</th><th>${escapeHtml(hfT("colFile"))}</th><th class="r">${escapeHtml(hfT("colSize"))}</th><th>${escapeHtml(hfT("colDisk"))}</th><th>${escapeHtml(hfT("colDate"))}</th><th></th></tr></thead>` : "";
    return `<table class="hfp-files">${cols}${thead}<tbody>${body}</tbody></table>`;
  }

  // Where we have the file and how it stands against HF: this disk first, then
  // 📚 for a library's copy — with the word only when this disk has none.
  // `fetchPaths`: the paths of this row whose copy differs from HF — beside the ⇪ stands "fetch new", the same button /models
  // has (issue #266), so the operator need not tick the row and run the general download to update one file.
  diskCellHtml(fresh, library = null, fetchPaths = null) {
    const cls = HfRepoView.freshClass;
    const parts = [];
    if (fresh) {
      parts.push(`<span class="hfp-fresh ${cls(fresh)}${fresh.verified ? " is-verified" : ""}" title="${escapeHtml(HfRepoView.freshTitle(fresh))}">`
        + `${freshMark(fresh)} ${escapeHtml(HfRepoView.freshWord(fresh.state))}</span>`);
      if (fetchPaths && fetchPaths.length && DIFFERS.includes(fresh.state)) {
        parts.push(`<button type="button" class="hfp-fetch-new" data-act="fetch-new" data-paths="${escapeHtml(JSON.stringify(fetchPaths))}"`
          + ` data-t="hf-fetch-new" data-t-id="${escapeHtml(fetchPaths[0])}" title="${escapeHtml(hfT("mdlStagedGetTip"))}">${escapeHtml(hfT("mdlStagedGet"))}</button>`);
      }
    }
    if (library) {
      const title = `${hfT("inLibrary", { places: library.places.join(", ") })}\n${HfRepoView.freshTitle(library)}`;
      parts.push(`<span class="hfp-fresh hfp-in-lib ${cls(library)}" data-t="hf-file-in-library" title="${escapeHtml(title)}">`
        + `${CaravanIcon.html("library")} ${freshMark(library)}${fresh ? "" : ` ${escapeHtml(HfRepoView.freshWord(library.state))}`}</span>`);
    }
    return parts.join(" ");
  }

  quantRowHtml(facts, row, picked, state) {
    const open = HfRepoView.rowOpen(facts, row, state.verified);
    const on = HfRepoView.rowOn(facts, row, picked, state.verified);
    const shut = open.length === 0;
    const note = shut ? ` title="${escapeHtml(HfRepoView.haveNote(facts, row.files, state.verified))}"` : "";
    const fresh = HfRepoView.rowFresh(facts, row, state.verified);
    const library = HfRepoView.rowLibraryFresh(facts, row);
    const differsPaths = row.files.filter((f) => DIFFERS.includes((HfRepoView.fresh(facts, f, state.verified) || {}).state)).map((f) => f.path);
    const local = row.files.filter((f) => facts.localNames && facts.localNames.has(f.name));
    const paths = JSON.stringify(open.map((f) => f.path));
    const cls = ["hfp-q", on ? "is-picked" : "", local.length ? "is-local" : library ? "is-library" : "", row.low ? "is-low" : ""].filter(Boolean).join(" ");
    const del = local.length
      ? `<button type="button" class="hfp-icon-btn" data-act="delete" data-names="${escapeHtml(JSON.stringify(local.map((f) => f.name)))}" data-t="hf-file-delete" data-t-id="${escapeHtml(local[0].name)}" title="${escapeHtml(hfT("deleteLocalTitle"))}" aria-label="${escapeHtml(hfT("deleteLocalTitle"))}">${CaravanIcon.html("delete")}</button>`
      : "";
    const parts = row.files.length > 1 ? ` <span class="hfp-parts">×${row.files.length}</span>` : "";
    return `<tr class="${cls}" data-t="hf-quant" data-t-id="${escapeHtml(row.quant)}">`
      + `<td${note}><input type="checkbox" class="hfp-check" data-act="pick" data-paths="${escapeHtml(paths)}" data-t="hf-file-check" data-t-id="${escapeHtml(row.files[0].path)}"${on ? " checked" : ""}${shut ? " disabled" : ""} aria-label="${escapeHtml(`${hfT("selectForDownload")}: ${row.quant}`)}"${note}></td>`
      + `<td class="q">${escapeHtml(row.quant)}${parts}</td>`
      + `<td class="fn" title="${escapeHtml(row.files.map((f) => f.path).join("\n"))}">${escapeHtml(row.files[0].name)}</td>`
      + `<td class="r">${escapeHtml(HfFormat.bytes(row.size))}</td>`
      + `<td>${this.diskCellHtml(fresh, library, differsPaths)}</td>`
      + `<td class="hfp-muted" title="${escapeHtml(row.date)}">${escapeHtml(hfText.ago(row.date))}</td>`
      + `<td>${del}</td></tr>`;
  }

  fileRowHtml(facts, f, picked, rec, state) {
    const shut = !!HfRepoView.haveIt(facts, f, state.verified);
    const note = shut ? ` title="${escapeHtml(HfRepoView.haveNote(facts, [f], state.verified))}"` : "";
    const on = !shut && picked.has(f.path);
    const local = facts.localNames && facts.localNames.has(f.name);
    const fresh = local ? HfRepoView.fresh(facts, f, state.verified) : null;
    const library = HfRepoView.libraryFresh(facts, f);
    const differsPaths = fresh && DIFFERS.includes(fresh.state) ? [f.path] : [];
    const isRec = rec.has(f.path);
    const cls = ["hfp-q", on ? "is-picked" : "", local ? "is-local" : library ? "is-library" : "", isRec ? "is-rec" : ""].filter(Boolean).join(" ");
    const kind = f.kind === "mmproj" ? `${CaravanIcon.html("projector")} mmproj` : f.kind === "mtp" ? `${CaravanIcon.html("mtp")} mtp` : escapeHtml(f.kind);
    const del = local
      ? `<button type="button" class="hfp-icon-btn" data-act="delete" data-names="${escapeHtml(JSON.stringify([f.name]))}" data-t="hf-file-delete" data-t-id="${escapeHtml(f.name)}" title="${escapeHtml(hfT("deleteLocalTitle"))}" aria-label="${escapeHtml(hfT("deleteLocalTitle"))}">${CaravanIcon.html("delete")}</button>`
      : "";
    return `<tr class="${cls}" data-t="hf-file" data-t-id="${escapeHtml(f.path)}">`
      + `<td${note}><input type="checkbox" class="hfp-check" data-act="pick" data-paths="${escapeHtml(JSON.stringify([f.path]))}" data-t="hf-file-check" data-t-id="${escapeHtml(f.path)}"${on ? " checked" : ""}${shut ? " disabled" : ""} aria-label="${escapeHtml(`${hfT("selectForDownload")}: ${f.name}`)}"${note}></td>`
      + `<td class="q">${f.kind === "model" ? escapeHtml(f.quant || "—") : `<span class="hfp-badge is-${escapeHtml(f.kind)}">${kind}</span>`}</td>`
      + `<td class="fn" title="${escapeHtml(f.path)}">${escapeHtml(f.name)}</td>`
      + `<td class="r">${escapeHtml(HfFormat.bytes(f.size))}</td>`
      + `<td>${this.diskCellHtml(fresh, library, differsPaths)}${isRec ? ` <span class="hfp-rec">${escapeHtml(hfT("recLabel"))}</span>` : ""}</td>`
      + `<td class="hfp-muted" title="${escapeHtml(f.date || "")}">${escapeHtml(hfText.ago(f.date))}</td>`
      + `<td>${del}</td></tr>`;
  }

  // The weights of a format the caravan does not read (issue #483): the `.gguf_file` Engram tables of a repository, its `.onnx` or `.bin`
  // weights when it holds no checkpoint — the server names them (`otherWeights`). Open, a box on each: they used to lie in the folded
  // grey card beside the licence, with no way to download them. The caravan does not list them on /models or start them, and the page
  // does not look for them on the disk: the note says so, and the table has no column of what we have, rather than an empty one that
  // would read as "not here". No weights, no section.
  otherWeightsHtml(facts, state) {
    const rows = (facts.meta && facts.meta.otherWeights) || [];
    if (!rows.length) return "";
    const picked = new Set(state.picks || []);
    const bytes = rows.reduce((sum, f) => sum + (Number(f.size) || 0), 0);
    const body = rows.map((f) => {
      const on = picked.has(f.path);
      return `<tr class="hfp-q${on ? " is-picked" : ""}" data-t="hf-other-weight" data-t-id="${escapeHtml(f.path)}">`
        + `<td><input type="checkbox" class="hfp-check" data-act="pick" data-paths="${escapeHtml(JSON.stringify([f.path]))}" data-t="hf-file-check" data-t-id="${escapeHtml(f.path)}"${on ? " checked" : ""} aria-label="${escapeHtml(`${hfT("selectForDownload")}: ${f.name}`)}"></td>`
        + `<td class="fn" title="${escapeHtml(f.path)}">${escapeHtml(f.name)}</td>`
        + `<td class="r">${escapeHtml(HfFormat.bytes(f.size))}</td></tr>`;
    }).join("");
    const cols = `<colgroup><col class="c-check"><col class="c-file"><col class="c-size"></colgroup>`;
    // Every one lands where a file with no quant does: the folder the download itself names.
    const folder = HfDownloads.destDir(facts.id, rows[0]);
    return `<div class="hfp-sect" data-t="hf-other-weights"><span>${escapeHtml(hfT("otherWeightsTitle"))}</span>`
      + `<em>· ${rows.length} · ${escapeHtml(HfFormat.bytes(bytes))}</em></div>`
      + `<table class="hfp-files">${cols}<tbody>${body}</tbody></table>`
      + `<p class="hfp-note">${escapeHtml(hfT("otherWeightsNote", { folder }))}</p>`;
  }

  // The model tree and the other files: folded cards under the files, each a
  // button, so a redraw never loses what was open.
  cardsHtml(facts, state) {
    const tree = facts.tree;
    const cards = [];
    if (tree && ((tree.quantizations || []).length || (tree.siblings || []).length)) {
      const q = tree.quantizations || [];
      const s = tree.siblings || [];
      let body = "";
      if (state.treeOpen) {
        body = this.treeListHtml(hfT("treeQuants"), q) + this.treeListHtml(hfT("treeSiblings", { base: tree.base || "" }), s);
      }
      cards.push(`<div class="hfp-card"><button type="button" class="hfp-fold" data-act="tree" data-t="hf-tree-toggle" aria-expanded="${!!state.treeOpen}">`
        + `${state.treeOpen ? CaravanIcon.html("down") : CaravanIcon.html("right")} ${CaravanIcon.html("embedding")} ${escapeHtml(hfT("treeTitle"))} <span class="hfp-muted">· ${q.length + s.length}</span></button>${body}</div>`);
    }
    const others = (facts.meta && facts.meta.otherFiles) || [];
    if (others.length) {
      const bytes = others.reduce((sum, f) => sum + (Number(f.size) || 0), 0);
      const body = state.otherOpen
        ? `<div class="hfp-other">${others.map((f) => `<div class="hfp-other-row"><span>${escapeHtml(f.name)}</span><span class="hfp-num">${escapeHtml(HfFormat.bytes(f.size))}</span></div>`).join("")}</div>`
        : "";
      cards.push(`<div class="hfp-card is-grey"><button type="button" class="hfp-fold" data-act="other" data-t="hf-other-toggle" aria-expanded="${!!state.otherOpen}" aria-label="${escapeHtml(hfT("a11yOtherFiles"))}">`
        + `${state.otherOpen ? CaravanIcon.html("down") : CaravanIcon.html("right")} … ${escapeHtml(hfT("otherTitle"))} <span class="hfp-muted">· ${others.length} · ${escapeHtml(HfFormat.bytes(bytes))}</span></button>${body}</div>`);
    }
    return cards.length ? `<div class="hfp-cards">${cards.join("")}</div>` : "";
  }

  treeListHtml(title, items) {
    if (!items.length) return "";
    const rows = items.map((it) => `<button type="button" class="hfp-tree-row" data-act="open-repo" data-repo="${escapeHtml(it.id)}" data-t="hf-tree-repo" data-t-id="${escapeHtml(it.id)}" title="${escapeHtml(it.id)}">`
      + `<span class="hfp-badge is-fmt">${escapeHtml(it.format || "?")}</span><span class="hfp-tree-id">${escapeHtml(it.id)}</span>`
      + `<span class="hfp-muted">${CaravanIcon.html("downloads")} ${escapeHtml(HfFormat.count(it.downloads))}${it.likes ? ` · ${CaravanIcon.html("like-count")} ${escapeHtml(HfFormat.count(it.likes))}` : ""}</span></button>`).join("");
    return `<div class="hfp-tree"><div class="hfp-tree-title">${escapeHtml(title)} · ${items.length}</div>${rows}</div>`;
  }
}
