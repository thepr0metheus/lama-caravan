import { CaravanIcon } from "./caravan-icons.js";
import { BoardEngines } from "./board-engines.js";
import { CellMake } from "./cell-make.js";
import { EngineMark } from "./engine-mark.js";
import { EngineWords } from "./engine-words.js";
import { mbadge } from "./form.js";
import { errorWords, lang, t } from "./i18n.js";
import { runnerJobs, runnerRegistry } from "./llama-edit.js";
import { cellJobs, JOB_LABELS, JOB_MARKS, jobsFromKinds } from "./model-jobs.js";
import { _modelBenchKey, fetchServerBenchIfNeeded, serverBenchCache } from "./model-meta.js";
import { formatCtxTokens } from "./polling.js";
import { escapeHtml } from "./utils.js";

/** The chips of a cell's model block: window, trained length, bench, language, schedule, crash, stale and disk marks, the library. */
export class CellChips {
  // The chip and the assembly details use the same names and registry marks.
  static runnerLabel(runnerId) {
    const row = runnerRegistry().find((engine) => engine.id === runnerId);
    const name = BoardEngines.name(runnerId);
    const label = EngineWords.label(row, lang, t, name);
    return label ? [EngineMark.from(row), label] : null;
  }

  static runnerChip(runnerId) {
    const meta = CellChips.runnerLabel(runnerId);
    if (!meta) return "";
    return `<span class="mbadge mbadge-cmd node-runner-chip">${meta[0].html()} ${escapeHtml(meta[1])}</span>`;
  }

  //: Spelled out, not composed — see the same table in form.js.
  static HOOKS = { llm: "cell-job-llm", embed: "cell-job-embed", asr: "cell-job-asr", tts: "cell-job-tts",
                      translate: "cell-job-translate",
                      "speech-translate": "cell-job-speech-translate",
                      "voice-chat": "cell-job-voice-chat",
                      "robot-policy": "cell-job-robot-policy" };

  // What the cell DOES, beside the chip that says what RUNS it.
  static jobs(runnerId, cellMeta, cfg) {
    return cellJobs(runnerJobs(runnerId), cellMeta, cfg).map((job) => {
      const key = JOB_LABELS[job];
      if (!key) return "";
      return `<span class="mbadge mbadge-job node-job-chip" data-t="${CellChips.HOOKS[job]}">${
        JOB_MARKS[job] || ""} ${escapeHtml(t(key))}</span>`;
    }).join("");
  }

  // What an engine's model DOES, as the engine types it (LM Studio: llm, vlm,
  // embedding) — the cells' job chip, in the same words. An engine that does not
  // type its models (Ollama) draws none rather than a guessed one.
  // `skip`: jobs a line leaves unsaid — a model in an engine is a chat model
  // unless it says otherwise, and a chip on every line would say only that.
  static engineJobs(m, { skip = [] } = {}) {
    return jobsFromKinds(m?.type ? [m.type] : []).filter((job) => !skip.includes(job)).map((job) => `<span class="mbadge mbadge-job node-job-chip"
      data-t="node-engine-job" data-t-id="${escapeHtml(job)}">${JOB_MARKS[job] || ""} ${escapeHtml(t(JOB_LABELS[job]))}</span>`).join("");
  }

  // Launch file roles — in the operator's words, not the config's field names.
  static roleName(role) {
    if (role === "mmproj") return t("cellLaunchFileMmproj");
    if (role === "draft") return t("cellLaunchFileDraft");
    return t("cellLaunchFileModel");
  }

  static roleNames(roles) {
    return roles.map(CellChips.roleName).join(", ");
  }

