import { CaravanIcon } from "./caravan-icons.js";
// /models page: the models this controller can serve, wherever they lie. The
// side column chooses a place (drawn by model-stores.js) and a filter; the
// main column shows that place's summary and the tree of its files (model →
// author → quant → files) in columns — status, size here and in the library,
// age — with which cells use each file, downloads, moves (model-moves.js),
// renames inside a place (model-rename.js) and deletion of what nobody uses.
// Data: /api/models/unused (this disk), /api/model-stores/files (the
// libraries), /api/models/freshness, /api/hf/download/jobs, /api/model-notes, /api/engine-ids and /api/model-fits
// (one comment on each model, whatever its quants); deletion:
// /api/models/gc (refuses referenced files server-side too).
import { appConfirm, settleAppConfirm } from "./dialogs.js";
import { initDialogLlamas } from "./dialog-llamas.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { LIVE_STATES } from "./hf-downloads.js";
import { applyLanguage, applyTheme, initLanguage, lang, onLangChange, setupLangSelect, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { LibraryPath } from "./library-path.js";
import { ModelRating } from "./model-rating.js";
import { FitHands, FitPicker, ModelFits, ModelFitsReading } from "./model-fits.js";
import { ModelFacts } from "./model-facts.js";
import { ShelfWords } from "./model-places.js";
import { ModelImportUI } from "./model-import.js";
import { mountMoves } from "./model-moves.js";
import { RenamePlaces, RenameQuestion, RenameRule } from "./model-rename.js";
import { mountStores } from "./model-stores.js";
import { fetchQuestion as stagedQuestion, freshRowOf, stagedPost } from "./staged-fetch.js";
import { ui } from "./state.js";
import { $, api, escapeHtml, fmtGb, markPageState, toast, fillVersionChipFromHealth } from "./utils.js";
//: The controller's own models directory, as the stores registry names it.
const LOCAL_ID = "local";
//: The scope that shows every place at once.
const ALL = "all";

// The move tracker (model-moves.js), once mounted. Module-level because the
// tree and the selection bar both ask it: what a move says on each row, and
// what the move button says for the files picked now.
let moves = null;
// The stores the tree's ⇢ buttons were drawn for (see the stores' onChange).
let storesDrawn = "";
// The places panel. Module-level like `moves`, because every listing tells it
// what this disk now holds, and the tree asks it which place to show.
let stores = null;
// Whether the tree holds a drawn list (not "…", not an error): only then is
// there something worth keeping on screen while a refresh waits.
let treeDrawn = false;
// Refreshes started so far. Each one remembers its number, and an answer that
// lands after a newer refresh began is dropped instead of drawn.
let refreshes = 0;
// The last answers, kept so that another place, filter or name redraws the
// list without asking the server again.
let last = null;
// Who reads the page, as /api/auth/me says it: "admin" (also where the caravan has no accounts), "viewer", or "" while it is not known.
let role = "";
// The engine IDs each model is marked for (issue #720, model-fits.js): the page's reading of the marks, the picker open under «+ Engine ID»,
// and the presses on them. Only an admin changes a mark; anyone sees them.
const FITS = new FitHands({ reading: ModelFitsReading.PAGE, editable: () => role === "admin", redraw: () => { if (last) draw(); } });
// What the list shows besides the place: one filter of the side column (or
// none), the words typed into the name box, and what the models do and how long a
// context they take (model-facts.js; "" and 0 — any).
const view = { filter: "", query: "", job: "", window: 0 };
// The owner's texts on a model (rust/crates/admin/src/models/notes.rs, ModelFields): the description, as the comment on a model was called until
// 2026-10-31; the launch parameters its developer recommends; the owner's own word. `from` is its map in what /api/model-notes answers.
const NOTE_FIELDS = [
  { field: "note", from: "notes", mark: CaravanIcon.html("note"), head: "mdlFieldNote", add: "mdlNoteAdd", hint: "mdlNotePlaceholder",
    hooks: { box: 'data-t="models-note"', add: 'data-t="models-note-add"', edit: 'data-t="models-note-edit"', input: 'data-t="models-note-input"', save: 'data-t="models-note-save"', cancel: 'data-t="models-note-cancel"' } },
  { field: "params", from: "params", mark: CaravanIcon.html("build"), head: "mdlFieldParams", add: "mdlParamsAdd", hint: "mdlParamsPlaceholder",
    hooks: { box: 'data-t="models-params"', add: 'data-t="models-params-add"', edit: 'data-t="models-params-edit"', input: 'data-t="models-params-input"', save: 'data-t="models-params-save"', cancel: 'data-t="models-params-cancel"' } },
  { field: "comment", from: "comments", mark: CaravanIcon.html("comment"), head: "mdlFieldComment", add: "mdlCommentAdd", hint: "mdlCommentPlaceholder",
    hooks: { box: 'data-t="models-comment"', add: 'data-t="models-comment-add"', edit: 'data-t="models-comment-edit"', input: 'data-t="models-comment-input"', save: 'data-t="models-comment-save"', cancel: 'data-t="models-comment-cancel"' } },
];

// The comment being written on a model: whose it is and the words so far. They
// are kept here and not in the markup, because the tree is drawn anew after
// every answer and a box only the markup held would lose what was typed.
const noteEdit = { model: "", field: "note", draft: "" };
// The box was just opened: the next drawing puts the cursor in it.
let noteFocus = false;
// The branches that were open before a filter or a name narrowed the list.
// Narrowed, the list opens every branch it keeps — a match folded out of sight
// is a match not found — and clearing it gives back the branches that were
// open, instead of everything the narrowing opened.
let openBefore = null;

// The filters of the side column, in their order. What each keeps is decided
// in draw(), next to the data it reads.
const FILTERS = [
  { id: "moving", icon: CaravanIcon.html("moving"), key: "mdlFilterMoving", tone: "mv" },
  { id: "unused", icon: CaravanIcon.html("unused"), key: "mdlFilterUnused", tone: "warn" },
  { id: "used", icon: CaravanIcon.html("used"), key: "mdlFilterUsed", tone: "" },
  { id: "newer", icon: CaravanIcon.html("newer"), key: "mdlFilterNewer", tone: "" },
];

// The picked rows, as the counter and the move panel both read them. A folder
// (a Hugging Face cache, a safetensors checkpoint) is one row here as it is one
// item everywhere else: deleted whole, moved whole. It says so in `kind`, and
// the move's confirm counts those apart — "one item" and "six thousand files"
// are the same move, and the one about to press it should know which.
function pickedFiles() {
  return [...document.querySelectorAll("#mdlTree input[data-del-path]:checked")].map((el) => ({
    path: el.dataset.delPath, size: Number(el.dataset.size || 0), kind: el.dataset.kind || "" }));
}

function updatePicked() {
  const picked = pickedFiles();
  const bytes = picked.reduce((a, f) => a + f.size, 0);
  $("mdlPicked").textContent = picked.length ? `${picked.length} · ${fmtGb(bytes)}` : "";
  $("mdlDelete").disabled = !picked.length;
  // The bar floats over the list only while something is picked: two
  // disabled buttons hovering over every row would be in the way of reading.
  if ($("mdlFoot")) $("mdlFoot").hidden = !picked.length;
  if (moves) moves.syncButton();
}

// `force`: the libraries are listed again, not taken from their last look — a
// rename that ended changed a path there (the move tracker says so).
async function refresh({ force = false } = {}) {
  const tree = $("mdlTree");
  const mine = ++refreshes;
  // The tree stays on screen while the new answer travels. It used to be wiped
  // to "…" before the requests went out, and a move redraws the tree every
  // time a file arrives — while the library is being measured over a network
  // busy with that very copy. Seen live: "…" where seventy models had been,
  // for as long as the NAS took to answer. "…" is for the first load only,
  // when there is nothing to keep.
  if (!treeDrawn) paint(tree, `<p class="muted">…</p>`);
  let data, fresh = null, jobs = null, libs = null, notes = null, rows = null, ids = null;
  try {
    // Freshness comes from the SAVED watcher report, not a trip to HF on
    // every redraw: 75 files across 20 repositories would be 20 outbound
    // requests for a page that's opened to look at the disk.
    [data, fresh, jobs, libs, notes, rows, ids] = await Promise.all([
      api("/api/models/unused"),
      api("/api/models/freshness").catch(() => null),
      // Jobs live on the SERVER. So progress survives a page reload, is
      // visible in another tab, and shows downloads started from /hf.
      api("/api/hf/download/jobs").catch(() => null),
      // What the libraries hold: a model moved to the NAS is still one of the
      // caravan's models, and the tree is where models are looked for.
      api(force ? "/api/model-stores/files?force=1" : "/api/model-stores/files").catch(() => null),
      // The comments on the models. Not having them is not "no comments": the
      // page then offers no box to write one (see noteBlock), since a box that
      // opens empty over a comment it did not read would save over it.
      api("/api/model-notes").catch(() => null),
      // What each model does and the window its weights were trained with: the
      // cell editor's rows, which carry every GGUF's header (model-facts.js).
      // Not having them is not "no job": the two columns then say nothing.
      api("/api/models/rows").catch(() => null),
      // The engine IDs a model can be marked for, and the marks themselves (issue #720): not having them is not "no marks" — the rows then
      // draw none, and «+ Engine ID» is not offered.
      api("/api/engine-ids").catch(() => null),
      FITS.reading.read(true).catch(() => null),
    ]);
  } catch (err) {
    if (mine !== refreshes) return;
    paint(tree, `<p class="muted">${escapeHtml(String(err.message || err))}</p>`);
    treeDrawn = false;
    last = null;
    markPageState("error", err.message);
    return;
  }
  // A later refresh started while this one waited: its answer is newer, and
  // this one must not paint an older tree over it when it lands second.
  if (mine !== refreshes) return;
  if (!data.ok) {
    paint(tree, `<p class="muted">${escapeHtml(data.error || "models dir not found")}</p>`);
    treeDrawn = false;
    last = null;
    markPageState("error", data.error || "models dir not found");
    return;
  }
  // A refresh that could not read the comments keeps the ones it read last: they change rarely, and a box being typed in must not vanish.
  last = { data, fresh, jobs, libs, notes: notes || (last && last.notes) || null, rows: rows || (last && last.rows) || null,
           engineIds: ids?.ok && Array.isArray(ids.engineIds) ? ids.engineIds : (last?.engineIds ?? null) };
  const dlByPath = draw();
  // Polling starts ONLY when there's something to show, and stops on its own
  // once no downloads are left: a timer ticking over an empty page is work
  // with nothing to do.
  if (dlByPath.size) pollDownloads();
}

// Draws the list from the last answers, for the place, filter and name chosen
// now. Returns the downloads it drew, by path.
function draw() {
  if (!last) return new Map();
  const tree = $("mdlTree");
  const { data, fresh, jobs, libs, notes, rows: modelRows } = last;
  const words = view.query.trim().toLowerCase();
  const narrowed = !!(view.filter || words || view.job || view.window);
  // What lives in the markup is read at the moment it is replaced — AFTER the
  // answer, not before the request: a branch opened or a box ticked while the
  // data travelled survives the redraw too. Open branches, because the whole
  // tree is rebuilt and a pressed button deep inside it would otherwise
  // collapse everything; the selection, because a move redraws on every file
  // that arrives and a pick wiped each time would be picked again mid-thought.
  const openBranches = branchesToKeep(narrowed);
  const pickedBefore = new Set(pickedFiles().map((f) => f.path));
  const wasScrolled = typeof window !== "undefined" ? window.scrollY || 0 : 0;
  // On a wide screen the list scrolls in its own pane (models.html), and that pane is what keeps its place; on a narrow one, the page.
  const listPane = document.querySelector?.(".mdl-main");
  const listWasScrolled = Number(listPane?.scrollTop) || 0;
  const files = data.files || [];
  const totalBytes = files.reduce((a, f) => a + f.sizeBytes, 0);

  // Group flat rel-paths into model → author → quant → files. Each level also
  // rolls up the FRESHEST file age inside it — the collapsed row answers
  // "when was anything in here last touched" without expanding.
  // The key is the file's PATH, the same one data-t-id and the delete
  // checkbox already carry. By name, two quants of one repository are
  // indistinguishable: a live check found the same file in `Q5_K_M` and
  // `default`, and by name the tree lit up both rows with one verdict,
  // counting one divergence as two.
  // What's downloading right now: file path → how many bytes out of how
  // many. The same key as the tree row, so the bar is drawn ON ITS OWN file
  // no matter how many downloads run at once. Progress used to be a single
  // one for the whole page, and a second button press erased the first one's
  // reading.
  const dlByPath = downloadsByPath(jobs);
  const prevByPath = (fresh && fresh.prev) || {};
  const freshByPath = new Map();
  for (const repo of Object.values((fresh && fresh.repos) || {})) {
    for (const [key, row] of Object.entries(repo.files || {})) freshByPath.set(key, row);
  }
  const differsAt = (path) => {
    const row = freshByPath.get(path);
    return row && (row.state === "size" || row.state === "date") ? 1 : 0;
  };
  // The buttons live right on the file's row: looking for them anywhere else
  // after spotting a ⇪ here is an extra step at the exact moment the
  // decision is already made.
  const updateBtns = (path) => {
    // While a file is downloading, its row has no button at all: there's a
    // bar instead. A button next to an active download would be offering to
    // start what's already running.
    const dl = dlByPath.get(path);
    if (dl) return progressBar(path, dl);
    const st = prevByPath[path] || {};
    const row = freshByPath.get(path);
    const differs = row && (row.state === "size" || row.state === "date");
    const get = differs
      ? `<button class="mdl-mini get" type="button" data-t="models-staged-download"`
        + ` data-staged-get="${escapeHtml(path)}" title="${escapeHtml(t("mdlStagedGetTip"))}">`
        + `${escapeHtml(t("mdlStagedGet"))}</button>`
      : "";
    // The rollback shows only while the kept build is STILL THERE. It no
    // longer exists on HF, so the size next to it is the cost of the
    // decision, not decoration.
    return get + (st.prev ? prevBtn(path, st) : "");
  };
  // The previous build is no longer on HF — there's nowhere to get it back
  // from except this copy. So the rollback button shows while the copy
  // exists, with its size right next to it: freeing that space is also the
  // operator's decision.
  const prevBtn = (path, st) => `<button class="mdl-mini prev" type="button" data-t="models-staged-revert"`
    + ` data-staged-prev="${escapeHtml(path)}" title="${escapeHtml(t("mdlStagedPrevTip"))}">`
    + `${escapeHtml(t("mdlStagedPrev"))} · ${fmtGb(st.prevSize || 0)}</button>`;
  // What the libraries hold, path → its copies. A file only a library holds
  // takes its own place in the tree — the path is the same as it was here,
  // since a move keeps it.
  const libByPath = libraryFilesByPath(libs);
  const localPaths = new Set(files.map((f) => f.path));
  const libOnly = [...libByPath.entries()].filter(([path]) => !localPaths.has(path))
    .map(([path, copies]) => ({ path, sizeBytes: copies[0].size, ageDays: copies[0].ageDays,
      kind: copies[0].kind, runner: copies[0].runner, libraryOnly: true, copies }));
  // Models on their way (issue #47): a live download writes to a path neither
  // this disk nor a library holds yet. The destination IS the tree's own layout
  // (<model>/<author>/<quant>), so the row takes its place at once — grey and
  // inactive, with the download's bar — instead of appearing only when the file
  // lands. The progress is the same dlByPath reading the rows on disk use; the
  // job's end takes the row away: a finished file is picked up by the listing
  // above (presentPaths keeps the two from doubling), a cancelled one leaves
  // nothing behind. An interrupted partial is not live: it waits for Resume on
  // /hf, and a frozen grey row would read as a download still running.
  const presentPaths = new Set([...localPaths, ...libByPath.keys()]);
  const incoming = [...dlByPath.entries()]
    .filter(([path, dl]) => LIVE_STATES.includes(dl.status) && !presentPaths.has(path))
    .map(([path, dl]) => ({ path, dl, incoming: true, sizeBytes: 0, ageDays: Infinity }));

  // What this disk holds goes to its place in the side column — the same
  // count the tree below is made of, said once — with the model families of
  // every place: a family is a top folder of the tree.
  const family = (path) => (path.includes("/") ? path.split("/")[0] : "(root)");
  const families = new Map([[ALL, new Set()], [LOCAL_ID, new Set()]]);
  const countFamily = (scope, path) => {
    if (!families.has(scope)) families.set(scope, new Set());
    families.get(scope).add(family(path));
  };
  for (const f of files) { countFamily(ALL, f.path); countFamily(LOCAL_ID, f.path); }
  for (const [path, copies] of libByPath) {
    countFamily(ALL, path);
    for (const c of copies) countFamily(c.id, path);
  }
  if (stores) {
    stores.holds({ files: files.length, size: totalBytes,
      families: Object.fromEntries([...families].map(([scope, names]) => [scope, names.size])) });
  }

  // The place the list shows: every place, this disk, or one library. A file
  // both here and in a library belongs to both.
  const scope = (stores && stores.scope) || ALL;
  const place = scope === ALL ? null : ((stores && stores.stores) || []).find((s) => s.id === scope) || null;
  const libScope = place && !place.builtin ? place.id : "";
  const inPlace = (f) => (!place ? true : place.builtin ? !f.libraryOnly
    : (libByPath.get(f.path) || []).some((c) => c.id === libScope));
  // Named by a cell and read by one are different facts, and they decide
  // different controls. The checkbox below (delete, and the server refuses it
  // too) goes by NAMED: removing a stopped cell's model breaks it silently. A
  // move only needs that nobody is READING it — a stopped cell's model travels,
  // and its start brings it back. A folder (a cache, a checkpoint) moves whole.
  // A model on its way moves not at all: there is no file here to carry yet.
  const readBy = (f) => (f.readBy || []).join(", ");
  const movableFile = (f) => !f.incoming && !f.libraryOnly && !readBy(f) && !(moves && (moves.onWay(f.path) || moves.renaming(f.path)));
  // ✎ on a row (issue #238): what lies at a path inside a model's folder, in the
  // one place that holds it, offered while nothing else has a hand in it — no
  // move or rename on its way there, no running assembly reading it as far as
  // this disk's listing says (a library's does not say; the server asks for
  // itself and refuses in words). A path two places hold is offered nowhere: a
  // machine keeps its copy by the path alone, and the server will not guess
  // whose copy it is (`other-store`). A path that holds a folder whose name the
  // server keeps — a hub's cache, a folder a package's table of models names — is
  // offered nowhere either (issue #441). The index is of every place, whatever the
  // list shows: a folder renames what a filter left out of sight too.
  const places = RenamePlaces.of(files, libs && libs.libraries);
  const renameOpen = (path, opts) => {
    if (!RenameRule.offers(path, opts) || (moves && (moves.onWay(path) || moves.renaming(path)))) return "";
    const facts = places.facts(path);
    const held = places.stores(path);
    return facts && !facts.read && !facts.kept && held.length === 1 ? RenameQuestion.buttonHtml(path, held[0], !!opts.folder) : "";
  };
  // A branch offers its folder while none of its files travel. A folder is a path the listings hold: "(root)" and "·", the tree's words
  // for no folder, never are, and a model's own folder offers none (RenameRule).
  const renameBranch = (trail) => (moves && moves.branch(trail) ? "" : renameOpen(trail, { folder: true }));
  // What each filter keeps. "Unused" and "newer" are facts of this disk: a
  // file only a library holds is used by nobody here and compared with
  // nothing, and a file on its way is not here at all — none of the four
  // filters speaks for it, so a narrowed list leaves it to the full one.
  const keeps = {
    moving: (f) => !!(moves && moves.onWay(f.path)),
    unused: (f) => !f.incoming && !f.libraryOnly && !f.referenced,
    used: (f) => !!f.referenced,
    newer: (f) => !f.libraryOnly && differsAt(f.path) === 1,
  };
  const inView = [...files, ...libOnly, ...incoming].filter(inPlace);
  // The filters count what they would keep in THIS place — the number beside
  // a filter is the length of the list it gives.
  const counts = Object.fromEntries(FILTERS.map(({ id }) => {
    const kept = inView.filter(keeps[id]);
    return [id, { n: kept.length, size: kept.reduce((a, f) => a + f.sizeBytes, 0) }];
  }));
  drawFilters(counts);
  // The one number the stores cannot say: how much of this place is lying
  // unused. It is the reason the page has a Delete button, so it stands next
  // to the button that selects exactly those files — and it is the filter's
  // own count, in the filter's own words: the line used to print the
  // server's rounding ("159.9 GB") beside the filter's "160 GB".
  const idle = $("mdlUnused");
  const unused = counts.unused;
  idle.textContent = unused.n ? t("mdlUnusedLine", { n: String(unused.n), size: fmtGb(unused.size) })
    : place && !place.builtin ? "" : t("mdlUnusedNone");
  idle.classList.toggle("warn", !!unused.n);
  // A button that would pick nothing is not offered.
  $("mdlSelectAll").hidden = !unused.n;
  const named = (f) => !words || f.path.toLowerCase().includes(words);
  // What the models of this place do, and how long a context they take: the
  // side column's two more groups count them here, the tree says them on each row.
  const facts = ModelFacts.of(modelRows, files, Array.isArray(notes?.runners) ? notes.runners : null);
  // Where else the machines keep these very files (issue #252): the controller put the answer on the
  // same rows, so the row and the file it names come from one reading and cannot part.
  const shelves = ShelfWords.of(modelRows);
  const jobsBox = $("mdlJobs");
  const windowsBox = $("mdlWindows");
  if (jobsBox) paint(jobsBox, facts.jobsNavHtml(inView, view.job));
  if (windowsBox) paint(windowsBox, facts.windowsNavHtml(inView, view.window));
  const shown = inView.filter((f) => (!keeps[view.filter] || keeps[view.filter](f)) && named(f) && facts.keeps(f.path, view));

  // What a row weighs in each column: this disk's bytes, and the library's —
  // every library's under "All models", the chosen one's under a library.
  const libSize = (f) => (libByPath.get(f.path) || []).filter((c) => !libScope || c.id === libScope)
    .reduce((a, c) => a + c.size, 0);
  const hereSize = (f) => (f.libraryOnly ? 0 : f.sizeBytes);
  const grouped = new Map();
  const node = (leaf) => (leaf ? { bytes: 0, libBytes: 0, minAge: Infinity, differs: 0, movable: 0, incoming: 0, facts: ModelFacts.blank(), files: [] }
    : { bytes: 0, libBytes: 0, minAge: Infinity, differs: 0, movable: 0, incoming: 0, facts: ModelFacts.blank(), children: new Map() });
  shown.forEach((f) => {
    const segs = f.path.split("/");
    const model = segs.length > 1 ? segs[0] : "(root)";
    const author = segs.length > 2 ? segs[1] : "·";
    const quant = segs.length > 3 ? segs[2] : "·";
    // Freshness rolls up the tree the same way bytes and age do: a file's
    // icon isn't visible until its branch is opened — and a collapsed list
    // exists for exactly that reason: so you don't have to open everything
    // just to find ten files.
    const d = f.libraryOnly ? 0 : differsAt(f.path);
    // What a branch's ⇢ would carry: the files a checkbox is offered for.
    const movable = movableFile(f) ? 1 : 0;
    const add = (n) => {
      n.bytes += hereSize(f);
      n.libBytes += libSize(f);
      n.minAge = Math.min(n.minAge, f.ageDays);
      n.differs += d;
      n.movable += movable;
      n.incoming += f.incoming ? 1 : 0;
      facts.take(n.facts, f.path);
    };
    if (!grouped.has(model)) grouped.set(model, node(false));
    const l1 = grouped.get(model); add(l1);
    if (!l1.children.has(author)) l1.children.set(author, node(false));
    const l2 = l1.children.get(author); add(l2);
    if (!l2.children.has(quant)) l2.children.set(quant, node(true));
    const l3 = l2.children.get(quant); add(l3);
    l3.files.push(f);
  });
  // Every size stands under its column's header, and the header says where
  // those bytes are: 🏠 this disk, 📚 the library. Under "All models" both
  // columns; a place of its own has one. A dash is "none there" — "0.00 GB"
  // beside a model would read as an empty folder.
  const two = !place;
  const dash = `<span class="mdl-dim">—</span>`;
  const sizes = (here, lib) => (two
    ? `<span class="mdl-c-size here">${here ? fmtGb(here) : dash}</span><span class="mdl-c-size lib">${lib ? fmtGb(lib) : dash}</span>`
    : `<span class="mdl-c-size ${libScope ? "lib" : "here"}">${fmtGb(libScope ? lib : here)}</span>`);
  // filename → state from the report. The key is the name because the
  // report is stored per repository, while this tree is grouped by
  // directory; same-named files from different repositories already sit in
  // different branches on disk.
  // A size that differs is another build for sure; the same size with a newer commit on HF is only a hint — the bytes may be the
  // same, and only a hash tells (the /hf page's Verify). Each is said as what it is, the way /hf says it: until 1.3.679 both read
  // "a different file", and on 2026-10-27 that stood over an IQ1_M part whose size matched HF's to the byte.
  const freshChip = (path) => {
    const row = freshByPath.get(path);
    // No entry means not checked. Stay silent: an empty space is more honest than a ✓.
    if (!row || row.state === "same") return "";
    // A refused repository carries its words onto the file (issue #278): the page must say why it cannot tell,
    // not hide the question mark's reason.
    if (row.state === "unknown") return `<span class="mdl-fresh unknown" title="${escapeHtml(
      row.error ? t("mdlFreshRepoRefused", { why: row.error }) : t("mdlFreshUnknown"))}">${CaravanIcon.html("unknown")}</span>`;
    const title = t(row.state === "date" ? "mdlFreshReuploaded" : "mdlFreshNewer", {
      ours: `${fmtGb(row.localSize || 0)} · ${row.localDate || "?"}`,
      theirs: `${fmtGb(row.remoteSize || 0)} · ${row.remoteDate || "?"}`,
    });
    return `<span class="mdl-fresh newer" title="${escapeHtml(title)}">${CaravanIcon.html("newer")}</span>`;
  };
  // What a move says about a file (model-moves.js) is said on the file's own
  // row: on its way — a bar with the pass, the speed and Stop, instead of a
  // checkbox and the download buttons; left here by a finished move — why;
  // free to move — ⇢, at the row's right edge.
  const fileRow = (f, depth) => {
    const name = f.path.split("/").pop();
    const usedBy = (f.referencedBy || []).join(", ");
    const way = moves ? moves.onWay(f.path) : null;
    // A rename on its way here: the row says so where the download buttons stand, and offers nothing that would argue with it.
    const renaming = moves ? moves.renaming(f.path) : null;
    // A cell that has the file open says so plainly; one that only names it is
    // stopped, and the chip says the model may still travel.
    const used = f.referenced
      ? `<span class="mdl-used${readBy(f) ? "" : " parked"}"`
        + ` title="${escapeHtml(readBy(f) ? usedBy : t("mdlUsedStopped", { names: usedBy }))}">`
        + `${CaravanIcon.html("used")} ${escapeHtml(usedBy || "used")}</span>`
      : "";
    // data-t-id is the model's PATH, not its display name: the name is just
    // the last segment and two quantisations of the same model share it, so a
    // test selecting by name would pick whichever came first. The path is
    // what the delete call sends.
    // aria-label is the path, the same string data-t-id carries. Without it a
    // screen reader reads fifty-nine identical "checkbox, not checked", and
    // the control after the list is Delete selected — so a keyboard user could
    // pick files for deletion with no way to hear which ones. The name exists
    // already; it was simply not exposed.
    // A referenced file is deletable too (issue #271): its checkbox stands as any file's, and the ✓ chip beside it names the assemblies
    // that go with it — the delete question lists them and asks. Only a move or a rename on its way takes the checkbox away.
    const box = way || renaming
      ? `<span class="mdl-nobox"></span>`
      : `<input type="checkbox" aria-label="${escapeHtml(f.path)}" data-t="models-model-select" data-t-id="${escapeHtml(f.path)}"`
        + ` data-del-path="${escapeHtml(f.path)}" data-size="${f.sizeBytes}"${f.kind ? ` data-kind="${escapeHtml(f.kind)}"` : ""}`
        + `${pickedBefore.has(f.path) ? " checked" : ""}>`;
    const go = moves && movableFile(f) ? moves.openHtml("file", f.path, { size: f.sizeBytes, kind: f.kind }) : "";
    return `<div class="mdl-file mdl-row" style="--lvl:${depth}">`
      + `<span class="mdl-c-name"><span class="tw"></span>${box}${folderChip(f)}<code title="${escapeHtml(f.path)}">${escapeHtml(name)}</code>`
      + `${renameOpen(f.path, { kind: f.kind, folder: !!f.kind })}</span>`
      + `${facts.jobsHtml(facts.single(f.path), f.path)}${facts.windowHtml(facts.single(f.path), f.path)}`
      + `<span class="mdl-c-status">${used}${alsoInLibrary(f.path)}${shelves.chip(f.path)}${freshChip(f.path)}`
      + `${way ? moves.rowHtml(f.path) : renaming ? "" : updateBtns(f.path)}${way || !moves ? "" : moves.stayedHtml(f.path) + moves.renameHtml(f.path)}</span>`
      + `${sizes(f.sizeBytes, libSize(f))}<span class="mdl-c-age">${f.ageDays}d</span><span class="mdl-c-go">${go}</span></div>`;
  };
  // A row that is a whole folder says so. Without this a whisper cache reads
  // as one more file, and "move 1 item" would quietly mean six thousand.
  const folderChip = (f) => (f.kind
    ? `<span class="mdl-kind" data-t="models-folder-item" data-t-id="${escapeHtml(f.path)}"`
      + ` title="${escapeHtml(t("mdlFolderItem", { kind: f.runner || f.kind }))}">${CaravanIcon.html("folder")}</span>`
    : "");
  // A file on this disk that a library holds too: the icon, and the library
  // named in its tooltip.
  const alsoInLibrary = (path) => {
    const copies = libByPath.get(path);
    return copies ? `<span class="mdl-lib" title="${escapeHtml(t("mdlAlsoInLibrary", { name: copies.map((c) => c.name).join(", ") }))}">${CaravanIcon.html("library")}</span>` : "";
  };
  // A file only a library holds: where it is instead of a checkbox — it is not
  // on this disk to delete. It can still move: ⇢ sends it back here or on to
  // another library, and while it travels its row carries the same bar.
  // And a file whose tensors nobody has checked says why beside its name (issue #173): either the controller's reader has not reached it yet,
  // or the header it read says nothing — the file is no GGUF the reader knows, or a tensor is of a kind whose size the reader does not have.
  // It is no refusal: such a file starts as any other, and #155 pinned that a file nobody checked is not drawn as one cut short.
  const libUnchecked = (f) => {
    const why = (f.copies || []).map((c) => c.unchecked).find(Boolean);
    return why ? `<span class="mdl-unchecked" data-t="${why === "noheader" ? "mdlUncheckedNoheader" : "mdlUncheckedUnread"}" title="${escapeHtml(t(why === "noheader" ? "mdlUncheckedNoheader" : "mdlUncheckedUnread"))}">${CaravanIcon.html("unchecked")}</span>` : "";
  };
  const libRow = (f, depth) => {
    const where = f.copies.map((c) => c.name).join(", ");
    const way = moves ? moves.onWay(f.path) : null;
    const go = moves && !way && !moves.renaming(f.path) ? moves.openHtml("file", f.path, { size: f.sizeBytes, from: f.copies[0].id, kind: f.kind }) : "";
    return `<div class="mdl-file mdl-file-lib mdl-row" data-t="models-library-file" data-t-id="${escapeHtml(f.path)}" style="--lvl:${depth}">`
      + `<span class="mdl-c-name"><span class="tw"></span><span class="mdl-nobox"></span>${folderChip(f)}`
      + `<code title="${escapeHtml(f.path)}">${escapeHtml(f.path.split("/").pop())}</code>${libUnchecked(f)}`
      + `${renameOpen(f.path, { kind: f.kind, folder: !!f.kind })}</span>`
      + `${facts.jobsHtml(facts.single(f.path), f.path)}${facts.windowHtml(facts.single(f.path), f.path)}`
      + `<span class="mdl-c-status"><span class="mdl-lib" title="${escapeHtml(t("mdlInLibrary", { name: where }))}">${CaravanIcon.html("library")} ${escapeHtml(where)}</span>`
      + `${way ? moves.rowHtml(f.path) : moves ? moves.renameHtml(f.path) : ""}</span>`
      + `${sizes(0, libSize(f))}<span class="mdl-c-age">${f.ageDays}d</span><span class="mdl-c-go">${go}</span></div>`;
  };
  // A model on its way (issue #47): the destination path is known, the file is
  // not here yet. The row says so — grey, no checkbox (nothing to delete), no
  // move or update buttons (nothing to carry or write over) — and carries the
  // same bar a downloading file on disk carries, updated by the same poller.
  // Sizes are dashes and age is silence: bytes that have not arrived are not
  // "0.00 GB", and a file that is not here has no age. When the job lands the
  // file, the disk listing takes the row over; when it is cancelled, the row
  // leaves with the job.
  const incomingRow = (f, depth) => {
    const name = f.path.split("/").pop();
    const sizeCells = two
      ? `<span class="mdl-c-size here">${dash}</span><span class="mdl-c-size lib">${dash}</span>`
      : `<span class="mdl-c-size ${libScope ? "lib" : "here"}">${dash}</span>`;
    return `<div class="mdl-file mdl-file-incoming mdl-row" data-t="models-incoming-row" data-t-id="${escapeHtml(f.path)}" style="--lvl:${depth}">`
      + `<span class="mdl-c-name"><span class="tw"></span><span class="mdl-nobox"></span>`
      + `<code title="${escapeHtml(f.path)}">${escapeHtml(name)}</code>${incomingWord(escapeHtml(t("mdlIncoming")))}</span>`
      + `${facts.jobsHtml(facts.single(f.path), f.path)}${facts.windowHtml(facts.single(f.path), f.path)}`
      + `<span class="mdl-c-status">${progressBar(f.path, f.dl)}</span>`
      + `${sizeCells}<span class="mdl-c-age"></span><span class="mdl-c-go"></span></div>`;
  };
  const age = (days) => (days === Infinity ? "" : `${days}d`);
  // Three nesting levels — model, author, quantisation — all rendered by this
  // one helper, so they share a hook and are told apart by data-t-id. The
  // <summary> carries its own hook because that is the element you click to
  // expand: `details > summary`, direct child, since a nested details' summary
  // would otherwise match too.
  // The count on a collapsed row: "how many inside need attention". Zero
  // means empty, not "0": the page shows what needs a look, not a tally.
  const groupChip = (n) => (n.differs
    ? `<span class="mdl-fresh newer" title="${escapeHtml(t("mdlFreshGroup", { n: String(n.differs) }))}">${CaravanIcon.html("newer")} ${n.differs}</span>`
    : "");
  // The word that names the absence (issue #47): a model on its way is not here
  // yet. The ⬇ says it is a download; the tooltip says what becomes of the row.
  // On a file's row it is the word itself; on a branch, how many files inside
  // are on their way — the same count the ⇪ chip gives for freshness.
  const incomingWord = (label) => `<span class="mdl-incoming-word" title="${escapeHtml(t("mdlIncomingTip"))}">${CaravanIcon.html("download")} ${label}</span>`;
  // What the owner keeps on a model, one of each for all its quants (NOTE_FIELDS; ModelRating; ModelFits): a 💬, its mark and the engine IDs it is
  // marked for on the folded row say there is something; the opened model reads the texts above its authors, each with the way to write or change
  // it, its like and dislike, and its engine IDs with their × and «+ Engine ID» (#720). The row of the files that lie straight in the models
  // folder is many models, not one, so it has none. A page that did not get them draws neither the chip nor the box (see refresh).
  const noted = notes && notes.ok && notes.notes && typeof notes.notes === "object" && Number(notes.limit) > 0 ? notes : null;
  const textOf = (model, f) => (noted && model !== noted.root ? String((noted[f.from] || {})[model] || "") : "");
  const noteOf = (model) => textOf(model, NOTE_FIELDS[0]);
  const noteChip = (model) => (noteOf(model)
    ? `<span class="mdl-note-chip" data-t="models-note-chip" data-t-id="${escapeHtml(model)}" title="${escapeHtml(noteOf(model))}">${CaravanIcon.html("note")}</span>` : "")
    + (noted && model !== noted.root ? ModelRating.markHtml(ModelRating.of(noted.ratings, model), t) : "")
    + (noted && model !== noted.root ? ModelFits.chipsHtml(model, ModelFits.of(FITS.reading.fits, model), last?.engineIds, noted.runners, t, { language: lang, day: ModelFits.day(lang) }) : "");
  const fieldHtml = (model, f) => {
    const text = textOf(model, f), id = escapeHtml(model), flag = f.field === "note" ? "" : ` data-note-field="${f.field}"`;
    if (noteEdit.model === model && noteEdit.field === f.field) {
      return `<div class="mdl-note editing" ${f.hooks.box} data-t-id="${id}"><span class="mdl-note-head">${escapeHtml(t(f.head))}</span>`
        + `<textarea class="mdl-note-input" data-note-input ${f.hooks.input} data-t-id="${id}" maxlength="${Number(noted.limits?.[f.field] ?? noted.limit)}" rows="4"`
        + ` placeholder="${escapeHtml(t(f.hint))}">${escapeHtml(noteEdit.draft)}</textarea>`
        + `<span class="mdl-note-actions"><button class="mdl-mini save" type="button" data-note-save="${id}" ${f.hooks.save} data-t-id="${id}">${escapeHtml(t("save"))}</button>`
        + `<button class="mdl-mini" type="button" data-note-cancel ${f.hooks.cancel} data-t-id="${id}">${escapeHtml(t("cancel"))}</button></span></div>`;
    }
    if (!text) return "";
    return `<div class="mdl-note" ${f.hooks.box} data-t-id="${id}"><span class="mdl-note-mark" aria-hidden="true">${f.mark}</span><span class="mdl-note-head">${escapeHtml(t(f.head))}</span>`
      + `<span class="mdl-note-text">${escapeHtml(text)}</span>`
      + `<button class="mdl-mini" type="button" data-note-edit="${id}"${flag} ${f.hooks.edit} data-t-id="${id}"`
      + ` title="${escapeHtml(t("edit"))}" aria-label="${escapeHtml(t("edit"))}">${CaravanIcon.html("edit")}</button></div>`;
  };
  const noteBlock = (model) => {
    if (!noted || model === noted.root) return "";
    const id = escapeHtml(model);
    // What has no words yet is one line of buttons under the texts, with the like and the dislike.
    const adds = NOTE_FIELDS.filter((f) => !textOf(model, f) && !(noteEdit.model === model && noteEdit.field === f.field))
      .map((f) => `<button class="mdl-mini" type="button" data-note-edit="${id}"${f.field === "note" ? "" : ` data-note-field="${f.field}"`} ${f.hooks.add} data-t-id="${id}">${CaravanIcon.html("add")} ${escapeHtml(t(f.add))}</button>`).join("");
    return NOTE_FIELDS.map((f) => fieldHtml(model, f)).join("")
      + `<div class="mdl-note mdl-note-foot">${adds}${ModelRating.buttonsHtml(model, ModelRating.of(noted.ratings, model), t, { cls: "mdl-rate", hook: 'data-t="models-rate"' })}`
      + `${ModelFits.editHtml(model, ModelFits.of(FITS.reading.fits, model), last?.engineIds, noted.runners, t,
                             { language: lang, day: ModelFits.day(lang), picker: FITS.picker, hook: "models-fits", editable: FITS.editable() })}</div>`;
  };
  // Open branches survive a redraw (captured above). The whole tree is rebuilt
  // from scratch after every action, and without this pressing "update" deep
  // inside it collapsed everything — taking down the very progress bar the
  // operator had started it to watch. The key is the CHAIN of labels from the
  // root: one label ("bartowski", "Q8_0") repeats across different branches,
  // and keying on it alone would open someone else's branches too. A narrowed
  // list opens every branch it keeps (see branchesToKeep). A branch with files
  // on their way opens on its own: a download hidden behind three folds is a
  // download the page does not show (issue #47).
  // A branch whose files travel says how far they are (model-moves.js), and a
  // branch with files that can move offers ⇢ for all of them at once.
  // The way from a branch to Hugging Face. An author branch is a repository —
  // <model>/<author>/<quant> is how /hf lays its downloads out — so it opens
  // that one; a model branch searches its name, which finds every author's
  // build. A folder not laid out that way ("(root)", "·", a cache folder) has none.
  // The rule is LibraryPath's, which the cell window's link to /hf asks too.
  const hfLink = (trail, depth) => {
    const [model, author] = trail.split("/");
    const query = depth > 1 ? "" : LibraryPath.hfQuery(model, depth === 1 ? (author ?? "") : null);
    if (!query) return "";
    const title = t(depth === 1 ? "mdlHfRepo" : "mdlHfSearch");
    return `<a class="mdl-tree-hf" href="/hf?q=${encodeURIComponent(query)}" data-t="models-hf-open" data-t-id="${escapeHtml(query)}"`
      + ` title="${escapeHtml(title)}" aria-label="${escapeHtml(title)}">${CaravanIcon.html("hf")}</a>`;
  };
  const lvl = (label, n, inner, trail, depth) => `
    <details data-t="models-tree-group" data-t-id="${escapeHtml(label)}"${n.differs ? " data-differs=\"1\"" : ""}`
      + ` data-branch="${escapeHtml(trail)}"${narrowed || openBranches.has(trail) || n.incoming ? " open" : ""}>
      <summary class="mdl-row" data-t="models-tree-group-toggle" data-t-id="${escapeHtml(label)}" style="--lvl:${depth}">`
      + `<span class="mdl-c-name"><span class="tw"></span><span class="mdl-name">${escapeHtml(label)}</span>${hfLink(trail, depth)}${renameBranch(trail)}</span>`
      + `${facts.jobsHtml(n.facts, trail)}${facts.windowHtml(n.facts, trail)}`
      + `<span class="mdl-c-status">${depth === 0 ? noteChip(label) : ""}${groupChip(n)}${n.incoming ? incomingWord(n.incoming) : ""}`
      + `${moves ? moves.branchHtml(trail) + moves.renameHtml(trail) : ""}</span>`
      + `${sizes(n.bytes, n.libBytes)}<span class="mdl-c-age">${age(n.minAge)}</span>`
      + `<span class="mdl-c-go">${moves && n.movable ? moves.openHtml("branch", trail) : ""}</span></summary>
      <div class="mdl-lvl">${depth === 0 ? noteBlock(label) : ""}${inner}</div>
    </details>`;
  // Every level sorts largest-first (authors, quants and files too — not just
  // the top-level repos), so the biggest disk eaters always float up. Under
  // "All models" what this disk holds sorts first and branches living only in
  // a library follow; a library sorts by what it holds.
  const weight = (n) => (libScope ? n.libBytes : n.bytes);
  const bySize = (a, b) => (weight(b[1]) - weight(a[1])) || (b[1].libBytes - a[1].libBytes);
  const fileWeight = (f) => (libScope ? libSize(f) : f.sizeBytes);
  // A library that names only part of its files says how many it left out,
  // instead of passing the list off as whole.
  const libMore = ((libs && libs.libraries) || []).filter((l) => l.more > 0 && (!place || l.id === libScope))
    .map((l) => `<p class="muted">${CaravanIcon.html("library")} ${escapeHtml(l.name || l.id)}: ${escapeHtml(t("storeMore", { n: String(l.more) }))}</p>`).join("");
  storesDrawn = moves ? moves.storesKey() : "";
  const rows = [...grouped.entries()]
    .sort(bySize)
    .map(([model, l1]) => lvl(model, l1,
      [...l1.children.entries()].sort(bySize).map(([author, l2]) => lvl(author, l2,
        [...l2.children.entries()].sort(bySize).map(([quant, l3]) =>
          lvl(quant, l3, l3.files.slice().sort((a, b) => fileWeight(b) - fileWeight(a))
            .map((f) => (f.incoming ? incomingRow(f, 3) : f.libraryOnly ? libRow(f, 3) : fileRow(f, 3))).join(""),
          `${model}/${author}/${quant}`, 2)).join(""), `${model}/${author}`, 1)).join(""), model, 0))
    .join("");
  const head = `<div class="mdl-row mdl-head" data-t="models-tree-head"><span>${escapeHtml(t("mdlColModel"))}</span>`
    + `<span class="mdl-c-job">${escapeHtml(t("mdlColJob"))}</span><span class="mdl-c-window">${escapeHtml(t("mdlColWindow"))}</span>`
    + `<span class="mdl-c-status">${escapeHtml(t("mdlColStatus"))}</span>`
    + (two
      ? `<span class="mdl-c-size">${CaravanIcon.html("home")} ${escapeHtml(t("mdlColHere"))}</span><span class="mdl-c-size">${CaravanIcon.html("library")} ${escapeHtml(t("mdlColLibrary"))}</span>`
      : `<span class="mdl-c-size">${libScope ? CaravanIcon.html("library") : CaravanIcon.html("home")} ${escapeHtml(t("mdlColSize"))}</span>`)
    + `<span class="mdl-c-age">${escapeHtml(t("mdlColAge"))}</span><span></span></div>`;
  tree.classList.toggle("one", !two);
  // The tree is replaced whole, and a box being typed in would lose its cursor: it is put back where it was, the pickers' search too (#720).
  const typing = document.activeElement?.matches?.("[data-note-input]")
    ? [document.activeElement.selectionStart, document.activeElement.selectionEnd] : null;
  const searching = FitPicker.typedIn(document);
  const unknown = noted ? "" : `<p class="muted mdl-notes-unknown" data-t="models-notes-unknown">${escapeHtml(t("mdlNoteUnknown"))}</p>`;
  paint(tree, rows ? head + rows + libMore + unknown : (libMore || emptyList(narrowed, place)));
  treeDrawn = true;
  FitPicker.resume(tree, searching);
  if (typing || noteFocus) {
    const field = tree.querySelector?.("[data-note-input]");
    if (field) {
      field.focus?.();
      const [from, to] = typing || [field.value.length, field.value.length];
      field.setSelectionRange?.(from, to);
    }
    noteFocus = false;
  }
  renderFreshnessRow(fresh, files.length, dlByPath);
  updatePicked();
  if (wasScrolled && typeof window.scrollTo === "function") window.scrollTo(0, wasScrolled);
  if (listWasScrolled) listPane.scrollTop = listWasScrolled;
  markPageState("ready");
  dlDrawn = dlSignature(dlByPath);
  return dlByPath;
}

// Puts markup on screen unless the same markup is already there. The page
// draws itself again after every answer, and markup replaced under a pressed
// mouse button swallows the click: the press lands on one element, the
// release on its copy. What the element last got is kept on the element, so a
// replaced element is always drawn.
function paint(el, html) {
  if (el.__painted === html) return;
  el.innerHTML = html;
  el.__painted = html;
}

// An empty list says why it is empty: a filter or a name that keeps nothing
// (with the way back), a place that holds nothing, or a disk with nothing on
// it at all.
function emptyList(narrowed, place) {
  if (narrowed) {
    return `<div class="mdl-empty" data-t="models-filter-empty"><span>${escapeHtml(t("mdlFilterEmpty"))}</span>`
      + `<button class="mini-link" type="button" data-show-all data-t="models-filter-clear">${escapeHtml(t("mdlShowAll"))}</button></div>`;
  }
  return `<p class="muted mdl-empty">${escapeHtml(t(place ? "storeEmpty" : "gcNoUnused"))}</p>`;
}

// The open branches the next drawing keeps. Narrowed, every kept branch opens
// anyway — so the markup no longer says which ones the operator had opened —
// and the ones open before the narrowing are put aside to come back when it is
// cleared.
function branchesToKeep(narrowed) {
  const now = treeOpenBranches();
  if (narrowed) {
    if (openBefore === null) openBefore = now;
    return now;
  }
  if (openBefore === null) return now;
  const back = openBefore;
  openBefore = null;
  return back;
}

// The filters with what each would keep here. A filter that keeps nothing is
// off — unless it is the one on, which must stay reachable to be cleared.
function drawFilters(counts) {
  const box = $("mdlFilters");
  if (!box) return;
  paint(box, FILTERS.map(({ id, icon, key, tone }) => {
    const on = view.filter === id;
    const { n, size } = counts[id] || { n: 0, size: 0 };
    const count = !n ? "" : id === "unused" ? `${n} · ${fmtGb(size)}` : String(n);
    return `<button class="mdl-filter" type="button" data-filter="${id}" data-t="models-filter" data-t-id="${id}"`
      + ` aria-pressed="${on}"${n || on ? "" : " disabled"}><span aria-hidden="true">${icon}</span>`
      + `<span>${escapeHtml(t(key))}</span><span class="c${n && tone ? ` ${tone}` : ""}">${escapeHtml(count)}</span></button>`;
  }).join(""));
}

// A timestamp and a count, right next to the button. Without the time, a
// report reads as "just checked", and yesterday's "everything matches" looks
// like today's.
function renderFreshnessRow(fresh, fileCount, dlByPath) {
  const stamp = $("mdlFreshStamp");
  const w = (fresh && fresh.watch) || {};
  const auto = $("mdlFreshAuto");
  if (auto) auto.checked = !!w.check;
  if ($("mdlFreshGet")) $("mdlFreshGet").checked = !!w.download;
  if ($("mdlFreshKeep")) $("mdlFreshKeep").checked = !!w.keepPrev;
  if (!stamp) return;
  // While something is downloading, the row says so: per-file details live
  // on their own rows, and this is the overall total, visible without
  // scrolling the tree.
  const dl = dlByPath || new Map();
  if (dl.size) {
    stamp.textContent = downloadsSummary(dl);
    return;
  }
  if (!fresh || !fresh.checkedAt) {
    stamp.textContent = t("mdlFreshNever");
    return;
  }
  let differs = 0, checked = 0;
  for (const repo of Object.values(fresh.repos || {})) {
    for (const row of Object.values(repo.files || {})) {
      checked += 1;
      if (row.state === "size" || row.state === "date") differs += 1;
    }
  }
  stamp.textContent = t("mdlFreshStamp", {
    when: Dating.of(lang).dateTime(fresh.checkedAt),
    differs: String(differs),
    // The denominator is CHECKED files, not everything on disk: a
    // repository that couldn't be reached must not dissolve into "so-many
    // out of seventy-five".
    files: String(checked || fileCount),
  });
}

// A download runs as a job ON THE SERVER, and the page only displays it.
// Everything else follows from that: progress survives a page reload, is
// visible in a second tab, and covers downloads started from /hf. The page
// keeps no state of its own about downloads — keeping one would be a second
// source of truth.
let stagedPoll = null;
// The signature of the download set the page last DREW. Comparisons must go
// against this, not the DOM: a mismatch against the DOM (a row not yet
// drawn, a file missing from the on-disk list) would mean "redraw" — and the
// very next tick would see the same mismatch again. That's an endless
// redraw loop, not a refresh.
let dlDrawn = "";

const dlSignature = (byPath) => [...byPath.keys()].sort().join("|");

// What the libraries hold as path → [{id, name, size, ageDays, kind}]. The key
// is the path relative to the store's root — the same as on this disk. `kind`
// is set for a model folder (a whisper cache, a checkpoint) and empty for a
// file, the same word the models disk uses for it.
function libraryFilesByPath(libs) {
  const out = new Map();
  for (const lib of (libs && libs.libraries) || []) {
    for (const f of lib.files || []) {
      if (!out.has(f.path)) out.set(f.path, []);
      out.get(f.path).push({ id: lib.id, name: lib.name || lib.id, size: f.size || 0, ageDays: f.ageDays || 0, kind: f.kind || "", runner: f.runner, unchecked: f.unchecked || "" });
    }
  }
  return out;
}

function treeOpenBranches() {
  const open = new Set();
  for (const el of document.querySelectorAll("#mdlTree details[open][data-branch]")) {
    open.add(el.dataset.branch);
  }
  return open;
}

// The overall total across all downloads — the same number as in the status
// row. Computed in one place: two separate tallies of the same thing will
// drift apart (and did — a file's own row kept counting while the total sat
// frozen at zero, because only the render used to update it).
function downloadsSummary(byPath) {
  let done = 0, total = 0;
  for (const x of byPath.values()) { done += x.done || 0; total += x.total || 0; }
  return t("mdlStagedGetting", {
    pct: String(total ? Math.min(100, Math.round((done * 100) / total)) : 0),
  });
}

// Active downloads as {file path: {done, total}}. The key is the
// destination path, because one name can sit in a repository twice, and the
// bar has to land on its own row. `filePaths` line up in order with
// `fileNames`; bytes are known precisely only for the file downloading right
// now, the rest of a job is just waiting its turn.
function downloadsByPath(jobs) {
  const out = new Map();
  for (const job of (jobs && jobs.jobs) || []) {
    if (job.done) continue;
    const paths = job.filePaths || [];
    paths.forEach((path, i) => {
      const current = job.current_path ? job.current_path === path : i === (job.current_idx || 0);
      out.set(path, {
        done: current ? (job.file_bytes_done || 0) : (i < (job.current_idx || 0) ? 1 : 0),
        total: current ? (job.file_bytes_total || 0) : 0,
        // An interrupted download isn't an active one: its bar has stopped,
        // and that has to be said with a word, not with frozen percentages.
        status: job.status || "running",
        whole: i !== (job.current_idx || 0),
      });
    });
  }
  return out;
}

function progressBar(path, dl) {
  const pct = dl.total ? Math.min(100, Math.round((dl.done * 100) / dl.total)) : 0;
  const label = dl.status === "interrupted"
    ? t("mdlStagedInterrupted")
    : (dl.whole ? t("mdlStagedQueued")
                : `${fmtGb(dl.done)} / ${fmtGb(dl.total)} · ${pct}%`);
  return `<span class="mdl-dl${dl.status === "interrupted" ? " stalled" : ""}"`
    + ` data-t="models-staged-progress" data-t-id="${escapeHtml(path)}"`
    + ` data-dl-path="${escapeHtml(path)}" title="${escapeHtml(t("mdlStagedGetTip"))}">`
    + `<span class="mdl-dl-bar" style="width:${pct}%"></span>`
    + `<span class="mdl-dl-text">${escapeHtml(label)}</span></span>`;
}

// Both buttons write over the file a cell runs from — "fetch new" with the
// build on Hugging Face, "revert" with the kept one — so each asks first, and
// the question says what is lost. They used to act on the click: a mis-click
// on "fetch new" with no previous build kept replaced a working model for good.
async function stagedAction(endpoint, file, btn, busyKey, question) {
  if (!(await appConfirm(question.text, question.opts))) return;
  // The job is accepted — from here the shared poller takes over showing it. The page doesn't remember its own jobId: there can be several at
  // once, and remembering just one would crowd out the rest (that's exactly what used to erase the first download's progress).
  if (await stagedPost(api, toast, t, endpoint, file, btn, busyKey)) await refresh();
}

// One poller for every download. Bars move in place — the tree can't be
// redrawn once a second, or collapsed branches would fold shut mid-interaction.
function pollDownloads() {
  clearTimeout(stagedPoll);
  const tick = async () => {
    let jobs = null;
    try { jobs = await api("/api/hf/download/jobs"); } catch { /* network hiccup */ }
    const live = downloadsByPath(jobs);
    // The set changed (something arrived, something started) — redraw the
    // whole thing ONCE: refresh will remember the new set, and the next tick
    // won't repeat this.
    if (dlSignature(live) !== dlDrawn) { await refresh(); return; }
    // Walk the bars already drawn and read the path off the element itself:
    // a filename is free to contain anything, and building a SELECTOR out of
    // it risks a syntax error the day a path shows up with a quote in it.
    for (const el of document.querySelectorAll("[data-dl-path]")) {
      const dl = live.get(el.dataset.dlPath);
      if (!dl) continue;
      const pct = dl.total ? Math.min(100, Math.round((dl.done * 100) / dl.total)) : 0;
      const bar = el.querySelector(".mdl-dl-bar");
      const text = el.querySelector(".mdl-dl-text");
      if (bar) bar.style.width = `${pct}%`;
      if (text && !dl.whole && dl.status !== "interrupted") {
        text.textContent = `${fmtGb(dl.done)} / ${fmtGb(dl.total)} · ${pct}%`;
      }
    }
    // The total updates on the same tick as the bars. Otherwise it stays
    // whatever it was at the moment of drawing — meaning zero.
    const stamp = $("mdlFreshStamp");
    if (stamp && live.size) stamp.textContent = downloadsSummary(live);
    if (live.size) stagedPoll = setTimeout(tick, 1200);
  };
  tick();
}

// The report's row for a file on this disk, by its path — the one rule, staged-fetch.js.
function freshRow(fresh, path) {
  return freshRowOf(fresh, path);
}

// Before "fetch new": which file, how big the build that replaces it is, and
// whether the build on disk now survives — kept as the previous one only when
// the watch setting says so. The one rule, staged-fetch.js.
function fetchQuestion(path) {
  const fresh = (last && last.fresh) || null;
  const kept = !!(fresh && fresh.watch && fresh.watch.keepPrev);
  return stagedQuestion(path, freshRow(fresh, path) || {}, kept, t, fmtGb);
}

// Before "revert": the newer file is deleted — it can always be fetched again.
function revertQuestion(path) {
  return {
    text: t("mdlStagedPrevConfirm", { name: path.split("/").pop() }),
    opts: { title: t("mdlStagedPrevTitle"), confirmLabel: t("mdlStagedPrev"), danger: true, scene: "change" },
  };
}

function bindStagedButtons() {
  const tree = $("mdlTree");
  if (!tree || tree.__stagedBound) return;
  tree.__stagedBound = true;
  // Delegation: the tree is rebuilt from scratch after every action, and
  // handlers bound to the buttons themselves would be gone along with them.
  tree.addEventListener("click", (e) => {
    // A folder's ✎ sits on its branch's summary: the click asks, it does not fold.
    const rename = e.target.closest?.("[data-rename]");
    if (rename) { e.preventDefault?.(); return askRename(rename); }
    const get = e.target.closest?.("[data-staged-get]");
    if (get) return stagedAction("/api/models/staged/download", get.dataset.stagedGet, get, "mdlStagedStarting", fetchQuestion(get.dataset.stagedGet));
    const prev = e.target.closest?.("[data-staged-prev]");
    if (prev) return stagedAction("/api/models/staged/revert", prev.dataset.stagedPrev, prev, "mdlStagedApplying", revertQuestion(prev.dataset.stagedPrev));
    if (e.target.closest?.("[data-show-all]")) showAll();
    const edit = e.target.closest?.("[data-note-edit]");
    if (edit) return openNote(edit.dataset.noteEdit, edit.dataset.noteField || "note");
    const rate = e.target.closest?.("[data-model-rate]");
    if (rate) return rateModel(rate.dataset.modelRateFor, rate.dataset.modelRate);
    // The engine IDs of an opened model (issue #720): «+ Engine ID», a chip's ×, a row of its picker.
    if (FITS.clicked(e.target)) return undefined;
    if (e.target.closest?.("[data-note-cancel]")) return closeNote();
    const save = e.target.closest?.("[data-note-save]");
    if (save) return saveNote(save.dataset.noteSave, save);
    return undefined;
  });
  // What is typed in the comment box is kept as it is typed (see noteEdit), and Escape lets it go.
  tree.addEventListener("input", (e) => {
    if (FITS.typed(e.target)) return;
    const box = e.target.closest?.("[data-note-input]");
    if (box) noteEdit.draft = box.value;
  });
  tree.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && e.target.closest?.("[data-note-input]")) closeNote();
    else FITS.escaped(e);
  });
}

