// The engines block that stood in the middle column of a machine's page (the owner, 2026-11-17: «делай задачу — то что на
// скрине — переносим в /engines»): per machine, the caravan's strip and the engines' groups with their shelves. Since /engines took
// variant А (issue #227, the owner's choice of 2026-11-21) it is the card's «Machines and versions» tab, drawn for the engine the card
// shows: a section per machine of the fleet with that engine's part of the block — the caravan's strip for its llama.cpp, the strip of
// the runtime the scout installed apart for PrismML (its release and archive, part 2 of the issue), the group of an engine next to the
// cells (its strip and its shelf) for Ollama or LM Studio. Which engine a report says, and how, is one rule
// with the list's counts and the card's band (engine-standing.js EngineStanding); of an engine no report says, the tab says so. The
// drawing is the board's own (topology-nodes.js nodeCaravanStripHtml, nodeEngineGroupsHtml), so the block cannot tell two stories on
// two pages.
//
// This class gives the block a home outside the board: it reads the picture the board reads (/api/topology on the board's beat with
// the version it holds; /api/state — the runners and the controller's llama.cpp — is the page's to read, engines-page.js), and keeps
// the tab live the way the board keeps its cards — a structural change redraws (the board's own fingerprint parts), the engines'
// memory is patched in place between redraws (topology-render.js syncTopologyLive does the same on the board). A structural change is
// told to the page as well (`moved`): the list's counts and the card's band follow it. The block's controls are the board's handlers,
// told to draw and read here instead of the board (remote-cells.js, routers.js): the lever starts and stops an engine's server, the
// shelf's ⏏ and 🗑 unload and delete, its "+" reserves a cell on the machine, and the expose switch turns a router output off. llama.cpp's
// update is its build panel's «Update…» alone (llama-build-panel.js): the strip is drawn without the board's ⇪ (issue #309).
import { EngineWords } from "./engine-words.js";
import { EngineStrip } from "./card-rows.js";
import { EngineStanding } from "./engine-standing.js";
import { lang, t } from "./i18n.js";
import { LlamaArchives, LlamaBuildPanel, LlamaRelease } from "./llama-build-panel.js";
import { PackageStanding } from "./package-standing.js";
import { LIVE_REFRESH_MS, TOPOLOGY_PACE } from "./polling.js";
import { actOnEngineButton, reserveEngineButton, serveEngineButton } from "./remote-cells.js";
import { setEngineModelExposed } from "./routers.js";
import { state, TOPOLOGY_READINGS, topology } from "./state.js";
import { TopologyAsk } from "./topology-ask.js";
import { engineRamText, engineRunnerOf, engineVramText, nodeCaravanStripHtml, nodeEngineGroupsHtml } from "./topology-nodes.js";
import { _liveSet, topologyStructureParts } from "./topology-render.js";
import { Button } from "./ui-parts.js";
import { api, escapeHtml, toast } from "./utils.js";

export class MachineEngines {
  /** `host`: the page's element that stands as long as the page does (engines.html #enginesRoot), where the block's one listener is;
   *  `panel`: where the drawing stands now — the card's tab, drawn anew with the card, null while another tab is shown; `moved`: told
   *  when the picture came, failed, or moved in its structure; `get`: the read, as the page's own. */
  constructor({ doc, get = api, host = null, panel = () => null, moved = () => {}, release = null, archives = null, admin = () => false }) {
    this.doc = doc; this.get = get; this.host = host; this.panel = panel; this.moved = moved; this.admin = admin;
    this.engine = ""; this.state = "asking"; this.error = ""; this.structure = ""; this.timer = null; this.bound = false;
    // llama.cpp's build panel (llama-build-panel.js, issue #306): the newest release, read by the browser once, when the panel is first
    // drawn, and each machine's earlier builds, read when their list is opened.
    this.release = release || new LlamaRelease(); this.archives = archives || new LlamaArchives(get);
  }

  // The picture, then the beat. A refusal is said in its own words, in the tab and in the card's band.
  async load() {
    try {
      await this.read();
      this.state = "read";
    } catch (error) {
      this.state = "failed"; this.error = error.message;
    }
    this.paint();
    this.moved();
    this.start();
  }