  // A suffix on the chip — only when it's NOT the weights: "⇪ model re-issued"
  // on a card with no further detail reads as "the model has been updated",
  // and the operator goes looking for one.
  static filesSuffix(roles) {
    const others = roles.filter((r) => r !== "model");
    if (!others.length) return "";
    return ` · ${escapeHtml(CellChips.roleNames(others))}`;
  }
  constructor(card) {
    const { _audioMs, _isSpeechCell, _isTokenCell } = card.make;
    const { named, s } = card;
    // Compact model block (name + quant/size/vision chips) — click to drill in.
    const parsed = named.parsed;
    const hasVision = !!s.mmproj;
    // Authoritative input modalities from the running server's /props, when known.
    const mods = s.modalities || null;
    // ⚡ mtp: the cell drafts — a draft file its start loads, or its model's own MTP head — by the builder's rule (cell-plan.js
    // CellDraft), over the type and the file it was started with (its config's while it stands). The chip lit for any draft file
    // named, a switched-off one ("none") included, and for a model whose name says -mtp that runs no head (2026-11-07).
    const hasMtp = CellMake.drafts(s);
    const ctxChip = _isSpeechCell
      ? (_audioMs > 0 ? mbadge("ctx", `${CaravanIcon.html("context-window")} ${Math.round(_audioMs / 1000)} s`, t("audioWindowChipTitle")) : "")
      : (s.ctxMax
          ? mbadge("ctx", `${CaravanIcon.html("context-window")} ${escapeHtml(formatCtxTokens(s.ctxMax || 0))}`, t("topologyCtxUsageTip") || "Context window")
          : "");
    // What the weights were trained with, right after the model's name: a fact
    // about the model, not about this cell — the cell's own window is the 🪟
    // chip below, and the two differ on this fleet (131k trained, 60k served).
    // Never a substitute for 🪟: a card with no served window shows none.
    const trainedChip = (_isTokenCell && !_isSpeechCell && Number(s.ctxTrained) > 0)
      ? mbadge("trained", `${CaravanIcon.html("trained")} ${escapeHtml(formatCtxTokens(Number(s.ctxTrained)))}`, t("trainedCtxChipTitle"))
      : "";
    // The window is the controller's word alone (`ctxMax`): a build on values keeps the fields its move left for the way back (#651 step 5),
    // the old window field among them, and no start reads them. null is a window the engine decides, and no chip says a number for it.
    const _benchKey = s.model ? (_modelBenchKey(s.model) || "") : "";
    const _bdata = _benchKey ? serverBenchCache.get(_benchKey) : null;
    const _aaScore = _bdata?.scores?.aa_intelligence;
    const benchChip = _aaScore != null ? mbadge("bench", `${CaravanIcon.html("score")} ${_aaScore}`) : "";
    if (s.model) fetchServerBenchIfNeeded(s.model);
    // What language a translating cell WRITES. The card carried no language at
    // all, so two cells serving different languages off the same checkpoint were
    // indistinguishable — and the one fact that tells them apart is the one the
    // cell already reports. Taken from the live report first, falling back to the
    // saved config so a stopped cell still says what it is configured for.
    const _tgtLang = String((s.cellMeta || {}).targetLang || "").trim();
    const langChip = _tgtLang
      ? mbadge("it", `${CaravanIcon.html("language-target")} ${escapeHtml(_tgtLang)}`, t("targetLangChipTitle"))
      : "";
    const chips = [
      langChip,
      parsed.quant && _isTokenCell ? mbadge("quant", `${CaravanIcon.html("quant")} ${escapeHtml(parsed.quant)}`) : "",
      parsed.size ? mbadge("size", `${CaravanIcon.html("size")} ${escapeHtml(parsed.size)}`) : "",
      parsed.variant && _isTokenCell ? mbadge("it", `${CaravanIcon.html("instruct")} ${escapeHtml(parsed.variant)}`) : "",
      // Prefer real /props modalities; fall back to the mmproj-presence heuristic.
      mods ? [
        mods.vision ? mbadge("vision", `${CaravanIcon.html("vision")} vision`) : "",
        mods.audio ? mbadge("audio", `${CaravanIcon.html("audio")} audio`) : "",
        mods.video ? mbadge("video", `${CaravanIcon.html("video")} video`) : "",
      ].join("") : (hasVision && _isTokenCell ? mbadge("mmproj", `${CaravanIcon.html("projector")} mmproj`) : ""),
      hasMtp && _isTokenCell ? mbadge("mtp", `${CaravanIcon.html("mtp")} mtp`) : "",
      ctxChip,
      benchChip,
    ].filter(Boolean).join("");
    // Schedule chip: the cell is started/stopped by a time window.
    const schedChip = (s.schedule && s.schedule.enabled)
      ? mbadge("sched", `${CaravanIcon.html("schedule")} ${escapeHtml(s.schedule.start)}–${escapeHtml(s.schedule.stop)}`,
               t("schedChipTitle"))
      : "";
    // The running process is older than the cell server the controller ships. The
    // file next to it is already current — a restart is what picks it up — so no
    // other chip on this card can show the gap. Command cells only: a llama or
    // vLLM cell runs a binary, whose staleness has its own banner.
    // The cell HAS CRASHED. systemd brings it back up, and a minute later the
    // card is "running" again — an evening with three crashes looked like
    // smooth operation (2026-09-06: Xid 8, "CUDA error: the launch timed
    // out"). The count is kept since the last MANUAL start: restart it
    // yourself and the counter resets, which is honest.
    const crash = s.crash && Number(s.crash.count) > 0 ? s.crash : null;
    const crashChip = crash
      ? mbadge("crashed", `${CaravanIcon.html("crash")} ${escapeHtml(t("cellCrashedChip", { count: String(crash.count) }))}`,
               t("cellCrashedTip", { count: String(crash.count),
                                     at: String(crash.at || "?"),
                                     reason: String(crash.reason || "?") })
                 // Why its machine does not bring it back (issue #755), beside what it died of.
                 + (crash.refused ? `\n\n${errorWords(crash.refused)}` : "")
                 + (crash.tail ? `\n\n${crash.tail}` : ""), "cell-crashed")
      : "";
    const staleSrcChip = (s.cellMeta || {}).sourceState === "stale"
      ? mbadge("stale-src", `${CaravanIcon.html("newer")} ${escapeHtml(t("cellSourceStaleChip"))}`,
               t("cellSourceStaleTip"), "cell-source-stale")
      : "";
    // The same ⇪ as the stale-binary chip, but about the WEIGHTS: a different
    // file sits under this name on HF now. An empty field means "not
    // checked", and it stays silent: a "matches" icon over an unchecked file
    // would be exactly the defect the watcher exists to fix.
    // The file on disk has already been swapped, but the process is still
    // running the old weights — it holds the INODE, not the name. This isn't
    // "broken", it's "restart whenever convenient", and that has to be said
    // plainly: silence here reads as "already updated".
    // A launch involves not one file but up to three: the weights, mmproj, and
    // the draft. All of them come from HF and all get re-issued, so the chip
    // speaks about ANY of them and names which one — otherwise the operator
    // goes looking for an update that isn't there.
    const launchNewer = Array.isArray(s.launchDiskNewer) ? s.launchDiskNewer : [];
    const diskNewerFiles = launchNewer.length ? launchNewer : (s.modelDiskNewer ? ["model"] : []);
    const diskNewerChip = diskNewerFiles.length
      ? mbadge("disk-newer",
               `${CaravanIcon.html("pending")} ${escapeHtml(t("cellModelDiskNewerChip"))}${CellChips.filesSuffix(diskNewerFiles)}`,
               `${t("cellModelDiskNewerTip")}\n${t("cellLaunchFilesLine", { files: CellChips.roleNames(diskNewerFiles) })}`,
               "cell-model-disk-newer")
      : "";
    const staleRows = (Array.isArray(s.launchFresh) ? s.launchFresh : [])
      .filter((r) => r && (r.state === "size" || r.state === "date"));
    // A fallback for a source that doesn't yet report a list: the card must
    // not go blind just because that field hasn't arrived.
    const staleRoles = staleRows.length
      ? staleRows.map((r) => r.role)
      : ((s.modelFresh === "size" || s.modelFresh === "date") ? ["model"] : []);
    const staleModelChip = staleRoles.length
      ? mbadge("stale-model",
               `${CaravanIcon.html("newer")} ${escapeHtml(t("cellModelStaleChip"))}${CellChips.filesSuffix(staleRoles)}`,
               `${t("cellModelStaleTip")}\n${t("cellLaunchFilesLine", {
                 files: staleRows.length
                   ? staleRows.map((r) => `${CellChips.roleName(r.role)} — ${r.file}`).join(", ")
                   : CellChips.roleNames(staleRoles),
               })}`,
               "cell-model-stale")
      : "";
    // Only a library holds this cell's files — they were moved off this disk.
    // The cell still starts, from there; the card says so and names which
    // files, instead of looking like a cell whose weights are right here.
    const libRoles = Array.isArray((s.modelStore || {}).roles) ? s.modelStore.roles : [];
    const libName = ((s.modelStore || {}).stores || []).map((x) => String((x || {}).name || "")).join(", ");
    const libraryChip = libRoles.length
      ? mbadge("lib", `${CaravanIcon.html("library")} ${escapeHtml(libName)}${CellChips.filesSuffix(libRoles)}`,
               `${t("mdlInLibrary", { name: libName })}\n${t("cellLaunchFilesLine", { files: CellChips.roleNames(libRoles) })}`,
               "cell-model-in-library")
      : "";
    Object.assign(this, { chips, crash, crashChip, diskNewerChip, libraryChip, mods, parsed, schedChip, staleModelChip, staleSrcChip, trainedChip });
  }
}