// The question before a rename (model-rename.js), for the ✎ pressed: what lies
// there is read off the page's last answers, the question sends the rename
// itself, and a rename it took comes back in the move tracker's list of jobs —
// the row says it is on its way until the server says what came of it. The
// libraries are listed again at once: a rename that ended before the tracker
// read it again would leave the old name in their last look.
async function askRename(btn) {
  if (!last) return;
  const path = btn.dataset.rename;
  const store = btn.dataset.renameStore;
  const places = RenamePlaces.of(last.data.files, last.libs && last.libs.libraries);
  const job = await RenameQuestion.ask({ path, store, folder: btn.dataset.renameScope === "folder",
    place: moves ? moves.nameOf({ id: store }) : store, facts: places.facts(path) });
  if (!job) return;
  if (moves) await moves.refresh();
  await refresh({ force: true });
}

// The box of a text on a model opens with the words it has now.
function openNote(model, field = "note") {
  const from = NOTE_FIELDS.find((f) => f.field === field).from;
  const kept = last && last.notes && last.notes[from] ? String(last.notes[from][model] || "") : "";
  noteEdit.model = model;
  noteEdit.field = field;
  noteEdit.draft = kept;
  noteFocus = true;
  draw();
}

function closeNote() {
  noteEdit.model = "";
  noteEdit.field = "note";
  noteEdit.draft = "";
  draw();
}

