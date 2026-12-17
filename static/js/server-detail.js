import { MachineSize } from "./machine-size.js";
import { CaravanIcon } from "./caravan-icons.js";
import { BoardEngines } from "./board-engines.js";
import { CELL_LINES, CellLines } from "./build-values.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { CellMake } from "./cell-make.js";
import { CellMemory } from "./cell-memory.js";
import { EngineMark } from "./engine-mark.js";
import { EngineWords } from "./engine-words.js";
import { mbadge } from "./form.js";
import { lang, t } from "./i18n.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { MACHINE_BUILD } from "./machine-build.js";
import { cellRunnerId } from "./model-jobs.js";
import { parseModelName } from "./model-meta.js";
import { formatCtxTokens, formatTps } from "./polling.js";
import { topology } from "./state.js";
import { topologyLlamaActivity, topologyStatusPill } from "./topology-activity.js";
import { escapeHtml } from "./utils.js";

// What a start's port is called before the scout leases one (rust/crates/admin/src/config/args.rs LlamaArgs::LEASED_PORT): a cell
// holds a port only while it runs, so the command its details preview carries the placeholder the scout fills, never a number.
const LEASED_PORT = "{{PORT}}";

/** The details of a cell as text for the machine's page: its status, its model, its numbers and its command; and the way to open them. */
export class ServerDetail {
  // Drill-in detail modal for a node server (full info that the compact card omits), of cell `cellId` — found by its id alone,
  // which is unique across the fleet: a cell holds a port only while it runs. It names no address of the cell for the same reason:
  // the address with the port of a run is no address of the cell, and its requests come to it through its machine's model.
  static html(cellId) {
    const id = String(cellId || "");
    const node = id ? (topology?.nodes || []).find((n) => (n.servers || []).some((x) => String(x.cellId || "") === id)) : null;
    const s = node ? (node.servers || []).find((x) => String(x.cellId || "") === id) : null;
    if (!s) return "";
    const phase = s.phase || (s.status && s.status.phase) || "stopped";
    const running = phase === "running";
    const parsed = parseModelName(s.model) || {};
    const activity = running ? (topologyLlamaActivity(id) || {}) : {};
    const hasMtp = CellMake.drafts(s);
    const _scfg = s.slotConfig || {};
    // ONE lookup, from the registry the backend derives from the runner classes.
    // This modal used to enumerate five runners by hand and draw everything else
    // as llama-server: a translate cell showed `llama-server --model … --ctx-size
    // 100000 --spec-type draft-mtp`, a command it has never run, plus a 🪟 100k
    // window for a translator that has no context window. Confidently wrong, and
    // nothing about it looked broken.
    const _runnerId = cellRunnerId(_scfg);
    const _runnerRow = runnerRegistry().find((r) => r.id === _runnerId) || null;
    const isCmd = _runnerId === "custom";
    const isLlama = usesLlamaConfig(_runnerId);
    // CTX_SIZE is inherited by every cell config, including the ones that will
    // never read it. Only a runner that says its work is measured in tokens gets
    // the chip; an unknown runner says nothing, so it gets none.
    const _hasCtx = !!(_runnerRow ? _runnerRow.tokenContext : isLlama);
    // The controller's window (`ctxMax`), as on the card: never the window field, which a build on values keeps only for the way back.
    const nsdCtxChip = _hasCtx && s.ctxMax
      ? mbadge("ctx", `${CaravanIcon.html("context-window")} ${escapeHtml(formatCtxTokens(s.ctxMax))}`, t("topologyCtxUsageTip") || "Context window") : "";
    // The cards and what the cell holds on each, read as its card reads them (cell-memory.js).
    const gpuLines = CellMemory.cards(s).map(({ i, mib }) => `GPU${i}${mib ? ` · ${(mib / 1024).toFixed(1)} ${MachineSize.pageUnit}` : ""}`).join(", ");

    // GPU badges for the status row
    const nodeGpusList = node.gpus || [];
    const statusGpuBadges = CellMemory.cards(s).map(({ i, mib }) => {
      const usedGb = mib ? (mib / 1024).toFixed(1) : null;
      const gpuMeta = nodeGpusList.find((g) => g.index === i);
      const totalMib = gpuMeta ? Number(gpuMeta.memoryTotalMiB || 0) : 0;
      const totalGb = totalMib > 0 ? Math.round(totalMib / 1024) : null;
      const memLabel = usedGb ? (totalGb ? `${usedGb}/${totalGb}${MachineSize.suffix}` : `${usedGb}${MachineSize.suffix}`) : "";
      return `<span class="node-gpu-badge">GPU${escapeHtml(String(i))}${memLabel ? " " + escapeHtml(memLabel) : ""}</span>`;
    }).join(" ");

    const row = (k, v) => v ? `<div class="nsd-row"><span class="nsd-k">${escapeHtml(k)}</span><span class="nsd-v">${v}</span></div>` : "";

    const cmdSection = (lines) => {
      const cmdText = lines.join("\n");
      const pre = lines.map((l) => `<span class="cmd-token">${escapeHtml(l)}</span>`).join("\n");
      return `<div class="nsd-cfg-section"><div class="nsd-cfg-head">COMMAND <button class="nsd-copy-btn" type="button" data-cell-command-copy="${escapeHtml(cmdText)}" title="${escapeHtml(t("copyCommand"))}">${CaravanIcon.html("copy")}</button></div><pre class="command-preview nsd-cmd-pre">${pre}</pre></div>`;
    };

    // The command block: the line the controller says, never a mirror of the builder rewritten in JS. There were four such mirrors here,
    // one per runner someone had remembered to add, and the two nobody added fell through to the llama branch and were drawn as llama
    // cells; the last one, llama.cpp's, left with #651.
    const cmdBlockHtml = (() => {
      const cfg = s.slotConfig || {};
      if (!isLlama) {
        // The backend answers this for BOTH kinds of host: a controller cell from
        // its start.sh, a client cell from the same builder that hands the scout
        // its line. A custom cell's COMMAND is the last fallback — it IS the
        // config, so it is a fact and not a re-render.
        const saved = String(s.savedCommand || (isCmd ? cfg.COMMAND : "") || "")
          .trim().replace(/^\s*exec\s+/, "");
        if (!saved) {
          // Never applied, and nothing to read. Said plainly rather than guessed —
          // but only when it is TRUE: this line once appeared on client cells that
          // had been serving for hours, because it was asked for a start.sh that
          // only a controller host ever has.
          return `<div class="nsd-cfg-section"><div class="nsd-cfg-head">COMMAND</div>`
               + `<pre class="command-preview nsd-cmd-pre muted">${escapeHtml(t("cmdNotSavedYet"))}</pre></div>`;
        }
        // The port is the run's: the scout leases it at the start and fills the placeholder (LEASED_PORT) — no number is the cell's.
        const lines = [`export PORT=${LEASED_PORT}`];
        if (isCmd) {
          String(cfg.ENV || "").split(/[\n,]/).forEach((raw) => {
            const it = raw.trim(); if (!it || it.startsWith("#") || !it.includes("=")) return;
            const i = it.indexOf("="); const k = it.slice(0, i).trim();
            if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(k)) return;
            lines.push(`export ${k}="${it.slice(i + 1).trim()}"`);
          });
          if (cfg.WORKDIR) lines.push(`cd ${cfg.WORKDIR}`);
        }
        lines.push(`exec ${saved}`);
        return cmdSection(lines);
      }
      if (!Object.keys(cfg).length) return "";
      // A build of the llama.cpp family starts from the commands of its aliases (#651): its line is the controller's, the one the Settings
      // tab names «Новая команда (на машине)», asked while the operator keeps this block open (build-values.js CellLines). The page builds
      // none of its own: the copy of the builder that stood here drew, after #651 step 1, a line no start runs.
      return CELL_LINES.html(id, CellLines.build(cfg, node.id, s.engineId, s.slotValues), CELL_DETAILS.command === id);
    })();