  // One numbered reading of the picture, as the board's (topology-ask.js): what lands is held by the page's one binding, and an
  // older reading that lands later says nothing. True when this reading is the one the page holds now.
  async read() {
    const number = TOPOLOGY_READINGS.setOut();
    const held = topology;
    const reading = await this.get(TopologyAsk.path(held), TopologyAsk.options(held));
    return TOPOLOGY_READINGS.land(number, TopologyAsk.landed(held, reading));
  }

  // The board's picture is read at its pace (polling.js TOPOLOGY_PACE, issue #735): one reading on its way for this block and the board's
  // own beat together, and a longer wait after a failure. A beat with no reading of its own draws from what the page holds.
  start() {
    if (this.timer) return;
    this.timer = setInterval(() => {
      if (this.doc?.hidden) return;
      TOPOLOGY_PACE.poll(() => this.read()).then(() => this.sync(), (err) => toast(err.message));
    }, LIVE_REFRESH_MS);
  }

  stop() {
    clearInterval(this.timer);
    this.timer = null;
  }

  /** Where engine `id` stands by the picture this block holds — the one answer the list, the band and this tab read. */
  standing(id = this.engine) {
    return EngineStanding.of(id, { runners: state?.runners, nodes: topology?.nodes || [], read: this.state });
  }

  // The parts of the board's structure fingerprint this block draws by: the machines (one coming or going), their cells (the
  // engines offered and the models a cell already serves), the engines themselves, and the llama.cpp builds. The board's own
  // rule, not a second one here that would drift from it.
  structureKey() {
    const parts = topologyStructureParts();
    return [parts.hosts, parts.nodeSrv, parts.engines, parts.llamaVer].join("||");
  }

  // A beat: redraw when the structure moved — and tell the page —, patch the engines' memory when it did not.
  sync() {
    if (this.state !== "read") return;
    if (this.structureKey() !== this.structure) {
      this.paint();
      this.moved();
    } else this.live();
  }

  /** The tab's drawing of engine `id`, its frame with it: what the card puts in its «Machines and versions» tab. It keeps the structure
   *  it drew, so the next beat redraws only when that moved. */
  show(id) {
    this.engine = String(id ?? "");
    this.structure = this.structureKey();
    return `<div class="engines-machines" data-t="engines-machines" data-engines-machines data-t-state="${this.word()}"`
      + ` aria-label="${escapeHtml(t("enginesMachinesTitle"))}">${this.html()}</div>`;
  }

  /** How far the tab goes: `unknown` for an engine no report says, else reading, read or failed. */
  word() {
    if (!this.standing().known) return "unknown";
    return this.state === "asking" ? "reading" : this.state;
  }

  // What the tab holds: of an engine no report says, that the page does not show it — before the picture as well, since no picture
  // would show it; while the picture is read, and when it failed, those words; with no machine, the bar's own words; else a section per
  // machine.
  html() {
    const standing = this.standing();
    const said = (words) => `<p class="machine-side-none">${escapeHtml(words)}</p>`;
    if (!standing.known) return said(t("enginesMachinesNotShown"));
    if (this.state !== "read") return said(this.state === "failed" ? this.error || t("enginesMachinesUnread") : t("enginesMachinesReading"));
    const nodes = topology?.nodes || [];
    if (!nodes.length) return said(t("headerMachinesNone"));
    return nodes.map((n) => this.machineHtml(n, standing)).join("");
  }

  // Redraws the tab where it stands, if it stands: its words, its state, and the build panels' buttons (bound at each drawing — they are
  // made anew with the sections).
  paint() {
    this.structure = this.structureKey();
    const root = this.panel();
    if (!root) return;
    root.innerHTML = this.html();
    root.setAttribute?.("data-t-state", this.word());
    this.bindAll(root);
  }

  // The tab's buttons, bound at each drawing: the build panels' «Update…», «Restore» and archive lists. There is no ⇪ to bind: the strips
  // are drawn without it (partsHtml, issue #309).
  bindAll(root) {
    LlamaBuildPanel.bind(root, { nodeOf: (id) => (topology?.nodes || []).find((n) => String(n.id) === String(id)), release: this.release,
                                 archives: this.archives, redraw: () => this.paint(), get: this.get });
  }

