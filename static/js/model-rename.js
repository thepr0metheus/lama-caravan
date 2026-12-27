import { CaravanIcon } from "./caravan-icons.js";
// Renaming a model's folder or file inside the place it lies in (issue #238; the owner, 2026-11-22: «давай. лишнее не будет»). The server
// renames one path of one store in one rename(2) and takes along what names it (#216): the saved assemblies' settings, a library's header
// memory and every machine's copies; it refuses, with a code, whatever would leave one of them behind. This module is the page's half:
// - RenameRule: which rows offer it, and the one rule the page needs as the program has it (a file's ending), held with the program's copy
//   to contract/store_rename.json; where a path lies is the program's rule alone — the page asks it of the server, never of its own copy;
// - RenamePlaces: what each place holds at and under a path, out of the page's two listings — the places it lies in, how much, who names it;
// - RenameCopies: which machines report a copy of it, out of the narrow read of the machines' reports (issue #240);
// - RenameWords: a refusal in words, by its code;
// - RenameQuestion: the window — what was, what will be (the box) and what follows — which sends the rename itself when its button is
//   pressed, so that a refusal stays in the window, in words, beside the path that was refused;
// - RenameJobs: what a rename says on the tree's rows afterwards — on its way, renamed (with what followed, machine by machine) or not
//   renamed and why. The move tracker (model-moves.js) asks it: a rename is a move inside one store and comes back in its list of jobs.
// Data: /api/model-stores/move (`as`), /api/model-stores/moves, /api/model-stores/copies (the machines' copies of a path), /api/machines (their names).
import { appConfirm, appPrompt } from "./dialogs.js";
import { t } from "./i18n.js";
import { LibraryPath } from "./library-path.js";
import { ModelCopy } from "./model-copy.js";
import { ModelOwners } from "./model-owners.js";
import { StoreCard } from "./store-card.js";
import { api, escapeHtml, fmtGb, refusalSaid } from "./utils.js";

const FINISHED = new Set(["done", "failed", "cancelled"]);
const ITEM_FINAL = new Set(["done", "skipped", "cancelled"]);

/** The rules of a rename the page asks before it offers or sends one. */
export class RenameRule {
  /** The one kind of model folder a rename takes: a checkpoint's. A listing gives a folder row one of three kinds (rules::ModelFiles::
   *  folder_kind), and the server keeps the name of the other two (issue #441): a hub's cache (`hf-cache`, #436), whose snapshots are links
   *  by their names (`hub-cache`), and a folder a package's table of models names (#437), which its runner finds by its path
   *  (`table-path`) — its kind is `table` (#438), whatever runner's table names it. */
  static RENAMED_KIND = "safetensors";

  /** Whether the server keeps the name of a folder of `kind`, and of every path that holds one: any folder kind but a checkpoint's. A file and
   *  an ordinary folder say no kind. */
  static keeps(kind) {
    return !!kind && kind !== RenameRule.RENAMED_KIND;
  }

  /** The ending of the name a path ends in, from the last dot of its last part (".gguf"); "" for a name with no dot. The page's copy of
   *  rules::StorePath::ending: a listing knows a model file by it, byte for byte. */
  static ending(path) {
    const name = String(path ?? "").split("/").pop();
    const dot = name.lastIndexOf(".");
    return dot < 0 ? "" : name.slice(dot);
  }

  /** Whether a file renamed from `from` to `to` keeps its ending: renamed out of it, a model file drops out of every listing while the
   *  assemblies that name it follow it there. The server refuses the same (`other-ending`); asked here first, it is said before a request. */
  static keepsEnding(from, to) {
    return RenameRule.ending(from) === RenameRule.ending(to);
  }

  /** Whether a row offers to rename what lies at `path`: a file or a folder inside a model's folder — the model's own folder keeps its name
   *  (the notes, likes and marks on a model hang on it), and a file straight in the library has no folder to stay in; not a folder whose name
   *  the server keeps (`keeps`); not one part of a split model, whose folder renames its parts together. A branch that holds a folder the
   *  server keeps is kept too: the index says so (RenamePlaces). What else the server refuses, it refuses in words. */
  static offers(path, { folder = false, kind = "" } = {}) {
    if (!new LibraryPath(path).model() || RenameRule.keeps(kind)) return false;
    return folder || !ModelCopy.part(path);
  }

