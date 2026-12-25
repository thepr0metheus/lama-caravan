// The servers of Ollama and LM Studio in the opened rows of their engine IDs on /engines (issue #760; since 2026-11-17 a block of its own, then a tab of the
// engine's card, #227). Such an engine stands beside the cells of a machine and is the user's to install (`engineCell` in the registry): the caravan says how its
// server does there, starts and stops it, and shows the models it holds that no assembly serves. The drawing is the board's own (nodeEngineGroupsHtml), given
// one engine at a time, so the two pages cannot tell two stories; a person who may not write sees it with no button in it.
//
// The class reads the picture the board reads (/api/topology), on the board's beat, and has the page drawn by it while such a row stands open. The controls are
// the board's handlers, told to draw and read here instead of the board (remote-cells.js, routers.js): the switch of the server, a model unloaded, deleted,
// given an assembly, taken off the router's outputs.
import { EngineRowPart } from "./engine-row-part.js";
import { errorWords, t } from "./i18n.js";
import { IsolatedWords } from "./isolated-words.js";
import { runnerRegistry } from "./llama-edit.js";
import { LIVE_REFRESH_MS, sayMissed, TOPOLOGY_PACE } from "./polling.js";
import { actOnEngineButton, reserveEngineButton, serveEngineButton } from "./remote-cells.js";
import { setEngineModelExposed } from "./routers.js";
import { TOPOLOGY_READINGS, topology } from "./state.js";
import { TopologyAsk } from "./topology-ask.js";
import { engineRunnerOf, nodeEngineGroupsHtml } from "./topology-nodes.js";
import { api, escapeHtml } from "./utils.js";

export class MachineEngines {
  /** A control of the board's drawing. */
  static CONTROL = "[data-engine-serve], [data-engine-act], [data-engine-reserve], [data-engine-expose]";
  static BUTTON = /<button\b[\s\S]*?<\/button>/g;

  /** `doc`: the page's document; `get`: its read; `admin`: whether the person may write; `paint`: the page drawn by what was read. */
  constructor({ doc, get = api, admin = () => false, paint = () => {} }) {
    Object.assign(this, { doc, get, admin, paint });
    this.state = "asking"; this.error = ""; this.timer = null;
    // Whether a drawing since the last beat showed a server: a beat draws the page for nothing else.
    this.shown = false;
  }

  /** The picture, then the beat. */
  async load() {
    try {
      await this.read();
      this.state = "read";
    } catch (error) {
      this.state = "failed"; this.error = errorWords(error);
    }
    this.paint();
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

  // The board's picture is read at its pace (polling.js TOPOLOGY_PACE, issue #735): one reading on its way for this class and the board's
  // own beat together, and a longer wait after a failure. A beat with no reading of its own draws from what the page holds.
  start() {
    this.timer ??= setInterval(() => {
      if (!this.doc.hidden) TOPOLOGY_PACE.poll(() => this.read()).then(() => this.sync(), (error) => sayMissed(errorWords(error)));
    }, LIVE_REFRESH_MS);
  }

  stop() {
    clearInterval(this.timer);
    this.timer = null;
  }

  /** A beat that read the picture, after a first reading that failed too. */
  sync() {
    this.state = "read";
    if (this.shown) { this.shown = false; this.paint(); }
  }

  /** The servers of engine `id`, a part for each machine that has one; "" for an engine the caravan starts by itself. */
  html(id) {
    if (!runnerRegistry().some((one) => one.id === id && one.engineCell === true)) return "";
    this.shown = true;
    return this.serversHtml(id) || EngineRowPart.html({ id: "server", title: escapeHtml(t("enginesMachinesTitle")), body: `<p class="engine-ids-none" dir="auto">${escapeHtml(this.none())}</p>` });
  }

  /** The board's group of the engine on each machine: its strip and the models it holds, or its strip named missing where a cell of the machine runs in it and
   *  the machine does not report it. */
  serversHtml(id) {
    return this.nodes().map((n) => {
      const engines = (n.engines || []).filter((one) => one.kind === id), servers = (n.servers || []).filter((one) => engineRunnerOf(one)?.id === id);
      const group = nodeEngineGroupsHtml({ ...n, engines }, servers);
      return group && EngineRowPart.html({ id: `server:${escapeHtml(n.id)}`, title: IsolatedWords.html("engineRowServer", { machine: n.name || n.id }),
        body: `<div class="node-launchers">${this.admin() ? group : group.replace(MachineEngines.BUTTON, "")}</div>` });
    }).join("");
  }

  nodes() { return this.state === "read" ? topology.nodes || [] : []; }

  /** Why there is no server to show. */
  none() {
    if (this.state !== "read") return this.state === "failed" ? `${t("enginesMachinesUnread")} ${this.error}` : t("enginesMachinesReading");
    return t(this.nodes().length ? "enginesMachineNotReported" : "headerMachinesNone");
  }

  /** A press on a control of the board's drawing. */
  clicked(target) {
    const press = target.closest(MachineEngines.CONTROL);
    if (!press) return false;
    const said = press.dataset, draw = () => this.paint();
    if (said.engineServe) void serveEngineButton(press, draw);
    else if (said.engineAct) void actOnEngineButton(press, draw);
    else if (said.engineReserve) void reserveEngineButton(press, { draw, read: () => this.read() });
    else {
      press.disabled = true;
      void setEngineModelExposed(said.engineExpose, said.engineKind, said.engineModel, said.engineExposed !== "1", draw);
    }
    return true;
  }
}
