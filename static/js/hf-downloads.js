import { CaravanIcon } from "./caravan-icons.js";
// Getting files onto the models disk from /hf: the selection, the plan of where each file lands, the jobs on the server and the partials they left.
//
// The selection spans repositories and survives a new search. The plan shows, before anything is sent, the folder each file lands in, whether the
// whole selection fits the models disk and which files it would write over. Starting sends one job per repository (the endpoint takes one repository
// id). Writing over a file on disk and downloading more than fits both ask first, in the page's own dialog; a declined question sends nothing.
//
// Jobs are polled while they run, including while the server retries a dropped
// connection. Cancel stops the job on the server; what it fetched comes back as
// an interrupted partial with Resume. Jobs survive a reload: the server lists
// them, and this browser's own list is the fallback when it cannot.
//
// A gated repository lists its files and refuses them until the owner of the token
// accepts its terms on its page. The server says so on the failed job (`access`: the
// page's address), and the page that started the job opens it in a new window at
// once — the person goes there anyway, and found the way by asking. A job brought
// back by a reload does not open it again; the row's button does, at any time.
import { escapeHtml } from "./utils.js";
import { HfFormat } from "./hf-format.js";
import { DownloadRefusal } from "./download-refusal.js";
import { hfT } from "./hf-text.js";
//: This browser's own copy of the running jobs, for when the server list fails.
const STORE_KEY = "hfDlJobs";
//: How often a running job is asked about.
const POLL_MS = 600;
//: A finished job stays on screen this long, then leaves.
const DONE_LINGER_MS = 4000;
//: How often the page asks the server which downloads run, to show the ones it did not start itself.
const SYNC_MS = 10000;
//: The states of a job still at work. The others (done, error, cancelled) leave by their own poll, and a job in one of them
//: must not be taken in again by the next look at the server's list. Shared with /models (models-page.js), which draws a
//: grey "on its way" row for a live download whose file is not on disk yet — the same vocabulary, one home.
export const LIVE_STATES = ["running", "retrying", "pausing", "paused"];
//: How far each answer moves the pace the time left is read from, toward the speed of the last step. The speed on the row
//: moves 0.3 a step; a time left that followed every wobble of the line would not be an estimate any more.
const PACE_WEIGHT = 0.05;
//: A pace under this (bytes a second) is a stall, and a stalled job has no time left to name.
const STALL_BPS = 1024;
//: Room a multi-part file needs on top of its size while it is assembled.
const ASSEMBLY_SLACK_GB = 5;
const GIB = 1073741824;

export class HfDownloads {
  // `confirm(title, body, okLabel, danger)` resolves true or false;
  // `onFinished(repoId)` hears about a job that landed its files;
  // `go(url)` leaves this page for another, in this tab (the owner, 2026-10-17: the caravan opens
  // nothing in a new tab or window);
  // `commentHtml(repoId, id)` draws the owner's comment on the model a job downloads, in its row (HfComments, the page's).
  // `openRepo(repoId)` opens a job's repository in place, without leaving the page (issue #46): the /hf page hands it over so the
  // 🤗 by a downloading model opens that repository right there, the download strip staying. Without it the 🤗 is a link to /hf?q=.
  constructor({ getJson, postJson, confirm, toast, storage, later, now, onChange, onFinished, go, commentHtml, openRepo } = {}) {
    this.getJson = getJson;
    this.postJson = postJson;
    this.confirm = confirm;
    this.toast = toast || (() => {});
    this.go = go || ((url) => globalThis.location.assign(url));
    this.commentHtml = commentHtml || (() => "");
    this.openRepo = openRepo || null;
    this.storage = storage;
    this.later = later || ((fn, ms) => setTimeout(fn, ms));
    this.now = now || (() => Date.now());
    this.onChange = onChange || (() => {});
    this.onFinished = onFinished || (() => {});
    this.selection = new Map();
    this.jobs = [];
    this.interrupted = [];
    this.disk = null;
    this.seq = 0;
    this.detailsOpen = false;
    this.jobsOpen = false;
  }

  // The folder a repository's files land in: the model the library calls it, and the key of what is kept on a model.
  static modelOf(repoId) {
    return repoId.split("/").pop();
  }

  static destDir(repoId, file) {
    const author = repoId.includes("/") ? repoId.split("/")[0] : "unknown";
    return `${HfDownloads.modelOf(repoId)}/${author}/${file.variant || file.quant || "default"}`;
  }

  static checkpointDir(repoId, format) {
    const author = repoId.includes("/") ? repoId.split("/")[0] : "unknown";
    return `${HfDownloads.modelOf(repoId)}/${author}/${format}`;
  }

