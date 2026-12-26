// A cell's log in the Power step of its machine's page (1.3.623): the last lines its server wrote and the runs there are to read, as
// the machine's scout reads them (2.36, GET /api/llama-node/log) and the controller passes them on (GET /api/cell-log?cell=<cellId>)
// — the board is https, the scout plain http. A cell's logs follow its id, whatever ports its runs leased. Before, the page said only
// what the scout reported of a failure: a reason and eight lines.
//
// What was read is kept here, by cell id, and not in the page: the board repaints the lane wholesale, and a log read into the page
// would go with the next repaint. The step draws it from here (html), and here its lines stay where the person reads them.
//
// The log takes turns with the conversation on one card (launch-cell-stage.js, issue #676), and the step is open nearly always. So a
// log is read only while its tab is open (`follow`): when it comes onto the page, and again while it stands there and grows. It is
// written over itself in place (in-place.js), and nothing of it is shut while it is read: neither the keyboard nor the list of runs is
// taken from the hand on it.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { InPlace } from "./in-place.js";
import { LogScroll } from "./log-scroll.js";
import { api, escapeHtml, isAdminsOnly, refusalSaid } from "./utils.js";

export class CellLog {
  /** The view's data-t names (docs/testability.md): the section, the button that reads the log, the one that reads it again,
   *  the choice of a run and the lines. data-t-id = the cell's id; the section's data-t-state says idle, loading, ok, error, closed. */
  static HOOKS = { view: "cell-log", show: "cell-log-show", refresh: "cell-log-refresh", run: "cell-log-run", lines: "cell-log-lines" };
  /** The log the page shows: it stands in the open tab of the launch block; a tab that is not open is not in the page. */
  static SHOWN = '[data-cell-details-live] [data-cell-window-panel="log"] [data-cell-log-view]';
  static LINES = ".cw-tail-lines";
  /** How often the present run of a running cell is read again while its log is shown. */
  static EVERY_MS = 5000;
  /** The name of a run rotate put aside: the log's stem, the moment, maybe a number (the scout's CellLog.RUN_STAMP). */
  static EARLIER = /\.\d{8}-\d{6}(?:-\d+)?\.log$/;

  constructor({ call = api, now = () => Date.now(), when = (epoch) => Dating.of(lang).dateTime(epoch) } = {}) {
    this.call = call;
    this.now = now;
    this.when = when;
    // cellId → {state, run, runs, lines, error, at, reading}; `reading` — the read under way: which run, and whether the page asked for it itself.
    this.cells = new Map();
    this.places = new Map();   // cellId → where its lines are read (log-scroll.js): at their end, or at the line the person scrolled to
    this.on = "";              // the log that stood on the page at the last look, whether its assembly ran, and the fall it was at
    this.bound = false;
  }

  /** What is known of the log of cell `cellId`: the state of one never read when nothing is. */
  of(cellId) {
    return { state: "idle", run: "", runs: [], lines: [], error: "", at: 0, reading: null, ...(this.cells.get(String(cellId)) || {}) };
  }

  placeOf(cellId) {
    if (!this.places.has(cellId)) this.places.set(cellId, new LogScroll());
    return this.places.get(cellId);
  }

  /** True for the present run's log: not one rotate put aside. */
  static present(name) {
    return !!name && !CellLog.EARLIER.test(String(name));
  }

  /** The words of a run in the choice: this run or an earlier one, and when its last line was written. */
  runWords(row) {
    const time = Number(row.modifiedAt) > 0 ? this.when(Number(row.modifiedAt)) : "?";
    return t(CellLog.present(row.name) ? "cwLogTailNow" : "cwLogTailBefore", { time });
  }

  /** The run the choice stands at: the one that was read, or the one the person has just picked, which is on its way. */
  static chosen(s) { return s.reading?.run || s.run; }