// A like or a dislike pressed on an opened model: it moves the model's number (issue #180) — the controller counts the presses, so the
// press is sent by its kind and the number it left comes back. What the answer carries is every model's mark, so the tree needs no second
// trip; a refusal says why and changes nothing.
async function rateModel(model, kind) {
  try {
    const res = await api("/api/model-rating", { method: "POST", body: { model, rating: kind } });
    if (last?.notes) last.notes.ratings = res.ratings;
    draw();
  } catch (err) {
    toast(String(err.message || err));
  }
}

// Saves what was typed — one text of its field for the model, whatever its quants; an
// empty box takes it away. The page keeps what the server says it
// kept (it trims the ends), so the tree needs no second trip. A refusal says
// why and leaves the box open with the words in it.
async function saveNote(model, btn) {
  if (noteEdit.model !== model) return;
  btn.disabled = true;
  const field = noteEdit.field;
  try {
    const res = await api("/api/model-notes", { method: "POST", body: { model, field, note: noteEdit.draft } });
    const from = NOTE_FIELDS.find((f) => f.field === field).from;
    if (last?.notes) {
      const kept = (last.notes[from] ||= {});
      if (res.note) kept[model] = res.note;
      else delete kept[model];
    }
    toast(t(res.note ? "mdlNoteSaved" : "mdlNoteGone"));
    noteEdit.model = "";
    noteEdit.field = "note";
    noteEdit.draft = "";
    draw();
  } catch (err) {
    toast(String(err.message || err));
    btn.disabled = false;
  }
}