  // Where one file of a checkpoint lands: its folder in the repository kept under the
  // checkpoint's folder. Every file went into that one folder, and a runtime that reads
  // `experiment_cfg/conf.yaml` (nvidia/GR00T-N1.7-3B, 2026-10-12) found no such folder.
  static checkpointFileDir(destDir, path) {
    const parts = String(path || "").split("/").slice(0, -1).filter((p) => p && p !== "." && p !== "..");
    return parts.length ? `${destDir}/${parts.join("/")}` : destDir;
  }

  changed() {
    this.onChange();
  }

  // ── the selection ─────────────────────────────────────────────────────────
  toggle(repoId, files, on) {
    const picked = this.selection.get(repoId) || new Map();
    for (const f of files) {
      if (on) picked.set(f.path, f);
      else picked.delete(f.path);
    }
    if (picked.size) this.selection.set(repoId, picked);
    else this.selection.delete(repoId);
    this.changed();
  }

  picks(repoId) {
    return [...((this.selection.get(repoId) || new Map()).keys())];
  }

  remove(repoId, path) {
    const picked = this.selection.get(repoId);
    if (!picked) return;
    picked.delete(path);
    if (!picked.size) this.selection.delete(repoId);
    this.changed();
  }

  // Lets the picked files of one repository that `unwanted` names leave the selection, without announcing it: the caller repaints.
  // True when any went. A file we came to have since it was ticked (a job landed it, a verify found it the same) is such a file.
  unpickWhere(repoId, unwanted) {
    const picked = this.selection.get(repoId);
    if (!picked) return false;
    let dropped = false;
    for (const [path, file] of [...picked]) {
      if (!unwanted(file)) continue;
      picked.delete(path);
      dropped = true;
    }
    if (!picked.size) this.selection.delete(repoId);
    return dropped;
  }

  clear() {
    this.selection.clear();
    this.detailsOpen = false;
    this.changed();
  }

  files() {
    return [...this.selection.entries()].flatMap(([repoId, picked]) => [...picked.values()].map((file) => ({ repoId, file })));
  }

  count() {
    return this.files().length;
  }

  bytes() {
    return this.files().reduce((sum, { file }) => sum + (Number(file.size) || 0), 0);
  }

  // Where everything lands, grouped by repository and folder, and which of it
  // writes over a file on the disk (`writesOver(repoId, file, dir)`). The server is the one
  // that refuses to write over a file; this is the warning before the button, not the guard.
  plan(writesOver = () => false) {
    const groups = [];
    const overwrite = [];
    for (const [repoId, picked] of this.selection) {
      const dirs = new Map();
      for (const file of picked.values()) {
        const dir = HfDownloads.destDir(repoId, file);
        if (!dirs.has(dir)) dirs.set(dir, []);
        dirs.get(dir).push(file);
        if (writesOver(repoId, file, dir)) overwrite.push(`${dir}/${file.name}`);
      }
      groups.push({ repoId, dirs: [...dirs.entries()].map(([dir, files]) => ({ dir, files })) });
    }
    return { groups, count: this.count(), bytes: this.bytes(), overwrite };
  }

  setDisk(info) {
    this.disk = info && info.ok ? info : null;
  }

  // Needs the files plus room to assemble a split one. Unknown disk: no claim.
  fit(bytes) {
    if (!this.disk) return { known: false };
    const needGb = bytes / GIB + ASSEMBLY_SLACK_GB;
    const freeGb = Number(this.disk.freeGb) || 0;
    return { known: true, needGb, freeGb, totalGb: Number(this.disk.totalGb) || 0, fits: needGb <= freeGb, leftGb: freeGb - bytes / GIB };
  }

  async askRoom(bytes) {
    const fit = this.fit(bytes);
    if (!fit.known || fit.fits) return true;
    return this.confirm(hfT("diskFitTitle"), hfT("diskFitBody", { need: fit.needGb.toFixed(1), free: fit.freeGb }), hfT("diskFitOk"), true);
  }

  // ── starting ──────────────────────────────────────────────────────────────
  async start() {
    const byRepo = [...this.selection.entries()].map(([repoId, picked]) => [repoId, [...picked.values()]]);
    if (!byRepo.length) return;
    if (!(await this.askRoom(this.bytes()))) return;
    for (const [repoId, files] of byRepo) {
      const payload = files.map((f) => ({ path: f.path, name: f.name, size: f.size, destDir: HfDownloads.destDir(repoId, f) }));
      await this.launch(repoId, payload);
    }
  }

  // A checkpoint is one artifact in one folder, asked about first: a row of the card (`HfCheckpoint`), the folder a table's row names
  // (issue #441) or the one a safetensors checkpoint's format makes. The question names it as its row does.
  async startCheckpoint(repoId, checkpoint) {
    const destDir = checkpoint.folder || HfDownloads.checkpointDir(repoId, checkpoint.format);
    if (!(await this.askRoom(checkpoint.totalSize))) return;
    // The size in the units the checkpoint row shows it in.
    if (!(await this.confirm(` ${checkpoint.name} · ${HfFormat.bytes(checkpoint.totalSize)}`, `${repoId} → ${destDir}/`, hfT("a11yStartDownload"), false))) return;
    await this.launch(repoId, checkpoint.files.map((f) => ({ path: f.path, name: f.name, size: f.size,
                                                             destDir: HfDownloads.checkpointFileDir(destDir, f.path) })), false);
  }

