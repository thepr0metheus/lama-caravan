import { CARD_FOLD, CardFold } from "./card-fold.js";
import { CellContext, CellRow, FoldSlot } from "./card-rows.js";
import { CELL_CHAT, CellChat } from "./cell-chat.js";
import { CellChips } from "./cell-chips.js";
import { CELL_DETAILS } from "./cell-details-control.js";
import { CellDetails } from "./cell-details.js";
import { CellError } from "./cell-error.js";
import { CELL_LOG } from "./cell-log.js";
import { CellMemory } from "./cell-memory.js";
import { CellWay } from "./cell-name.js";
import { CellOutput } from "./cell-output.js";
import { CELL_SETTINGS } from "./cell-settings.js";
import { CellSpeed } from "./cell-speed.js";
import { modelsByPath } from "./form.js";
import { t } from "./i18n.js";
import { runnerRegistry, usesLlamaConfig } from "./llama-edit.js";
import { CellFit, MachineMap } from "./machine-head.js";
import { CardShare, runnerDeviceCaps, ServedModel } from "./memory.js";
import { ModelRating } from "./model-rating.js";
import { LaunchThreads } from "./placement.js";
import { formatTps } from "./polling.js";
import { RequestReasoning } from "./request-reasoning.js";
import { ServerDetail } from "./server-detail.js";
import { SplitMode } from "./split-mode.js";
import { StartStrip } from "./start-strip.js";
import { state, topology, ui } from "./state.js";
import { topologyRuntimePanelHtml, topologyServerGroup } from "./topology-activity.js";
import { escapeHtml } from "./utils.js";

/** The cell as the machine's page and the board's lane see it folded: how settled it is, its start words, the entry it leaves on the machine's
 *  page (`picks`), its line and its window. `html()` is the line with its window; the full card is the card's (server-card.js). */