  /** The new path as a row names it: the new name when only the name changed, else the path inside the model's folder. */
  static shown(from, to) {
    const parent = (path) => String(path).split("/").slice(0, -1).join("/");
    if (parent(from) === parent(to)) return String(to).split("/").pop();
    return String(to).split("/").slice(1).join("/");
  }
}

/** What each place holds at a path and under it, out of the page's two listings: one index a drawing makes, which every row asks. */
export class RenamePlaces {
  constructor() {
    // A path — a file, a model folder or any folder above them — → what lies at it and under it: the places that hold it, how many items,
    // their bytes (null once one of them was not sized), who names them (null once one of them did not say: not known, never "nobody"),
    // whether a running assembly reads one of them (this disk's listing says so; a library's does not, and the server asks for itself), and
    // whether one of them is a folder whose name the server keeps (RenameRule.keeps, by the row's kind in either listing: issue #441).
    this.at = new Map();
  }

  /** Of this disk's listing (`/api/models/unused` files) and the libraries' (`/api/model-stores/files` libraries). */
  static of(local, libraries) {
    const places = new RenamePlaces();
    for (const f of local || []) places.add("local", f.path, f.sizeBytes, f.referencedBy, f.readBy, f.kind);
    for (const lib of libraries || []) {
      for (const f of lib.files || []) places.add(lib.id, f.path, f.size, f.referencedBy, null, f.kind);
    }
    return places;
  }

  add(store, path, size, named, read, kind = "") {
    const parts = String(path ?? "").split("/").filter(Boolean);
    for (let end = 1; end <= parts.length; end += 1) {
      const key = parts.slice(0, end).join("/");
      if (!this.at.has(key)) this.at.set(key, { stores: new Set(), count: 0, bytes: 0, named: new Set(), read: false, kept: false });
      const at = this.at.get(key);
      at.stores.add(String(store));
      at.count += 1;
      at.bytes = at.bytes === null || !Number.isFinite(size) ? null : at.bytes + size;
      if (!Array.isArray(named)) at.named = null;
      else if (at.named) named.forEach((who) => at.named.add(String(who)));
      if (Array.isArray(read) && read.length) at.read = true;
      if (RenameRule.keeps(kind)) at.kept = true;
    }
  }

  /** The places that hold something at `path` or under it, by id, sorted. */
  stores(path) {
    const at = this.at.get(path);
    return at ? [...at.stores].sort() : [];
  }

  /** What lies at `path` and under it — {count, bytes, named, read, kept} — or null when nothing does. */
  facts(path) {
    const at = this.at.get(path);
    return at ? { count: at.count, bytes: at.bytes, named: at.named ? [...at.named].sort() : null, read: at.read, kept: at.kept } : null;
  }
}

/** Which machines report a copy of a path: the machines' own reports say what their caches hold (issue #170), and the narrow read brings
 *  them without the board's picture (issue #240). Which of a machine's copies lie at or under the path is the program's rule, one for the
 *  rename and this question together (`rules::StorePath::lies_in`): the page asks the question and does not answer it twice. */
export class RenameCopies {
  /** Of the rows the read sent — one per machine that keeps a cache: `id`, `name`, `online`, `held` — `holders`, the machines that report a
   *  copy {name, online, n}, and `unsure`, those that keep a cache and do not say all they hold (`held` came not a number). Null when the
   *  rows did not come: not known, and the question says so. A machine that keeps no cache is not among the rows: it keeps no copy of a
   *  store's file, and the server asks it nothing. */
  static of(rows) {
    if (!Array.isArray(rows)) return null;
    const holders = [];
    const unsure = [];
    for (const row of rows) {
      const name = String((row && (row.name || row.id)) || "");
      if (typeof (row && row.held) !== "number") unsure.push({ name });
      else if (row.held > 0) holders.push({ name, online: row.online === true, n: row.held });
    }
    return { holders, unsure };
  }

  /** The same, read now; null when the answer did not come. Read narrow, and not off the board's picture (issue #240): a read of the picture
   *  says a board is watched, and while one is the tick pulls every scout every five seconds — a dialog three lines tall set the whole fleet
   *  to reporting for half a minute. */
  static async read(path, send = api) {
    try {
      const said = await send(`/api/model-stores/copies?path=${encodeURIComponent(path)}`);
      return RenameCopies.of(said && said.hosts);
    } catch {
      return null;
    }
  }
}