    return `<div class="nsd-body" data-cell-command="${escapeHtml(id)}">
          ${row("Status", `${topologyStatusPill(running ? "running" : (phase === "error" ? "failed" : phase))} ${statusGpuBadges || (running ? `<span class="node-gpu-badge node-cpu-badge" title="${escapeHtml(t("topologyCpuCellsHint"))}">CPU</span>` : "")}`)}
          ${isCmd
              ? row("Command", `<code class="nsd-cmd-inline">${escapeHtml(String(_scfg.COMMAND || "").replace(/^\s*exec\s+/, "") || "—")}</code>`)
              : _runnerRow && _runnerRow.modelField && !isLlama
              // Each runner keeps its model in its OWN field; reading MODEL_FILE
              // for all of them is what once labelled an NLLB cell "gemma".
              ? row("Model", `<code class="nsd-cmd-inline">${escapeHtml(String(_scfg[_runnerRow.modelField] || "") || "—")}</code>`)
              : row("Model", escapeHtml(parsed.label || s.model || ""))}
          ${(!isLlama && !isCmd && _runnerRow)
              ? row("Runner", `${mbadge("cmd", `${EngineMark.from(_runnerRow).html()} ${escapeHtml(EngineWords.label(_runnerRow, lang, t))}`)}${_runnerRow.health ? mbadge("cmd", `${CaravanIcon.html("health")} ${_runnerRow.health}`) : ""}`)
              : ""}
          ${BoardEngines.isPrism(_runnerId) && node.prismRuntime?.installed
              ? row("PrismML", `<code>${escapeHtml(node.prismRuntime.release || "")} · ${escapeHtml(node.prismRuntime.binary || "")}</code>`)
              : ""}
          ${isCmd
              ? (row("Health", _scfg.HEALTH_PATH ? `<code>${escapeHtml(_scfg.HEALTH_PATH)}</code>` : "") + row("Workdir", _scfg.WORKDIR ? `<code>${escapeHtml(_scfg.WORKDIR)}</code>` : ""))
              : (() => { const chips = [parsed.quant ? mbadge("quant", `${CaravanIcon.html("quant")} ${escapeHtml(parsed.quant)}`) : "", parsed.size ? mbadge("size", `${CaravanIcon.html("size")} ${escapeHtml(parsed.size)}`) : "", parsed.variant ? mbadge("it", `${CaravanIcon.html("instruct")} ${escapeHtml(parsed.variant)}`) : "", s.mmproj ? mbadge("mmproj", `${CaravanIcon.html("projector")} mmproj`) : "", (hasMtp && _hasCtx) ? mbadge("mtp", `${CaravanIcon.html("mtp")} mtp`) : "", nsdCtxChip].filter(Boolean).join(""); return chips ? `<div class="nsd-row"><span class="nsd-k"></span><span class="nsd-v"><span class="model-chips">${chips}</span></span></div>` : ""; })()}
          ${row("GPU", gpuLines ? escapeHtml(gpuLines) : (running ? "CPU" : ""))}
          ${row(t("topologyTokenSpeedHead"), (s.promptTps != null || s.genTps != null) ? `${formatTps(s.promptTps || 0)} / ${formatTps(s.genTps || 0)} t/s (${t("topologyPromptGen")})` : "")}
          ${row("Context", s.ctxMax ? `${s.ctxUsed != null ? escapeHtml(formatCtxTokens(s.ctxUsed)) : "—"} / ${escapeHtml(formatCtxTokens(s.ctxMax))} ${escapeHtml(t("topologyLlamaContextWindow").toLowerCase())}` : "")}
          ${row("Activity", [activity.label, activity.summary].filter(Boolean).map(escapeHtml).join(" · "))}
          ${s.isSlot ? row("Service", escapeHtml([s.service, s.pid ? `PID ${s.pid}` : ""].filter(Boolean).join(" · "))) : ""}
          ${phase === "error" && s.lastError ? row("Error", `<code>${escapeHtml(s.lastError)}</code>`) : ""}
          ${cmdBlockHtml}
          <div class="nsd-cfg-section nsd-note-section">
            <div class="nsd-cfg-head">${escapeHtml(t("cellNoteHead"))}</div>
            <textarea class="nsd-note-input" maxlength="280" rows="2"
              placeholder="${escapeHtml(t("cellNotePlaceholder"))}">${escapeHtml((topology?.cellNotes || {})[id] || "")}</textarea>
            <button class="nsd-note-save" data-cell-note-save type="button">${escapeHtml(t("cellNoteSave"))}</button>
          </div>
          ${(() => {
              const model = (topology?.cellModelNotes || {})[id];
              return model ? `<div class="nsd-cfg-section nsd-model-note" data-t="cell-model-note-full">
            <div class="nsd-cfg-head" title="${escapeHtml(t("cellModelNoteTip"))}">${CaravanIcon.html("book")} ${escapeHtml(t("cellModelNoteHead"))}</div>
            <div class="nsd-model-note-text">${escapeHtml(model)}</div>
          </div>` : "";
            })()}
        </div>`;
  }

  // Existing details entry points select the same workspace as a rack or legend click.
  static open(cellId) {
    const id = String(cellId || "");
    const node = (topology?.nodes || []).find(n => (n.servers || []).some(s => String(s.cellId || "") === id));
    if (node) CELL_DETAILS.open(id, node.id, MACHINE_BUILD);
  }
}
