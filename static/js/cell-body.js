import { CaravanIcon } from "./caravan-icons.js";
import { BoardEngines } from "./board-engines.js";
import { CellRow } from "./card-rows.js";
import { CellChips } from "./cell-chips.js";
import { mbadge } from "./form.js";
import { t } from "./i18n.js";
import { topologyModelIcon } from "./model-meta.js";
import { formatCtxTokens, formatTps } from "./polling.js";
import { escapeHtml } from "./utils.js";

/** The body of a card: the block of its model (or engine, vLLM, table, command, reserved) and the class of the card. */
export class CellBody {
  constructor(card) {
    const {
      _runner, _scfg, cmdText, engineModel, engineModelName, engineRunner,
      isCmdCell, isVllmCell, vllmAlias, vllmFmt, vllmModel, vllmName,
    } = card.make;
    const { _runnerRow, deviceChip, isCpuCell, memBadge } = card.place;
    const { cellId, named, s } = card;
    const { chips, crashChip, diskNewerChip, libraryChip, parsed, schedChip, staleModelChip, staleSrcChip, trainedChip } = card.chips;
    const { detailAttrs } = card.label;
    const { isBroken, isConfiguredCell, isDeleting, isError, isNewReserved, isReserved, isStopped, isStopping, running, statusRow } = card.life;
    // The model as the engine names it, verbatim — "google/gemma-4-e4b", not a
    // file name parsed out of it; what it is from the engine's report.
    const engineBlock = engineRunner ? `
    <div class="node-model-block" role="button" tabindex="0" data-t="cell-engine-model" data-t-id="${escapeHtml(cellId)}"
         ${detailAttrs} title="${escapeHtml(t("topologyLlamaDetailOpen") || "Show details")}">
      <div class="node-model-ident">
        <strong class="node-model-name" title="${escapeHtml(engineModelName)}"><span>${escapeHtml(engineModelName)}</span></strong>
      </div>
      ${statusRow || `<div class="node-model-row2"><span class="model-chips">${CellChips.jobs(_runner, s.cellMeta, _scfg) || CellChips.engineJobs(engineModel)}${CellChips.runnerChip(_runner)}${memBadge}${engineModel?.params ? mbadge("size", `${CaravanIcon.html("size")} ${escapeHtml(engineModel.params)}`) : ""}${engineModel?.quant ? mbadge("quant", `${CaravanIcon.html("quant")} ${escapeHtml(engineModel.quant)}`) : ""}${running && engineModel?.contextLength ? mbadge("ctx", `${CaravanIcon.html("context-window")} ${escapeHtml(formatCtxTokens(Number(engineModel.contextLength)))}`) : ""}${schedChip}${staleSrcChip}${crashChip}</span></div>`}
    </div>` : "";
    const modelBlock = s.model ? `
    <div class="node-model-block" role="button" tabindex="0"
         ${detailAttrs} title="${escapeHtml(t("topologyLlamaDetailOpen") || "Show details")}">
      ${/* The NAME owns this line. It used to share row 1 with three chips and
               was left 38-72px wide: on a 31-card board 20 names wrapped to two
               ragged lines. The name is what the operator is scanning for; the
               chips describe it and belong beneath it. The trained-context number
               stays pinned right as a fixed anchor — one thing that can run, one
               thing that never moves. */""}
      <div class="node-model-ident">
        <strong class="node-model-name" title="${escapeHtml(s.modelPath || s.model)}"><span>${escapeHtml(parsed.label || s.model)}</span></strong>${trainedChip}
      </div>
      ${/* One ordered row, always the same sequence: what it DOES, what RUNS it,
               WHERE it computes, how MUCH it takes, then the file's own facts, and
               warnings last. Two cards of the same kind now read in the same
               order, which is what makes a board scannable at all. */""}
      ${statusRow || (CellChips.jobs(_runner, s.cellMeta, _scfg) || deviceChip || memBadge || chips || schedChip || diskNewerChip || staleModelChip || libraryChip || crashChip ? `<div class="node-model-row2"><span class="model-chips">${CellChips.jobs(_runner, s.cellMeta, _scfg)}${CellChips.runnerChip(_runner)}${deviceChip}${memBadge}${chips}${schedChip}${diskNewerChip}${staleModelChip}${libraryChip}${crashChip}</span></div>` : "")}
    </div>` : "";
    const emptyCellBlock = isReserved ? `
    <div class="node-model-block node-model-block-empty">
      <div class="node-model-ident">
        ${topologyModelIcon()}
        <strong class="node-model-name"><span>${escapeHtml(cellId)}</span></strong>
        <span class="node-reserved-tag">${escapeHtml(t("topologyReservedCellLabel"))}</span>${schedChip}
      </div>
      ${statusRow}
    </div>` : "";
    const commandBlock = isCmdCell ? `
    <div class="node-model-block" role="button" tabindex="0"
         ${detailAttrs} title="${escapeHtml(t("topologyLlamaDetailOpen") || "Show details")}">
      ${/* A typed command is the longest text on the board and was the most
               squeezed of all; here it gets the whole line, and the rest of it
               runs past on hover. */""}
      <div class="node-model-ident">
        <strong class="node-model-name" title="${escapeHtml(cmdText)}"><span>${escapeHtml(cmdText || t("commandCellFallback"))}</span></strong>
      </div>
      ${statusRow || `<div class="node-model-row2"><span class="model-chips">${CellChips.jobs("custom", s.cellMeta, _scfg)}${CellChips.runnerChip("custom")}${deviceChip}${memBadge}${_scfg.HEALTH_PATH ? mbadge("cmd", `${CaravanIcon.html("health")} ${escapeHtml(_scfg.HEALTH_PATH)}`) : ""}${schedChip}${staleSrcChip}${crashChip}</span></div>`}
    </div>` : "";
    const vllmBlock = (isVllmCell && !s.model) ? `
    <div class="node-model-block" role="button" tabindex="0"
         ${detailAttrs} title="${escapeHtml(t("topologyLlamaDetailOpen") || "Show details")}">
      <div class="node-model-ident">
        <strong class="node-model-name" title="${escapeHtml(vllmModel || vllmName)}${vllmAlias ? escapeHtml(` · served as ${vllmAlias}`) : ""}"><span>${escapeHtml(vllmName)}</span></strong>
      </div>
      ${statusRow || `<div class="node-model-row2"><span class="model-chips">${CellChips.jobs(BoardEngines.VLLM, s.cellMeta, _scfg)}${CellChips.runnerChip(BoardEngines.VLLM)}${deviceChip}${memBadge}${vllmFmt ? mbadge("quant", `${CaravanIcon.html("quant")} ${escapeHtml(vllmFmt)}`) : ""}${s.vllmStats ? mbadge("cmd", `${CaravanIcon.html("active")} ${s.vllmStats.requestsRunning}${s.vllmStats.requestsWaiting ? ` ${CaravanIcon.html("queue")}` + s.vllmStats.requestsWaiting : ""}`, "running / queued requests") : ""}${s.vllmStats && s.vllmStats.genTps != null ? mbadge("bench", `${formatTps(s.vllmStats.genTps)} t/s`) : ""}${mbadge("cmd", `${CaravanIcon.html("health")} /v1/models`)}${_scfg.MAX_MODEL_LEN ? mbadge("ctx", `${CaravanIcon.html("context-window")} ${escapeHtml(formatCtxTokens(Number(_scfg.MAX_MODEL_LEN)))}`) : ""}${schedChip}${staleSrcChip}${crashChip}</span></div>`}
    </div>` : "";
    // A cell of a runner whose package keeps a table of models (CellName: whisper's size, Moonshine's language, NLLB's checkpoint, the voice
    // clone's engine): the row its field names, titled by the table's name and the word; its health check is the one its registry row
    // names, none where it names none (issue #440: one block a runner, by its id, each saying /health of its own).
    const tableBlock = (named.table && !s.model) ? `
    <div class="node-model-block" role="button" tabindex="0"
         ${detailAttrs} title="${escapeHtml(t("topologyLlamaDetailOpen") || "Show details")}">
      <div class="node-model-ident">
        <strong class="node-model-name" title="${escapeHtml(`${named.table.name} ${named.tableWord}`)}"><span>${escapeHtml(named.tableName)}</span></strong>
      </div>
      ${statusRow || `<div class="node-model-row2"><span class="model-chips">${CellChips.jobs(_runner, s.cellMeta, _scfg)}${CellChips.runnerChip(_runner)}${deviceChip}${memBadge}${_runnerRow.health ? mbadge("cmd", `${CaravanIcon.html("health")} ${escapeHtml(_runnerRow.health)}`) : ""}${schedChip}${staleSrcChip}${crashChip}</span></div>`}
    </div>` : "";
    const bodyBlock = engineBlock || modelBlock || vllmBlock || tableBlock || commandBlock || emptyCellBlock;
    // No model/command block to host the status (e.g. a bare stopped server) —
    // fall back to the old below-the-body progress panel.
    const progressPanel = (!bodyBlock && statusRow)
      ? `<div class="topology-runtime-panel node-progress-panel">${statusRow}</div>`
      : "";
    const cardCls = [
      isStopping ? "stopping" : (isDeleting ? "deleting" : (running ? "running" : ((isError || isBroken) ? "error" : (isStopped ? (isConfiguredCell ? "configured-cell" : "stopped") : "loading")))),
      isReserved ? "reserved-cell" : "",
      isNewReserved ? "reserved-new" : "",
      isCpuCell ? "cpu-cell" : "",
      engineRunner ? `engine-cell engine-${CellRow.launcher(engineRunner.id)}` : "",
    ].filter(Boolean).join(" ");
    Object.assign(this, { bodyBlock, cardCls, progressPanel });
  }
}
