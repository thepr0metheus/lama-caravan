// The caravan's llama.cpp build on a machine, as llama.cpp's card on /engines shows it (issue #306): what the machine runs now, the newest
// release, «Update…» to that release or to a tag the operator names, how the build goes, and the earlier builds the scout keeps there,
// each with «Restore». The scout does the work — scripts/update-llama.sh through /api/fleet/llama-update, /api/fleet/llama-restore and
// /api/fleet/llama-builds, routes that were there with no page to ask them (the board's ⇪ could only follow the controller's commit, and the
// archive was reached from a crash banner alone). This panel says in words what each of them does and asks first.
//
// The newest release is read by the operator's browser from GitHub, once per page (LlamaRelease): the controller in its container has no
// llama.cpp of its own to compare with. What «Update» sends is the tag the panel showed — the build is the release the operator saw, not
// one that came out between the look and the click; where the release could not be read, the box stays empty, and the words say that the
// scout takes the newest release when the build starts. Its build number is never compared with the machine's: the counts differ (a
// tag's «b12549» and a shallow clone's «build 2744» count different histories), so the panel says both and judges neither.
//
// Since llama.cpp is a package of the caravan (#229) this panel is the build of before's alone: it is drawn for a machine that holds no
// version of the package whole (machine-engines.js), and says the way to the package — the card's «Install on a machine…» —, after which
// the card's table installs, chooses and deletes the versions, and the update and the archive refuse in words (the scout's builds.rs).
import { appConfirm, appPrompt } from "./dialogs.js";
import { EngineStanding } from "./engine-standing.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { LlamaBuild } from "./llama-build.js";
import { Button } from "./ui-parts.js";
import { api, escapeHtml, toast } from "./utils.js";

/** The newest llama.cpp release, as GitHub says it to the operator's browser: read once per page — later asks wait for the same reading. */
export class LlamaRelease {
  static URL = "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest";

  /** `fetcher(url)` → a Response-like answer ({ok, status, json()}); the browser's fetch by default. */
  constructor(fetcher = (url) => fetch(url, { headers: { Accept: "application/vnd.github+json" } })) {
    this.fetcher = fetcher;
    this.state = "unread"; this.tag = ""; this.date = ""; this.error = ""; this.asking = null;
  }

  read() {
    if (!this.asking) this.asking = this.ask();
    return this.asking;
  }

  // A refusal is kept in its own words: «not known» is a state, never an empty tag that would read as «no release».
  async ask() {
    this.state = "reading";
    try {
      const answer = await this.fetcher(LlamaRelease.URL);
      if (!answer?.ok) throw new Error(`GitHub ${answer?.status ?? "—"}`);
      const body = await answer.json();
      const tag = String(body?.tag_name ?? "").trim();
      if (!tag) throw new Error(t("llamaPanelLatestNoTag"));
      this.tag = tag; this.date = String(body?.published_at ?? ""); this.state = "read";
    } catch (error) {
      this.state = "failed"; this.error = String(error?.message || error);
    }
  }
}

/** The earlier builds the scout keeps on each machine: read when the operator opens their list, kept by machine until the page redraws them. */
export class LlamaArchives {
  constructor(get = api) {
    this.get = get;
    this.byHost = new Map();
  }

  /** {state: "unread" | "reading" | "read" | "failed", rows, error} of machine `hostId`. */
  of(hostId) {
    return this.byHost.get(String(hostId)) || { state: "unread", rows: [], error: "" };
  }

  async read(hostId) {
    const id = String(hostId);
    this.byHost.set(id, { state: "reading", rows: [], error: "" });
    try {
      const answer = await this.get(`/api/fleet/llama-builds?hostId=${encodeURIComponent(id)}`);
      if (answer?.ok === false || !Array.isArray(answer?.builds)) throw new Error(String(answer?.error || t("llamaPanelArchiveUnread")));
      this.byHost.set(id, { state: "read", rows: answer.builds, error: "" });
    } catch (error) {
      this.byHost.set(id, { state: "failed", rows: [], error: String(error?.message || error) });
    }
    return this.of(id);
  }
}

/** The panel of machine `n` (a topology node, its scout's report): its words and its state. `admin`: whether the reader may install,
 *  which the way to the package's button is offered by. */
export class LlamaBuildPanel {
  constructor(n, release, archive, { admin = false } = {}) {
    this.n = n || {}; this.release = release; this.archive = archive || { state: "unread", rows: [], error: "" }; this.admin = admin === true;
  }