// Clears what narrows the list — the filter and the name — and keeps the place.
function showAll() {
  view.filter = "";
  view.query = "";
  if ($("mdlSearch")) $("mdlSearch").value = "";
  draw();
}

// The side column's filters and the name box redraw the list from what the
// page already has: choosing what to look at asks the server nothing.
function bindListControls() {
  const filters = $("mdlFilters");
  if (filters) {
    filters.addEventListener("click", (e) => {
      const btn = e.target.closest?.("[data-filter]");
      if (!btn || btn.disabled) return;
      // The filter on is pressed again to take it off.
      view.filter = view.filter === btn.dataset.filter ? "" : btn.dataset.filter;
      draw();
    });
  }
  // What the models do and how long a context they take: a choice pressed again is taken off.
  $("mdlJobs")?.addEventListener("click", (e) => {
    const btn = e.target.closest?.("[data-mdl-job]");
    if (!btn) return;
    view.job = view.job === btn.dataset.mdlJob ? "" : btn.dataset.mdlJob;
    draw();
  });
  $("mdlWindows")?.addEventListener("click", (e) => {
    const btn = e.target.closest?.("[data-mdl-window]");
    if (!btn) return;
    const size = Number(btn.dataset.mdlWindow) || 0;
    view.window = view.window === size ? 0 : size;
    draw();
  });
  const search = $("mdlSearch");
  if (search) {
    search.addEventListener("input", () => { view.query = search.value; draw(); });
    search.addEventListener("keydown", (e) => {
      if (e.key !== "Escape" || !search.value) return;
      e.preventDefault();
      search.value = "";
      view.query = "";
      draw();
    });
  }
}