  async launch(repoId, payload, fromSelection = true) {
    const job = this.addJob({ repoId, title: repoId, totalFiles: payload.length, state: "starting", paths: payload.map((f) => `${f.destDir}/${f.name}`) });
    this.jobsOpen = true;
    this.changed();
    let answer;
    try {
      answer = await this.send(repoId, payload);
    } catch (e) {
      answer = { ok: false, error: String((e && e.message) || e) };
    }
    if (answer.declined) {
      this.dropJob(job);
      return;
    }
    if (!answer.ok) {
      Object.assign(job, { error: await DownloadRefusal.words(answer), state: "error" });
      this.changed();
      return;
    }
    job.jobId = answer.jobId;
    job.state = "running";
    // The files belong to the job now: out of the selection, so the button
    // cannot start a second job for the same destinations.
    if (fromSelection) {
      const picked = this.selection.get(repoId);
      if (picked) {
        for (const p of payload) picked.delete(p.path);
        if (!picked.size) this.selection.delete(repoId);
      }
    }
    this.persist();
    this.changed();
    this.poll(job);
  }

  // Sends a download, asking first when it would write over files already on
  // disk: the server refuses such a download until told otherwise (code
  // "exists", with the files), and only a yes resends it with replace:true.
  async send(repoId, payload) {
    const first = await this.postJson("/api/hf/download", { repo: repoId, files: payload });
    if (first.ok || first.code !== "exists") return first;
    const taken = first.files || [];
    const body = `${hfT("replaceLocalCount", { n: String(taken.length) })}\n${taken.join("\n")}`;
    if (!(await this.confirm(hfT("replaceLocalTitle"), body, hfT("replaceLocalOk"), true))) return { ok: false, declined: true };
    return this.postJson("/api/hf/download", { repo: repoId, files: payload, replace: true });
  }

  // ── jobs ──────────────────────────────────────────────────────────────────
  addJob(fields) {
    const job = { uid: `dlj${++this.seq}`, jobId: null, repoId: "", title: "", totalFiles: 1, pct: 0, state: "starting",
      idx: 0, file: "", paths: [], filePct: 0, speed: 0, pace: 0, bytesDone: 0, bytesTotal: 0, error: "", pollError: "", access: null, ...fields };
    this.jobs.push(job);
    return job;
  }

  // A job the server runs and this page did not start joins the dock, polled like one it started; one it holds already is that one. The caller draws.
  attach(fields) {
    if (this.jobs.some((job) => job.jobId === fields.jobId)) return;
    this.jobsOpen = true;
    this.poll(this.addJob({ state: "resuming", ...fields }));
    this.persist();
  }

  dropJob(job) {
    this.jobs = this.jobs.filter((j) => j !== job);
    this.persist();
    this.changed();
  }

  poll(job) {
    const tick = async () => {
      if (!this.jobs.includes(job)) return;
      let s;
      try {
        s = await this.getJson(`/api/hf/download/status?job=${encodeURIComponent(job.jobId)}`);
      } catch (e) {
        // A missed answer is not the end of the job: say so and ask again.
        job.pollError = String((e && e.message) || e);
        this.changed();
        this.later(tick, POLL_MS);
        return;
      }
      if (!this.jobs.includes(job)) return;
      if (!s || !s.ok) {
        this.dropJob(job);
        return;
      }
      job.pollError = ""; job.paths = s.filePaths || job.paths; job.totalFiles = s.total_files || job.totalFiles;
      job.pct = s.total_bytes > 0 ? Math.round((s.total_bytes_done / s.total_bytes) * 100)
        : (s.total_files > 0 ? Math.round((s.current_idx / s.total_files) * 100) : 0);
      if (s.status === "done") {
        job.state = "done";
        job.pct = 100;
        this.persist();
        this.changed();
        this.onFinished(s.repo || job.repoId);
        this.later(() => this.dropJob(job), DONE_LINGER_MS);
        return;
      }
      if (s.status === "cancelled") {
        this.dropJob(job);
        this.refreshInterrupted();
        return;
      }
      if (s.status === "error") {
        job.state = "error";
        job.error = s.error || "unknown";
        job.access = s.access && s.access.url ? s.access : null;
        this.persist();
        this.changed();
        return;
      }
      const state = LIVE_STATES.includes(s.status) ? s.status : "running";
      if (!job.cancelling) job.state = state;
      job.idx = Math.min((Number(s.current_idx) || 0) + 1, job.totalFiles);
      job.file = s.current_file || "";
      job.fileBytesDone = Number(s.file_bytes_done) || 0;
      job.filePct = s.file_bytes_total > 0 ? Math.round((s.file_bytes_done / s.file_bytes_total) * 100) : 0;
      const t = this.now();
      // No speed from a sample of zero: a resumed job reports nothing until the
      // server has counted the part already on disk, and that jump is not speed.
      if (state === "pausing" || state === "paused") {
        job.speed = job.pace = 0;
      } else if (job.lastBytes > 0 && t > job.lastTime) {
        const inst = (s.total_bytes_done - job.lastBytes) / ((t - job.lastTime) / 1000);
        if (inst >= 0) {
          job.speed = job.speed ? job.speed * 0.7 + inst * 0.3 : inst;
          job.pace = job.pace ? job.pace * (1 - PACE_WEIGHT) + inst * PACE_WEIGHT : inst;
        }
      }
      job.lastBytes = state === "paused" ? 0 : s.total_bytes_done;
      job.lastTime = t;
      job.bytesDone = Number(s.total_bytes_done) || 0;
      job.bytesTotal = Number(s.total_bytes) || 0;
      this.changed();
      this.later(tick, POLL_MS);
    };
    tick();
  }