/** A refusal of the server in words, by its code. */
export class RenameWords {
  /** The planner's codes (/api/model-stores/move) → the keys of their words. A code the server adds tomorrow is said in the server's own
   *  words, never dropped: a refusal with no reason would be half an answer. `busy` is one code for another move and a download alike. */
  static CODES = {
    "other-model": "mdlRenameNoOtherModel", "hub-cache": "mdlRenameNoHubCache", "split-part": "mdlRenameNoSplitPart",
    "other-store": "mdlRenameNoOtherStore", "name-taken": "mdlRenameNoNameTaken", busy: "mdlRenameNoBusy", "in-use": "mdlRenameNoInUse",
    "other-ending": "mdlRenameNoEnding", "bad-path": "mdlRenameNoBadPath", "into-itself": "mdlRenameNoIntoItself",
    "same-store": "mdlRenameNoSame", link: "mdlRenameNoLink", "unknown-file": "mdlRenameNoUnknown", "no-source": "mdlRenameNoSource",
    "table-path": "mdlRenameNoTablePath", "own-words": "mdlRenameNoOwnWords", "by-link": "mdlRenameNoByLink",
    "whole-folder": "mdlRenameNoWholeFolder",
  };

  /** The words of `answer` ({code, error, cells}); `vars` fill them: {model, ending, place}, and the assemblies it is refused for (`cells`,
   *  #758), as `name` says their marks. A place that is not usable now (`source-<state>`) is said with its state's word. */
  static of(answer, vars = {}, name = ModelOwners.by()) {
    const code = String((answer && answer.code) || "");
    if (RenameWords.CODES[code]) return t(RenameWords.CODES[code], { ...vars, names: new ModelOwners(answer.cells).line(name) });
    if (code.startsWith("source-")) return t("mdlRenameNoSourceState", { ...vars, state: StoreCard.stateWord(code.slice(7), t) });
    return String((answer && answer.error) || code || "?");
  }

  /** Why the server began no move between two stores, in words. A file that a running assembly reads, or a stopped one finds through a link (#793), is said with
   *  the assemblies, as `name` says their marks (#787): «machine:cell», which the server has them by, stands on no page. The rest goes by the refusal's key, else
   *  in the server's own words. */
  static ofMove(answer, name = ModelOwners.by()) {
    const key = { "in-use": "moveNoInUse", "by-link": "moveNoByLink" }[answer.code];
    if (key) return t(key, { names: new ModelOwners(answer.cells).line(name) });
    return refusalSaid(answer) || "failed";
  }

  /** What a machine did with its copies after a rename (`followed.copies[]`), by the code the server gives each outcome (issue #240, found on
   *  #238: the server's sentence was all the page had, so a Russian board repeated «the scout 2.54.0 does not rename its copies» in English).
   *  The server's words are not dropped: they say a code the page has no words for yet, exactly as `of` does above. */
  static COPY_CODES = {
    "scout-old": "mdlRenameCopyScoutOld", "not-reached": "mdlRenameCopyNotReached",
    "no-answer": "mdlRenameCopyNoAnswer", "shelf-refused": "mdlRenameCopyRefused",
  };

  /** One machine's line of copies: `copy` is what the move kept of it, `host` names the machine in the board's own words. */
  static copyLine(copy, host) {
    const key = RenameWords.COPY_CODES[String((copy && copy.code) || "")];
    if (!key) return t("mdlRenameResultKept", { host, why: String((copy && copy.why) || "?") });
    if (copy.code === "scout-old") {
      return t(key, { host, version: String(copy.version || "?"), needs: String(copy.needs || "?") });
    }
    if (copy.code === "shelf-refused") {
      return t(key, { host, shelves: (Array.isArray(copy.shelves) ? copy.shelves : []).join(", ") || "?" });
    }
    return t(key, { host });
  }
}

/** The question before a rename, and the rename sent from it. */
export class RenameQuestion {
  /** The ✎ on a row: what it renames, in which place, and whether it is a folder. */
  static buttonHtml(path, store, folder) {
    return `<button class="mdl-rename" type="button" data-rename="${escapeHtml(path)}" data-rename-store="${escapeHtml(store)}"`
      + ` data-rename-scope="${folder ? "folder" : "file"}" data-t="models-rename-open" data-t-id="${escapeHtml(path)}"`
      + ` title="${escapeHtml(t("mdlRenameOpen"))}" aria-label="${escapeHtml(t("mdlRenameOpenFor", { path }))}">${CaravanIcon.html("edit")}</button>`;
  }