  static of(n, release, archive, options = {}) {
    return new LlamaBuildPanel(n, release, archive, options);
  }

  get hostId() {
    return String(this.n.id ?? "");
  }

  get host() {
    return String(this.n.name || this.n.id || "");
  }

  get line() {
    return String(this.n.llamaBinaryVersion ?? "").trim();
  }

  // The update the scout reports with every heartbeat (its job's slim status), or none.
  get job() {
    const job = this.n.llamaUpdate;
    return job && typeof job === "object" ? job : {};
  }

  /** `none` — the machine reports no build; `building` — its scout builds now; `failed` — the last update ended badly; else `ok`. */
  get state() {
    if (!this.line) return "none";
    if (this.job.running) return "building";
    if (this.job.done && Number(this.job.rc) !== 0 && this.job.rc != null) return "failed";
    return "ok";
  }

  /** A day in the page's language («Nov 2, 2026», «2 нояб. 2026 г.»): `at` is epoch seconds (an archived build's meta.json says so) or an
   *  ISO moment (the binary's time, a release's day); "" for what is no moment — the scout's word is never shown as a date. */
  static day(at) {
    if (at === null || at === undefined || at === "") return "";
    const seconds = Number(at);
    if (Number.isFinite(seconds)) return Dating.of(lang).dayYear(seconds);
    const when = new Date(String(at));
    return Number.isFinite(when.getTime()) ? Dating.of(lang).dayYear(when) : "";
  }

  /** What the machine runs now, in words: the release word or the build's number, the commit and the day the binary was built; the scout's
   *  line itself where it reads as neither form — its words, never a number made up. */
  nowWords() {
    const build = LlamaBuild.of(this.line);
    const date = LlamaBuildPanel.day(this.n.llamaBinaryMtime);
    if (!build) return this.line;
    const name = build.release || `b${build.build}`;
    return t(date ? "llamaPanelNowValue" : "llamaPanelNowValueNoDate", { name, commit: build.commit, date });
  }

  latestHtml() {
    const r = this.release;
    const state = r?.state === "read" || r?.state === "failed" ? r.state : "reading";
    const day = state === "read" ? LlamaBuildPanel.day(r.date) : "";
    const words = state === "read" ? t(day ? "llamaPanelLatestValue" : "llamaPanelLatestValueNoDate", { tag: r.tag, date: day })
      : state === "failed" ? t("llamaPanelLatestFailed", { error: r.error }) : t("llamaPanelLatestReading");
    return `<div class="llama-panel-row" data-t="llama-build-latest" data-t-state="${state}"><span class="llama-panel-label">`
      + `${escapeHtml(t("llamaPanelLatest"))}</span><span class="llama-panel-value">${escapeHtml(words)}</span></div>`;
  }

