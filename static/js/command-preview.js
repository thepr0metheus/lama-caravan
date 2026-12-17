// Controller command preview with a token diff for llama.cpp cells.
import { readConfigForm } from "./form.js";
import { BuildLineSources } from "./build-values.js";
import { CellConfig } from "./cell-config.js";
import { t } from "./i18n.js";
import { drawScriptPreview, effectiveRunnerId, runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { formBuild, formMachine } from "./remote-cells.js";
import { state } from "./state.js";
import { $, api, escapeHtml } from "./utils.js";

/** The models directory a config's files are read from — the rule of cell-config.js, named for the preview's reader. */
export function effectiveModelsDir(config = {}) {
  return CellConfig.modelsDir(config);
}

export function splitCommand(command) {
  return String(command || "").trim().split(/\s+/).filter(Boolean);
}

export function formatCmdline(command) {
  const tokens = splitCommand(command);
  const lines = [];
  let i = 0;
  while (i < tokens.length) {
    const tok = tokens[i];
    if (tok.startsWith("--") && i + 1 < tokens.length && !tokens[i + 1].startsWith("-")) {
      lines.push(tok + " " + tokens[i + 1]);
      i += 2;
    } else {
      lines.push(tok);
      i += 1;
    }
  }
  return lines.join("\n");
}

export function lcsPreviewIndexes(currentTokens, previewTokens) {
  const dp = Array.from({ length: currentTokens.length + 1 }, () => Array(previewTokens.length + 1).fill(0));
  for (let i = currentTokens.length - 1; i >= 0; i -= 1) {
    for (let j = previewTokens.length - 1; j >= 0; j -= 1) {
      dp[i][j] = currentTokens[i] === previewTokens[j]
        ? dp[i + 1][j + 1] + 1
        : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const unchanged = new Set();
  let i = 0;
  let j = 0;
  while (i < currentTokens.length && j < previewTokens.length) {
    if (currentTokens[i] === previewTokens[j]) {
      unchanged.add(j);
      i += 1;
      j += 1;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      i += 1;
    } else {
      j += 1;
    }
  }
  return unchanged;
}

// Debounce + stale-response guard, per form prefix. The preview is computed by
// the controller (single source of truth) so it always matches the real launch
// command; a short debounce avoids a request per keystroke.
export const _cmdPreviewTimers = {};
export const _cmdPreviewSeq = {};

// The "current command" a form's New-Command preview diffs against: the cell's
// OWN current command, set by setEditCurrentCommand() when the cell editor
// opens. A form that set none diffs against nothing, and every flag reads as
// added. (The classic page diffed against the controller's own running
// service; it went with the controller's own cells in step 6.9.)
export const _cmdBaselineTokens = {};

export function currentBaselineTokens(pfx) {
  return _cmdBaselineTokens[pfx] || [];
}

// The transport and the renderer stay independent: the renderer also takes fixture replies directly.
export async function controllerCommandOf(config, hostId, build = {}) {
  try {
    return await api("/api/llama-command-preview", {
      method: "POST",
      // `build`: the engine ID and the values of the build the form holds (remote-cells.js formBuild, #651 step 5) — a build on values
      // starts from its values on its engine ID, and its line is asked so.
      body: { config, runnerCommand: true, hostId, ...build },
    });
  } catch (error) {
    return error.data?.ok === false ? error.data : null;
  }
}

export function renderCommandPreview(pfx = "") {
  const runner = effectiveRunnerId(pfx);
  const llama = usesLlamaConfig(runner);
  const target = $(pfx + (llama ? "previewCmdline" : "cmdPreview"));
  if (!target || !state) return;

  const seq = (_cmdPreviewSeq[pfx] = (_cmdPreviewSeq[pfx] || 0) + 1);
  clearTimeout(_cmdPreviewTimers[pfx]);
  const hostId = formMachine(pfx);
  const config = readConfigForm(pfx);
  const field = runnerRegistry().find((row) => row.id === runner)?.modelField;
  const missing = field && !String(config[field] ?? "").trim() ? "commandPreviewModel" : "commandPreviewVersion";
  drawScriptPreview(pfx, []);
  if (!hostId) {
    drawCommandReply(pfx, target, llama, { ok: true, tokens: [] }, "commandPreviewMachine");
    return;
  }
  target.classList.add("cmd-loading");
  target.textContent = t("commandComputing");
  _cmdPreviewTimers[pfx] = setTimeout(async () => {
    const reply = await controllerCommandOf(config, hostId, formBuild(pfx));
    if (seq !== _cmdPreviewSeq[pfx]) return;
    drawCommandReply(pfx, target, llama, reply, missing);
  }, 160);
}

// The pane draws data only. The script pane needs the same tokens, without parsing the display text.
export function drawCommandReply(pfx, target, llama, reply, missing) {
  target.classList.remove("cmd-loading");
  const tokens = reply?.tokens;
  if (reply?.ok !== true || !Array.isArray(tokens) || !tokens.length) {
    target.dataset.ready = "";
    // A refusal in the words every block of the line says it by (the review's finding on !1149: its key in the reader's language).
    if (reply?.ok === false) target.textContent = BuildLineSources.refusalWords(reply);
    else target.textContent = t(Array.isArray(tokens) ? missing : "commandPreviewUnavailable");
    return;
  }
  if (llama) {
    renderPreviewTokens(pfx, target, tokens, Array.isArray(reply.owners) ? reply.owners : []);
  } else {
    target.dataset.ready = "1";
    target.textContent = reply.command;
    drawScriptPreview(pfx, tokens);
  }
}

export function renderPreviewTokens(pfx, target, previewTokens, owners = []) {
  target.classList.remove("cmd-loading");
  const currentTokens = currentBaselineTokens(pfx);
  if (!previewTokens.length) {
    target.textContent = t("noPreviewCommand");
    target.dataset.ready = "";
    return;
  }
  target.dataset.ready = "1";
  const unchanged = lcsPreviewIndexes(currentTokens, previewTokens);
  const previewChanged = previewTokens.some((_, index) => !unchanged.has(index));
  const removedTokens = currentTokens.filter((token) => !previewTokens.includes(token));
  const hasChanges = previewChanged || removedTokens.length > 0;

  // Show removed (struck-through) flags whenever there's a real baseline to diff
  // against — the cell's own current command; "new"/add modes have an empty
  // baseline, so nothing is flagged removed anyway.
  const showRemoved = true;
  const removedHtml = (showRemoved && hasChanges && currentTokens.length && removedTokens.length)
    ? `\n<span class="cmd-removed-row"><span class="cmd-removed-label">${t("removedFlags")}:</span> ${
        removedTokens.map((tk) => `<span class="cmd-token cmd-removed">${escapeHtml(tk)}</span>`).join(" ")
      }</span>`
    : "";

  // Each token carries the config field that produced it (measured server-side),
  // so hovering a flag can light up the tab and input it came from.
  const ownerAttr = (index) => {
    const field = owners[index];
    return field ? ` data-cmd-field="${escapeHtml(String(field))}"` : "";
  };

  // Group --flag value pairs into single visual blocks.
  const cmdParts = [];
  let ti = 0;
  while (ti < previewTokens.length) {
    const tok = previewTokens[ti];
    const hasValue = tok.startsWith("--") && ti + 1 < previewTokens.length && !previewTokens[ti + 1].startsWith("-");
    if (hasValue) {
      const val = previewTokens[ti + 1];
      const changed = !unchanged.has(ti) || !unchanged.has(ti + 1);
      const cls = changed ? "cmd-token changed" : "cmd-token";
      cmdParts.push(`<span class="${cls}"${ownerAttr(ti)}>${escapeHtml(tok)} <span class="cmd-value">${escapeHtml(val)}</span></span>`);
      ti += 2;
    } else {
      const changed = !unchanged.has(ti);
      const cls = changed ? "cmd-token changed" : "cmd-token";
      cmdParts.push(`<span class="${cls}"${ownerAttr(ti)}>${escapeHtml(tok)}</span>`);
      ti += 1;
    }
  }
  target.innerHTML = cmdParts.join("\n") + (hasChanges ? removedHtml : `\n<span class="cmd-note">${t("noCommandChanges")}</span>`);
}