  // Stops the job on the server. The poll sees it end and brings back what it
  // fetched as an interrupted partial.
  async cancel(uid) {
    const job = this.jobs.find((j) => j.uid === uid);
    if (!job) return;
    if (!job.jobId) {
      this.dropJob(job);
      return;
    }
    job.cancelling = true;
    job.state = "cancelling";
    this.changed();
    let answer;
    try {
      answer = await this.postJson("/api/hf/download/cancel", { jobId: job.jobId });
    } catch (e) {
      answer = { ok: false, error: String((e && e.message) || e) };
    }
    if (!answer.ok) {
      job.cancelling = false;
      job.state = "running";
      this.toast(hfT("jobCancelFailed", { err: answer.error || "" }));
      this.changed();
    }
  }

  async jobCommand(job, action) {
    if (!job?.jobId || job.command) return null;
    job.command = action;
    this.changed();
    try {
      return await this.postJson(`/api/hf/download/${action}`, { jobId: job.jobId });
    } catch (e) {
      return { ok: false, error: String((e && e.message) || e) };
    } finally {
      job.command = "";
      this.changed();
    }
  }

  async pause(uid) {
    const job = this.jobs.find((j) => j.uid === uid);
    const answer = await this.jobCommand(job, "pause");
    if (answer && !answer.ok) this.toast(answer.error);
  }

  async resumePaused(uid) {
    const job = this.jobs.find((j) => j.uid === uid);
    const answer = await this.jobCommand(job, "resume");
    if (answer && !answer.ok) this.toast(answer.error);
  }

  async discardPaused(uid) {
    const job = this.jobs.find((j) => j.uid === uid);
    if (!job || !(await this.confirmDiscard(job.file, job.fileBytesDone, job.totalFiles - job.idx))) return;
    const answer = await this.jobCommand(job, "discard");
    if (answer && !answer.ok) this.toast(hfT("deleteFailed", { err: answer.error || "" }));
    if (answer?.ok) this.dropJob(job);
  }

  dismiss(uid) {
    const job = this.jobs.find((j) => j.uid === uid);
    if (job && job.state === "error") this.dropJob(job);
  }

  // The page where the terms of a gated repository are accepted: the button of the row goes to it, in
  // this tab. The job stays on the server and the page reads it back when the operator returns. Nothing
  // goes there by itself: it used to open in a window of its own, once, when the refusal came, and a
  // page that takes this tab on its own is not what the owner asked for (2026-10-17). Answers whether
  // it went: no, when the refusal named no page.
  openAccessPage(job) {
    const url = job && job.access && job.access.url;
    if (!url) return false;
    this.go(url);
    return true;
  }

  openPageOf(uid) {
    return this.openAccessPage(this.jobs.find((j) => j.uid === uid));
  }

  // The 🤗 by a downloading model (issue #46): open its repository in place, the download strip staying. The page hands over
  // openRepo; without it the 🤗 is a link to /hf?q=, so there is nothing to do here.
  openRepoOf(repoId) {
    if (this.openRepo && repoId) this.openRepo(repoId);
  }

  // Deletes what a stopped download left on the disk, after the window that says how much (the owner, 2026-10-28: "not only stop
  // them, but delete the files not downloaded"). Stopping keeps the bytes for Resume, so this is the other way out of that row.
  async discard(destDir, name) {
    const row = this.interrupted.find((r) => r.destDir === destDir && r.current_file === name);
    if (!row) return;
    // The row is a job: the files after the partial are not on the disk, and with the partial goes the only record of them.
    if (!(await this.confirmDiscard(name, row.total_bytes_done, (row.total_files || 1) - 1))) return;
    let answer;
    try {
      answer = await this.postJson("/api/hf/download/discard", { destDir, name });
    } catch (e) {
      answer = { ok: false, error: String((e && e.message) || e) };
    }
    if (!answer || !answer.ok) {
      this.toast(hfT("deleteFailed", { err: (answer && answer.error) || "" }));
      return;
    }
    this.interrupted = this.interrupted.filter((r) => r !== row);
    this.changed();
  }