export class ServerLine {
  constructor(card) {
    this.card = card;
    const { _isSpeechCell, _isTokenCell, _runner, _scfg, cellRunner, engineName, engineRunner, isCmdCell, jobIds } = card.make;
    const { _runnerRow, asked, isCpuCell, memory, plannedVramGb } = card.place;
    const { canPlay, canStop, code, lack, launchAttrs, playTitle, stopAttrs, stopTitle } = card.controls;
    const {
      cellHostId, hasPendingStart, isBroken, isCtlStopping, isDeleting, isDownloading,
      isError, isReserved, isStopping, isWarming, pendingCellAction, phase,
      running, startCopy, startInner, startLabel, statusRow,
    } = card.life;
    const { cellId, fold, node, picks, s } = card;
    const { crash } = card.chips;
    const { fullBase, fullName, heldRef, libraryRef, shownName } = card.label;
    // The start said in the folded line: the copy under the name, or the card's own words while the cell loads. A cell that is being
    // stopped, deleted or has failed says that its own way (the line's spinner, its red) and has no strip.
    // A start just asked for, or the scout's first "starting", already shows in the line: its switch is locked and spins. The strip is
    // for what the full card used to open for — the copy, the load, the warm-up. A cell being stopped, deleted or failed has no start
    // words to give: each of those has a status of its own above, and the branches are exclusive.
    const startingMotion = (hasPendingStart || phase === "starting") && !isDownloading && !isWarming;
    const startStrip = startingMotion ? ""
      : startCopy ? StartStrip.download(startCopy, startLabel, shownName) : StartStrip.status(startInner);
    // How settled the cell is, once — the fold and the machine's eye both ask.
    const settle = {
      phase,
      // The line can say how the start goes (the strip under it), so the full card need not open for it (card-fold.js).
      progress: !!startStrip,
      motion: isStopping || isCtlStopping || phase === "stopping" ? "stop"
        : startingMotion ? "start" : "",
      deleting: isDeleting,
      failed: isError || isBroken,
      transient: isDeleting || isStopping || isCtlStopping || !!pendingCellAction || !!statusRow,
      crashed: !!crash,
    };
    // The machine's page folds every cell whatever the board's density says: its cells are on the map and the bench, its list draws no
    // line (machine.css), and the panel opens each one's window — a cell in trouble's too, whose window says the trouble (its band, its
    // log, its overview's alerts) and whose panel says it on the page (MachinePick.panel: crashed). Until 1.3.653 a cell in
    // trouble stayed a full card there, with no window at all: a Strata cell the scout's watchdog brought back after a crash ran with
    // no way to its Talk tab (2026-10-26). On the board trouble still does not fold away.
    const foldMode = !fold ? "full" : picks ? "line" : CARD_FOLD.mode("cells", cellId, CardFold.cellFoldable(settle));
    // The machine's page shows every cell on its map or its bench and chooses one there (machine-head.js): what it draws and what its
    // panel acts with — the cell's name, its window, its start and stop, what it does, the repository its model comes from, what it
    // weighs and how its runner lays it — as this card has them, said once. The size is the one the card's memory badge expects (its runner's measured figure, else its
    // files); the way it is laid, its runner's (CellFit): a CPU cell in RAM, llama.cpp over its cards — by the cell window's own plan
    // when the library knows its model (its weights, its cache and its buffers), else by its files — vLLM by its share of each card
    // it takes (the form's rule, read off the stored config), Strata on its card's free room, any other runner on its one card; an
    // engine's cell where its engine puts it, which nobody here can say.
    // The window the cell is set to and the most its model was trained for: the line, the window's tile and the bench of the machine's
    // page say them alike (card-rows.js CellContext). The window is a request's as its running server says it (`ctxServed`, its /props
    // n_ctx), else the one its settings ask for — the controller's word while the server says none — and CellContext says which
    // (issue #134). Token cells only, as on the card — a speech cell's window is a length of audio.
    const ctxServed = Number(s.ctxServed) > 0 ? Number(s.ctxServed) : 0;
    const ctxSet = ctxServed || Number(s.ctxMax) || 0;
    const ctxTrained = Number(s.ctxTrained) || 0;
    const ctxFacts = _isTokenCell && !_isSpeechCell ? { set: ctxSet, max: ctxTrained, served: ctxServed > 0 } : null;
    if (picks) {
      // A card's unknown size stays unknown even when the same start reserves RAM.
      const target = isCpuCell ? memory.ram : memory.gpu;
      const expected = target.kind === "expected" ? target : null;
      // What a working cell holds is what a plan to move it must find room for, where no plan of its own says more: gigaam read "place
      // not known" on the rack with 0.6 GB measured on its card (2026-11-01).
      const held = memory.gpu?.kind === "held" ? memory.gpu : memory.ram?.kind === "held" ? memory.ram : null;
      const how = CellWay.how({ runner: _runner, engine: !!engineRunner, cpu: isCpuCell, row: _runnerRow });
      // An engine that takes a share of each card (CardShare): what a start with these fields asks of its cards. A checkpoint is a folder: the
      // parked cell's file size (s.modelSizeBytes) knows only a file, the library's row knows the folder.
      const checkpoint = how === "asks"
        ? ServedModel.resolve(_runnerRow, _scfg[_runnerRow.modelField], () => ServedModel.at(_scfg.MODEL_FILE)) : null;
      const shareWeightsGb = (Number(s.modelSizeBytes) || 0) / 2 ** 30 || Number(checkpoint?.sizeGb) || 0;
      const shareAt = (config) => CardShare.from(_runnerRow, config, node.gpus || [], shareWeightsGb, checkpoint || {}, s.engineId || "");
      const cardShare = how === "asks" ? shareAt(_scfg) : null;
      picks.set(cellId, {
        host: cellHostId,
        key: cellId, name: isReserved ? t("topologyReservedCellLabel") : shownName, window: foldMode !== "full",
        // The model's storage signature, computed once above (issue #16): every display label of the machine's page reads it, so the bars, the
        // rows, the window and the rail head cannot name one model two ways. `name` stays the short board name (the identifier).
        fullName, fullBase,
        requests: RequestReasoning.requestsHtml(CellOutput.of(cellId)?.id, ui.latestSystemMonitor?.latest?.agentProxies?.agents, new CellSpeed(s, running).working),
        group: MachineMap.groupOf(MachineMap.phase(s)), stop: canStop ? stopAttrs : "", stopTitle,
        launch: canPlay ? launchAttrs : "", playTitle, reason: isError ? CellError.blockTitle(s) : "", lack, code,
        // A stop or a start asked of it and not yet said by the topology ("stop", "start", ""), as its line's switch reads it: the machine's
        // power switch says "stopping…" or "starting…" by the same word (launch-switch-state.js, issue #87).
        motion: settle.motion,
        crashed: crash ? Number(crash.count) : 0,
        jobs: jobIds, runner: engineRunner ? engineName : (CellChips.runnerLabel(isCmdCell ? "custom" : _runner) || [])[1] || "",
        // The runner it starts with, by the registry's id — the one its start sends: the mark of its engine in the machine's list is drawn by it
        // from the registry's rows (issue #156, machine-head.js MachineMap.engineMark).
        runnerId: cellRunner,
        ctx: ctxFacts, repo: libraryRef ? libraryRef.hfRepo() : "",
        // The model it runs and the owner's mark on it (topology.modelRatings, one for all its quants): its row in the list of models says them.
        // A vLLM cell names its checkpoint by a path of its machine: the library's row it found (vllmArt, vllmFile) says which model
        // that is; a cell of a package's table of models, its row's folder (CellName.tableRef).
        model: heldRef ? heldRef.model() : "",
        libraryFile: heldRef?.parts.join("/") || "",
        quant: heldRef ? heldRef.quant() : "",
        listed: heldRef ? heldRef.listed() : "",
        rating: heldRef ? ModelRating.of(topology?.modelRatings, heldRef.model()) : 0,
        fit: CellFit.facts({ how, bytes: expected ? expected.bytes : held ? held.bytes : null, planned: plannedVramGb > 0 && !isCpuCell, measured: !!held, config: _scfg,
                             defaults: state.config || {}, row: _runnerRow, cardShare,
                             mode: new SplitMode(asked.text("SPLIT_MODE")).value === "tensor" ? "tensor" : "layer",
                             models: !engineRunner && usesLlamaConfig(_runner) ? modelsByPath() : null,
                             family: CellWay.family({ runner: _runner, engine: !!engineRunner, row: _runnerRow }),
                             caps: runnerDeviceCaps(_runner), onCard: CellWay.onCard(_runnerRow),
                             asksFor: cardShare ? (fields) => { const at = shareAt({ ..._scfg, ...fields });
                               return { asks: CellFit.asksOf(at), over: at.weightsOver || at.kvOver, ridesGb: at.ridesGb, offloadNeededGb: at.offloadNeededGb, weightsGb: at.weightsGb / at.tp, speed: at.speed }; } : null }),
      });
    }
    Object.assign(this, { ctxFacts, ctxSet, ctxTrained, foldMode, settle, startStrip });
  }