  /** The Log tab's section of cell `cellId`. `live`: the cell runs, so its present run grows and is read again while shown. `fell`: the moment of its last
   *  fall, whose words stand over these lines (issue #764). Its name is for a reader of the screen: who looks has it on the tab. */
  html(cellId, { live = false, fell = "" } = {}) {
    const s = this.of(cellId);
    const k = escapeHtml(String(cellId));
    const H = CellLog.HOOKS;
    const open = `<section class="cw-sec cw-tail" aria-label="${escapeHtml(t("cwLogTailTitle"))}"${s.reading && !s.reading.quiet ? ' aria-busy="true"' : ""}`
      + ` data-cell-log-view="${k}" data-cell-log-live="${live ? "1" : ""}" data-cell-log-fell="${escapeHtml(fell)}" data-t="${H.view}" data-t-id="${k}" data-t-state="${s.state}">`;
    const read = (hook, attr, words) => `<button type="button" class="cw-btn" ${attr}="${k}" data-t="${hook}" data-t-id="${k}">${escapeHtml(words)}</button>`;
    if (s.state === "idle") {
      return `${open}<p class="cw-empty">${escapeHtml(t("cwLogTailLead"))}</p>`
        + `<div class="cw-buttons">${read(H.show, "data-cell-log-show", t("cwLogTailShow"))}</div></section>`;
    }
    const retry = `<div class="cw-buttons">${read(H.show, "data-cell-log-show", t("cwLogTailRetry"))}</div>`;
    if (s.state === "loading") {
      // Asked again after a refusal, the press stays where the hand is.
      return `${open}<p class="cw-empty"><span class="topology-spinner" aria-hidden="true"></span> ${escapeHtml(t("cwLogTailLoading"))}</p>${s.error ? retry : ""}</section>`;
    }
    // The log is an administrator's to read (issue #772): the section stays and says so, with nothing to press.
    if (s.state === "closed") return `${open}<p class="cw-empty">${escapeHtml(t("onlyAdminSees"))}</p></section>`;
    if (s.state === "error") return `${open}<p class="cw-tail-error" role="alert">${escapeHtml(s.error)}</p>${retry}</section>`;
    const options = s.runs.map((row) => `<option value="${escapeHtml(row.name)}"${row.name === CellLog.chosen(s) ? " selected" : ""}>`
      + `${escapeHtml(this.runWords(row))}</option>`).join("");
    const choose = s.runs.length > 1
      ? `<select class="cw-tail-run" data-cell-log-run="${k}" data-t="${H.run}" data-t-id="${k}" aria-label="${escapeHtml(t("cwLogTailRunLabel"))}">${options}</select>`
      : `<span class="cw-tail-run-one">${escapeHtml(s.runs[0] ? this.runWords(s.runs[0]) : "")}</span>`;
    const lines = s.lines.length
      ? `<pre class="cw-tail-lines" data-t="${H.lines}" data-t-id="${k}">${escapeHtml(s.lines.join("\n"))}</pre>`
      : `<p class="cw-empty">${escapeHtml(t("cwLogTailEmpty"))}</p>`;
    const growing = live && CellLog.present(s.run);
    return `${open}<div class="cw-tail-head">${choose}<span class="cw-tail-count">${escapeHtml(t("cwLogTailCount", { n: String(s.lines.length) }))}</span>`
      + `${read(H.refresh, "data-cell-log-refresh", t("cwLogTailRefresh"))}</div>${lines}`
      + `${growing ? `<p class="cw-tail-note">${escapeHtml(t("cwLogTailLive"))}</p>` : ""}</section>`;
  }

  /** Reads the log of cell `cellId` — the run `run`, or the newest — and draws the section again where it stands in `doc`. A
   *  read already under way is not doubled; another run picked meanwhile is read at once, and the answer of the one before is
   *  let go. `quiet`: the page reads a log that grows by itself, and says nothing of it. A refusal is said in the page's words where it
   *  has them, else in the scout's or the controller's, as they came. */
  async load(cellId, { run = "", doc = globalThis.document, quiet = false } = {}) {
    const k = String(cellId);
    const before = this.of(k);
    if (before.reading?.run === run) return before;
    const reading = { run, quiet };
    this.cells.set(k, { ...before, reading, state: before.state === "ok" || before.state === "closed" ? before.state : "loading" });
    this.paint(doc, k);
    const query = new URLSearchParams({ cell: k, ...(run ? { run } : {}) });
    let next;
    try {
      const got = await this.call(`/api/cell-log?${query}`);
      next = got?.ok
        ? { state: "ok", run: String(got.run || ""), runs: Array.isArray(got.runs) ? got.runs : [],
            lines: Array.isArray(got.lines) ? got.lines.map(String) : [], error: "" }
        : { ...before, state: "error", error: String(refusalSaid(got) || t("cwLogTailNone")) };
    } catch (e) {
      next = isAdminsOnly(e?.data) ? { ...before, state: "closed", error: "" } : { ...before, state: "error", error: String(e?.message || e) };
    }
    if (this.of(k).reading !== reading) return this.of(k);
    this.cells.set(k, { ...next, at: this.now(), reading: null });
    this.paint(doc, k);
    return this.of(k);
  }

