import { CaravanIcon } from "./caravan-icons.js";
import { CHAT_TEMPLATE_FIELD } from "./constants.js";
import { HiddenWords } from "./hidden-words.js";
import { errorWords, t } from "./i18n.js";
import { escapeHtml } from "./utils.js";

/** What a failed or broken cell says: the words of a start's death (`classify`), the hover of the block and the blocks themselves. */
export class CellError {
  // How a scout words a process's end when the log gave no reason (its
  // Watchdog.how): by a signal, an exit code, or a code it cannot know. That is
  // a death with no reason in the log — "Model loading failed" said of a cell
  // that had served for hours.
  static EXIT_WORDS = /^(died of SIG[A-Z0-9]+|exited \(code -?\d+\)|ended with an unknown exit code)/;
  // llama.cpp names the option whose file it could not open, so the line says it of the path of that start, whatever the settings say now.
  static TEMPLATE_WORDS = /--chat-template-file.*failed to open file '(.+)'/i;

  /** The file of the chat template the build of `config` names; "" where it names none. */
  static templateOf(config) { return String(config?.[CHAT_TEMPLATE_FIELD] || "").trim(); }

  /** The chat template the log's line `raw` says could not be opened: the one the build names, or the one of the engine's own words. "" — another file. */
  static lostTemplate(raw, config) {
    const path = CellError.templateOf(config);
    return path && raw.includes(path) ? path : CellError.TEMPLATE_WORDS.exec(raw)?.[1] || "";
  }

