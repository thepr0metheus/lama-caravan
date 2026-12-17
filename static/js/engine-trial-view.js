// A version's trial on a machine (issue #223), as the card's «Machines and versions» and the update window say it: the trial that runs
// now — the one this page follows, else the one the machine's last report says, when it tries this very version —, else the last one the
// controller keeps (`trials` of GET /api/engines/installed): passed, failed or refused, its reason, its day and what it weighed. A
// version never tried says «no trial run yet»: absence said, never drawn as a pass. A figure the trial did not weigh is said as not
// weighed, never as 0; a record that no longer reads is said with why; a scout that runs no trial is named with the version it needs.
// The caches the trial saw grow are said in the scout's words: a model the engine downloaded by itself, which failed it, and a growth
// that is allowed — a compiler's kernels, pip's wheels — which did not.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { Badge } from "./ui-parts.js";
import { escapeHtml, formatBytesMiB } from "./utils.js";

export class EngineTrialView {
  /** The badge of each end of a trial: its tone and its words. */
  static ENDS = { passed: ["good", "enginesTrialPassed"], failed: ["bad", "enginesTrialFailed"], refused: ["busy", "enginesTrialRefused"] };

  /** Where the trial of `engine`'s `version` on machine `one` (EngineInstalled.fleet of that engine) stands, `followed` the job this page
   *  follows there (or null): `{state, job, record}` — `running` with the job; `passed`, `failed`, `refused` with the record kept;
   *  `unreadable` with it; `none` for a version never tried; `cannot` for a scout that runs no trial (and no record). */
  static of(one, engine, version, followed = null) {
    const tag = `${engine}@${version}`;
    const live = [followed?.job, one?.trial].find((job) => job && String(job.tag || "") === tag && job.running === true);
    if (live) return { state: "running", job: live, record: null };
    const record = one?.trials?.[version] || null;
    if (record?.unreadable) return { state: "unreadable", job: null, record };
    const state = record?.verdict?.state;
    if (EngineTrialView.ENDS[state]) return { state, job: null, record };
    return { state: one?.tries ? "none" : "cannot", job: null, record: null };
  }

  /** What a trial weighed, in words: seconds to health and of the request, the card's memory or the processor, the machine's — each
   *  «not weighed» where the trial did not weigh it. "" for a trial that weighed nothing at all: it was refused before it ran. */
  static figures(record) {
    const verdict = record?.verdict || {};
    const said = verdict.figures || {};
    if (!verdict.on) return "";
    const unweighed = t("enginesTrialUnweighed");
    const seconds = (value, key) => (Number.isFinite(value) ? t(key, { s: value }) : `${t(key, { s: "—" })} (${unweighed})`);
    const cards = Array.isArray(said.vramMiB) ? said.vramMiB.map((one) => t("enginesTrialCard", { card: one.card, mib: one.mib })).join(", ")
      : verdict.on.cpu ? t("enginesTrialCpu") : `${t("enginesTrialCardUnweighed")}`;
    const ram = Number.isFinite(said.ramMiB) ? t("enginesTrialRam", { mib: said.ramMiB }) : `${t("enginesTrialRam", { mib: "—" })} (${unweighed})`;
    return [seconds(said.healthSeconds, "enginesTrialHealth"), seconds(said.askSeconds, "enginesTrialAsk"), cards, ram].join(" · ");
  }

  /** The caches a trial saw grow, in the scout's words (`said`): each folder, by how much where it was weighed, and what the growth is —
   *  a model it downloaded by itself, or a growth allowed. "" for a trial whose caches did not grow. */
  static caches(record) {
    const caches = Array.isArray(record?.verdict?.caches) ? record.verdict.caches : [];
    return caches.map((one) => {
      const grew = Number.isFinite(one?.grewBytes) ? ` +${formatBytesMiB(one.grewBytes / 1048576)}` : "";
      return `${one?.folder || "?"}${grew}: ${one?.said || "?"}`;
    }).join(" · ");
  }