  confirmDiscard(name, bytes, more) {
    const size = HfFormat.bytes(bytes || 0);
    const body = more > 0 ? hfT("dlDiscardBodyMore", { name, size, n: more }) : hfT("dlDiscardBody", { name, size });
    return this.confirm(hfT("dlDiscardTitle"), body, hfT("deleteWord"), true);
  }

  async resume(destDir, name) {
    const row = this.interrupted.find((r) => r.destDir === destDir && r.current_file === name);
    let answer;
    try {
      answer = await this.postJson("/api/hf/download/resume", { destDir, name });
    } catch (e) {
      answer = { ok: false, error: String((e && e.message) || e) };
    }
    if (!answer || !answer.ok) {
      this.toast((answer && answer.error) || "resume failed");
      return;
    }
    // The partial is a live job now: not listed twice while it reports.
    this.interrupted = this.interrupted.filter((r) => r !== row);
    // The resume is the row's whole job: the partial's file and the files after it still to fetch.
    this.attach({ jobId: answer.jobId, repoId: (row && row.repo) || "", title: (row && (row.repo || row.title)) || name, totalFiles: (row && row.total_files) || 1 });
    this.changed();
  }

  // Re-attaches to what the server is still doing, and lists the partials no
  // job owns. This browser's saved list stands in only when the server's
  // cannot be read.
  async restore() {
    let saved = null;
    try {
      const answer = await this.getJson("/api/hf/download/jobs");
      if (answer && answer.ok && Array.isArray(answer.jobs)) {
        this.interrupted = answer.jobs.filter((j) => j.status === "interrupted");
        saved = answer.jobs.filter((j) => j.status !== "interrupted")
          .map((j) => ({ jobId: j.jobId, title: j.title, repoId: j.repo || "", totalFiles: j.total_files }));
      }
    } catch { /* the saved list below */ }
    if (!saved) {
      try {
        saved = JSON.parse((this.storage && this.storage.getItem(STORE_KEY)) || "[]");
      } catch {
        saved = [];
      }
    }
    for (const st of Array.isArray(saved) ? saved : []) {
      if (!st || !st.jobId || this.jobs.some((j) => j.jobId === st.jobId)) continue;
      const job = this.addJob({ jobId: st.jobId, title: st.title || "", repoId: st.repoId || "", totalFiles: st.totalFiles || 1, state: "resuming" });
      this.poll(job);
    }
    // Running downloads open the list; interrupted ones only colour the button,
    // so a partial left from last week does not take half the screen.
    if (this.jobs.length) this.jobsOpen = true;
    this.changed();
  }

  // Downloads the server runs that this page did not start — another tab, a script, a client of the API — join the dock without
  // a reload. Until 1.3.566 the page asked once, at load, and a job started after that ran unseen (the owner, 2026-10-17: "I see
  // nothing on the page that says something is downloading"). Every SYNC_MS the server's list is read again.
  follow() {
    const tick = async () => {
      await this.adopt();
      this.later(tick, SYNC_MS);
    };
    this.later(tick, SYNC_MS);
  }

  // One look at the server's list: a live job this page does not hold is polled like one it started, the partials that cannot
  // go on are refreshed with it.
  async adopt() {
    let answer;
    try {
      answer = await this.getJson("/api/hf/download/jobs");
    } catch {
      return; // a missed answer is the next look's
    }
    if (!answer || !answer.ok || !Array.isArray(answer.jobs)) return;
    // A job this page is just starting has no id until the server answers it, and the list may already hold it: held twice,
    // it would show twice. The next look finds it with its id.
    if (this.jobs.some((j) => !j.jobId)) return;
    this.interrupted = answer.jobs.filter((j) => j.status === "interrupted");
    for (const j of answer.jobs) {
      if (LIVE_STATES.includes(j.status) && j.jobId) this.attach({ jobId: j.jobId, title: j.title || "", repoId: j.repo || "", totalFiles: j.total_files || 1, paths: j.filePaths || [] });
    }
    this.changed();
  }

  async refreshInterrupted() {
    try {
      const answer = await this.getJson("/api/hf/download/jobs");
      if (answer && answer.ok && Array.isArray(answer.jobs)) {
        this.interrupted = answer.jobs.filter((j) => j.status === "interrupted");
        this.changed();
      }
    } catch { /* the next restore will */ }
  }

