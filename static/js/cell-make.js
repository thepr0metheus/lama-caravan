import { BoardEngines } from "./board-engines.js";
import { CellDraft, CellFields } from "./cell-plan.js";
import { EngineWords } from "./engine-words.js";
import { lang, t } from "./i18n.js";
import { runnerJobs, runnerRegistry } from "./llama-edit.js";
import { OwnLine } from "./own-line.js";
import { cellJobs, cellRunnerId, windowInSound } from "./model-jobs.js";

/** What the cell is made of: its settings, its runner, what it does (jobs), the engine it runs in, the vLLM and command facts of its name. */
export class CellMake {
  // Whether a cell drafts (cell-plan.js CellDraft.drafts) by the type and the draft file it started with — its config's while it
  // stands — so the card's ⚡ mtp and its window's say what its command says. A build on values by the words of its values, by its runner's
  // row (CellFields.byRoles, #651 step 5). A face: the rule is CellDraft's.
  static drafts(s) {
    const config = s.slotConfig || {};
    const row = runnerRegistry().find((r) => r.id === cellRunnerId(config)) || null;
    return CellDraft.drafts(CellFields.ofConfig({ ...config, SPEC_TYPE: s.specType ?? "" }, {}, row), s.specDraft ?? "");
  }

  /** The model behind a displayed name, also read from the fresh record before asking about a start.
   *  The engine ID can name its own field even without a registry entry. */
  static modelWord(server, row = runnerRegistry().find(r => r.id === cellRunnerId(server.slotConfig || {}))) {
    const line = OwnLine.of(server);
    return String(server.slotConfig?.[line ? line.row().modelField : row?.modelField || "MODEL_FILE"] ?? "").trim();
  }

  constructor(card) {
    const { named, node, s } = card;
    // For configured (stopped) slot cells pull key params from slotConfig as fallback chips
    const _scfg = s.slotConfig || {};
    // A speech cell's window is an AUDIO length, not a token count. Its config
    // still carries a llama CTX_SIZE it will never use, and rendering that as
    // "🪟 100k" put a confident, precise, entirely fictional number on the card.
    // The cell reports the real one on its health path, so prefer that and show
    // nothing rather than the fiction when it is unavailable.
    const _audioMs = Number((s.cellMeta || {}).maxAudioMs || 0);
    // Only llama and vLLM measure their work in tokens. Every other runner keeps
    // an inherited CTX_SIZE in its saved config that it will never read, so an
    // allow-list of token cells is the safe direction: a runner added later gets
    // no window chip until someone decides it has one, instead of silently
    // inheriting a precise, fictional "🪟 100k".
    const _runner = cellRunnerId(_scfg);
    // The allow-list moved to the runner classes on the controller and arrives
    // in state.runners; keeping a copy here is how the two came to disagree.
    const _isTokenCell = !_runner
      || !!runnerRegistry().find((r) => r.id === _runner)?.tokenContext;
    // What the cell does, read once (model-jobs.js cellJobs: its own live kinds, else the words of its runner's package): whether it is
    // a speech cell, its row on the machine's page and its window's overview read these jobs.
    const jobIds = cellJobs(runnerJobs(_runner), s.cellMeta, _scfg);
    // A speech cell says a window of sound, or does work whose window is one (model-jobs.js windowInSound: asr, speech-translate) — by
    // what it does, not by which engine runs it. A list of four engine ids decided it until issue #450: a typed command that said asr
    // wore a token window, and a whisper cell that said tts wore none.
    const _isSpeechCell = _audioMs > 0 || windowInSound(jobIds);
    // A cell whose model runs inside an engine next to it (Ollama, LM Studio;
    // 2026-09-25): the registry says which runners those are, and the machine's
    // report on that engine says the rest — the model's job, the memory it
    // holds, its size. The cell's own process holds no model: it is no CPU cell.
    const engineRunner = named.engine;
    // The engine lists the model of this run by its exact name. The form may already name the next one.
    const liveName = engineRunner && s.phase === "running" ? String(s.cellMeta?.model || "").trim() : "";
    const engineModelName = liveName || named.engineModel;
    const engineRep = engineRunner
      ? (Array.isArray(node.engines) ? node.engines : []).find((e) => String(e.kind || "") === engineRunner.id) || null
      : null;
    const engineModel = engineRep && Array.isArray(engineRep.models)
      ? engineRep.models.find((m) => m && m.name === engineModelName) || null : null;
    const engineName = engineRunner ? String(EngineWords.label(engineRunner, lang, t, engineRep?.label)) : "";
    const isCmdCell = named.command;
    const cmdText = named.commandText;
    // vLLM runner cell: no MODEL_FILE — the artifact lives in VLLM_MODEL (CellName reads it). Same
    // body layout as a llama cell: model icon + model NAME, then runner chips.
    const { isVllm: isVllmCell, vllmModel, vllmArt, vllmName, vllmFmt, vllmAlias } = named;
    const linkRow = runnerRegistry().find((r) => r.id === _runner);
    // The confirm has to know what it is starting: a command-path cell runs a
    // command, and its "model name" row holds that command line — only the
    // render knows the runner, so hand it to the click handler.
    const cellRunner = engineRunner ? engineRunner.id : isCmdCell ? "custom"
      : (String(_scfg.RUNNER || "").toLowerCase() || BoardEngines.defaultRunner());
    Object.assign(this, {
      _audioMs, _isSpeechCell, _isTokenCell, _runner, _scfg, cellRunner,
      cmdText, engineModel, engineModelName, engineName, engineRunner, isCmdCell,
      isVllmCell, jobIds, linkRow, vllmAlias, vllmArt, vllmFmt,
      vllmModel, vllmName,
    });
  }
}
