import { CaravanIcon } from "./caravan-icons.js";
import { CellError } from "./cell-error.js";
import { t } from "./i18n.js";
import { SwitchState } from "./launch-switch-state.js";
import { ModelCopy, ModelLoad } from "./model-copy.js";
import { _deletingSlots, _newReservedCells, _pendingCellActions, _stoppingCells, _stoppingHosts } from "./remote-cells.js";
import { escapeHtml } from "./utils.js";

/** Where the cell stands: its phase, what is being done to it (stop, delete, a pending start), the status line of its model block
 *  and the start words of its folded line. One reading for the card, the line and the window. */
export class CellLife {
  // Shared lifecycle breadcrumb bar used by real server cards and the ghost "no server" card.
  // lcIdx: 0=reserved, 1=stopped, 2=starting, 3=running; -1 = all future (ghost card)
  // lcActiveStep: key for CSS colour class on the active dot (stopped/error/loading/running)
  // The reserved step carried the cell's :port and moved the cell to another one while it was parked, until a cell held a port only
  // while it runs (2026-11-08, Papyrus caravan-scout-port-lease): no step is a port's button any more; the configured one is the cell's ⚙.
  static bar(lcIdx, lcActiveStep, uptimeTxt = "", cfgAttrs = "") {
    const steps = ["reserved", "configured", "starting", "running"];
    const stepLabels = { reserved: t("lcReserved"), configured: t("lcConfigured"), starting: t("lcStarting"), running: t("lcRunning") };
    return `<div class="node-server-lc">${
      steps.map((lbl, i) => {
        const nodeState = i < lcIdx ? "done" : i === lcIdx ? "active" : "future";
        const railCls   = i > 0 ? (i <= lcIdx ? "done" : "future") : "";
        const colorKey  = i === lcIdx ? lcActiveStep : (i < lcIdx ? "done" : "future");
        // Once the "configured" step is behind us, tint it green like the AUTOSTART
        // button: pulsing while the server is still coming up (lcIdx 2 = starting),
        // solid green once running (lcIdx ≥ 3).
        const cfgLive = (i === 1 && nodeState === "done")
          ? (lcIdx < 3 ? " lc-cfg-live lc-cfg-starting" : " lc-cfg-live")
          : "";
        const label = escapeHtml(stepLabels[lbl] || lbl)
          + (i === 2 && uptimeTxt ? `<span class="lc-uptime">${escapeHtml(uptimeTxt)}</span>` : "");
        const inner = `<span class="lc-dot"></span><span class="lc-lbl">${label}</span>`;
        const node = (i === 1 && cfgAttrs)
          ? `<button class="lc-node lc-cfg-btn ${nodeState} lc-${colorKey}${cfgLive}" type="button" ${cfgAttrs} title="${escapeHtml(t("nodeConfigure"))}">${inner}</button>`
          : `<span class="lc-node ${nodeState} lc-${colorKey}${cfgLive}">${inner}</span>`;
        return `${i > 0 ? `<span class="lc-rail ${railCls}"></span>` : ""}${node}`;
      }).join("")
    }</div>`;
  }