  /** The folded line of the cell, with its window: what the lane draws for a cell that is not a full card. */
  html() {
    const { ctxFacts, ctxSet, ctxTrained, settle, startStrip } = this;
    const { _audioMs, _isSpeechCell, _isTokenCell, _runner, _scfg, cellRunner, engineModelName, engineRunner, isCmdCell, jobIds } = this.card.make;
    const {
      anchorHtml, bootAttrs, bootSupported, bootTitle, canConfigure, canDelete,
      canPlay, canStop, delWhy, launchAttrs, liveBtn, pageBtn,
      playTitle, stopAttrs, stopTitle, talkBtn,
    } = this.card.controls;
    const { asked, deviceChip, isCpuCell, memBadge, memory } = this.card.place;
    const { brokenBlockHtml, brokenText, errorBlockHtml } = this.card.errors;
    const { cellHostId, isBroken, isError, isReserved, isWarming, phase, retryWait, running } = this.card.life;
    const { cellId, picks, s } = this.card;
    const { crash, crashChip, diskNewerChip, libraryChip, mods, schedChip, staleModelChip, staleSrcChip } = this.card.chips;
    const { detailAttrs, fullName, nameAttr, shownName } = this.card.label;
    const failedLine = CardFold.cellFailed(settle);
    // The line breathes while the cell answers a request, and a speed it only holds is the last one: one rule (cell-speed.js), also for the live patch.
    const speed = new CellSpeed(s, running);
    // Why the switch is what it is, once: the line's switch and the window's main button say it alike.
    const switchWhy = settle.motion === "stop" ? t("nodeStoppingTitle") : settle.motion === "start" ? t("topologyRemoteStarting") : running ? stopTitle : playTitle;
    const row = new CellRow({
      cellId, host: cellHostId, name: shownName, title: s.model ? (s.modelPath || s.model) : shownName,
      // A broken cell's process is alive: its switch is ON (flipping it stops it), as red as the line.
      state: running || isBroken ? "running" : (isReserved ? "reserved" : "parked"),
      failed: failedLine, reason: failedLine ? (isError ? CellError.blockTitle(s) : brokenText) : "",
      cpu: isCpuCell, engine: engineRunner ? engineRunner.id : "", chip: memBadge || deviceChip,
      launch: canPlay ? launchAttrs : "",
      stop: canStop ? stopAttrs : "", why: switchWhy,
      motion: settle.motion,
      warn: !!(staleSrcChip || staleModelChip || diskNewerChip || memory.squeezeChip()),
      // The ⚠ says what the card knows the trouble to be: for an assembly the kernel is pressing, that is the squeeze in one
      // sentence — the short form of what the machine's warning line prints in full (#204). Empty for any other trouble,
      // and the ⚠ then keeps its own generic words.
      warnHint: CellMemory.squeezeMeans(memory.scope),
      tps: speed.words(formatTps), held: speed.held, tpsHint: speed.hint(),
      busy: speed.working, anchor: anchorHtml, strip: startStrip,
      ctx: ctxFacts,
    });
    // Right-hand details reuse the same cell facts and server actions as the left summary.
    const enginePort = engineRunner ? String(_scfg.ENGINE_PORT || "").trim() : "";
    const isLlamaCfg = !engineRunner && !isCmdCell && usesLlamaConfig(_runner);
    // A failed start in words, once: the band's second line and the log's entry.
    const failure = isError ? CellError.classify(s.lastError, s.crash?.tail) : null;
    // The overview's four figures: speed, window, and what the cell holds — each says "—" with the reason when it is not known. A cell
    // with no model has none of them: its overview says so in words instead of a row of dashes. Only a cell that generates tokens says a
    // speed — an embedding server returns vectors and a transcriber text from sound, neither says one; another cell gets the tile when a
    // speed did come. "No request measured yet" under them would be said for ever (an embedding cell on the live board, 2026-10-25).
    // The memory's two tiles and its cards' figures are the class's, as its badges are: the live patch writes them all again.
    const speedTile = !isReserved && ((_isTokenCell && !_isSpeechCell && !jobIds.includes("embed")) || speed.speed > 0);
    const winTiles = [
      !speedTile ? null : { id: "speed", label: t("cwTileSpeed"), value: speed.words(formatTps), live: "data-live-cwtps",
        sub: CellDetails.speedSub(speed, s.promptTps, formatTps, phase), liveSub: "data-live-cwtpssub" },
      _isSpeechCell
        ? (_audioMs > 0 ? { id: "window", label: t("cwTileAudio"), value: `${Math.round(_audioMs / 1000)} s`, sub: t("cwAudioSub") } : null)
        : (ctxFacts && (ctxSet || ctxTrained) ? { id: "context", label: t("cwTileContext"), ...new CellContext(ctxFacts).tile() } : null),
      memory.reserved ? null : memory.tile("gpu", t("cwTileGpu")),
      memory.reserved ? null : memory.tile("ram", t("cwTileRam")),
      // What the cell holds of the machine's memory, against the ceiling its own scope set it (#183). Said for every cell that is
      // not a bare port: a cell whose scout says nothing of its scope is told as not told, and not drawn as room it does not have.
      memory.reserved ? null : memory.scopeTile(t("cwTileScope")),
    ].filter(Boolean);
    const [ctxAsked, slotsAsked, kAsked, vAsked] = ["CTX_SIZE", "PARALLEL", "CACHE_TYPE_K", "CACHE_TYPE_V"].map((key) => asked.text(key));
    const [batchAsked, ubatchAsked] = ["BATCH_SIZE", "UBATCH_SIZE"].map((key) => asked.text(key));
    const settingsRows = isLlamaCfg ? [
      { k: t("cwRowContext"), v: ctxAsked },
      { k: t("cwRowSlots"), v: slotsAsked },
      { k: t("cwRowCache"), v: kAsked || vAsked ? `K ${kAsked || t("cwDefault")} · V ${vAsked || t("cwDefault")}` : "" },
      // The threads the cell starts with: its own setting, else what its place gives (LaunchThreads, issue #127).
      { k: t("cwRowThreads"), v: LaunchThreads.of((key) => asked.text(key)).threads || "" },
      { k: t("cwRowBatch"), v: batchAsked || ubatchAsked ? `${batchAsked || t("cwDefault")} / ${ubatchAsked || t("cwDefault")}` : "" },
      { k: t("cwRowAlias"), v: _scfg.ALIAS || "" },
    ] : [];
    // What the cell has reported going wrong, newest first: the start that failed, the engine that broke, the attempt the
    // scout's watchdog retried, the crashes since the last start by hand. Nothing reported is said so, not drawn as calm.
    const prevErr = s.status?.lastError || null;
    // Said by the same reading as the ⚠ and the error block: the log's lines, not the kind a table of needles guessed from them (issue #161).
    const prevSaid = prevErr ? CellError.classify(prevErr.detail, prevErr.tail) : null;
    const winLog = [
      failure ? { tone: "bad", title: t("cwLogFailed"), detail: failure.friendly, hint: failure.hint || "", raw: String(s.lastError || "") } : null,
      isBroken ? { tone: "bad", title: t("cwStateBroken"), detail: "", raw: brokenText } : null,
      prevErr ? { tone: "bad", title: t("cellPrevAttempt"), detail: prevSaid.friendly, hint: prevSaid.hint || "",
                  raw: String(prevErr.tail || prevErr.detail || "") } : null,
      crash ? { tone: "bad", title: t("cellCrashedChip", { count: String(crash.count) }),
                detail: t("cwCrashDetail", { at: String(crash.at || "?"), reason: String(crash.reason || "?") }), raw: String(crash.tail || "") } : null,
      // Issue #162: what the scout means to do next — which start, and how soon. Said while it is owed; nothing owed is nothing said.
      retryWait ? { tone: "bad", title: t("cwLogRetry"), detail: t("launchRetryTry", { n: String(retryWait.try) }) } : null,
    ].filter(Boolean);
    // A chat cell is asked in text from the Talk tab (cell-chat.js): its runner answers text-chat and its job is a chat. Until
    // 2026-11-08 llama.cpp's own page stood beside it, a link to the port the run leased: a cell listens on its machine's loopback
    // now, and a browser has no way to that port (the controller reaches the cell through its machine's scout).
    const trial = CellChat.trial(s, jobIds);
    const talkSpec = runnerRegistry().find((r) => r.id === cellRunner)?.talk || null;
    // The Settings node of a block is where the assembly's settings are edited while they may be changed (cell-settings.js,
    // issue #195): its tab is the full editor — the meanings, and one button to every field of the engine, command and all.
    // What the cell's dialog used to open from shows nothing now: the same editor stands in the tab. Placement stays on the
    // machine map. A cell whose process serves keeps the settings it started with until it restarts — the form's own rule
    // (memory.js cellHolds) — and the foot says so.
    // The Settings tab shows the cell's meanings (cell-settings.js, issue #197): it needs the engine the config is written
    // for and the config itself, read while the form holds no cell yet — and the mark of the last set the cell was launched
    // from (issue #205), which the row carries beside the config: null when none is kept.
    // The engine ID the build is kept on (#650 step 4): the tab names it and reads the values of its aliases by it; null when none is kept.
    const cellSettings = { editable: canConfigure, engine: cellRunner, engineId: s.engineId ?? null, config: _scfg, provenance: s.setProvenance ?? null,
                           values: s.slotValues ?? null };
    const details = new CellDetails({
      // The block is titled by the model's storage signature — vendor/model · quant (issue #16) — as every label of the machine's page is;
      // a cell the library does not lay out keeps its shown name, a reserved one its word (`fullName`'s fallbacks).
      key: cellId, name: fullName,
      via: enginePort ? `127.0.0.1:${enginePort}` : "",
      runner: cellRunner, command: CELL_DETAILS.command === cellId,
      menu: { boot: { attrs: bootAttrs, on: !!s.bootEnabled, supported: bootSupported, title: bootTitle },
              detail: detailAttrs,
              del: canDelete ? `data-node-slot-del="${escapeHtml(cellId)}" data-cell-id="${escapeHtml(cellId)}"${nameAttr}` : "",
              delTitle: delWhy },
      overview: { notice: isError ? errorBlockHtml : isBroken ? brokenBlockHtml : "", tiles: winTiles,
                  alerts: `${diskNewerChip}${staleModelChip}${staleSrcChip}${libraryChip}${crashChip}${memory.squeezeChip()}${schedChip}`,
                  slots: running ? topologyRuntimePanelHtml(topologyServerGroup(s)) : "",
                  empty: isReserved ? t("cwOverviewNoModel") : "" },
      settings: { rows: settingsRows, command: ServerDetail.html(cellId), detail: detailAttrs,
                  editor: CELL_SETTINGS.html(cellId, cellSettings) },
      foot: canConfigure ? CELL_SETTINGS.footHtml(cellId, { running: running || isWarming }) : "", footSlot: canConfigure,
      running: running || isWarming,
      log: winLog, talk: `${talkBtn}${liveBtn}${pageBtn}`,
      // The server's own log, read from its machine (cell-log.js): not for a cell with no model, nor for a cell in an engine,
      // whose model's log is the engine's.
      logTail: isReserved || engineRunner ? "" : CELL_LOG.html(cellId, { live: running }),
      chat: trial || CellChat.offered(talkSpec, jobIds)
        // The talk is held with the cell's model (cell-chat.js heldWith): a cell in an engine names it only in its config — its
        // record's model and path are empty, and its talk outlived the cell on the port (live check, 2026-10-26).
        ? CELL_CHAT.html(cellId, { running, trial, carried: talkSpec?.turns, format: formatTps,
                                   model: (trial && this.card.label.libraryRef?.parts.join("/")) || s.modelPath || s.model || engineModelName || "",
                                   // What the model takes and gives (issue #179): the cell says its inputs on its /props — a promise said
                                   // is drawn as a fact, silence is drawn as a question; the runner says whether its answers come in a voice.
                                   vision: mods ? mods.vision === true : null, speaks: !trial && (talkSpec?.modes || []).includes("spoken-chat") })
        : "",
    });
    if (picks?.has(cellId)) picks.get(cellId).details = details;
    return new FoldSlot({ key: cellId, lane: "cells", mode: "line", line: row.html() }).html();
  }
}