  /** The trial's cell of a version's row: its state in a badge or in words, the line it runs at, its reason, its day, its figures, the
   *  caches it saw grow. `brief`: the badge and the day alone — the rest stands in the trial's box under the row (#227). */
  static cellHtml(one, engine, version, followed = null, need = null, { brief = false } = {}) {
    const { state, job, record } = EngineTrialView.of(one, engine, version, followed);
    const hook = `data-t="engines-version-trial" data-t-id="${escapeHtml(`${one?.hostId}:${version}`)}" data-t-state="${state}"`;
    if (state === "running") {
      const line = job?.lastLine || (Array.isArray(job?.lines) ? job.lines[job.lines.length - 1] : "") || "";
      return `<span class="engines-version-trial" ${hook}>${new Badge({ tone: "act", text: t("enginesTrialRunning") }).html()}`
        + `${line ? `<span class="engines-version-trial-line">${escapeHtml(line)}</span>` : ""}</span>`;
    }
    if (state === "none") return `<span class="engines-version-trial" ${hook}>${escapeHtml(t("enginesTrialNone"))}</span>`;
    if (state === "cannot") {
      return `<span class="engines-version-trial" ${hook}>${escapeHtml(t("enginesTrialOldScout", { need: need || "?" }))}</span>`;
    }
    if (state === "unreadable") {
      return `<span class="engines-version-trial is-refused" ${hook}>${escapeHtml(t("enginesTrialUnreadable", { why: record.unreadable }))}</span>`;
    }
    const verdict = record.verdict;
    const [tone, key] = EngineTrialView.ENDS[state];
    const day = Number.isFinite(verdict.endedAt) ? Dating.of(lang).dateTime(verdict.endedAt) : "";
    if (brief) return `<span class="engines-version-trial" ${hook}>${new Badge({ tone, text: t(key) }).html()}${day ? ` <span class="engines-version-trial-day">${escapeHtml(day)}</span>` : ""}</span>`;
    const why = verdict.why ? `<span class="engines-version-trial-why">${escapeHtml(verdict.why)}</span>` : "";
    const figures = EngineTrialView.figures(record);
    const caches = EngineTrialView.caches(record);
    return `<span class="engines-version-trial" ${hook}>${new Badge({ tone, text: t(key) }).html()}`
      + `${day ? ` <span class="engines-version-trial-day">${escapeHtml(day)}</span>` : ""}${why}`
      + `${figures ? `<span class="engines-version-trial-figures" data-t="engines-version-trial-figures">${escapeHtml(figures)}</span>` : ""}`
      + `${caches ? `<span class="engines-version-trial-caches" data-t="engines-version-trial-caches">${escapeHtml(caches)}</span>` : ""}</span>`;
  }

  /** The headline of each stage a failed trial stopped at (#227), by `EngineTrialView.stage`. */
  static STAGES = { download: "enginesTrialStageDownload", health: "enginesTrialStageHealth", ask: "enginesTrialStageAsk",
                    answer: "enginesTrialStageAnswer" };

  /** Where a failed trial stopped, in one word, by what its record weighed (#227; the owner chose a headline in the page's language over
   *  the scout's words alone): `download` — the engine downloaded a model by itself, the one failure a trial declares after the engine
   *  answered; `health` — no seconds to health, the engine never got ready (it ended, did not start, or kept silent); `ask` — ready, and no
   *  seconds of the request: it gave no answer; `answer` — it answered, and the answer was refused. The scout's own words stay beside the
   *  headline: they say which. null for a trial that did not fail — passed, refused before it ran, or none. */
  static stage(record) {
    const verdict = record?.verdict;
    if (verdict?.state !== "failed") return null;
    if ((Array.isArray(verdict.caches) ? verdict.caches : []).some((one) => one?.download === true)) return "download";
    const figures = verdict.figures || {};
    if (!Number.isFinite(figures.healthSeconds)) return "health";
    if (!Number.isFinite(figures.askSeconds)) return "ask";
    return "answer";
  }

  /** The card the engine ran on in a trial, in words, with its model; "" for none — on the processor the figures already say so
   *  (`figures`), and a trial refused before it ran ran nowhere. */
  static where(on) {
    return on && Number.isFinite(on.card) ? t("enginesTrialWhereCard", { card: on.card, name: on.name || "—" }) : "";
  }