  // The newest llama.cpp release, asked once, when a build panel is first drawn: the tab is drawn again when the answer came.
  wantRelease() {
    if (this.release.state !== "unread") return;
    this.release.read().then(() => this.paint());
  }

  /** Binds the buttons of a drawing the page wrote itself (the card, drawn whole). */
  wire() {
    const root = this.panel();
    if (root) this.bindAll(root);
  }

  // One machine's section: the framing of the machine page's column (machine.css), the machine's name, and its part of the block.
  machineHtml(n, standing) {
    const name = String(n.name || n.id);
    const said = `${t("machineEnginesTitle")} · ${name}`;
    return `<section class="machine-side-part engines-machine" aria-label="${escapeHtml(said)}" data-t="engines-machine" data-t-id="${escapeHtml(String(n.id))}"`
      + ` data-t-state="${standing.stands(n) ? "stands" : "absent"}"><div class="machine-side-title">${escapeHtml(name)}</div>`
      + this.partsHtml(n, standing)
      + "</section>";
  }

  // The engine's part on machine `n`: the caravan's strip of its llama.cpp (without the board's ⇪: the build panel's «Update…» is the one
  // update button, issue #309), under it — on a machine its package holds (#229) — what its
  // assemblies start on in words, its versions being the card's table's, and on a machine of the build of before alone that build's panel
  // (llama-build-panel.js: its update, its archive, and the way to the package); for an engine the scout installs apart (PrismML), the same
  // words on a machine its package holds, else the strip of the runtime of before (its release and the archive it came from) and the way
  // to the package; or the board's group of an engine next to the cells — its strip and its shelf, or its strip named missing where a
  // cell of the machine runs in it and the machine does not report it (nodeEngineGroupsHtml, given this engine alone). A machine that
  // reports none says so, not an empty space.
  partsHtml(n, standing) {
    const none = (key, vars) => `<p class="machine-side-none">${escapeHtml(t(key, vars))}</p>`;
    if (standing.way === "build") {
      if (!standing.stands(n)) return none("enginesMachineNoBuild");
      const strip = `<div class="node-launchers"><div class="node-launcher-group">${nodeCaravanStripHtml(n, { updateButton: false })}</div></div>`;
      const pkg = PackageStanding.of(n, standing.id);
      if (pkg) return strip + this.packageHtml(n, pkg);
      this.wantRelease();
      return strip + LlamaBuildPanel.of(n, this.release, this.archives.of(n.id), { admin: this.admin() }).html();
    }
    if (standing.way === "runtime") {
      const pkg = PackageStanding.of(n, standing.id);
      if (pkg) return this.packageHtml(n, pkg);
      const runtime = standing.runtime(n);
      if (runtime.state === "silent") return none("enginesMachineNotReported");
      if (runtime.state === "absent") return none("enginesRuntimeNotInstalled", { engine: this.label(standing.id) });
      return `<div class="node-launchers"><div class="node-launcher-group">${this.runtimeStripHtml(n, standing.id, runtime)}</div></div>`
        + this.runtimeMoveHtml(standing.id);
    }
    const engines = (Array.isArray(n.engines) ? n.engines : []).filter((e) => String(e?.kind ?? "") === standing.id);
    const servers = (Array.isArray(n.servers) ? n.servers : []).filter((srv) => engineRunnerOf(srv)?.id === standing.id);
    const group = nodeEngineGroupsHtml({ ...n, engines }, servers);
    return group ? `<div class="node-launchers">${group}</div>` : none("enginesMachineNotReported");
  }

  /** An engine on a machine its package holds (#229): what its assemblies start on, in the words of the board's chip, and that its versions
   *  are the card's table's — no panel or strip of what ran before the package, whose update and archive refuse there: one way to change
   *  the engine. */
  packageHtml(n, pkg) {
    return `<p class="machine-side-none" data-t="engine-package" data-t-id="${escapeHtml(String(n.id))}" data-t-state="${escapeHtml(pkg.state)}">`
      + `${escapeHtml(pkg.words(t))} ${escapeHtml(t("enginePackageTable"))}</p>`;
  }

