import { CaravanIcon } from "./caravan-icons.js";
import { CellLife } from "./cell-life.js";
import { PageCell } from "./cell-page.js";
import { t } from "./i18n.js";
import { SwitchState } from "./launch-switch-state.js";
import { LibraryLack } from "./library-lack.js";
import { MachineModels } from "./machine-models.js";
import { ModelCode } from "./model-code.js";
import { OwnLine } from "./own-line.js";
import { state } from "./state.js";
import { topologyServerUpstreamHost } from "./topology-proxies.js";
import { escapeHtml } from "./utils.js";
import { LiveCell } from "./voice-live.js";
import { TalkCell } from "./voice-talk.js";

/** What can be done to the cell: the ▶ ⏹ ↥ ✕ buttons, the lifecycle bar and the attributes its line's switch shares with them. */
export class CellControls {
  constructor(card) {
    const { _scfg, cellRunner, engineRunner, isCmdCell, linkRow } = card.make;
    const { askedName, cellTitle, modelWord, nameAttr, shownName } = card.label;
    const {
      cellHostId, healthCls, isCellBusy, isCtlStopping, isDeleting, isError,
      isReserved, isStopped, lcActiveStep, lcIdx, phase, retryWait,
      running,
    } = card.life;
    const { cellId, node, s } = card;
    // What leads to the cell's settings, once (issue #195): the machine's page with the Settings node of this assembly.
    // The lifecycle's ⚙ adds its own hook and words; the handler (remote-cells.js) goes there, not to the cell's dialog.
    const cfgCore = `data-node-cell-start="${escapeHtml(node.id)}" data-cell-id="${escapeHtml(cellId)}" data-node-role="${escapeHtml(node.role)}"`;
    const cfgAttrs = `data-t="cell-configure" data-t-id="${escapeHtml(cellId)}" aria-label="${escapeHtml(t("nodeConfigure"))}: ${escapeHtml(cellTitle)}" ${cfgCore}`;

    // ✕ delete — active only when reserved / stopped / error: what runs is stopped first. A machine that says nothing cannot be told to stop it, and the
    // deletion asks nothing of the machine (issue #772): what its last report said of the assembly, however long ago, holds no deletion there.
    const canDelete = (isReserved || phase === "stopped" || isError || node.online === false) && !isDeleting && !isCellBusy;
    const delWhy = canDelete ? t("nodeRemoveCell") : t("nodeCannotRemoveActive");
    const delBtn = isDeleting
      ? `<button class="node-action-btn muted" type="button" disabled title="${escapeHtml(t("removingSlotLabel"))}"><span class="topology-spinner stopping-spinner" aria-hidden="true"></span><span class="nab-lbl">${escapeHtml(t("deleteAction"))}</span></button>`
      : `<button class="node-action-btn ${canDelete ? "del" : "muted"}" type="button"
         ${canDelete ? `data-t="cell-delete" data-t-id="${escapeHtml(cellId)}" data-node-slot-del="${escapeHtml(cellId)}" data-cell-id="${escapeHtml(cellId)}"${nameAttr}` : "disabled"}
         title="${escapeHtml(delWhy)}">${CaravanIcon.html("delete")}<span class="nab-lbl">${escapeHtml(t("deleteAction"))}</span></button>`;

    // ⚙ Configure — disabled only during starting / stopping / deleting. An
    // engine cell has no editor: it is made at the reserve step, engine and
    // model chosen there, and the editor's forms are the caravan's own runners'.
    const canConfigure = !engineRunner && !isDeleting && !isCellBusy && phase !== "starting";
    // No step of the bar moves the cell to another port: it has one only while it runs, the one its scout leased for that run.
    const lifecycleBar = CellLife.bar(lcIdx, lcActiveStep, "", canConfigure ? cfgAttrs : "");

    // ▶ start — active when stopped or error (model already configured).
    // Launches the saved slot directly; server-cell/action handles both
    // controller and client hosts (for a client it forwards to the route-agent
    // via client_llama_start). Reserved cells (no model yet) are configured via
    // the lifecycle-bar ⚙ (cfgAttrs → the machine's page, its Settings node),
    // not this button.
    // Nor a cell whose model the library does not hold whole (issue #149: «ready to start», then «the controller has no …» once started):
    // what it lacks is asked once here, by the library's one rule (MachineModels.lack, the Quant step's verdict of issue #136), and the
    // ▶ of its card and line, its row on the machine's page and its saved assembly's power switch all read this answer. A file that did
    // not load on this machine with its engine the last time (issue #155, the machine's `loadFailures`, read with its line of each engine:
    // LibraryLack.failures, #429) is that verdict too, and refuses
    // nothing: the operator may try it on purpose, and the start asks once, naming the error (`data-node-cell-warn`, CellButton). A file the library has never
    // heard of is the same verdict and says where the copy is, if the machine the cell lives on holds one (issue #170) — `copies` the names it read off its
    // cache, `more` whether the list it sent is all it has, `off` whether the machine stopped keeping copies, `cacheModels` whether this cell reads its models
    // through that cache at all (the cell's own setting, the one its start carries).
    const cache = node.modelCache;
    const machine = { copies: cache?.copies?.files ?? null, more: cache?.copies?.more === true, off: cache?.off === true,
                      cacheModels: s.cacheModels === true };
    const lack = engineRunner || isCmdCell || isReserved ? null
      : MachineModels.lack(_scfg, linkRow, state.models, state.artifacts, LibraryLack.failures(node), machine);
    // A model that loads with its own Python code starts only for an assembly that trusts it, and the controller refuses such a start before
    // the scout is asked (issue #154) — which reached the operator as ▶ pressed and the controller's English sentence in a toast (issue #167).
    // The same rule is asked here, so the switch withholds the start it knows is refused and says where the trust is; the trust itself stays
    // the operator's word, and this page never turns it on.
    const code = engineRunner || isCmdCell || isReserved ? null
      : ModelCode.ofConfig(_scfg, linkRow, state.models, state.artifacts, state.paths?.modelsDir);
    // A build on an engine ID that starts by its own line (#721): the controller refuses its start now while the line names an adapter the
    // ID keeps none of, or one nobody else has read, and says so of the build's row (`ownLine`, the build window's reading of the line,
    // own-line.js OwnLine) at every reading — none the reading after the adapter is marked as read. The switch withholds that start and
    // says why in the window's words (the review of !1202, finding 4), as for a model's own code; the last refused start (`startRefusal`)
    // is history, the group row's to say, and withholds nothing.
    const lineWhy = OwnLine.refusalOf(s);
    const startable = (phase === "stopped" || (isError && !retryWait)) && !isCellBusy && !isDeleting;
    const canPlay = startable && !LibraryLack.refuses(lack) && !code?.refused && !lineWhy;
    // What a start needs to know, once: the card's ▶ and the folded line's ▶
    // are the same start, and two copies of these attributes would drift. A
    // model in a library asks nothing more: the scout reads it where it is.
    const warned = LibraryLack.asked(lack);
    const launchAttrs = `data-node-cell-launch="${escapeHtml(cellHostId)}" data-cell-id="${escapeHtml(cellId)}" data-node-cell-runner="${escapeHtml(cellRunner)}"${nameAttr}`
      + (modelWord ? ` data-node-cell-word="${escapeHtml(modelWord)}"` : "")
      + (warned ? ` data-node-cell-warn="${escapeHtml(warned)}"` : "");
    // Why the start is on or off, once: the card's ▶ and the line's switch say it alike — a file the library lacks by its own words, a model
    // whose own code the assembly does not trust, a line the controller refuses now, and a start offered over a load that failed with them
    // after it.
    const playTitle = canPlay ? [t("nodeStartServer"), LibraryLack.words(lack)].filter(Boolean).join(" · ")
      : startable && lack ? LibraryLack.words(lack)
        : startable && code?.refused ? code.refusal(askedName)
          : startable && lineWhy ? lineWhy
          : retryWait && isError ? SwitchState.withTry(t("nodeStartRetryWait"), retryWait)
          : isReserved ? t("nodeConfigureFirst") : t("nodeNotStopped");
    const playBtn = `<button class="node-action-btn ${canPlay ? "ok" : "muted"}" type="button"
      ${canPlay ? `data-t="cell-start" data-t-id="${escapeHtml(cellId)}" ${launchAttrs}` : "disabled"}
      title="${escapeHtml(playTitle)}">${CaravanIcon.html("start")}<span class="nab-lbl">${escapeHtml(t("start"))}</span></button>`;

    // ⏹ stop — active when starting or running; spinner while stopping
    const canStop = (!isStopped || !!retryWait) && !isDeleting && !isCellBusy;
    // What a stop needs to know, once — for the same reason as launchAttrs: the
    // card's ⏹ and the line's switch are the same stop.
    const stopAttrs = `data-node-cell-stop="${escapeHtml(cellHostId)}" data-cell-id="${escapeHtml(cellId)}"${nameAttr}`;
    const stopTitle = canStop ? (retryWait && !running ? SwitchState.withTry(t("nodeStopRetryTitle"), retryWait) : t("nodeStopServer"))
      : t("nodeNotRunning");
    const stopBtn = isCtlStopping
      ? `<button class="node-action-btn muted" type="button" disabled title="${escapeHtml(t("nodeStoppingTitle"))}"><span class="topology-spinner stopping-spinner" aria-hidden="true"></span><span class="nab-lbl">${escapeHtml(t("stop"))}</span></button>`
      : `<button class="node-action-btn ${canStop ? "warn" : "muted"}" type="button"
         ${canStop ? `data-t="cell-stop" data-t-id="${escapeHtml(cellId)}" ${stopAttrs}` : "disabled"}
         title="${escapeHtml(stopTitle)}">${CaravanIcon.html("stop")}<span class="nab-lbl">${escapeHtml(t("stop"))}</span></button>`;

    // 🎙 Talk — the voice window over a running cell whose runner talks (voice-talk.js): what it can do is its
    // runner's to say; a cell that hears says so on its /props (`modalities.audio`), and not said is not yes.
    const talkBtn = new TalkCell({ cellId, name: shownName, runner: cellRunner,
                                   hears: s.modalities ? s.modalities.audio : null }).buttonHtml(running);
    // 📞 Live — a talk both ways at once over the cell's own WebSocket (voice-live.js), for a runner that says it talks live.
    const liveBtn = new LiveCell({ cellId, name: shownName, runner: cellRunner }).buttonHtml(running);
    // 🌐 Page — the page the cell serves itself, at the https address its config names (cell-page.js), for a runner
    // that says it serves one.
    const pageBtn = new PageCell({ cellId, runner: cellRunner, config: _scfg }).buttonHtml(running);

    // ↑ autostart — a scout keeps the cell's start and runs it when its machine
    // boots (2.4+; the server says whether it can, bootSupported). Three looks:
    // ok = enabled, off = disabled but CLICKABLE (it's a toggle — muted here read
    // as dead chrome), muted = genuinely unavailable (an older scout, or busy). A cell that failed to start counts as stopped here, as for
    // every other control: its autostart would bring it back at the next boot, and there was no way to take that off (2026-11-01).
    const bootSupported = !!s.bootSupported;
    const canBoot = bootSupported && (phase === "stopped" || running || isError) && !isDeleting && !isCellBusy;
    // The toggle's attributes and words, once: the card's ↥ and the window's "⋯" item are the same switch.
    const bootAttrs = canBoot
      ? `data-node-cell-boot="${escapeHtml(cellHostId)}" data-cell-id="${escapeHtml(cellId)}" data-node-cell-boot-action="${s.bootEnabled ? "disable" : "enable"}"`
      : "";
    const bootTitle = bootSupported ? (s.bootEnabled ? t("tnBootDisable") : t("tnBootEnable")) : t("tnBootUnsupported");
    const bootBtn = `<button class="node-action-btn${bootSupported && s.bootEnabled ? " ok" : (canBoot ? " off" : " muted")}" type="button"
      ${bootAttrs || "disabled"}
      title="${escapeHtml(bootTitle)}">${bootSupported && s.bootEnabled ? CaravanIcon.html("boot-on") : CaravanIcon.html("boot-off")}<span class="nab-lbl">${escapeHtml(t("topologyAutostart"))}</span></button>`;

    // The cable's handle. Exactly one element may carry it: cables and drops
    // find it by querySelector and read its position, and a copy inside a
    // hidden card would hand them a rectangle of zeros — a cable drawn to the
    // board's corner. While the card is folded, the line owns it.
    const anchorHtml = `<span class="topology-handle server-input ${healthCls}" data-topology-llama-input="1"
            data-cell-id="${escapeHtml(cellId)}" data-llama-host="${escapeHtml(topologyServerUpstreamHost(s, node))}" title="${escapeHtml(t("tnTitleProxyUpstream"))}"></span>`;
    Object.assign(this, {
      anchorHtml, bootAttrs, bootBtn, bootSupported, bootTitle, canConfigure,
      canDelete, canPlay, canStop, code, delBtn, delWhy,
      lack, launchAttrs, lifecycleBar, liveBtn, pageBtn, playBtn,
      playTitle, stopAttrs, stopBtn, stopTitle, talkBtn,
    });
  }
}