  persist() {
    try {
      const live = this.jobs.filter((j) => j.jobId && !["done", "error"].includes(j.state))
        .map((j) => ({ jobId: j.jobId, title: j.title, repoId: j.repoId, totalFiles: j.totalFiles }));
      if (this.storage) this.storage.setItem(STORE_KEY, JSON.stringify(live));
    } catch { /* storage unavailable — the server list still works */ }
  }

  // ── the dock ──────────────────────────────────────────────────────────────
  // Seconds a running job still needs at the pace it keeps, or null when nothing honest can be said: it does not run (a
  // dropped connection leaves an old pace that says nothing), it has no pace yet (the first answer, or a resumed job that has
  // not counted the part on disk), or it stalls. No total from the server is "nothing left" here too: 0 bytes to go. A job with
  // nothing left is done, not "0 s left".
  static etaSeconds(job) {
    if (job.state !== "running" || !(job.pace >= STALL_BPS)) return null;
    const left = job.bytesTotal - job.bytesDone;
    return left > 0 ? left / job.pace : null;
  }

  jobLabel(job) {
    let text;
    switch (job.state) {
      case "starting": text = hfT("jobStarting"); break;
      case "resuming": text = hfT("dlResuming"); break;
      case "cancelling": text = hfT("jobCancelling"); break;
      case "done": text = hfT("jobDone", { n: job.totalFiles }); break;
      case "error": text = job.access
        ? hfT(job.access.tokenSet ? "jobGated" : "jobGatedNoToken", { repo: job.access.repo || job.repoId, open: hfT("jobOpenPage"), token: hfT("tokenLabel") })
        : hfT("jobError", { err: job.error }); break;
      default: {
        text = hfT("jobFile", { i: job.idx || 1, n: job.totalFiles, name: job.file, pct: job.filePct });
        if (job.speed > 0) text += ` — ${hfT("jobSpeed", { speed: (job.speed / 1048576).toFixed(1) })}`;
        const left = HfDownloads.etaSeconds(job);
        if (left !== null) text += ` — ${HfFormat.eta(left)}`;
        if (job.state === "retrying") text = `${hfT("jobRetrying")} — ${text}`;
        if (job.state === "pausing") text = `${hfT("jobPausing")} — ${text}`;
        if (job.state === "paused") text = `${hfT("jobPaused")} · ${hfT("jobPausedSaved")} — ${text}`;
      }
    }
    return job.pollError ? `${text} · ${hfT("jobPollError", { err: job.pollError })}` : text;
  }

  visible() {
    return this.count() > 0 || this.jobs.length > 0 || this.interrupted.length > 0;
  }

  html(writesOver) {
    const count = this.count();
    const bar = [];
    if (count) {
      const plan = this.plan(writesOver);
      const dirs = plan.groups.flatMap((g) => g.dirs.map((d) => `${d.dir}/`));
      const shownDirs = dirs.slice(0, 2).join(" · ") + (dirs.length > 2 ? ` +${dirs.length - 2}` : "");
      bar.push(`<span class="hfp-sel">${escapeHtml(hfT("selSummary", { n: count, size: HfFormat.bytes(plan.bytes) }))}</span>`
        + `<span class="hfp-sel-dirs" title="${escapeHtml(dirs.join("\n"))}">→ ${escapeHtml(shownDirs)}</span>`
        + `<button type="button" class="hfp-btn" data-act="sel-details" data-t="hf-selection-toggle" aria-expanded="${this.detailsOpen}">${escapeHtml(hfT(this.detailsOpen ? "selHide" : "selDetails"))} ${this.detailsOpen ? CaravanIcon.html("up") : CaravanIcon.html("down")}</button>`
        + `<button type="button" class="hfp-btn is-primary" data-act="download" data-t="hf-download-start">${escapeHtml(hfT("a11yStartDownload"))}</button>`);
    }
    bar.push(`<span class="grow"></span>`);
    if (this.jobs.length || this.interrupted.length) bar.push(this.jobsButtonHtml());
    let html = `<div class="hfp-dock-bar">${bar.join("")}</div>`;
    if (count && this.detailsOpen) html += this.planHtml(writesOver);
    if (this.jobsOpen && (this.jobs.length || this.interrupted.length)) html += this.jobsHtml();
    return html;
  }

  jobsButtonHtml() {
    const running = this.jobs.filter((j) => !["done", "error", "paused"].includes(j.state));
    const parts = [hfT("jobsBtn")];
    if (running.length) {
      const pct = Math.round(running.reduce((sum, j) => sum + (j.pct || 0), 0) / running.length);
      parts.push(`${hfT("jobsRunning", { n: running.length })} · ${pct}%`);
    }
    const paused = this.jobs.filter((j) => j.state === "paused").length;
    if (paused) parts.push(hfT("jobsPaused", { n: paused }));
    if (this.interrupted.length) parts.push(hfT("jobsInterrupted", { n: this.interrupted.length }));
    const warn = this.interrupted.length || this.jobs.some((j) => j.state === "error");
    return `<button type="button" class="hfp-btn${warn ? " is-warn" : ""}" data-act="jobs" data-t="hf-downloads-toggle" aria-expanded="${this.jobsOpen}">${CaravanIcon.html("download")} ${escapeHtml(parts.join(" · "))} ${this.jobsOpen ? CaravanIcon.html("up") : CaravanIcon.html("down")}</button>`;
  }