  /** The way to the package of an engine the scout installed apart (#229): that installation alone cannot start
   *  an assembly (#424) — the words for every reader, an admin's button that opens the window of the
   *  card's «Install on a machine…». */
  runtimeMoveHtml(id) {
    const button = this.admin() ? new Button({ text: t("enginesInstallOn"),
      attrs: `data-engines-act="install" data-engines-act-id="${escapeHtml(id)}" data-t="engines-runtime-move-act"` }).html() : "";
    return `<div class="engines-runtime-move" data-t="engines-runtime-move"><p class="machine-side-none">`
      + `${escapeHtml(t("enginesRuntimeMove", { engine: this.label(id) }))}</p>${button}</div>`;
  }

  /** The name of engine `id` as the registry says it, its id where the registry has no row for it. */
  label(id) {
    const runner = (Array.isArray(state?.runners) ? state.runners : []).find((one) => one?.id === id);
    return EngineWords.label(runner, lang, t) || id;
  }

  /** The strip of a runtime installed on machine `n` — the board's engine strip (card-rows.js EngineStrip), no lever: the scout installs the
   *  runtime for the first start of an assembly in it and keeps it: the engine's name, its release (or that the binary is the scout's own,
   *  `custom`) and, under them, the archive it came from — the binary's path in its hover. */
  runtimeStripHtml(n, id, runtime) {
    const version = runtime.own ? t("enginesRuntimeOwnBinary") : runtime.release;
    const notes = runtime.asset ? `<span class="engines-runtime-asset">${escapeHtml(t("enginesRuntimeAsset", { asset: runtime.asset }))}</span>` : "";
    return new EngineStrip({ key: `${n.id}:${id}`, engine: id, hook: "engines-runtime", state: runtime.state, label: this.label(id), version, notes,
                             title: runtime.binary }).html();
  }

  // The engines' memory between redraws, into the strips already drawn — the same slots and the same words the board's live
  // patch writes (topology-render.js syncTopologyLive), so the two pages cannot say different figures.
  live() {
    const root = this.panel();
    if (!root?.querySelector) return;
    for (const n of topology?.nodes || []) {
      const box = root.querySelector(`[data-t="engines-machine"][data-t-id="${CSS.escape(String(n.id))}"]`);
      if (!box) continue;
      for (const e of Array.isArray(n.engines) ? n.engines : []) {
        const strip = box.querySelector(`[data-t="node-engine"][data-t-id="${CSS.escape(`${n.id}:${e.kind}:${e.port}`)}"]`);
        if (!strip) continue;
        _liveSet(strip, "[data-live-engine-ram]", engineRamText(e));
        _liveSet(strip, "[data-live-engine-vram]", engineVramText(n, e));
      }
      // A build's last line moves at each beat while it runs; the structure (running or not) redraws the panel, the line is patched here.
      const job = box.querySelector('[data-t="llama-build-job"]');
      if (job) {
        const words = LlamaBuildPanel.of(n, this.release, this.archives.of(n.id)).jobWords();
        if (words && job.textContent !== words) job.textContent = words;
      }
    }
  }

  // One listener for the block's controls, bound once on the page's standing element: the tab is written whole between beats and
  // with every drawing of the card, and a listener on it would go deaf with it. Each handler is the board's own, told to draw here
  // (and, for the reserve, to read here); after the answer the page hears of it too.
  bind() {
    if (this.bound || !this.host?.addEventListener) return;
    this.bound = true;
    this.host.addEventListener("click", (event) => {
      const by = (selector) => event.target?.closest?.(selector);
      const draw = () => { this.paint(); this.moved(); };
      const serve = by("[data-engine-serve]");
      if (serve) { event.stopPropagation(); serveEngineButton(serve, draw); return; }
      const act = by("[data-engine-act]");
      if (act) { event.stopPropagation(); actOnEngineButton(act, draw); return; }
      const reserve = by("[data-engine-reserve]");
      if (reserve) { event.stopPropagation(); reserveEngineButton(reserve, { draw, read: () => this.read() }); return; }
      const expose = by("[data-engine-expose]");
      if (expose) {
        event.stopPropagation();
        expose.disabled = true;
        setEngineModelExposed(expose.dataset.engineExpose, expose.dataset.engineKind, expose.dataset.engineModel,
          expose.dataset.engineExposed !== "1", draw);
      }
    });
  }
}