  // What a start died of, in words — the one place that says it: the card's error block, the ⚠ of the attempt the watchdog is bringing back,
  // and the cell's log line all ask this and nothing else. `raw` is the reason the scout read off the log, `tail` the last lines of the run
  // that died. Returns { friendly, hint, raw }, friendly the short reason in the reader's language. A table of the kinds a start dies of used
  // to sit beside this and word them for the ⚠ — one sentence for "model", whatever the log said; issue #161 is what that cost.
  // `config` is the build's: the chat template it names, which its machine does not have, is no missing model (issue #772).
  // `hidden`: what the process wrote is an administrator's to read (issue #772). No cause is guessed from a mark, and `friendly` says who sees it.
  static classify(raw, tail = "", config = null) {
    if (HiddenWords.is(raw) || HiddenWords.is(tail)) return { friendly: t("onlyAdminSees"), hint: "", raw: "", hidden: true };
    // The cause is often NOT the line the scout picked: llama.cpp says it, then ends with "exiting due
    // to model loading error", and that last line is what a card showed. The crashed run's last lines
    // (scout 2.6+) hold the cause, and a cause named outranks every guess made from the other line.
    if (String(tail || "").toLowerCase().includes("quantized v cache requires flash_attn")) {
      return { friendly: t("llamaErrKvCache"), hint: t("llamaErrKvCacheHint"), raw: raw || "" };
    }
    // MTP asked of a model that has none (a draft-mtp type with no draft file, on weights without MTP layers): llama.cpp warns
    // of it a few lines before the one it dies on, so the card named only "exiting due to model loading error" (2026-10-17, :22025).
    if (/model doesn't contain mtp layers|failed to create mtp context/i.test(`${tail || ""}\n${raw || ""}`)) {
      return { friendly: t("llamaErrMtp"), hint: t("llamaErrMtpHint"), raw: raw || "" };
    }
    // A split by rows that this llama.cpp build cannot do: "device CUDA0 does not support split buffers" stood a few lines above
    // "exiting due to model loading error", and the card said only that (2026-10-17, :22027). It was the first choice the cell
    // form made for two cards — "Tensor" was its default — on the machine with a 3090 and a 5090 (llama.cpp b1141).
    if (/does not support split buffers/i.test(`${tail || ""}\n${raw || ""}`)) {
      return { friendly: t("llamaErrSplitRow"), raw: raw || "",
               hint: t("llamaErrSplitRowHint", { group: t("splitMode"), row: t("splitRow"), layer: t("splitLayer"), tensor: t("splitTensor") }) };
    }
    // A start the machine could not even begin, and one whose port another process holds: both say themselves in the log, and neither is
    // anything of the model or its file, so nothing of the model family below may speak for them (issue #161: a start that died of a loader
    // line of ANY kind was called «model file missing or unreadable — re-download it», and the operator went to re-download a good file).
    if (/status=203|203\/exec|failed to locate executable/i.test(`${tail || ""}\n${raw || ""}`)) {
      return { friendly: t("llamaErrExec"), hint: t("llamaErrExecHint"), raw: raw || "" };
    }
    if (/address already in use|couldn't bind|failed to bind/i.test(`${tail || ""}\n${raw || ""}`)) {
      return { friendly: t("llamaErrPort"), hint: t("llamaErrPortHint"), raw: raw || "" };
    }
    // The loader does not know what the file says it is: «unknown model architecture: 'qwen4exp-mtp'» of an MTP draft head (issue #161, the
    // owner's Qwen3.8-Flash-Next on llama.cpp). The file is whole and readable — a build that knows the architecture loads it — so the words
    // must not send the operator to re-download it: what is old here is the engine. llama.cpp words the tokenizer and vocabulary cousins of
    // this family separately («unknown tokenizer», «unknown pre-tokenizer type» — the controller's LoadErrors table names them); the page
    // names only the architecture, and the rest stays the general «Model loading failed», which is the truth of not knowing.
    if (/unknown model architecture|model architecture not supported|architecture not supported/i.test(`${tail || ""}\n${raw || ""}`)) {
      return { friendly: t("llamaErrArch"), hint: t("llamaErrArchHint"), raw: raw || "" };
    }
    // No reason at all is itself a fact worth stating. The log reader now returns
    // "" rather than blaming a harmless warning line, so a crash whose cause is
    // not in the log reaches here empty — and the card used to render red with no
    // panel, which reads as "we know something and won't say". Say "unknown" and
    // point at the log instead.
    if (!raw) return { friendly: t("llamaErrUnknown"), hint: t("llamaErrUnknownHint"), raw: "" };
    if (CellError.EXIT_WORDS.test(raw)) return { friendly: t("llamaErrUnknown"), hint: t("llamaErrUnknownHint"), raw };
    const r = raw.toLowerCase();
    if (r.includes("invalid ggml type") || r.includes("unsupported quantization")) {
      return { friendly: t("llamaErrUnsupportedQuant"), hint: t("llamaErrUnsupportedQuantHint"), raw };
    }
    // Corrupted / incomplete file
    if (r.includes("not within the file bounds") || r.includes("corrupted or incomplete") || r.includes("unexpected end of file")) {
      return { friendly: t("llamaErrCorrupted"), hint: t("llamaErrCorruptedHint"), raw };
    }
    // VRAM / memory OOM
    if (r.includes("out of memory") || r.includes("cudaerroromemoryallocation") || r.includes("failed to allocate") || r.includes("not enough memory")) {
      return { friendly: t("llamaErrOOM"), hint: t("llamaErrOOMHint"), raw };
    }
    // Wrong mmproj: the projector says it is not this model's
    if (r.includes("mismatch between text model") || r.includes("wrong mmproj")) {
      return { friendly: t("llamaErrMmproj"), hint: t("llamaErrMmprojHint"), raw };
    }
    // A file given as mmproj that could not be read as a vision projector at all — damaged, not a projector, or of a newer
    // kind than this llama.cpp knows. It was told as "embedding size does not match", which is a different fault (:22011,
    // whose "projector" file was a part of a speech pipeline, 2026-10-17).
    if (r.includes("failed to load clip model") || r.includes("mtmd_init_from_file")) {
      return { friendly: t("llamaErrClip"), hint: t("llamaErrClipHint"), raw };
    }
    // Model file not found. «failed to load model» used to sit here, and it was the defect of issue #161: llama.cpp ends EVERY load that
    // failed with that line («llama_model_load_from_file_impl: failed to load model»), so an unknown architecture, a bad tensor table and a
    // model that did not fit all read «file missing — re-download it». A missing file says itself: «No such file or directory», «failed to
    // open». What says nothing of itself stays the general «Model loading failed».
    if (r.includes("no such file") || r.includes("failed to open")) {
      const lost = CellError.lostTemplate(raw, config);
      if (lost) return { friendly: t("llamaErrTemplate", { path: lost }), hint: "", raw };
      return { friendly: t("llamaErrNotFound"), hint: t("llamaErrNotFoundHint"), raw };
    }
    // Generic
    return { friendly: t("llamaErrGeneric"), hint: "", raw };
  }