  /** The words above the box: where it lies and how much, the folder it stays in, a file's ending, and what follows the new path — the
   *  assemblies that name it and the machines' copies; what is not known is said so. The controller's own launch config is no assembly and
   *  keeps its path: the server refuses such a rename. */
  static text({ place, folder, facts, model, ending, copies, name = ModelOwners.by() }) {
    const size = facts && facts.bytes !== null ? fmtGb(facts.bytes) : "?";
    const where = folder ? t("mdlRenameFolder", { place, n: facts ? facts.count : 0, size }) : t("mdlRenameFile", { place, size });
    const lines = [where, t("mdlRenameStays", { model })];
    if (!folder) lines.push(t("mdlRenameKeepsEnding", { ending }));
    lines.push("");
    const owners = facts && facts.named ? new ModelOwners(facts.named) : null;
    lines.push(!owners ? t("mdlRenameCellsUnknown") : owners.cells.length ? t("mdlRenameCells", { names: owners.line(name) }) : t("mdlRenameCellsNone"));
    if (owners && owners.ownConfig) lines.push(t("mdlRenameOwnConfig"));
    lines.push(...RenameQuestion.copiesLines(copies));
    return lines.join("\n");
  }

  /** What the question says of the machines' copies. */
  static copiesLines(copies) {
    if (!copies) return [t("mdlRenameCopiesUnknown")];
    const named = (rows) => rows.map((row) => (row.n > 1 ? `${row.name} (${row.n})` : row.name)).join(", ");
    const here = copies.holders.filter((row) => row.online);
    const away = copies.holders.filter((row) => !row.online);
    const lines = [];
    if (here.length) lines.push(t("mdlRenameCopies", { names: named(here) }));
    if (away.length) lines.push(t("mdlRenameCopiesAway", { names: named(away) }));
    if (copies.unsure.length) lines.push(t("mdlRenameCopiesUnsure", { names: named(copies.unsure) }));
    return lines.length ? lines : [t("mdlRenameCopiesNone")];
  }

  /** The part of the box chosen when the window opens: the last name, without a file's ending — a rename is mostly a new name, and typing
   *  over it keeps the folders and the ending. */
  static selection(path, folder) {
    const ending = folder ? "" : RenameRule.ending(path);
    return [path.lastIndexOf("/") + 1, path.length - ending.length];
  }

  /** Asks, and sends the rename from the window when its button is pressed: resolves the job the server took, or null when the operator
   *  said no. `where`: {path, store, folder, place, facts, name}, `name` saying an assembly's mark in words. A refusal keeps the window open with
   *  its words beside the box. */
  static async ask(where, { send = api, prompt = appPrompt, copies = RenameCopies.read } = {}) {
    const { path, store, folder, place, facts, name } = where;
    const model = new LibraryPath(path).model();
    const ending = folder ? "" : RenameRule.ending(path);
    const seen = await copies(path, send);
    let job = null;
    const check = async (typed) => {
      const to = String(typed ?? "").trim();
      if (to === path) return { ok: false, words: t("mdlRenameNoSame") };
      if (!folder && !RenameRule.keepsEnding(path, to)) return { ok: false, words: t("mdlRenameNoEnding", { ending }) };
      const res = await send("/api/model-stores/move", { method: "POST", body: { files: [path], from: store, to: store, as: to } });
      if (!res || res.ok !== true) return { ok: false, words: RenameWords.of(res, { model, ending, place }, name) };
      job = res.job || null;
      return { ok: true };
    };
    const value = await prompt(t("mdlRenameTitle"), {
      title: t("mdlRenameTitle"), text: RenameQuestion.text({ place, folder, facts, model, ending, copies: seen, name }), detail: path,
      value: path, select: RenameQuestion.selection(path, folder), confirmLabel: t("mdlRenameGo"), needed: t("mdlRenameNeeded"),
      checking: t("mdlRenameChecking"), scene: "move", check,
    });
    return value === null ? null : job;
  }
}