  constructor(card) {
    const { cellId, node, s } = card;
    const isStopping = _stoppingHosts.has(node.id);
    const isDeleting = _deletingSlots.has(cellId);
    const pendingCellAction = _pendingCellActions.get(cellId) || "";
    const isCellStopping = (s.isSlot && _stoppingCells.has(cellId)) || pendingCellAction === "stop";
    const isNewReserved = _newReservedCells.has(cellId);
    // If a start was just submitted for this cell and it still shows "stopped", treat it as "starting" so the user can't accidentally
    // click Start again. The cell's own pending action says it (cellServiceAction): the machine-wide record of a pending remote start
    // went (2026-11-08) — it kept every stopped cell of its machine reading "starting", and nothing registers one any more.
    const hasPendingStart = pendingCellAction === "start";
    const rawPhase = isStopping ? "stopping" : (s.phase || (s.status && s.status.phase) || "stopped");
    const phase = (rawPhase === "stopped" && hasPendingStart) ? "starting" : rawPhase;
    const running = phase === "running";
    const isReserved = phase === "reserved";
    const isError = phase === "error";
    // Broken = the wrapper process is up and its health path answers WITH AN
    // ERROR (engine never initialised). Deliberately not lumped into isError:
    // error behaves like stopped (Start available), while a broken cell is a
    // running process — Stop must work and Start must not.
    const isBroken = phase === "broken";
    const isStopped = phase === "stopped" || isReserved || isError;  // error behaves like stopped for controls
    // What the scout's watchdog owes this cell (issue #162): a start on its way, or one it is making. It is the cell's own scout that
    // knows this, and it changes which press is true: the cell is not waiting for the operator, and ⏹ is the press that takes the
    // attempts away — the owner's «остановить повторные попытки тем же Стопом».
    const retryWait = SwitchState.retryOf(s);
    const isDownloading = phase === "downloading";
    const isWarming = phase === "warming";  // process up, model still loading into VRAM
    // Transient status (stopping / downloading / warming / starting) renders as a
    // compact line INSIDE the model block, replacing the chips row — the card
    // keeps its height instead of growing extra rows at the bottom.
    const _msl = (cls, inner) => `<div class="node-model-row2 model-status-line${cls ? " " + cls : ""}">${inner}</div>`;
    const _mslSpin = (stop) => `<span class="topology-spinner${stop ? " stopping-spinner" : ""}" aria-hidden="true"></span>`;
    // While a scout's watchdog brings a crashing cell back the card mostly shows
    // "loading …" — this ⚠ carries what the PREVIOUS attempt died of (hover for
    // its last lines).
    const _prevErrChip = (srv) => {
      const err = srv.status?.lastError;
      if (!err) return "";
      // What the attempt died of, in the same words the card's error block says a failure: the controller sends the log's lines here too, and
      // the cause they name outranks any one sentence kept aside for a kind of failure (issue #161 — «re-download it» for an architecture).
      const { friendly: said, hidden } = CellError.classify(err.detail, err.tail, srv.slotConfig);
      // Issue #162: a cell the watchdog brings back shows this ⚠ for every attempt — alone it read as the same failure once, so the line
      // carries which attempt this is. The scout says it; a page counting deaths of its own would disagree.
      const owed = SwitchState.retryOf(srv);
      const tip = `${t("cellPrevAttempt")} ${said}\n\n${hidden ? "" : err.tail || err.detail || ""}`.trim();
      return `<span class="msl-prev-err" title="${escapeHtml(tip)}">${CaravanIcon.html("warn")}${owed ? ` ${escapeHtml(t("launchRetryTry", { n: String(owed.try) }))}` : ""}</span>`;
    };
    // The bar of a cell on its way: at the share of its load while its scout measures one, looping while it does not.
    const _loadBar = (srv) => {
      const load = ModelLoad.now(srv);
      return load?.pct != null ? `<span class="msl-bar"><span style="width:${load.pct}%"></span></span>`
        : `<span class="msl-bar indeterminate"><span></span></span>`;
    };
    let statusRow = "";
    // The same status for the folded line (start-strip.js): the copy's own figures, or the words of the card's line while the cell
    // loads or warms up. The line carries the model's name already, so the strip leaves it out.
    let startCopy = null;
    let startLabel = "";
    let startInner = "";
    if (isDeleting) {
      statusRow = _msl("msl-stop", `${_mslSpin(true)}<span class="msl-bar indeterminate msl-bar-stop"><span></span></span><span class="msl-text">${escapeHtml(t("removingSlotLabel"))}</span>`);
    } else if (isStopping || isCellStopping) {
      statusRow = _msl("msl-stop", `${_mslSpin(true)}<span class="msl-bar indeterminate msl-bar-stop"><span></span></span><span class="msl-text">${escapeHtml(t("stoppingLabel"))}</span>`);
    } else if (isDownloading) {
      // The whole model's copy, in the pages' own gigabytes (model-copy.js): not the one file the scout is on, in decimal ones.
      const copy = ModelCopy.now(s);
      const dlLine = ModelCopy.line(copy, s.downloadingFile || t("topologyRemoteDownloading"));
      statusRow = _msl("", `<span class="msl-bar"><span style="width:${copy.pct ?? 0}%"></span></span><span class="msl-text" data-live-dl>${escapeHtml(dlLine)}</span>`);
      startCopy = copy;
      startLabel = s.downloadingFile || t("topologyRemoteDownloading");
    } else if (isWarming) {
      // "into VRAM" is a lie on a CPU cell — it loads into RAM: the words are ModelLoad.label's, read off the cell's config. While
      // its scout measures the reading (2.43), the line says how far, how fast and how long (ModelLoad), over a bar at the share;
      // the live patch moves both (topology-render.js).
      startInner = `${_mslSpin(false)}${_loadBar(s)}<span class="msl-text" data-live-load>${escapeHtml(ModelLoad.words(s, "warming"))}</span>${_prevErrChip(s)}`;
      statusRow = _msl("", startInner);
    } else if (retryWait && isError) {
      // Issue #162: the gap between a death and the restart the scout scheduled read as a dead end with «Запустить сервер» on it, while the
      // next load of the same model was ten seconds off. It is a start that has not begun: the line says so, and which one it will be.
      const words = SwitchState.retryWords(retryWait);
      statusRow = _msl("", `${_mslSpin(false)}<span class="msl-text">${escapeHtml(words)}</span>${_prevErrChip(s)}`);
      startLabel = words;
    } else if (isBroken) {
      // The diagnosis is the cell's own health body, a string.
      const bErr = CellError.lines(s.status?.error);
      statusRow = _msl("msl-err", `<span class="msl-err-icon" aria-hidden="true">${CaravanIcon.html("failure")}</span>`
        + `<span class="msl-text" data-t="cell-broken-error" data-t-id="${escapeHtml(cellId)}"`
        + ` title="${escapeHtml(bErr)}">${escapeHtml(t("failed"))}: ${escapeHtml(bErr.slice(0, 140))}${bErr.length > 140 ? "…" : ""}</span>`);
    } else if (!running && !isStopped) {
      // progressNote (from the lines the cell wrote while starting, carried by
      // its scout) says WHERE a long start currently is — vLLM downloads/compiles
      // for minutes and a bare spinner reads as a hang. Log-derived, so shown
      // as-is (same policy as error details).
      // A process that already reads its model (Strata's engine before its port listens) says how far, as a warming one does.
      startInner = `${_mslSpin(false)}${_loadBar(s)}<span class="msl-text" data-live-load>${escapeHtml(ModelLoad.words(s, phase))}</span>${_prevErrChip(s)}`;
      statusRow = _msl("", startInner);
    }
    const healthCls = running ? "running" : (isBroken ? "error" : (isStopped ? "" : "loading"));
    const isConfiguredCell = phase === "stopped" && !isReserved && !isError;
    // Lifecycle breadcrumb — reserved(0) → configured(1) → starting(2) → running(3)
    const lcIdx = (running || isStopping || isBroken) ? 3 : (isReserved ? 0 : (isStopped || isError ? 1 : 2));
    const lcActiveStep = isStopping ? "stopping" : ((isError || isBroken) ? "error" : (running ? "running" : (isReserved ? "reserved" : (phase === "stopped" ? "configured" : "loading"))));
    // Every cell is a scout's machine's (the controller's own went in step
    // 6.9): one card, the same for every machine. Its config lives with the
    // cell's slot, so the ▶ button opens the cell form on its machine.
    const cellHostId = node.id;
    // The card's own controls count a live cell's stop too, not only a slot's.
    const isCtlStopping = _stoppingCells.has(cellId) || pendingCellAction === "stop";
    const isCellBusy = isCtlStopping || !!pendingCellAction;
    Object.assign(this, {
      cellHostId, hasPendingStart, healthCls, isBroken, isCellBusy, isConfiguredCell,
      isCtlStopping, isDeleting, isDownloading, isError, isNewReserved, isReserved,
      isStopped, isStopping, isWarming, lcActiveStep, lcIdx, pendingCellAction,
      phase, retryWait, running, startCopy, startInner, startLabel,
      statusRow,
    });
  }
}