function bindFreshness() {
  const btn = $("mdlFreshCheck");
  if (btn) {
    btn.addEventListener("click", async () => {
      btn.disabled = true;
      const was = btn.textContent;
      btn.textContent = t("mdlFreshChecking");
      try {
        await api("/api/models/freshness/check", { method: "POST", body: {} });
        await refresh();
      } catch (err) {
        toast(String(err.message || err));
      } finally {
        btn.disabled = false;
        btn.textContent = was;
      }
    });
  }
  // The checkboxes travel as ONE body: the server itself makes the lower
  // tiers required by the upper ones — sending fields one at a time would
  // mean arguing with it along the way. There is no hour to send: the first
  // board opened in a day starts the day's look (1.3.678).
  const boxes = ["mdlFreshAuto", "mdlFreshGet", "mdlFreshKeep"].map((id) => $(id)).filter(Boolean);
  const sendWatch = async () => {
    const body = {
      check: !!$("mdlFreshAuto")?.checked,
      download: !!$("mdlFreshGet")?.checked,
      keepPrev: !!$("mdlFreshKeep")?.checked,
    };
    const before = boxes.map((b) => b.checked);
    try {
      const res = await api("/api/models/freshness/watch", { method: "POST", body });
      const w = (res && res.watch) || {};
      if ($("mdlFreshAuto")) $("mdlFreshAuto").checked = !!w.check;
      if ($("mdlFreshGet")) $("mdlFreshGet").checked = !!w.download;
      if ($("mdlFreshKeep")) $("mdlFreshKeep").checked = !!w.keepPrev;
    } catch (err) {
      boxes.forEach((b, i) => { b.checked = before[i]; });
      toast(String(err.message || err));
    }
  };
  boxes.forEach((b) => b.addEventListener("change", sendWatch));
}