  /** The failed trial of `version` on machine `one` (`record` its record, EngineTrialView.of), under the version's row of the card (#227,
   *  the owner's choice of 2026-11-30): where it stopped in the page's words, the scout's own words, the model it ran on, where, what it
   *  weighed and which caches grew, what the failure means for assemblies, the engine's last lines, and `acts` (an admin's buttons). A part
   *  the record does not hold takes no row: an old record without the caches says nothing of them, rather than «none grew». */
  static boxHtml(one, engine, version, record, acts = "") {
    const verdict = record.verdict;
    const stage = EngineTrialView.stage(record);
    const day = Number.isFinite(verdict.endedAt) ? Dating.of(lang).dateTime(verdict.endedAt) : "";
    const facts = [version, one.machine, day].filter(Boolean).map(escapeHtml).join(" · ");
    const rows = [];
    if (verdict.model) rows.push(["enginesTrialModel", verdict.model]);
    const where = EngineTrialView.where(verdict.on);
    if (where) rows.push(["enginesTrialWhere", where]);
    const figures = EngineTrialView.figures(record);
    if (figures) rows.push(["enginesTrialFiguresLabel", figures]);
    if (Array.isArray(verdict.caches)) rows.push(["enginesTrialCachesLabel", EngineTrialView.caches(record) || t("enginesTrialCachesNone")]);
    const passport = rows.length ? `<dl class="engines-pass">${rows.map(([key, value]) => `<dt>${escapeHtml(t(key))}</dt><dd>${escapeHtml(value)}</dd>`).join("")}</dl>` : "";
    const log = Array.isArray(verdict.log) ? verdict.log.map(String) : [];
    const lines = log.length ? `<details class="engines-trial-lines" open data-t="engines-trial-lines"><summary>${escapeHtml(t("enginesTrialLines", { n: log.length }))}</summary>`
      + `<pre class="engine-add-log">${escapeHtml(log.join("\n"))}</pre></details>` : "";
    return `<div class="engines-trial-box" data-t="engines-trial-box" data-t-id="${escapeHtml(`${one.hostId}:${version}`)}" data-t-state="failed">`
      + `<div class="engines-trial-box-head"><span class="engines-trial-box-facts">${facts}</span></div>`
      + `<p class="engines-trial-stage" data-t="engines-trial-stage" data-t-state="${stage}">${escapeHtml(t(EngineTrialView.STAGES[stage]))}</p>`
      + (verdict.why ? `<p class="engines-trial-words"><span class="engines-trial-words-label">${escapeHtml(t("enginesTrialWords"))}</span>`
        + `<code data-t="engines-trial-why">${escapeHtml(verdict.why)}</code></p>` : "")
      + passport
      + `<p class="engines-card-hint is-refused engines-trial-gate" data-t="engines-trial-gate">${escapeHtml(t("enginesTrialGate", { version }))}</p>`
      + lines + (acts ? `<div class="engines-version-machine-acts">${acts}</div>` : "") + `</div>`;
  }

  /** Where the trial of a version a window installs stands, in words, by `TrialFollow.state`. */
  static WINDOW_WORDS = { ahead: "engineUpdateTrialAhead", waiting: "engineUpdateTrialWaiting", running: "engineUpdateTrialRunning",
    passed: "engineUpdateTrialPassed", failed: "engineUpdateTrialFailed", refused: "engineUpdateTrialRefused",
    unanswered: "engineUpdateTrialUnanswered", lost: "engineUpdateTrialLost", none: "engineUpdateTrialNone" };

  /** The trial of the version a window installs (`follow`, TrialFollow; `tag` its `engine@version`, `ended` where its install stands), in
   *  the window's own lines, `hooks` `{line, figures, caches}`: what comes after the install, the trial while it runs, how it ended with
   *  why, what it weighed, and the caches it saw grow. `words` carry the version, the machine and the scout it needs. */
  static windowHtml(follow, tag, ended, words, hooks) {
    const state = follow.state(tag, ended);
    const verdict = follow.verdict(tag, ended);
    const said = { ...words, why: verdict?.why || "—", answer: verdict?.answer || "—", line: follow.line() || "…" };
    const look = { passed: "engine-add-check is-ok", failed: "engine-add-check is-refused", refused: "engine-add-check is-refused" }[state]
      || "engine-add-hint";
    const role = EngineTrialView.ENDS[state] ? ' role="status"' : "";
    const figures = verdict ? EngineTrialView.figures({ verdict }) : "";
    const caches = verdict ? EngineTrialView.caches({ verdict }) : "";
    return `<p class="${look}"${role} data-t="${hooks.line}" data-t-state="${state}">${escapeHtml(t(EngineTrialView.WINDOW_WORDS[state], said))}</p>`
      + (figures ? `<p class="engine-add-hint" data-t="${hooks.figures}">${escapeHtml(figures)}</p>` : "")
      + (caches ? `<p class="engine-add-hint" data-t="${hooks.caches}">${escapeHtml(caches)}</p>` : "");
  }
}