  /** Writes the section of `cellId` over itself where it stands in `doc`, keeping the reader where they were: at the end when they were
   *  there (a tail is read at its end), at their line when they had scrolled up. The keyboard goes to the first press there is when the one
   *  it stood on is gone. */
  paint(doc, cellId) {
    const esc = globalThis.CSS?.escape ? globalThis.CSS.escape(cellId) : String(cellId).replace(/["\\]/g, "\\$&");
    const view = doc?.querySelector?.(`[data-cell-log-view="${esc}"]`);
    if (!view) return;
    const place = this.placeOf(cellId), held = doc.activeElement, inside = view.contains(held);
    place.remember(view.querySelector(CellLog.LINES));
    InPlace.write(view, this.html(cellId, { live: view.dataset.cellLogLive === "1", fell: view.dataset.cellLogFell }));
    place.restore(view.querySelector(CellLog.LINES));
    // What a list has chosen is its value and not its markup, once a hand was on it (in-place.js).
    const pick = view.querySelector("[data-cell-log-run]");
    if (pick) pick.value = CellLog.chosen(this.of(cellId));
    if (inside && !view.contains(held)) view.querySelector("button")?.focus({ preventScroll: true });
  }

  /** The log the page shows, followed: after every drawing of the launch block (machine-build.js `mounted`) and on the poll's tick. It is read
   *  when it comes onto the page — its tab was opened, its step or its assembly come back to, or the assembly started, stopped or fell under it, so
   *  its last words are there: a start that falls again and again never ran (issue #764) —, and every EVERY_MS while the assembly runs and its present
   *  run is chosen: an earlier one does not change.
   *  Nothing is read when the page shows no log (issue #676). */
  follow(doc = globalThis.document) {
    const view = doc?.querySelector?.(CellLog.SHOWN);
    if (!view) {
      this.on = "";
      return null;
    }
    const { cellLogView: cellId, cellLogLive, cellLogFell } = view.dataset, live = cellLogLive === "1", s = this.of(cellId), on = `${cellId} ${live} ${cellLogFell}`;
    this.placeOf(cellId).drawn(view.querySelector(CellLog.LINES));
    // One read at a time: what came onto the page meanwhile is read after it.
    if (s.reading) return null;
    const came = on !== this.on, grows = live && s.state === "ok" && CellLog.present(s.run) && this.now() - s.at >= CellLog.EVERY_MS;
    this.on = on;
    return came || grows ? this.load(cellId, { run: s.run, doc, quiet: !came }) : null;
  }

  /** Once, on the document (the lanes are repainted wholesale): the buttons that read, the choice of a run, and where the lines are
   *  scrolled to. */
  bind(doc = globalThis.document) {
    if (this.bound || !doc) return;
    this.bound = true;
    doc.addEventListener("click", (e) => this.onClick(e, doc));
    doc.addEventListener("change", (e) => this.onChange(e, doc));
    doc.addEventListener("scroll", ({ target }) => {
      if (target?.matches?.(CellLog.LINES)) this.placeOf(target.dataset.tId).remember(target);
    }, true);
  }

  onClick(e, doc = globalThis.document) {
    const read = e.target?.closest?.("[data-cell-log-show], [data-cell-log-refresh]");
    if (!read) return null;
    const cellId = read.dataset.cellLogShow || read.dataset.cellLogRefresh;
    return this.load(cellId, { run: read.dataset.cellLogRefresh ? this.of(cellId).run : "", doc });
  }

  onChange(e, doc = globalThis.document) {
    const pick = e.target?.closest?.("[data-cell-log-run]");
    if (!pick) return null;
    return this.load(pick.dataset.cellLogRun, { run: pick.value, doc });
  }
}

export const CELL_LOG = new CellLog();