function bindUserChip() {
  const doLogout = async () => {
    try { await api("/api/auth/logout", { method: "POST", body: "{}" }); } catch { /* ignore */ }
    window.location = "/login";
  };
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  api("/api/auth/me").then((me) => {
    // Who may change a mark of the engine IDs (issue #720): an admin, and anyone where the caravan keeps no accounts.
    role = !me.enabled ? "admin" : me.authenticated ? String(me.role || "") : "";
    if (last) draw();
    if (!me.enabled || !me.authenticated) return;
    $("userChipName").textContent = me.user + (me.role === "viewer" ? t("userViewerSuffix") : "");
    $("userChip").hidden = false;
    const menu = $("userMenu");
    const closeMenu = () => { menu.hidden = true; $("userChipBtn").setAttribute("aria-expanded", "false"); };
    $("userChipBtn").addEventListener("click", (e) => {
      e.stopPropagation();
      menu.hidden = !menu.hidden;
      $("userChipBtn").setAttribute("aria-expanded", String(!menu.hidden));
    });
    document.addEventListener("click", (e) => { if (!$("userChip").contains(e.target)) closeMenu(); }, true);
    document.addEventListener("keydown", (e) => { if (e.key === "Escape" && !menu.hidden) closeMenu(); });
    $("userMenuLogout").addEventListener("click", doLogout);
  }).catch(() => {});
}