  planHtml(writesOver) {
    const plan = this.plan(writesOver);
    const groups = plan.groups.map((g) => `<div class="hfp-plan-repo"><div class="hfp-plan-name">${escapeHtml(g.repoId)}</div>`
      + g.dirs.map((d) => `<div class="hfp-plan-dir">${escapeHtml(d.dir)}/</div>`
        + d.files.map((f) => `<div class="hfp-plan-file"><span class="hfp-plan-fn">${escapeHtml(f.name)}</span><span class="hfp-num">${escapeHtml(HfFormat.bytes(f.size))}</span>`
          + `<button type="button" class="hfp-icon-btn" data-act="sel-remove" data-repo="${escapeHtml(g.repoId)}" data-path="${escapeHtml(f.path)}" data-t="hf-selection-remove" data-t-id="${escapeHtml(f.path)}" title="${escapeHtml(hfT("selRemove"))}" aria-label="${escapeHtml(hfT("selRemove"))}">${CaravanIcon.html("close")}</button></div>`).join("")).join("")
      + `</div>`).join("");
    const fit = this.fit(plan.bytes);
    let disk;
    if (!fit.known) {
      disk = `<div class="hfp-plan-disk"><span class="hfp-muted">${escapeHtml(hfT("diskUnknown"))}</span></div>`;
    } else {
      const total = fit.totalGb || fit.freeGb;
      const used = Math.max(0, total - fit.freeGb);
      const pct = (v) => (total > 0 ? Math.min(100, Math.max(0, (v / total) * 100)) : 0).toFixed(1);
      const needGb = plan.bytes / GIB;
      disk = `<div class="hfp-plan-disk"><span class="hfp-diskbar"><i class="used" style="width:${pct(used)}%"></i><i class="plan" style="left:${pct(used)}%;width:${pct(needGb)}%"></i></span>`
        + `<span class="${fit.fits ? "hfp-good" : "hfp-bad"}">${escapeHtml(hfT(fit.fits ? "diskFits" : "diskNoFit"))}</span>`
        // Past the free space "left after" would go negative: say what is
        // missing instead, counted as the question counts it (with room to assemble).
        + `<span class="hfp-muted">${escapeHtml(fit.fits
          ? hfT("diskLeft", { free: fit.freeGb, total: fit.totalGb, left: fit.leftGb.toFixed(1) })
          : hfT("diskShort", { free: fit.freeGb, total: fit.totalGb, short: (fit.needGb - fit.freeGb).toFixed(1) }))}</span></div>`;
    }
    const overwrite = plan.overwrite.length
      ? `<div class="hfp-warn" title="${escapeHtml(plan.overwrite.join("\n"))}">${CaravanIcon.html("warn")} ${escapeHtml(hfT("overwriteSome", { n: plan.overwrite.length }))}</div>`
      : `<div class="hfp-good">${CaravanIcon.html("done")} ${escapeHtml(hfT("overwriteNone"))}</div>`;
    return `<div class="hfp-plan" data-t="hf-selection-plan">${groups}${disk}<div class="hfp-line">${overwrite}<span class="grow"></span>`
      + `<button type="button" class="hfp-link" data-act="sel-clear" data-t="hf-selection-clear">${escapeHtml(hfT("selClear"))}</button></div></div>`;
  }