/** What a rename job says on the tree's rows: on its way, renamed, or not renamed and why. */
export class RenameJobs {
  /** Why a rename left a path where it was, code → key; a code the server adds tomorrow is shown as it is. */
  static NOTES = { "local-gone": "mdlRenameNoteGone", "name-taken": "mdlRenameNoteTaken", "in-use": "mdlRenameNoteInUse", link: "mdlRenameNoteLink",
    "own-words": "mdlRenameNoteOwnWords", "by-link": "mdlRenameNoteByLink", "whole-folder": "mdlRenameNoteWholeFolder",
    "cross-device": "mdlRenameNoteDevice", errors: "moveNoteErrors" };

  /** `list()`: the page's answer that says the assemblies' names by their marks (`ModelOwners.by`). */
  constructor(list = () => null) {
    this.list = list;
    // A path — where a rename took a path from, or where it took it — → {job, row} of the newest rename that names it.
    this.byKey = new Map();
  }

  /** What says an assembly's mark in the words of the page's answer. */
  get name() { return ModelOwners.by(this.list()); }

  /** Whether a row of a job is a rename's: a rename says where it goes. */
  static is(row) {
    return !!(row && row.to);
  }

  /** The renames among the jobs, newest first as the server lists them. */
  index(jobs) {
    this.byKey = new Map();
    for (const job of jobs || []) {
      for (const row of job.files || []) {
        if (!RenameJobs.is(row)) continue;
        for (const key of [row.path, row.to]) if (!this.byKey.has(key)) this.byKey.set(key, { job, row });
      }
    }
  }

  /** The rename still on its way at `key` — from where, or to where, it takes the path — or null. */
  pending(key) {
    const hit = this.byKey.get(key);
    return hit && !FINISHED.has(hit.job.status) && !ITEM_FINAL.has(hit.row.item) ? hit : null;
  }

  /** The note a finished rename leaves at `key` until it is hidden: `done` on the new path, `stayed` on the old one with why. A rename
   *  stopped by hand says nothing: the operator knows. */
  note(key, seen) {
    const hit = this.byKey.get(key);
    if (!hit || !FINISHED.has(hit.job.status) || seen.has(`${hit.job.id}|${key}`)) return null;
    const { job, row } = hit;
    if (row.item === "done") return key === row.to ? { kind: "done", job, row } : null;
    if (key !== row.path) return null;
    if (row.item === "skipped") return { kind: "stayed", job, row, why: RenameJobs.why(row) };
    if (job.status === "failed" && !ITEM_FINAL.has(row.item)) return { kind: "stayed", job, row, why: job.reason || t("moveStatusFailed") };
    return null;
  }

  static why(row) {
    return RenameJobs.NOTES[row.note] ? t(RenameJobs.NOTES[row.note]) : String(row.note || "?");
  }

  /** What changes the tree when it changes, by key: the paths on their way with the phase of their job — in line, renaming, held up: the
   *  row's words change with it — and the notes. */
  shape(seen) {
    const parts = [];
    for (const key of this.byKey.keys()) {
      const way = this.pending(key);
      if (way) parts.push(`~${key}:${way.job.status}`);
      else if (this.note(key, seen)) parts.push(`note:${key}`);
    }
    return parts;
  }

  /** The ids of the renames that have ended: one more than before is a path the libraries' listing must be read again for. */
  ended() {
    const ids = new Set();
    for (const { job } of this.byKey.values()) if (FINISHED.has(job.status)) ids.add(job.id);
    return ids;
  }

  /** How many machines kept a copy under the old path, out of what followed the rename; 0 when nothing was said of the copies. */
  static kept(job) {
    const copies = job.followed && Array.isArray(job.followed.copies) ? job.followed.copies : [];
    return copies.filter((copy) => copy.ok !== true).length;
  }