document.addEventListener("DOMContentLoaded", async () => {
  // A page opens on the whole list: no filter, no name, nothing put aside — or, opened by a link that names a model (`?q=`, the
  // cell window's "in the library", 1.3.660), on the files whose path holds those words, its box saying them.
  view.filter = "";
  view.query = new URLSearchParams(globalThis.location?.search || "").get("q") || "";
  openBefore = null;
  // Nothing kept from before the page opened: the last answers (a comment read once is not one to fall back on), an open box, the picker.
  last = null;
  noteEdit.model = "";
  noteEdit.draft = "";
  noteFocus = false;
  FITS.picker.close();
  initDialogLlamas();
  applyTheme();
  // The language table is its own module now (see i18n-data.js), so it has
  // to arrive before the first render — otherwise the page paints English
  // and only repaints on the next language change.
  await initLanguage();
  const importer = new ModelImportUI({ root: () => last?.data?.path || "", changed: () => refresh() });
  $("mdlImport")?.addEventListener("click", () => importer.open());
  applyLanguage();
  setupLangSelect();
  // The places panel and the move tracker are modules with their own data;
  // the page gives each its place and connects them: the move button and every
  // ⇢ need the libraries the panel measured, and a file that arrived changes
  // both the tree and the places' numbers. `stores` exists before the tracker
  // mounts, because the tracker asks for it right away.
  moves = mountMoves({
    tree: $("mdlTree"), summary: $("mdlMovesSum"), button: $("mdlMove"), select: $("mdlMoveTo"), picked: pickedFiles,
    stores: () => (stores ? stores.stores : null),
    // `libraries`: a rename ended, and the libraries are listed again rather than drawn from their last look.
    onChange: (why = {}) => { refresh({ force: !!why.libraries }); if (stores) stores.refresh(true); },
    // The line "⇢ N files on their way" shows exactly those files: every
    // place, the filter that keeps them, no name — then the tracker brings the
    // first bar into view.
    onReveal: () => {
      view.filter = "moving";
      view.query = "";
      if ($("mdlSearch")) $("mdlSearch").value = "";
      if (stores && stores.scope && stores.scope !== ALL) stores.choose(ALL);
      else draw();
    },
  });
  // A new measurement re-labels the button; and when the places a ⇢ can send
  // to have changed — the first answer, one added, one gone — the tree is
  // redrawn, or its ⇢ buttons would offer the old ones.
  stores = mountStores($("mdlStores"), {
    summary: $("mdlSummary"),
    onChange: () => {
      if (!moves) return;
      moves.syncButton();
      if (moves.storesKey() !== storesDrawn) refresh();
    },
    // Another place chosen: the list shows it, from what the page already has.
    onScope: () => draw(),
    // Where the models directory is: the panel owns the row and the pencil,
    // the page owns what saving one means. Same contract as the board's MODELS
    // bar — /api/config replaces the WHOLE saved config, so the new path is
    // merged over the current one, fetched at save time.
    onSavePath: async (newPath) => {
      const st = await api("/api/state");
      const config = Object.assign({}, st.config || {}, { LLAMA_MODELS_DIR: newPath });
      await api("/api/config", { method: "POST", body: JSON.stringify({ config, restart: false }) });
      toast(t("saved"));
      await refresh();
    },
  });
  // The tree, the filters and the places are built with t() into innerHTML,
  // so switching language rebuilds them.
  onLangChange(() => { refresh(); if (stores) stores.render(); if (moves) moves.render(); });
  bindUserChip();
  bindFreshness();
  bindStagedButtons();
  bindListControls();
  if ($("mdlSearch")) $("mdlSearch").value = view.query;
  fillVersionChipFromHealth();

  $("confirmCancel").addEventListener("click", () => settleAppConfirm(false));
  $("confirmDelete").addEventListener("click", () => { if (ui.pendingConfirm) ui.pendingConfirm(); });
  $("confirmOverlay").addEventListener("click", (e) => {
    if (e.target.id === "confirmOverlay") settleAppConfirm(false);
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !$("confirmOverlay").hidden) settleAppConfirm(false);
  });

  $("mdlTree").addEventListener("change", updatePicked);
  $("mdlSelectAll").addEventListener("click", () => {
    document.querySelectorAll("#mdlTree input[data-del-path]").forEach((el) => { el.checked = true; });
    updatePicked();
  });
  $("mdlDelete").addEventListener("click", async () => {
    const picked = [...document.querySelectorAll("#mdlTree input[data-del-path]:checked")];
    if (!picked.length) return;
    const bytes = picked.reduce((a, el) => a + Number(el.dataset.size || 0), 0);
    // The assemblies naming the picked files go with them (issue #271): the question names each (machine:cell) and says which run now.
    const rows = new Map((last?.data?.files || []).map((f) => [f.path, f]));
    const cells = new Map();
    let legacy = false;
    for (const el of picked) {
      const f = rows.get(el.dataset.delPath);
      if (!f) continue;
      const running = new Set(f.readBy || []);
      for (const who of f.referencedBy || []) {
        if (who === "legacy") { legacy = true; continue; }
        cells.set(who, cells.get(who) || running.has(who));
      }
    }
    let question = t("gcConfirm", { count: String(picked.length) }) + ` (${fmtGb(bytes)})`;
    if (cells.size) {
      question += " " + t("gcConfirmCells", { names: [...cells.keys()].join(", ") });
      if ([...cells.values()].some(Boolean)) question += " " + t("gcConfirmCellsRunning");
    }
    if (legacy) question += " " + t("gcConfirmLegacy");
    if (!(await appConfirm(question, { confirmLabel: t("gcDelete") }))) return;
    const btn = $("mdlDelete");
    btn.disabled = true; btn.classList.add("btn-busy");
    try {
      const res = await api("/api/models/gc", {
        method: "POST",
        body: JSON.stringify({ files: picked.map((el) => el.dataset.delPath), withCells: cells.size > 0 }),
      });
      toast(t("gcFreed", { gb: String(res.freedGb) }));
      if (Array.isArray(res.cells) && res.cells.length) toast(t("gcCellsDeleted", { count: String(res.cells.length) }));
      // The Strata work copies the deletion took on the machines, and those it had to leave (issue #2).
      const copies = Array.isArray(res.strata) ? res.strata : [];
      const removed = copies.filter((copy) => copy.ok === true);
      const kept = copies.filter((copy) => copy.ok !== true);
      if (removed.length) {
        const gb = removed.reduce((sum, copy) => sum + Number(copy.freedBytes || 0), 0) / 1073741824;
        toast(t("gcStrataFreed", { count: String(removed.length), gb: gb.toFixed(2) }));
      }
      if (kept.length) toast(t("gcStrataKept", { count: String(kept.length) }));
      await refresh();
    } catch (err) {
      toast(err.message);
    } finally {
      btn.disabled = false; btn.classList.remove("btn-busy");
    }
  });

  refresh();
});