  jobsHtml() {
    const rows = this.jobs.map((job) => {
      const live = !["done", "error", "cancelling"].includes(job.state);
      const openPage = job.state === "error" && job.access
        ? `<button type="button" class="hfp-btn is-primary" data-act="job-open-page" data-uid="${escapeHtml(job.uid)}" data-t="hf-download-open-page" data-t-id="${escapeHtml(String(job.jobId || job.uid))}">${escapeHtml(hfT("jobOpenPage"))}</button>`
        : "";
      const button = (act, label) => `<button type="button" class="hfp-btn" data-act="job-${act}" data-uid="${escapeHtml(job.uid)}" data-t="hf-download-${act}" data-t-id="${escapeHtml(String(job.jobId || job.uid))}"${job.command ? " disabled" : ""}>${escapeHtml(hfT(label))}</button>`;
      const pause = job.jobId && ["running", "retrying"].includes(job.state) ? button("pause", "jobPause") : "";
      const action = job.state === "paused"
        ? button("resume", "dlResume") + button("discard", "modelImportDiscard")
        : live
        ? pause + `<button type="button" class="hfp-btn" data-act="job-cancel" data-uid="${escapeHtml(job.uid)}" data-t="hf-download-cancel" data-t-id="${escapeHtml(String(job.jobId || job.uid))}" aria-label="${escapeHtml(hfT("jobCancel"))}">${escapeHtml(hfT("cancelWord"))}</button>`
        : (job.state === "error" ? `${openPage}<button type="button" class="hfp-icon-btn" data-act="job-dismiss" data-uid="${escapeHtml(job.uid)}" data-t="hf-download-dismiss" aria-label="${escapeHtml(hfT("frontierClose"))}">${CaravanIcon.html("close")}</button>` : "");
      // The comment on the model it downloads, while it downloads (the owner, 2026-11-08); a job that names no repository has no model.
      const comment = job.repoId ? this.commentHtml(job.repoId, String(job.jobId || job.uid)) : "";
      // The 🤗 by the model it downloads (issue #46, the owner: «хочу добавить рядом к ней 🤗 и кликнуть на 🤗 … чтобы мне на /hf страницу с ней
      // там открывало»). On /hf it opens the repository in place, the download strip staying (openRepo); elsewhere it is a link to /hf?q= in a
      // new tab (issue #32). A job that names no repository has no 🤗 — absence, not a dead button.
      const repoJump = job.repoId
        ? (this.openRepo
          ? `<button type="button" class="hfp-icon-btn hfp-job-repo" data-act="job-open-repo" data-repo="${escapeHtml(job.repoId)}" data-t="hf-download-repo" data-t-id="${escapeHtml(String(job.jobId || job.uid))}" title="${escapeHtml(hfT("jobOpenRepo"))}" aria-label="${escapeHtml(hfT("jobOpenRepo"))}">${CaravanIcon.html("hf")}</button>`
          : `<a class="hfp-icon-btn hfp-job-repo" href="/hf?q=${encodeURIComponent(job.repoId)}" target="_blank" rel="noopener" data-t="hf-download-repo" data-t-id="${escapeHtml(String(job.jobId || job.uid))}" title="${escapeHtml(hfT("jobOpenRepo"))}" aria-label="${escapeHtml(hfT("jobOpenRepo"))}">${CaravanIcon.html("hf")}</a>`)
        : "";
      return `<div class="hfp-job is-${escapeHtml(job.state)}${job.access ? " is-gated" : ""}" data-t="hf-download-job" data-t-id="${escapeHtml(String(job.jobId || job.uid))}">`
        + `<div class="hfp-job-main"><div class="hfp-job-title${repoJump ? " has-repo" : ""}">${repoJump ? `<span class="hfp-job-name">${escapeHtml(job.title)}</span>` : escapeHtml(job.title)}${repoJump}</div>`
        + `<span class="hfp-bar"><i style="width:${Math.min(100, job.pct || 0)}%"></i></span>`
        + `<div class="hfp-job-label">${escapeHtml(this.jobLabel(job))}</div>${comment}</div>${action}</div>`;
    });
    for (const row of this.interrupted) {
      const done = row.total_bytes_done || 0;
      const total = row.total_bytes || 0;
      const pct = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : 0;
      const size = total > 0 ? `${HfFormat.bytes(done)} / ${HfFormat.bytes(total)}` : HfFormat.bytes(done);
      const name = row.current_file || "";
      const files = row.total_files || 1;
      const said = !row.resumable ? hfT("dlInterruptedNoManifest", { size })
        : (files > 1 ? hfT("dlInterruptedFiles", { size, n: files }) : hfT("dlInterrupted", { size }));
      const resume = row.resumable
        ? `<button type="button" class="hfp-btn" data-act="resume" data-dest="${escapeHtml(row.destDir || "")}" data-name="${escapeHtml(name)}" data-t="hf-download-resume" data-t-id="${escapeHtml(name)}">${escapeHtml(hfT("dlResume"))}</button>`
        : "";
      const discard = `<button type="button" class="hfp-btn" data-act="discard" data-dest="${escapeHtml(row.destDir || "")}" data-name="${escapeHtml(name)}" data-t="hf-download-discard" data-t-id="${escapeHtml(name)}">${escapeHtml(hfT("deleteWord"))}</button>`;
      rows.push(`<div class="hfp-job is-interrupted" data-t="hf-download-interrupted" data-t-id="${escapeHtml(name)}">`
        + `<div class="hfp-job-main"><div class="hfp-job-title">${escapeHtml(row.title || "")} · ${escapeHtml(name)}</div>`
        + `<span class="hfp-bar is-stalled"><i style="width:${pct}%"></i></span>`
        + `<div class="hfp-job-label hfp-warn">${escapeHtml(said)}</div></div>${resume}${discard}</div>`);
    }
    return `<div class="hfp-jobs" data-t="hf-downloads">${rows.join("")}</div>`;
  }
}