  /** What a row at `key` says of a rename: on its way, with Stop beside it; renamed, a button that tells what followed; not renamed, why. */
  html(key, seen) {
    const way = this.pending(key);
    if (way) return RenameJobs.wayHtml(key, way);
    const note = this.note(key, seen);
    if (!note) return "";
    const id = escapeHtml(note.job.id);
    const hide = escapeHtml(t("moveStayedHide"));
    const dismiss = `<button class="mdl-mini" type="button" data-move-seen="${id}" data-move-seen-path="${escapeHtml(key)}" data-t="models-rename-dismiss"`
      + ` data-t-id="${escapeHtml(key)}" title="${hide}" aria-label="${hide}">${CaravanIcon.html("close")}</button>`;
    if (note.kind === "stayed") {
      return `<span class="mdl-stayed" data-t="models-rename-stayed" data-t-id="${escapeHtml(key)}"${note.row.detail ? ` title="${escapeHtml(note.row.detail)}"` : ""}>`
        + `${CaravanIcon.html("warn")} ${escapeHtml(t("mdlRenameNotDone", { why: note.why }))}</span>${dismiss}`;
    }
    const kept = RenameJobs.kept(note.job);
    const label = kept ? t("mdlRenameDoneKept", { n: kept }) : t("mdlRenameDoneWord");
    return `<button class="mdl-renamed${kept ? " kept" : ""}" type="button" data-rename-done="${id}" data-rename-key="${escapeHtml(key)}" data-t="models-rename-done"`
      + ` data-t-id="${escapeHtml(key)}" title="${escapeHtml(t("mdlRenameDoneTip"))}">${CaravanIcon.html(kept ? "warn" : "done")} ${escapeHtml(label)}</button>${dismiss}`;
  }

  static wayHtml(key, { job, row }) {
    const phase = job.status === "waiting" ? (job.reason ? t("moveRowWaiting", { why: job.reason }) : t("moveStatusWaiting"))
      : job.status === "running" ? t("mdlRenamePhaseRunning") : t("movePhaseQueued");
    const stop = escapeHtml(t("moveStop"));
    return `<span class="mdl-rename-way${job.status === "waiting" ? " stalled" : ""}" data-t="models-rename-progress" data-t-id="${escapeHtml(key)}"`
      + ` title="${escapeHtml(`${row.path} → ${row.to}`)}">${CaravanIcon.html("edit")} → ${escapeHtml(RenameRule.shown(row.path, row.to))} · ${escapeHtml(phase)}</span>`
      + `<button class="mdl-mini mdl-move-stop" type="button" data-move-stop="${escapeHtml(job.id)}" data-t="models-rename-stop" data-t-id="${escapeHtml(key)}"`
      + ` title="${stop}" aria-label="${stop}">${CaravanIcon.html("close")}</button>`;
  }

  /** What followed a finished rename, machine by machine: the paths, the assemblies that name the new one, as `name` says their marks, and each
   *  machine's copies. A machine is named by the bar's list when it is read, by its id when it is not. */
  static detailsText(job, names = new Map(), name = ModelOwners.by()) {
    const row = (job.files || []).find(RenameJobs.is) || {};
    const lines = [`${row.path} → ${row.to}`, ""];
    const followed = job.followed && typeof job.followed === "object" ? job.followed : null;
    if (!followed) return [...lines, t("mdlRenameResultUnknown")].join("\n");
    const owners = new ModelOwners(followed.cells);
    lines.push(owners.cells.length ? t("mdlRenameResultCells", { names: owners.line(name) }) : t("mdlRenameResultCellsNone"), "");
    const copies = Array.isArray(followed.copies) ? followed.copies : [];
    if (!copies.length) return [...lines, t("mdlRenameResultNoCaches")].join("\n");
    lines.push(t("mdlRenameResultCopiesHead"));
    for (const copy of copies) {
      const host = names.get(copy.hostId) || String(copy.hostId || "?");
      if (copy.ok !== true) lines.push(RenameWords.copyLine(copy, host));
      else if (Number(copy.renamed) > 0) lines.push(t("mdlRenameResultCopied", { host, n: Number(copy.renamed) }));
      else lines.push(t("mdlRenameResultNoCopy", { host }));
    }
    return lines.join("\n");
  }

  /** The machines' names as the bar lists them, id → name; empty when the list did not come. */
  static async machineNames(send = api) {
    try {
      const res = await send("/api/machines");
      return new Map(((res && res.machines) || []).map((m) => [String(m.id), String(m.name || m.id)]));
    } catch {
      return new Map();
    }
  }

  /** What followed, in a window: resolves true when the operator chose to hide the note. */
  async details(job, { send = api, confirm = appConfirm } = {}) {
    const names = await RenameJobs.machineNames(send);
    return confirm(RenameJobs.detailsText(job, names, this.name), {
      title: t("mdlRenameDoneTitle"), confirmLabel: t("moveStayedHide"), cancelLabel: t("close"), danger: false, scene: "move",
    });
  }
}