  // The last job in words: while it runs, its tag and its last line; when it ended badly, the line it ended on; when it ended well, that
  // assemblies take the new binary at their next start (a running server holds the old one: builds.rs) — what the machine runs now is the
  // «Now» row's to say, read from the binary, not the tag that was asked.
  //
  // A job with no tag built the newest release of its start, and that has words of its own in every message, never «{tag}» filled with
  // «the newest release»: Russian declines those words where a tag does not decline, and the filler read «новейший выпуск готова» and
  // «до новейший выпуск» on the live panel (29.11.2026).
  /** The last job in words, "" when the scout reports none. */
  jobWords() {
    const job = this.job;
    const tag = String(job.tag || "").trim();
    // The scripts colour their words for a terminal («\x1b[0;31m[error]\x1b[0m»); the page says the words without the codes.
    const line = String(job.lastLine || "").replace(/\x1b\[[0-9;]*m/g, "").trim();
    if (this.state === "building") {
      return tag ? t("llamaPanelBuilding", { tag, line: line || "…" }) : t("llamaPanelBuildingNewest", { line: line || "…" });
    }
    if (this.state === "failed") {
      const said = line || t("llamaPanelNoLine");
      return tag ? t("llamaPanelFailed", { tag, line: said }) : t("llamaPanelFailedNewest", { line: said });
    }
    return job.done ? t("llamaPanelBuilt") : "";
  }

  jobHtml() {
    const words = this.jobWords();
    if (!words) return "";
    return `<p class="llama-panel-job" data-t="llama-build-job" data-t-state="${this.state}">${escapeHtml(words)}</p>`;
  }

  archiveHtml() {
    const a = this.archive;
    const open = a.state === "unread" ? "" : " open";
    let body;
    if (a.state === "read") {
      body = a.rows.length ? `<ul class="llama-panel-archive-list">${a.rows.map((row) => this.archiveRowHtml(row)).join("")}</ul>`
        : `<p class="machine-side-none">${escapeHtml(t("llamaPanelArchiveNone"))}</p>`;
    } else if (a.state === "failed") {
      body = `<p class="machine-side-none">${escapeHtml(t("llamaPanelArchiveFailed", { error: a.error }))}</p>`;
    } else if (a.state === "reading") {
      body = `<p class="machine-side-none">${escapeHtml(t("llamaPanelArchiveReading"))}</p>`;
    } else body = "";
    return `<details class="llama-panel-archive" data-t="llama-build-archive" data-t-state="${a.state}" data-llama-archive="${escapeHtml(this.hostId)}"${open}>`
      + `<summary>${escapeHtml(t("llamaPanelArchive"))}</summary>${body}</details>`;
  }

  /** Whether an archived build is the one the machine runs: the update script keeps every build it makes, the newest among them, so the
   *  archive holds the running build too. Its commit is the binary's, the shorter of the two a prefix of the longer — seven characters at
   *  least, git's shortest name, so that a stub of a commit matches nothing. A build that names no commit is no match: not known is not now. */
  runs(row) {
    const now = LlamaBuild.of(this.line)?.commit ?? "";
    const commit = String(row?.commit ?? "").trim().toLowerCase();
    const [short, long] = commit.length <= now.length ? [commit, now.toLowerCase()] : [now.toLowerCase(), commit];
    return short.length >= 7 && long.startsWith(short);
  }

  // One earlier build: its number or release, commit, day and size as its meta.json says them; what it does not say is left out, not made up.
  // The build the machine runs says «Now» where the others offer «Restore»: bringing back what already runs would copy it over itself.
  archiveRowHtml(row) {
    const id = String(row?.id ?? "");
    const parts = [LlamaBuild.number(row?.version) || "", row?.commit ? String(row.commit).slice(0, 12) : "",
                   LlamaBuildPanel.day(row?.builtAt), Number.isFinite(Number(row?.sizeMb)) && row?.sizeMb != null ? `${Math.round(Number(row.sizeMb))} MB` : ""]
      .filter(Boolean);
    const label = parts.join(" · ") || id;
    const runs = this.runs(row);
    const act = runs ? `<span class="llama-panel-archive-now">${escapeHtml(t("llamaPanelNow"))}</span>`
      : new Button({ text: t("llamaPanelRestore"), disabled: this.state === "building",
        attrs: `data-t="llama-build-restore" data-t-id="${escapeHtml(id)}" data-llama-restore="${escapeHtml(this.hostId)}" data-llama-build="${escapeHtml(id)}"`
          + ` data-llama-label="${escapeHtml(label)}"` }).html();
    return `<li class="llama-panel-archive-row" data-t="llama-build-archive-row" data-t-id="${escapeHtml(id)}" data-t-state="${runs ? "now" : "earlier"}">`
      + `<span>${escapeHtml(label)}</span>${act}</li>`;
  }

  html() {
    const state = this.state;
    const head = `<div class="llama-panel-title">${escapeHtml(t("llamaPanelTitle"))}</div>`;
    if (state === "none") {
      return `<div class="llama-panel" data-t="llama-build-panel" data-t-id="${escapeHtml(this.hostId)}" data-t-state="none">${head}`
        + `<p class="machine-side-none">${escapeHtml(t("enginesMachineNoBuild"))}</p></div>`;
    }
    const update = new Button({ text: t("llamaPanelUpdate"), disabled: state === "building",
      attrs: `data-t="llama-build-update" data-t-id="${escapeHtml(this.hostId)}" data-llama-update="${escapeHtml(this.hostId)}"` }).html();
    return `<div class="llama-panel" data-t="llama-build-panel" data-t-id="${escapeHtml(this.hostId)}" data-t-state="${state}">${head}`
      + `<div class="llama-panel-row" data-t="llama-build-now"><span class="llama-panel-label">${escapeHtml(t("llamaPanelNow"))}</span>`
      + `<span class="llama-panel-value" title="${escapeHtml(this.line)}">${escapeHtml(this.nowWords())}</span></div>`
      + this.latestHtml()
      + `<div class="llama-panel-actions">${update}</div>`
      + this.jobHtml()
      + this.moveHtml()
      + this.archiveHtml()
      + "</div>";
  }

  /** The way to the package (#229): a previous build alone cannot start an assembly (#424). The
   *  words for every reader; an admin's button opens the window of the card's «Install on a machine…» (engines-page.js, engine-add.js). */
  moveHtml() {
    const button = this.admin ? new Button({ text: t("enginesInstallOn"),
      attrs: `data-engines-act="install" data-engines-act-id="${EngineStanding.BUILD_RUNNER}" data-t="llama-build-move-act"` }).html() : "";
    return `<div class="llama-panel-move" data-t="llama-build-move"><p class="machine-side-none">${escapeHtml(t("llamaPanelMove"))}</p>${button}</div>`;
  }

  /** The panels' clicks under `root`, wired at each drawing (their buttons are made anew with it). `nodeOf(id)` gives a machine's node,
   *  `release` and `archives` are the page's readings, `redraw()` draws the tab again; the reads and the dialogs are parameters, so a test
   *  drives them by value. */
  static bind(root, { nodeOf, release, archives, redraw = () => {}, get = api, ask = appPrompt, confirm = appConfirm, say = toast }) {
    if (!root?.querySelectorAll) return;
    root.querySelectorAll("[data-llama-update]").forEach((button) => {
      button.onclick = () => LlamaBuildPanel.update(button.getAttribute("data-llama-update"), { nodeOf, release, get, ask, confirm, say, redraw });
    });
    root.querySelectorAll("[data-llama-restore]").forEach((button) => {
      button.onclick = () => LlamaBuildPanel.restore(button.getAttribute("data-llama-restore"), button.getAttribute("data-llama-build"),
        button.getAttribute("data-llama-label"), { nodeOf, get, confirm, say, redraw });
    });
    root.querySelectorAll("[data-llama-archive]").forEach((box) => {
      box.ontoggle = () => {
        if (!box.open || archives.of(box.getAttribute("data-llama-archive")).state !== "unread") return;
        archives.read(box.getAttribute("data-llama-archive")).then(() => redraw());
      };
    });
  }

  // «Update…»: the tag, the newest release filled in when it was read; then what will happen, in words; then the route. An empty box is the
  // newest release when the build starts — the scout's own reading (update-llama.sh), and the words say it. A refusal is shown as it came.
  static async update(hostId, { nodeOf, release, get, ask, confirm, say, redraw }) {
    const n = nodeOf(hostId) || { id: hostId };
    const host = String(n.name || n.id || hostId);
    const known = release?.state === "read" ? release.tag : "";
    const tag = await ask(t("llamaPanelUpdateAsk", { host }), { value: known, placeholder: t("llamaPanelUpdatePlaceholder") });
    if (tag === null || tag === undefined) return false;
    const chosen = String(tag).trim();
    // An empty box has words of its own, as a job with no tag has (jobWords).
    const question = chosen ? t("llamaPanelUpdateConfirm", { host, tag: chosen }) : t("llamaPanelUpdateConfirmNewest", { host });
    if (!(await confirm(question, { confirmLabel: t("llamaPanelUpdateGo"), danger: false }))) return false;
    try {
      const answer = await get("/api/fleet/llama-update", { method: "POST", body: JSON.stringify({ hostId: String(hostId), tag: chosen }) });
      if (answer?.ok === false) throw new Error(String(answer.error || t("llamaPanelRefused")));
      say(chosen ? t("llamaPanelUpdateStarted", { host, tag: chosen }) : t("llamaPanelUpdateStartedNewest", { host }));
    } catch (error) {
      say(String(error?.message || error));
      return false;
    }
    redraw();
    return true;
  }

  // «Restore»: which build, on which machine, and that running assemblies keep their binary until their next start.
  static async restore(hostId, buildId, label, { nodeOf, get, confirm, say, redraw }) {
    const n = nodeOf(hostId) || { id: hostId };
    const host = String(n.name || n.id || hostId);
    if (!(await confirm(t("llamaPanelRestoreConfirm", { host, build: label || buildId }), { confirmLabel: t("llamaPanelRestore"), danger: false }))) {
      return false;
    }
    try {
      const answer = await get("/api/fleet/llama-restore", { method: "POST", body: JSON.stringify({ hostId: String(hostId), id: String(buildId) }) });
      if (answer?.ok === false) throw new Error(String(answer.error || t("llamaPanelRefused")));
      say(t("llamaPanelRestoreStarted", { host, build: label || buildId }));
    } catch (error) {
      say(String(error?.message || error));
      return false;
    }
    redraw();
    return true;
  }
}