  /** What the cell died of, in the words of `classify`: of the cause alone. The scout writes behind it why it raises the cell no more, or why the start after
   *  the fall made no process, and words of a cause read off either would name another one (#755, #772). */
  static fell({ lastError, crash, slotConfig }) {
    const cause = ((crash?.refused || crash?.startFailed) && crash.reason) || lastError;
    const result = CellError.classify(cause, crash?.tail, slotConfig);
    return result.hidden || crash?.startFailed || HiddenWords.is(lastError) ? result : { ...result, raw: lastError };
  }

  /** Why the cell is still down, beside what it died of: its group refused to raise it (#755), or the start after the fall made no process (#772). "" where
   *  its machine said neither. */
  static stillDown(crash) {
    if (crash?.refused) return errorWords(crash.refused);
    if (HiddenWords.is(crash?.startFailed)) return t("onlyAdminSees");
    return crash?.startFailed ? t("cellStartFailed", { error: crash.startFailed }) : "";
  }

  /** `lines` a process wrote, as this reader has them: themselves, or who sees them. */
  static lines(lines) { return HiddenWords.is(lines) ? t("onlyAdminSees") : String(lines || ""); }

  // What the error block says on hover: the reason, then the last lines of the
  // crashed run's log when the cell's scout sent them (scout 2.6+). No lines, no
  // change.
  static blockTitle(s) {
    const tail = s.crash?.tail || "";
    if (HiddenWords.is(tail) || HiddenWords.is(s.lastError)) return t("onlyAdminSees");
    return tail ? `${s.lastError || ""}\n\n${tail}`.trim() : s.lastError;
  }

  /** Every word the pages say of a failure of the cell `s`, as one key: what it died of and the last lines of that run, how many times it fell and when, why its machine
   *  does not start it again, why its last start made no process, whether it owes a start and which, what the attempt before died of, a broken cell's own words. A page drawn once draws the cell anew when the key moves
   *  (topology-render.js `topologyStructureParts`, issue #764), so a figure that moves with every reading of a machine has no place in it. */
  static fingerprint({ lastError, crash, justFell, status, slotConfig }) {
    const { count, at, reason, tail, refused, startFailed, retryTry } = crash || {};
    return JSON.stringify([lastError || "", count, at, reason, tail, refused, startFailed, retryTry, !!justFell, status?.lastError, status?.error, CellError.templateOf(slotConfig)]);
  }

  constructor(card) {
    const { isBroken, isError } = card.life;
    const { s } = card;
    // What a failed cell has to say. The full card carries it at its foot; a failed cell folded into its red line
    // (card-fold.js cellFailed) shows it FIRST in its window, over the card, and the card inside leaves it out. A broken
    // cell (a live process around a dead engine) says its own health body, whole — the card's status row cuts it at 140.
    const errorBlockHtml = isError ? (() => {
      const err = CellError.fell(s);
      return `<div class="topology-remote-unreachable llama-err-block" title="${escapeHtml(CellError.blockTitle(s))}">
          <span class="llama-err-icon">${CaravanIcon.html("warn")}</span>
          <span class="llama-err-body">
            <span class="llama-err-friendly">${escapeHtml(err.friendly)}</span>
            ${err.hint ? `<span class="llama-err-hint">${escapeHtml(err.hint)}</span>` : ""}
            ${err.raw ? `<span class="llama-err-raw">${escapeHtml(err.raw)}</span>` : ""}
          </span>
        </div>`;
    })() : "";
    const brokenText = isBroken ? CellError.lines(s.status?.error) : "";
    const brokenBlockHtml = isBroken ? `<div class="topology-remote-unreachable llama-err-block" title="${escapeHtml(brokenText)}">
          <span class="llama-err-icon">${CaravanIcon.html("failure")}</span>
          <span class="llama-err-body">
            <span class="llama-err-friendly">${escapeHtml(t("failed"))}</span>
            ${brokenText ? `<span class="llama-err-raw">${escapeHtml(brokenText)}</span>` : ""}
          </span>
        </div>` : "";
    Object.assign(this, { brokenBlockHtml, brokenText, errorBlockHtml });
  }
}
