import { CaravanIcon } from "./caravan-icons.js";
// Routing (the owner, 2026-10-12): clients, pools and models in columns, joined by cables — the mockup the owner approved
// ("I like such mockups. Build them.").
//
// The owner, 2026-10-27: "every client we make has every model and every pool; the pools pass for models of their own; sets
// seem not to be needed; on a client we set which models or pools it may NOT have; the cables show only when we draw them, OR
// when a block is selected, OR when requests run". So three columns, and of the mockups the owner chose В2: Clients, «What is
// called» — on its top «Напрямую», pinned, a row for each model a client calls without a pool now (all of them, the owner: "let
// all be seen") — then the pools, and Models. A client's `GET /v1/models` lists every pool, then every model that runs, but what
// is blocked for it (rust/crates/rules/src/entry_models.rs); a client's card says how many it sees and what is blocked for it, and its
// "＋ Block" opens the window that blocks or unblocks a source whole, a model or a pool (option А). No cable crosses a column: a
// client's runs to a pool or to its «Напрямую» row, a pool's row and a «Напрямую» row run on to their model.
//
// "In a pool only the list of the models on the right is gathered, a row added by "+" in the pool; each row gives one more
// output, and that output is cabled to the model on the right": a pool is its rows in order, each a subscription's model or a
// machine's model (rust/crates/rules/src/cloud_pools.rs), tried from the top (rust/crates/proxy/src/pool_steps/mod.rs). "The limit bars belong not on
// the pool but on the models themselves, on the right": a subscription model's two levels hold in every pool whose row names it
// (rust/crates/rules/src/usage_limits.rs).
//
// The board draws the controller's reading and works out nothing of its own: what a client sees and is blocked from (`models`,
// `deny`, `entryModels`, `denyChoices`), what it called over three days (`calls`), what each row is cabled to, which row served
// last and why the others did not (the proxy's word, `poolsRuntime`). A pool's row is cabled by carrying an output's dot onto a
// model, and cut by a click on its cable; a new row by carrying a "＋" row from any point of it. A row is carried by its grip to
// another place (step-carry.js). A pool's settings — the window it states to its clients — open under its rows. A client's strip
// links what the client gets for its own GET questions, asked with its key by the controller. "Show only the models I added"
// (the owner, 2026-10-12): an account's card holds the models added to it with "＋ model", not every model the account offers
// (rust/crates/rules/src/cloud_models.rs). The account itself is set up on the main board (provider-glances.js).
//
// The reader block (static/js/reader-block.js) is the part of the Pools column that names a model for a picture none of any
// pool's rows can take: one row for the whole board, the name the operator gave it, and the word the rule answered for that
// name. The board draws the word it is given (`top.reader.answer`, from `Reader::word()`) and works out no state of its own;
// its row has an output dot and no input dot, and its cable — drawn at rest, because a wiring is what was named and not a
// path a request has run through — goes to the model card the name resolves to. A click on that cable writes the absence back.
import { BOARD_CLOCK } from "./board-clock.js";
import { CableFlow } from "./cable-flow.js";
import { ConsumerCards } from "./consumers.js";
import { EntryClients } from "./entry-clients.js";
import { appConfirm } from "./dialogs.js";
import { cloudApiIssuesHtml } from "./cloud.js";
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { GroupSwitches } from "./group-switches.js";
import { LimitWindow } from "./limit-window.js";
import { OutputCells } from "./output-cells.js";
import { PoolCards } from "./pools.js";
import { PoolDock } from "./pool-dock.js";
import { PoolEdits } from "./pool-edits.js";
import { PoolFlow } from "./pool-flow.js";
import { PoolLive } from "./pool-live.js";
import { PoolPanel } from "./pool-panel.js";
import { PoolParts } from "./pool-parts.js";
import { PoolReading } from "./pool-reading.js";
import { PoolReveal } from "./pool-reveal.js";
import { PoolCard, ProxyLine, StraightBlock } from "./pool-rows.js";
import { MachineTiles } from "./pool-tiles.js";
import { ReaderBlock } from "./reader-block.js";
import { JOB_LABELS, JOB_MARKS } from "./model-jobs.js";
import { ModelPanel } from "./model-panel.js";
import { ModelQueue } from "./model-queue.js";
import { ClientNameSettings } from "./client-name-settings.js";
import { ModelQueueSettings } from "./model-queue-settings.js";
import { localOutputGroups } from "./routers.js";
import { ServerOrder } from "./server-order.js";
import { setTopology, topology, ui } from "./state.js";
import { OwnClick, StepCarry } from "./step-carry.js";
import { ACTIVITY_SEEN } from "./topology-activity.js";
import { flushPendingTopologyRender, pressHeld, renderTopology } from "./topology-render.js";
import {
  READING_LANDED,
  fetchModelSpeeds,
  fetchSubscriptionUsage,
  fetchUpstreamErrors,
  modelSpeedHtml,
  previewSwitchLevel,
  saveSwitchLevel,
  subscriptionMetersHtml,
  subscriptionUsageHtml,
  switchDrag,
  toggleSubBanner,
  toggleUpstreamErrors,
  upstreamErrorsHtml,
} from "./usage-stats.js";
import { UnreadLists } from "./unread-lists.js";
import { api, copyText, escapeHtml, toast } from "./utils.js";
export class PoolBoard {
  constructor({ call = api, notify = toast, confirm = appConfirm, apply = null, copy = copyText, win = globalThis, doc = globalThis.document,
    agents = () => ui.latestSystemMonitor?.latest?.agentProxies?.agents, now = () => Date.now(),
    slots = () => ui.latestSystemMonitor?.latest?.agentProxies?.slotTotals,
    onDemand = () => ui.latestOnDemand, refresh = async () => {}, reread = async () => {}, silence = { since: null } } = {}) {
    this.call = call;
    this.agents = agents;          // the monitor's rows of requests, by client id: what the cables' drops are read from (pool-flow.js)
    this.slots = slots;            // the slots the proxy counted for each upstream, by its group: how many a model's queue serves at once
    this.onDemand = onDemand;      // the last reading of the on-demand groups: why a local model's requests wait (issue #304)
    this.refresh = refresh;        // the groups read again, and the machines: after a group was switched on from here (main.js binds both)
    this.reread = reread;
    this.silence = silence;        // whether the controller answers, and since when it does not (poll-pace.js ControllerSilence, bound by main.js)
    this.now = now;
    this.notify = notify;
    this.copy = copy;
    this.confirm = confirm;
    this._apply = apply;
    this.win = win;
    this.doc = doc;
    this.top = null;               // the topology the last drawing read
    this._sources = null;          // the order of the Models column's cards — made when the column first asks (see `get sources`)
    this.root = null;              // the page's container the board is drawn into (mount)
    this.expanded = new Set();     // "m:<machine>": the machines whose every model is shown
    this.picking = null;           // the account whose "＋ model" is open: {accountId, query}
    this.scroll = null;            // where the board stood scrolled when the page drew it last: {top, left}
    this.history = new Set();      // the pools whose switch history is open
    this.settings = new Set();     // the pools whose "Pool settings" are open
    this.tests = new Set();        // the clients (by id) whose "Test as the client" is open
    this.probe = null;             // a client's test request in its window: {id, label, path, model, busy | result | error}
    this.probeModel = new Map();   // client id → the model of its set its tests name (the first, until chosen)
    this.catalogues = new Map();   // usage account id → {models, fetchedAt} | {loading: true} | {error}
    this.drag = null;              // a cable being drawn: {kind, from, dot, pointerId}
    this.drops = [];               // the cables the last drawing could not place, and why
    this.flowDrawn = "";           // what the last drawing lit (PoolFlow signature): a reading that would light the same is skipped
    this.flowing = new Set();      // the dots the last drawing ringed, the ends of the cables that carry a request
    this.carry = null;             // who carries a row to another place (StepCarry, made on mount)
    this.cardCarry = null;         // who carries a client's, set's or pool's card to another place (made on mount)
    this.trace = null;             // the path lit on the board: {key, pinned} — a card's cables up to its clients and down to its models
    this.left = null;              // the card the pointer has just left: the panel below still tells of it for a moment (`point`)
    this.leftTimer = 0;
    this.chooser = null;           // the targets a click on an output lists: {kind, from, query, x, y}
    this.denying = null;           // the window of what is blocked for a client: {id, query}
    this.ticks = [];               // its boxes ticked and not answered yet, in their order: {id, key, on}
    this.moveKept = new Set();     // the twins the window of the move keeps, by id: unticked, they are not deleted
    this.pending = false;          // a drawing asked for while something was held
    this.pressWait = null;         // the next look whether the button that is down was let go (`pressed`)
    this.told = new WeakMap();     // a field of the page → what it held when it was sent last
    this._dock = null;             // the panel below the columns (see `get dock`)
    this.revealTimer = 0;          // the wait before the board follows the path of the card the pointer rests on (pool-reveal.js)
    this.userScrolled = -Infinity; // when the person last scrolled with a wheel or a finger: the board leaves the scrolling to them for a while
    this.pointer = { x: 0, y: 0 }; // where the pointer was last
    this.settling = null;          // the pointer's place while the board scrolled across under it: the cards that pass under a still pointer are not pointed at
    // The pool's own doors — its deletion with what holds it, its order, its name — are the
    // pool cards' (pools.js): one way to do each, for both pages.
    this._actions = null;
    // The models' queue: its two settings, one for every model (model-queue-settings.js).
    this._queue = null;
    this._clientName = null;
    this.policySaved = Promise.resolve();   // the last of the fields let go that are saved as the proxy's policy (`savePolicy`)
    this._live = null;             // the parts of the page the monitor's beat writes over in their place (pool-live.js)
    this._switches = null;         // «Switch on» of the on-demand groups on the cards' tiles (group-switches.js)
    this.ends = [];                // where the ends of the drawn cables stood: [the dot, its left, its top]
    this.onMove = (event) => this.follow(event);
    this.onUp = (event) => this.release(event);
    this.onKey = (event) => { if (event.key === "Escape" && this.drag) this.endDrag(); };
  }

  // ── the board's own helpers: made the first time they are asked for ─────────────────────────────
  // `POOL_BOARD` is built while pool-board.js evaluates, and every class below belongs to a module of the import ring that leads
  // back into pool-board.js. A `new X()` in the constructor read that class at the moment the ring was entered; a page that enters
  // the ring from the other side — booting `pool-dock.js` or `server-order.js` first — has not finished reading
  // the class it is told to build, and the whole page dies at "Cannot access 'PoolDock' before initialization". That is the trap
  // that killed the board on 2026-11-20 (93d2bcae), and it is what `scripts/test_js_boot.py` boots every module for. Made once on
  // first use and then kept: each of these holds what the page wrote into it — the order of the cards, which window is open — so
  // building a second one would throw the first's away, and the late answer is the same object the early one would have given.
  get sources() { return this._sources ??= new ServerOrder(); }
  get dock() { return this._dock ??= new PoolDock(); }
  get actions() {
    return this._actions ??= new PoolCards({ call: this.call, notify: this.notify, confirm: this.confirm, apply: (top) => this.applied(top), read: () => this.know(topology) });
  }
  get queue() { return this._queue ??= new ModelQueueSettings({ call: this.call, notify: this.notify }); }
  get clientName() { return this._clientName ??= new ClientNameSettings({ call: this.call, notify: this.notify }); }
  get live() { return this._live ??= new PoolLive(); }
  get switches() {
    return this._switches ??= new GroupSwitches({ doc: this.doc, read: () => this.onDemand(), admin: () => ui.accountRole === "admin",
      write: (path, body) => this.call(path, { method: "POST", body }), refresh: () => this.refresh(), reread: () => this.reread(), redraw: () => this.paintLive() });
  }

  // While a cable is carried, a row is carried or its order saved, or a level's handle is held,
  // the page must not be drawn anew: the drawing would drop what the pointer holds
  // (topology-render.js, topologyInteractionActive).
  get busy() {
    return !!this.drag || !!this.carry?.busy || !!this.cardCarry?.busy || !!switchDrag.active;
  }

  // Whether a button of the page is down. Drawn anew, it is another element when the hand lets go, and the click never comes: so the drawing waits for the hand, the
  // answer's as the beats' (topology-render.js; issue #772). Nothing says of every press that it ended: the page looks again, every PRESS_LOOK ms.
  static PRESS_LOOK = 60;
  pressed() {
    if (!pressHeld()) return false;
    this.pressWait ??= (this.win?.setTimeout?.bind(this.win) || setTimeout)(() => { this.pressWait = null; this.rested(); }, PoolBoard.PRESS_LOOK);
    return true;
  }

  // The controller's answer → the page, which knows at once what it says, and draws itself anew: now, or once nothing is held or typed, by the newest it knows then.
  applied(top) {
    if (this._apply) { this._apply(top); return; }
    if (top) setTopology(top);
    this.pending = this.busy || this.unsent() || this.pressed();
    if (this.pending) this.know(topology); else renderTopology();
  }

  // The hand is empty and every order answered: what waited is drawn once, by the newest known.
  rested() {
    if (this.pressed()) return;
    if (this.pending && !this.busy && !this.typing()) { this.pending = false; renderTopology(); }
    this.settled();
  }

  // The one picture the board draws and its cards' actions save from: with one of their own, behind a page written in place, a carried order was lost (issue #764).
  know(top) {
    this.top = top || {};
    this.sources.read(this.top);
    this.actions.set({ pools: this.top.pools || [], board: this.top });
  }

  // ── what the drawing reads ──────────────────────────────────────────

  runtime() {
    return this.top?.poolsRuntime || { available: false, pools: {}, events: [] };
  }

  account(id) { return PoolReading.account(this.top, id); }

  // Routing's router: its outputs are the machines' models and the engines', one per `mm:<hash>` and `eng:<id>`, and the
  // pools', `cb:<pool>` (rust/crates/admin/src/proxies/config/outputs.rs). A cell is no output of its own since 2026-11-07:
  // it is a copy of its machine's model.
  router() {
    const routers = this.top?.routers || [];
    return routers.find((r) => r.id === "router:default") || routers[0] || { outputs: [] };
  }

  cells() {
    return new OutputCells(this.top, this.router());
  }

  // The machines with their local outputs, each named as Routing names a machine: a machine stands in the column by the models
  // of its entry (1.3.506) and of its engines, by name. Until 2026-11-07 a cell was an output of its own (`srv:<port>`) and
  // stood here by its port where a pool's row still named it (1.3.655); now it is a copy of its machine's model, and a machine
  // whose scout lists no models stands here by its engines' models alone, if it has any.
  machines() {
    return localOutputGroups(this.router().outputs || []);
  }

  output(id) { return PoolReading.output(this.machines(), id); }

  static key(target) { return PoolParts.key(target); }

  // Target key → the names of the pools whose rows name it, in the pools' order.
  static uses(pools) {
    const map = new Map();
    for (const pool of pools || []) {
      for (const row of pool.steps || []) {
        const key = PoolBoard.key(row);
        if (!key) continue;
        if (!map.has(key)) map.set(key, []);
        const name = String(pool.name || pool.id);
        if (!map.get(key).includes(name)) map.get(key).push(name);
      }
    }
    return map;
  }

  // The models an account's card shows (the owner, 2026-10-12: "only the ones I added"): the ones
  // added to it, in the order they were added, then any a pool's row names that the list lacks — a
  // row's cable needs a model to land on, and one left out would be dropped without a word.
  static shown(added = [], named = []) {
    const out = [];
    for (const model of [...added, ...named]) if (model && !out.includes(model)) out.push(model);
    return out;
  }

  // How many models "＋ model" lists at once: OpenRouter's list has hundreds, and the search finds the rest.
  static PICK_ROWS = 60;

  // What "＋ model" offers: the account's chat models not on its card yet — those whose id or name
  // holds what was typed, in any case — at most PICK_ROWS of them, and what the rest count. When the
  // search finds none, what was typed is offered as it is: a list lags behind its provider (offered
  // beside models found, a part of an id read as a model of its own). `chat` counts the
  // list's chat models and `free` the ones left to add before the search: a list with none and a
  // list all on the card are two facts, said apart.
  static candidates(catalogue, shown = [], query = "", limit = PoolBoard.PICK_ROWS) {
    const typed = String(query || "").trim();
    const want = typed.toLowerCase();
    const chat = (catalogue?.models || []).filter((m) => m && m.chat && m.id);
    const free = chat.filter((m) => !shown.includes(String(m.id)));
    const found = want ? free.filter((m) => `${m.id} ${m.name || ""}`.toLowerCase().includes(want)) : free;
    const known = shown.includes(typed) || free.some((m) => String(m.id) === typed);
    return { models: found.slice(0, limit), more: Math.max(0, found.length - limit), typed: typed && !known && !found.length ? typed : "",
      free: free.length, chat: chat.length };
  }

  // A model's window as the list says it: tokens in thousands; none said — nothing.
  static windowText(tokens) {
    const n = Number(tokens);
    return n > 0 ? `${Math.round(n / 1000)}K` : "";
  }

  // A cable between two points: it leaves its output going right and enters its input from the left.
  static curve(a, b) {
    const dx = Math.max(40, (b.x - a.x) / 2);
    const n = (v) => Math.round(v * 10) / 10;
    return `M ${n(a.x)} ${n(a.y)} C ${n(a.x + dx)} ${n(a.y)}, ${n(b.x - dx)} ${n(b.y)}, ${n(b.x)} ${n(b.y)}`;
  }

  // A row as the windows name it: its model and where it stands, or that it has no cable.
  rowName(row) {
    if (row?.kind === "account") {
      const account = this.account(row.accountId);
      return `${row.model} · ${account?.name || row.accountId}`;
    }
    if (row?.kind === "output") {
      const found = this.output(row.output);
      return found ? PoolParts.outLabel(found.out, this.cells()) : String(row.output);
    }
    return t("poolNotConnected");
  }

  // The levels of one subscription model: its own pair, or the pair of a model nobody set — the
  // controller's default, never one of the page's. No reading from the controller, no handles:
  // `max` 0 draws none (usage-stats.js, subscriptionLimitRowHtml).
  levelsOf(accountId, model) {
    const levels = this.top?.modelLevels || {};
    const own = levels.set?.[accountId]?.[model];
    return { ...(own || levels.default || { stopAt: {}, switchAt: {} }), max: Number(levels.max || 0) };
  }

  // What a key's model does, as the controller keeps the operator's word (`modelJobs`,
  // rust/crates/rules/src/cloud_models.rs, 1.3.631): `said` — its jobs, empty when nobody said; `offered` — the jobs it may
  // be said to do. null when there is nothing to say: the account's type fixes the work (a subscription, an Anthropic key),
  // or the controller says nothing of words at all — then no field and no mark, never a guess.
  workOf(accountId, model) {
    const jobs = this.top?.modelJobs;
    if (!jobs || jobs.fixed?.[accountId]) return null;
    return { said: [...(jobs.set?.[accountId]?.[model] || [])], offered: [...(jobs.offered || [])] };
  }

  // What one drawing of the page, or one beat of it, reads of the machines and their models (pool-reading.js).
  reading() {
    return new PoolReading({ top: this.top, router: this.router(), machines: this.machines(), said: this.onDemand(), heard: this.controllerNow(this.onDemand()?.at), now: this.controllerNow(),
      queues: this.queues(), slots: (key) => this.slotsOf(key), uses: PoolBoard.uses(this.top?.pools || []), closed: EntryClients.closedBy(ConsumerCards.of(this.top)),
      flow: this.flowNow() });
  }

  // The parts of the columns that change while a person looks at them, by their marks (`data-pb-live`, pool-live.js), each with what draws it: a drawing
  // of the whole puts them on the page, and the monitor's beat writes over those that read otherwise since. The panel below is one more (`paintDock`).
  parts(reading) {
    return new Map([[StraightBlock.LIVE, () => new StraightBlock({ rows: this.directRows(), clients: ConsumerCards.of(this.top), reading }).html()],
      [ProxyLine.LIVE, () => new ProxyLine(reading).html()],
      ...(this.top?.pools || []).map((pool) => [PoolCard.live(pool), () => new PoolCard(reading.steps(pool)).html()]),
      ...reading.machines.map((group) => [MachineTiles.live(group), () => this.machineHtml(group, reading)])]);
  }

  // The controller's moment, seconds: the groups', the machines' and the proxy's moments are its own, and the page's clock may be off (`BOARD_CLOCK`). Once it
  // does not answer, that is the moment it fell silent at (issue #772): what stands on the page is of then, and no wait is counted on.
  controllerNow(at = this.silence.since ?? this.now()) { return at / 1000 + BOARD_CLOCK.offset; }

  // ── reading what the drawing needs ──────────────────────────────────

  // An account's catalogue, read once a page: the step window's reading (GET
  // /api/cloud-accounts/catalogue). None yet — null, and the card says it is being read.
  catalogue(owner) {
    const entry = this.catalogues.get(owner);
    if (entry) return entry;
    this.catalogues.set(owner, { loading: true });
    Promise.resolve()
      .then(() => this.call(`/api/cloud-accounts/catalogue?id=${encodeURIComponent(owner)}`))
      .then((res) => this.catalogues.set(owner, { models: Array.isArray(res?.models) ? res.models : [], fetchedAt: res?.fetchedAt ?? null }))
      .catch((err) => this.catalogues.set(owner, { error: String(err?.message || err) }))
      .finally(() => this.redraw());
    return this.catalogues.get(owner);
  }

  // A subscription's limits, read the main board's way (usage-stats.js); the board is drawn anew
  // when a reading lands (READING_LANDED, registered on mount) — a read the cache skips lands nothing.
  readUsage(owner) {
    Promise.resolve(fetchSubscriptionUsage(owner)).catch(() => {});
  }

  // ── drawing ─────────────────────────────────────────────────────────

  // The page draws the board whole (renderTopology): where the box about to be replaced, and each column in it (1.3.548), was scrolled to is the new one's on mount.
  html(top = topology) {
    this.know(top);
    const box = this.root?.querySelector?.("[data-pb-root]");
    this.keyboard = PoolLive.addressOf(this.doc?.activeElement, this.root);
    this.scroll = box ? { top: Number(box.scrollTop) || 0, left: Number(box.scrollLeft) || 0, columns: PoolBoard.columnScrolls(this.root) } : null;
    return `<div class="pb" data-pb-root data-t="pool-board">${this.inner()}</div>`;
  }

  // Where each column stands, by the mark it is known by (`data-pb-scroll`), and the same given back to
  // the columns of a board drawn anew: a drawing replaces them, and a column scrolled down to a card would
  // go back to its top with every reading that lands.
  static columnScrolls(root) {
    const tops = {};
    for (const col of root?.querySelectorAll?.("[data-pb-scroll]") || []) tops[col.dataset.pbScroll] = Number(col.scrollTop) || 0;
    return tops;
  }

  static scrollColumns(root, tops) {
    for (const col of root?.querySelectorAll?.("[data-pb-scroll]") || []) {
      const top = Number(tops?.[col.dataset.pbScroll]) || 0;
      if (!top) continue;
      col.scrollTop = top;
      // At once, not with the scroll event that follows: a column drawn anew would show its head without the strip for a frame.
      col.classList?.add("scrolled");
    }
  }

  inner() {
    return `<div class="pb-cols" data-pb-cols>
      <section class="pb-col" data-t="pb-clients">${this.clientsHtml()}</section>
      <section class="pb-col" data-pb-pools-drop data-pb-drop-hint="${escapeHtml(t("pbDropNewPool"))}" data-t="pb-pools">${this.poolsHtml()}</section>
      <section class="pb-col" data-t="pb-models">${this.modelsHtml()}</section>
      <svg class="pb-cables" data-pb-cables data-t="pb-cables" aria-hidden="true"></svg>
      <svg class="pb-cables pb-live-layer" data-pb-live-layer aria-hidden="true"></svg>
    </div>${this.live.keep(PoolDock.LIVE, this.dockHtml())}${this.probeHtml()}${this.chooserHtml()}${this.denyHtml()}${this.moveHtml()}`;
  }

  head(title, button) {
    return `<div class="pb-col-head"><span>${escapeHtml(title)}</span>${button}</div>`;
  }

  // A column is its head, which stays where it is, and under it its body: the list of its cards, which is what scrolls and
  // is the mark the scroll is kept by (`data-pb-scroll`) across drawings. The owner, 2026-10-18: "the headings outside the area
  // I scroll, shown always — it is not pretty when I scroll a column down": until 1.3.573 the head was the first child of the
  // scrolling column and stuck to its top, so the cards passed under it. The cards that can be put in another order name the list
  // they are carried in (`data-pb-list`); a column with nothing to carry has no such list.
  static column(key, head, body, { list = true } = {}) {
    return `${head}<div class="pb-col-body"${list ? ` data-pb-list="${key}"` : ""} data-pb-scroll="${key}">${body}</div>`;
  }

  // A card in its column's list: the seat it is carried from (StepCarry, `cardCarry`) — it stays as
  // the empty place while the card travels, by the card's grip in its head (PoolParts.gripHtml).
  static seat(id, html) {
    return `<div class="pb-seat" data-pb-seat="${escapeHtml(String(id))}">${html}</div>`;
  }

  // Clients and subscriptions are added on the main board (the owner, 2026-10-12): Routing's columns of clients and of models
  // have no "＋" of their own; it connects what is there. The built-in clients stand first, in their kinds' order
  // (ConsumerCards.of), with no seat: they stand first whatever the order, and a grip would offer to carry one where it cannot
  // stay. Since 1.3.675 they are clients as any other — no line under them, the same card.
  clientsHtml() {
    // The head says the name the cloud providers see, and opens its field at the top of the column. The name is in the clients' file, as the whole policy is.
    const policy = this.top?.proxyPolicy, said = (drawn) => this.unread.whenKnown("clients", drawn);
    const head = this.head(t("topologyClientsSection"), said(this.clientName.buttonHtml(policy))), entry = said(this.clientName.panelHtml(policy)) + this.entryHtml();
    const cards = ConsumerCards.of(this.top).map((c) => (EntryClients.builtin(c) ? this.clientHtml(c) : PoolBoard.seat(c.id, this.clientHtml(c)))).join("");
    return PoolBoard.column("clients", head, entry + this.unread.over("clients", cards || `<p class="pb-empty" data-t="pb-no-clients">${t("pbNoClients", {}, true)}</p>`));
  }

  // The lists whose files the caravan has not read, each said where it stands (unread-lists.js).
  get unread() { return new UnreadLists(this.top); }

  // A client's card says who it is, how many of the caravan's models it sees and whether it was refused, and what it is closed
  // to (the owner, 2026-10-27, option А: "chips on the card, and a window to choose"): a chip for each refusal and "＋ Block"
  // that opens the window (denyHtml). Its address, links, tests and errors are in the strip below while the card is pointed at
  // or pinned. The dot at its right edge is where its cables leave from: no cable is drawn from it by hand — a client calls what
  // it names, and every pool and model is open to it.
  clientHtml(c) {
    const id = escapeHtml(String(c.id || ""));
    const builtin = EntryClients.builtin(c);
    const paused = ["paused", "drain"].includes(String(c.mode || "open"));
    const missed = PoolBoard.missBadge(c);
    const badge = missed ? `<span class="pb-miss-badge" data-t="pb-client-misses-badge" title="${escapeHtml(t("pbClientMisses"))}">${CaravanIcon.html("warn")} ${escapeHtml(missed)}</span>` : "";
    const deny = EntryClients.denied(c);
    const sees = EntryClients.sees(c, this.top?.entryModels);
    const name = escapeHtml(String(c.label || ""));
    const chips = deny.map((key) => {
      const label = this.denyLabel(key);
      return `<span class="pb-chip pb-deny-chip${label.gone ? " gone" : ""}" data-t="pb-deny-chip" data-t-id="${escapeHtml(key)}" title="${escapeHtml(label.title)}">${CaravanIcon.html("blocked")} ${escapeHtml(label.name)}</span>`;
    }).join("");
    return `<article class="pb-card pb-client${builtin ? " builtin" : ""}${paused ? " paused" : ""}" data-pb-client="${id}" data-pb-node="client:${id}" data-t="pb-client" data-t-id="${id}" data-t-state="${builtin ? "builtin" : deny.length ? "closed" : "open"}"${builtin ? ` data-builtin="${escapeHtml(EntryClients.kind(c))}"` : ""}>
      ${builtin ? "" : PoolParts.gripHtml()}<span class="pb-client-name" title="${name}">${name}</span>
      ${builtin ? `<span class="pb-chip pb-builtin" data-t="pb-client-builtin" title="${escapeHtml(ConsumerCards.words(c).title)}">${escapeHtml(t("consumerBuiltinChip"))}</span>` : ""}
      <span class="pb-key" title="${escapeHtml(t("consumerKeyTitle"))}">${CaravanIcon.html("key")} …${escapeHtml(String(c.keyTail || ""))}</span>
      <span class="pb-dot out anchor" data-pb-anchor aria-hidden="true"></span>
      <span class="pb-client-sub"><span class="pb-client-count" data-t="pb-client-count" data-t-state="${sees}">${escapeHtml(ConsumerCards.seesText(c, this.top?.entryModels))}</span>${badge}</span>
      <span class="pb-client-deny" data-t="pb-client-deny">${chips}<button class="pb-deny-add" type="button" data-pb-deny-open data-t="pb-deny-open" title="${escapeHtml(t("pbDenyAddTitle", { name: String(c.label || "") }))}">${CaravanIcon.html("add")} ${escapeHtml(t("pbDenyAdd"))}</button></span>
    </article>`;
  }

  // A refusal's key as a chip says it (ClientDeny): a pool, a model or a source — an account or a machine — by the name the board
  // shows it by. A key whose pool, model or source the board no longer has is said as gone: it closes nothing, and the operator
  // takes it off in the window.
  denyLabel(key) {
    const [kind, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    const choices = this.top?.denyChoices;
    if (kind === "pool") {
      const pool = (this.top?.pools || []).find((x) => String(x.id) === id);
      return pool ? { name: String(pool.name || pool.id), title: t("pbDenyPool", { name: String(pool.name || pool.id) }) } : this.unfound(key);
    }
    if (kind === "model") {
      const model = (choices?.models || []).find((m) => m.key === key);
      return model ? { name: model.name, title: t("pbDenyModel", { name: model.name }) } : this.unfound(key);
    }
    if (kind === "account" || kind === "host") {
      const name = this.sourceName(key);
      return name ? { name, title: t("pbDenySource", { name }) } : this.unfound(key);
    }
    return PoolBoard.gone(key);
  }

  // A key nothing on the board answers to is gone — unless the controller does not know what there is to block (`denyChoices`): then the key stands as it is
  // written, and nobody is told to take off a block that may be in force.
  unfound(key) {
    return this.top?.denyChoices ? PoolBoard.gone(key) : { name: String(key).slice(String(key).indexOf(":") + 1), title: t("pbDenyUnread") };
  }

  static gone(key) {
    return { name: t("pbDenyGone"), title: t("pbDenyGoneTitle", { key: String(key) }), gone: true };
  }

  // A source a refusal names, by the name the board shows it by: an account by its name, a machine by its card's — "" for one
  // the board does not have.
  sourceName(key) {
    const [kind, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    if (kind === "account") {
      const account = this.account(id);
      return account ? String(account.name || account.id) : "";
    }
    if (kind === "host") {
      const group = this.machines().find((g) => (g.outs || []).some((o) => String(o.hostId || "") === id));
      return group ? String(group.name ?? id) : (((this.top?.denyChoices?.sources) || []).includes(key) ? id : "");
    }
    return "";
  }

  // How many times the client was answered with an error over the journal's days, as far as the lines
  // the card keeps say — "+" when lines were cut off, so at least that many. None — no badge.
  static missBadge(c) {
    const n = (c?.misses?.items || []).reduce((sum, m) => sum + (Number(m.count) || 0), 0);
    return n ? `${n}${Number(c.misses.more) > 0 ? "+" : ""}` : "";
  }

  // The address the entry gave its clients, said once under the column's head, with ⧉ (the owner,
  // 2026-10-13: the same address stood on all four cards): without its scheme — the column is narrow, the
  // hint names it whole and ⧉ copies it whole. Without the entry there is no address.
  entryHtml() {
    const base = String(this.top?.entry?.url || "");
    if (!base) return "";
    return `<div class="pb-entry" data-t="pb-entry"><span class="pb-client-url" title="${escapeHtml(`${t("consumerEntryTitle")}: ${base}`)}">${escapeHtml(base.replace(/^https?:\/\//i, ""))}</span>`
      + `<button class="pb-tool" type="button" data-pb-copy-url data-t="pb-client-copy" title="${escapeHtml(t("consumerCopyEntry"))}" aria-label="${escapeHtml(t("consumerCopyEntry"))}">${CaravanIcon.html("copy")}</button></div>`;
  }

  // What a client gets there (the owner, 2026-10-12: "links on each client's card, to get the same data the
  // client gets"): its two questions by GET — the model list, and one model — each opening what the entry answers
  // its key. The controller asks with the key (GET /api/consumers/ask): the page never holds one, and a link to the
  // entry itself would only be refused for want of it. The model is the one its tests name, chosen in the list
  // beside it: since 1.3.675 a client sees every model, and a link for each was a column of twenty. Without the entry
  // there is nothing to ask; with no model to see, no model to name. They stand in the strip below.
  asksHtml(c) {
    if (!String(this.top?.entry?.url || "")) return "";
    const ask = (path, id) => `<a class="pb-ask" href="${escapeHtml(`/api/consumers/ask?routeId=${encodeURIComponent(String(c.id))}&path=${encodeURIComponent(path)}`)}"`
      + ` data-t="pb-client-ask" data-t-id="${id}" title="${escapeHtml(t("pbClientAskTitle"))}">${escapeHtml(path)}</a>`;
    const model = this.probeModelOf(c);
    return `<div class="pb-client-asks" data-t="pb-client-links">${ask("/v1/models", "list")}${this.probeModelHtml(c, (c.models || []).map(String))}`
      + `${model ? ask(`/v1/models/${model}`, "model") : ""}</div>`;
  }

  // The work a client asks for by POST, each a test the controller sends as the client: the paths
  // are the controller's table (topology.clientProbes), the one that sends them, naming the model chosen
  // beside the GET links (asksHtml). Shut under "Test as the client" until opened —
  // six buttons are four lines of the narrow card — and kept open while the board is drawn again.
  probesHtml(c) {
    const table = this.top?.clientProbes || [];
    if (!table.length) return "";
    const open = this.tests.has(String(c.id));
    const head = `<button class="pb-tests-head${open ? " open" : ""}" type="button" data-pb-tests aria-expanded="${open}" data-t="pb-client-tests">`
      + `${escapeHtml(t("pbProbeRow"))}</button>`;
    if (!open) return head;
    const buttons = table.map((p) => `<button class="pb-probe-btn" type="button" data-pb-probe="${escapeHtml(String(p.path))}"`
      + ` data-t="pb-client-probe" data-t-id="${escapeHtml(String(p.path))}" title="${escapeHtml(t(p.paid ? "pbProbePaidTitle" : "pbProbeTitle"))}">`
      + `${escapeHtml(String(p.path).replace(/^\/v1\//, ""))} ${CaravanIcon.html("active")}</button>`).join("");
    return `${head}<span class="pb-client-probes">${buttons}</span>`;
  }

  // Which of the models the client sees its tests and its GET link name: a choice when it sees more than one.
  probeModelHtml(c, models) {
    if (models.length < 2) return "";
    const chosen = this.probeModelOf(c);
    return `<select class="pb-probe-model" data-pb-probe-model data-t="pb-client-probe-model" aria-label="${escapeHtml(t("pbProbeModel"))}" title="${escapeHtml(t("pbProbeModel"))}">`
      + models.map((m) => `<option value="${escapeHtml(m)}"${m === chosen ? " selected" : ""}>${escapeHtml(m)}</option>`).join("") + "</select>";
  }

  // The model a client's test names: the one chosen while the client still sees it, else the first.
  probeModelOf(c) {
    const models = (c?.models || []).map(String);
    const chosen = this.probeModel.get(String(c?.id));
    return models.includes(chosen) ? chosen : (models[0] || "");
  }

  // What the client asked and was answered with an error over the last 30 days (the owner,
  // 2026-10-12: "to see, say, that it asked /api/show"): the controller's reading of the proxy's
  // journal (rust/crates/admin/src/cloud/misses.rs), newest first, the rest counted. No errors, or no
  // reading — no list: the card stays as clean as Routing's other cards.
  missesHtml(c) {
    const items = c?.misses?.items || [];
    if (!items.length) return "";
    const lines = items.map((m) => `<li class="pb-miss" data-t="pb-client-miss" title="${escapeHtml(t("pbClientMissTitle", { reason: String(m.reason || "—") }))}">`
      + `<code>${escapeHtml([m.method, m.path].filter(Boolean).join(" "))}</code> <b>${escapeHtml(String(m.status))}</b>`
      + ` <span>×${escapeHtml(String(m.count))} · ${escapeHtml(PoolBoard.when(m.last))}</span></li>`).join("");
    const more = c.misses.more ? `<li class="pb-miss-more">${escapeHtml(t("pbClientMissesMore", { n: String(c.misses.more) }))}</li>` : "";
    return `<div class="pb-client-misses" data-t="pb-client-misses"><span class="pb-misses-head">${CaravanIcon.html("warn")} ${escapeHtml(t("pbClientMisses"))}</span><ul>${lines}${more}</ul></div>`;
  }

  // A moment of the journal as a card says it: day, month and time, in the page's language.
  static when(seconds) {
    const n = Number(seconds);
    return n > 0 ? Dating.of(lang).moment(n) : "—";
  }

  // An answer's size and time as the window says them.
  static size(bytes) {
    const n = Number(bytes) || 0;
    return n < 1024 ? `${n} B` : n < 1048576 ? `${Math.round(n / 102.4) / 10} KB` : `${Math.round(n / 104857.6) / 10} MB`;
  }

  static took(ms) {
    const n = Number(ms) || 0;
    return n < 1000 ? `${n} ms` : `${(n / 1000).toFixed(1)} s`;
  }

  // An answer's text as it is easiest to read: JSON laid out, anything else as it came.
  static pretty(text, contentType) {
    if (!/json/i.test(String(contentType || ""))) return String(text ?? "");
    try { return JSON.stringify(JSON.parse(text), null, 2); } catch { return String(text ?? ""); }
  }

  // The test's window, over the board: what went out as the client, and what came back — the
  // status, type, time and size, then the body laid out, or a player for speech. Closed by ✕ or
  // Escape; a drawing of the board keeps it, it is the board's own state.
  probeHtml() {
    const p = this.probe;
    if (!p) return "";
    const base = String(this.top?.entry?.url || "").replace(/\/v1\/?$/, "");
    const close = `<button class="pb-tool" type="button" data-pb-probe-close data-t="pb-probe-close" title="${escapeHtml(t("topologyClose"))}" aria-label="${escapeHtml(t("topologyClose"))}">${CaravanIcon.html("close")}</button>`;
    const head = `<header class="pb-probe-head"><b>${escapeHtml(String(p.label || ""))}</b><code>POST ${escapeHtml(base + p.path)}</code>${close}</header>`;
    const state = p.busy ? "busy" : p.error ? "failed" : "done";
    let body;
    if (p.busy) body = `<p class="pb-probe-note">${escapeHtml(t("pbProbeWaiting"))}</p>`;
    else if (p.error) body = `<p class="pb-probe-note bad">${escapeHtml(t("pbProbeFailed", { error: p.error }))}</p>`;
    else {
      const r = p.result || {};
      const ok = Number(r.status) >= 200 && Number(r.status) < 300;
      const said = `<p class="pb-probe-status ${ok ? "ok" : "bad"}" data-t="pb-probe-status"><b>${escapeHtml(String(r.status))}</b>`
        + ` · ${escapeHtml(String(r.contentType || "—"))} · ${escapeHtml(PoolBoard.took(r.ms))} · ${escapeHtml(PoolBoard.size(r.bytes))}</p>`;
      const shown = r.audio
        ? `<audio controls src="data:${escapeHtml(String(r.contentType || "audio/mpeg"))};base64,${escapeHtml(String(r.audio))}"></audio>`
        : `<pre class="pb-probe-text">${escapeHtml(PoolBoard.pretty(r.text, r.contentType))}</pre>`
          + (r.cut ? `<p class="pb-probe-note">${escapeHtml(t("pbProbeCut", { n: String(r.bytes) }))}</p>` : "");
      body = `<h4>${escapeHtml(t("pbProbeSent"))}</h4><pre class="pb-probe-text">${escapeHtml(String(r.request?.sent || ""))}</pre>`
        + `<h4>${escapeHtml(t("pbProbeAnswer"))}</h4>${said}${shown}`;
    }
    return `<div class="pb-probe" role="dialog" aria-modal="true" data-t="pb-probe" data-t-state="${state}"><div class="pb-probe-box">${head}${body}</div></div>`;
  }

  // A test of the card's client: the shortest standard request of that kind, sent by the
  // controller with the client's key (POST /api/consumers/probe) and naming the model the client
  // calls. A test that may cost money — a picture — is asked about first. The window waits, then
  // shows the answer, or why the controller could not ask; an answer for a test the window no
  // longer shows lands nowhere.
  async runProbe(id, path) {
    const client = ConsumerCards.of(this.top).find((c) => String(c.id) === String(id));
    const probe = (this.top?.clientProbes || []).find((p) => p.path === path);
    if (!client || !probe) return null;
    if (probe.paid) {
      const sure = await this.confirm(t("pbProbePaidAsk", { client: String(client.label || "") }),
        { title: t("pbProbePaidTitle"), danger: false, confirmLabel: t("pbProbeSend") });
      if (!sure) return null;
    }
    const asked = { id: String(client.id), label: String(client.label || ""), path, model: this.probeModelOf(client) };
    this.probe = { ...asked, busy: true };
    this.redraw();
    let landed;
    try {
      landed = { ...asked, result: await this.call("/api/consumers/probe", { method: "POST", body: JSON.stringify({ routeId: asked.id, path, model: asked.model }) }) };
    } catch (err) {
      landed = { ...asked, error: String(err?.message || err) };
    }
    if (this.probe?.id !== asked.id || this.probe?.path !== path) return null;
    this.probe = landed;
    this.redraw();
    this.root?.querySelector?.("[data-pb-probe-close]")?.focus?.();
    return landed;
  }

  closeProbe() {
    if (!this.probe) return null;
    this.probe = null;
    this.redraw();
    return true;
  }

  // ⧉ beside a client's address: the address on the clipboard, or — when the page may not write
  // there — in the toast, to be copied by hand.
  async copyUrl() {
    const url = String(this.top?.entry?.url || "");
    if (!url) return null;
    const copied = await this.copy(url);
    this.notify(copied ? t("consumerEntryCopied") : url);
    return copied;
  }

  // ── what a client is blocked from (the owner, 2026-10-27, option А) ────

  // "＋ Block" on a client's card opens what can be blocked for it (`denyChoices`, the controller's): each source — an account, a
  // machine — with a box that closes all of it and its models under it, then the pools, each ticked while it is closed. Listed at
  // once are the models that run and the ones closed already; the search finds the rest — a model can be closed before it runs.
  // A model a closed source closes is ticked and cannot be opened by itself. A model blocked for the client that one of its pools
  // still calls says so: the pool works whole (the owner's choice "а"). Each box is saved as it is ticked; "Done" closes the window.
  openDeny(id) {
    const client = ConsumerCards.of(this.top).find((c) => String(c.id) === String(id));
    if (!client) return null;
    this.denying = { id: String(client.id), query: "" };
    this.redraw();
    this.focusField("[data-pb-deny] [data-pb-deny-query]");
    return true;
  }

  closeDeny() {
    if (!this.denying) return null;
    this.denying = null;
    this.letGoField("[data-pb-deny-query]");
    this.redraw();
    return true;
  }

  denyHtml() {
    const d = this.denying;
    const client = d ? ConsumerCards.of(this.top).find((c) => String(c.id) === d.id) : null;
    if (!client) return "";
    const title = t("pbDenyTitle", { name: String(client.label || "") });
    const close = `<button class="pb-tool" type="button" data-pb-deny-close data-t="pb-deny-close" title="${escapeHtml(t("topologyClose"))}" aria-label="${escapeHtml(t("topologyClose"))}">${CaravanIcon.html("close")}</button>`;
    return `<div class="pb-modal" data-pb-deny role="dialog" aria-modal="true" aria-label="${escapeHtml(title)}" data-t="pb-deny" data-t-id="${escapeHtml(String(client.id))}">`
      + `<div class="pb-modal-box"><header class="pb-modal-head"><b>${escapeHtml(title)}</b>${close}</header>`
      + `<p class="pb-modal-note">${escapeHtml(t("pbDenyNote"))}</p>`
      + `<input class="pb-picker-find" type="search" data-pb-deny-query data-t="pb-deny-query" value="${escapeHtml(String(d.query || ""))}"`
      + ` placeholder="${escapeHtml(t("pbDenyFind"))}" aria-label="${escapeHtml(t("pbDenyFind"))}" autocomplete="off" spellcheck="false">`
      + `<div class="pb-deny-body" data-pb-deny-body>${this.denyBodyHtml(client)}</div>`
      + `<footer class="pb-modal-foot"><button class="primary" type="button" data-pb-deny-close data-t="pb-deny-done">${escapeHtml(t("pbDenyDone"))}</button></footer>`
      + `</div></div>`;
  }

  // The window's lists, as the search leaves them. Not read — not known, said so: an empty window would say nothing can be closed.
  denyBodyHtml(client) {
    const choices = this.top?.denyChoices;
    if (!choices) return `<p class="pb-picker-note" data-t="pb-deny-unread">${escapeHtml(t("pbDenyUnread"))}</p>`;
    const closed = new Set(EntryClients.denied(client, this.ticks));
    const want = String(this.denying?.query || "").trim().toLowerCase();
    const hit = (...texts) => !want || texts.some((text) => String(text || "").toLowerCase().includes(want));
    const box = ({ key, name, hint = "", note = "", by = "", head = false }) => {
      const on = closed.has(key) || !!by;
      return `<label class="pb-deny-item${head ? " head" : ""}${on ? " closed" : ""}" data-t="pb-deny-item" data-t-id="${escapeHtml(key)}" data-t-state="${by ? "by-source" : on ? "closed" : "open"}">`
        + `<input type="checkbox" data-pb-deny-key="${escapeHtml(key)}"${on ? " checked" : ""}${by ? " disabled" : ""}>`
        + `<span class="pb-deny-name" title="${escapeHtml(name)}">${escapeHtml(name)}</span>${hint ? `<small>${escapeHtml(hint)}</small>` : ""}`
        + (by ? `<small class="pb-deny-hint" data-t="pb-deny-by-source">${escapeHtml(t("pbDenyBySource", { name: by }))}</small>` : "")
        + (note ? `<small class="pb-deny-hint" data-t="pb-deny-still">${escapeHtml(note)}</small>` : "") + `</label>`;
    };
    const pools = this.top?.pools || [];
    // The pools that still call a model blocked for the client: the ones not blocked for it whose enabled rows name the model.
    const still = (key) => pools.filter((pool) => !closed.has(`pool:${pool.id}`)
      && (pool.steps || []).some((row) => row.enabled !== false && PoolParts.denyKey(PoolBoard.key(row)) === key)).map((pool) => String(pool.name || pool.id));
    const groups = [];
    for (const source of [...choices.sources, ""]) {
      const models = choices.models.filter((m) => m.source === source);
      if (!models.length && source === "") continue;
      const name = source ? this.sourceName(source) || source.slice(source.indexOf(":") + 1) : t("pbDenyNoSource");
      const whole = source && closed.has(source) ? name : "";
      const shown = models.filter((m) => (want ? hit(m.name, name) : m.runs || closed.has(m.key)));
      if (want && !shown.length && !hit(name)) continue;
      const rows = shown.map((m) => {
        const left = closed.has(m.key) && !whole ? still(m.key) : [];
        return box({ key: m.key, name: m.name, hint: m.runs ? "" : t("pbDenyStopped"), by: whole,
          note: left.length ? t("pbDenyStillPools", { pools: left.join(", ") }) : "" });
      }).join("");
      const more = models.length - shown.length;
      groups.push(`<div class="pb-deny-group" data-t="pb-deny-group" data-t-id="${escapeHtml(source)}">`
        + (source ? box({ key: source, name, hint: t("pbDenyWhole", { n: String(models.length) }), head: true }) : `<div class="pb-deny-head">${escapeHtml(name)}</div>`)
        + rows + (more > 0 && !want ? `<p class="pb-picker-note" data-t="pb-deny-more">${escapeHtml(t("pbDenyMore", { n: String(more) }))}</p>` : "") + `</div>`);
    }
    const poolRows = choices.pools.filter((pool) => hit(pool.name)).map((pool) => box({ key: pool.key, name: pool.name })).join("");
    if (poolRows) groups.push(`<div class="pb-deny-group" data-t="pb-deny-group" data-t-id="pools"><div class="pb-deny-head">${escapeHtml(t("pbPoolsSection"))}</div>${poolRows}</div>`);
    // A refusal whose pool, model or source the board no longer has: it closes nothing, and it is taken off here.
    const known = new Set([...choices.sources, ...choices.models.map((m) => m.key), ...choices.pools.map((pool) => pool.key)]);
    const gone = [...closed].filter((key) => !known.has(key)).map((key) => box({ key, name: key, hint: t("pbDenyGone") })).join("");
    if (gone) groups.push(`<div class="pb-deny-group" data-t="pb-deny-group" data-t-id="gone">${gone}</div>`);
    return groups.length ? groups.join("") : `<p class="pb-picker-note" data-t="pb-deny-none">${escapeHtml(t("pbChooseNoMatch"))}</p>`;
  }

  // What is typed redraws the lists alone: the field keeps its place and its caret.
  denyFind(query) {
    if (!this.denying) return;
    this.denying.query = String(query || "");
    const client = ConsumerCards.of(this.top).find((c) => String(c.id) === this.denying.id);
    const body = this.root?.querySelector?.("[data-pb-deny] [data-pb-deny-body]");
    if (client && body) body.innerHTML = this.denyBodyHtml(client);
  }

  // A box ticked: the client's refusals with that key or without it, saved at once (POST /api/consumers/deny). The list is made from the one the client has when
  // the edit's turn comes: of two boxes ticked faster than the answers, each keeps the other (issue #772). The board is drawn with the answer, and the keyboard
  // is on the box still. Refused — the toast says why, and the board is drawn from what the controller keeps.
  async toggleDeny(key, on) {
    const id = this.denying?.id, client = () => ConsumerCards.of(this.top).find((c) => String(c.id) === id), tick = { id, key, on };
    if (!key || !client()) return null;
    this.ticks.push(tick);
    const res = await this.actions.edits.send("/api/consumers/deny", () => client() && { routeId: id, deny: EntryClients.denied(client(), [tick]) });
    this.ticks = this.ticks.filter((one) => one !== tick);
    if (!res) this.redraw();
    else if (this.root) PoolLive.focus(this.root, `[data-pb-deny] [data-pb-deny-key="${globalThis.CSS.escape(key)}"]`);
    return res;
  }

  // ── the move to clients without sets (rust/crates/admin/src/cloud/entry_move.rs) ──

  // Once, after the move (the owner, 2026-10-27): what each client had and what it sees now, the sets that went, and the pools
  // that became twins — a pool of one row named as its model, which every client now calls straight by the same name — each
  // ticked to be deleted (the owner: "delete them"); this window is the one that asks. "Keep all" deletes nothing. Either answer
  // is the last time it shows.
  moveHtml() {
    const move = this.top?.entryMove;
    if (!move) return "";
    const twins = Array.isArray(move.twins) ? move.twins : [];
    const sees = t("pbClientSeesAll", { all: String(move.sees) });
    const rows = (move.clients || []).map((c) => `<tr data-t="pb-move-client" data-t-id="${escapeHtml(String(c.routeId || c.name || ""))}"><td>${escapeHtml(String(c.name || ""))}</td>`
      + `<td>${escapeHtml(String(c.had || t("pbMoveHadNone")))}</td><td>${escapeHtml(sees)}</td></tr>`).join("");
    const sets = (move.sets || []).map((x) => `${x.name}${(x.pools || []).length ? ` (${x.pools.join(", ")})` : ""}`).join("; ");
    const where = (twin) => (twin.where ? this.sourceName(`account:${twin.where}`) || this.sourceName(`host:${twin.where}`) || twin.where : "");
    const twinRows = twins.map((twin) => `<label class="pb-deny-item" data-t="pb-move-twin" data-t-id="${escapeHtml(twin.id)}">`
      + `<input type="checkbox" data-pb-move-twin="${escapeHtml(twin.id)}"${this.moveKept.has(twin.id) ? "" : " checked"}>`
      + `<span class="pb-deny-name">${escapeHtml(twin.name)}</span>${where(twin) ? `<small>${escapeHtml(where(twin))}</small>` : ""}</label>`).join("");
    return `<div class="pb-modal" data-pb-move role="dialog" aria-modal="true" aria-label="${escapeHtml(t("pbMoveTitle"))}" data-t="pb-move">`
      + `<div class="pb-modal-box wide"><header class="pb-modal-head"><b>${escapeHtml(t("pbMoveTitle"))}</b></header>`
      + `<p class="pb-modal-note">${t("pbMoveLead", { n: String(move.sees) }, true)}</p>`
      + (rows ? `<div class="pb-move-table"><table><thead><tr><th>${escapeHtml(t("topologyClientsSection"))}</th><th>${escapeHtml(t("pbMoveHad"))}</th>`
        + `<th>${escapeHtml(t("pbMoveNow"))}</th></tr></thead><tbody>${rows}</tbody></table></div>` : "")
      + (sets ? `<p class="pb-modal-note" data-t="pb-move-sets">${escapeHtml(t("pbMoveSets", { sets }))}</p>` : "")
      + (twins.length ? `<h4>${escapeHtml(t("pbMoveTwins"))}</h4><p class="pb-modal-note">${escapeHtml(t("pbMoveTwinsNote"))}</p><div class="pb-deny-group">${twinRows}</div>` : "")
      + `<footer class="pb-modal-foot">${twins.length ? `<button type="button" data-pb-move-keep data-t="pb-move-keep">${escapeHtml(t("pbMoveKeep"))}</button>`
        + `<button class="danger" type="button" data-pb-move-delete data-t="pb-move-delete">${escapeHtml(this.moveDeleteLabel(twins))}</button>`
        : `<button class="primary" type="button" data-pb-move-keep data-t="pb-move-done">${escapeHtml(t("pbDenyDone"))}</button>`}</footer>`
      + `</div></div>`;
  }

  // The twins the window deletes: the ticked ones.
  moveDoomed(twins = this.top?.entryMove?.twins || []) {
    return twins.filter((twin) => !this.moveKept.has(twin.id));
  }

  moveDeleteLabel(twins) {
    return t("pbMoveDelete", { n: String(this.moveDoomed(twins).length) });
  }

  // A box of a twin ticked: the button says how many go, in place — the window is not drawn anew under the pointer.
  paintMoveButton() {
    const button = this.root?.querySelector?.("[data-pb-move-delete]");
    if (!button) return null;
    button.textContent = this.moveDeleteLabel(this.top?.entryMove?.twins || []);
    button.disabled = !this.moveDoomed().length;
    return true;
  }

  // The window answered: the ticked twins deleted one by one (a pool cables or rules hold is refused and stays, the toast says
  // why), then the move is marked seen and the window does not come back.
  async answerMove(remove) {
    const doomed = remove ? this.moveDoomed() : [];
    const deleted = [], kept = [];
    for (const twin of doomed) {
      try {
        await this.call("/api/pools/delete", { method: "POST", body: JSON.stringify({ id: twin.id }) });
        deleted.push(twin.name);
      } catch (err) {
        kept.push(`${twin.name}: ${err.message}`);
      }
    }
    const res = await this.send("/api/entry-move/seen", {});
    if (deleted.length) this.notify(t("pbMoveDeleted", { names: deleted.join(", ") }));
    if (kept.length) this.notify(t("pbMoveNotDeleted", { names: kept.join("; ") }));
    return res;
  }

  // The order the column is read in, said once here and held by contract/media_reader_board.json (`column`): the direct
  // block, then the block that names a reader, then the line about a proxy that is silent, then the pools' cards. The parts are
  // named even when one of them is not drawn — no pools, so no cards — because an absence has to be said, not left as a hole. The reader block is drawn whatever
  // the pools are: the reader is the board's, so its row does not depend on a pool being there, and the absence it shows is
  // the operator not having named anything. While the pools' file has not read, nothing of the two is known, and the line that says so stands for both.
  // Nothing here pins itself: Direct is simply the first block, not one held in view while the column scrolls
  // (the owner, 2026-11-06), so a part has no position of its own and the order is the only fact about where it sits.
  poolsHtml() {
    const head = this.head(t("pbPoolsSection"),
      `<span class="pb-head-tools"><button class="pb-add" type="button" data-pb-arrange data-t="pb-arrange" title="${escapeHtml(t("pbArrangeTitle"))}">${CaravanIcon.html("reorder")} ${escapeHtml(t("pbArrange"))}</button>`
      + `<button class="pb-add" type="button" data-pb-add-pool data-t="pb-add-pool">${CaravanIcon.html("add")} ${escapeHtml(t("poolNew"))}</button></span>`);
    const pools = this.top?.pools || [], reading = this.reading();
    const parts = this.parts(reading), put = (id) => this.live.keep(id, parts.get(id)());
    const direct = put(StraightBlock.LIVE);
    // Null — the controller does not know what its reader answers: one of the files it is worked out of has not read (unread-lists.js).
    const block = this.top?.reader === null ? "" : ReaderBlock.html(this.top?.reader);
    const proxy = put(ProxyLine.LIVE);
    // How to cable to a model is said where there is one: a new Caravan has none (issue #772).
    const words = ["pbNoPools", ...(this.modelsThere(reading) ? ["pbNoPoolsCable"] : [])].map((key) => t(key)).join(" ");
    const empty = this.unread.over("pools", pools.length ? "" : `<p class="pb-empty" data-t="pb-no-pools">${escapeHtml(words)}</p>`);
    const cards = pools.map((pool) => PoolBoard.seat(pool.id, put(PoolCard.live(pool)))).join("");
    return PoolBoard.column("pools", head, [direct, block, proxy, empty, cards].join(""));
  }

  // «Напрямую» written over where it stands — a path came or went, a card was pinned or let go — before the cables that run to its rows are measured
  // (drawCables). It is the first block of the column and is not pinned there (the owner, 2026-11-06): "не надо его прям закреплять так чтобы его видно
  // было и при свайпах. Просто пусть будет всегда самым верхним."
  paintDirect(reading = this.reading()) { return this.live.paint(this.root, new Map([[StraightBlock.LIVE, this.parts(reading).get(StraightBlock.LIVE)]])); }

  // The rows of «Напрямую»: the models called straight now or a moment ago (PoolFlow, the monitor's rows — a request on a pool of
  // one row, `live:…`), in the order the paths came; then, while a client is pinned, the ones it called straight over three days
  // (`calls`); while a model is pinned, its own row with the clients that called it straight; while a row of the block is pinned,
  // that row. Each {pool, name, target, clients, state: live | ended | recent, count}: its name and its model on the board
  // (`target`, null — nobody names it) come from `liveCatalog`. A call of three days to a model the board no longer knows makes no
  // row — there is no model to cable it to; a request that runs now does, named by its pool's id.
  directRows() {
    const catalog = new Map((this.top?.liveCatalog || []).map((m) => [String(m.pool), m]));
    const rows = new Map();
    const add = (pool, id, state, count = 0) => {
      const entry = catalog.get(pool);
      if (!entry && state === "recent") return;
      if (!rows.has(pool)) rows.set(pool, { pool, name: String(entry?.id || pool), target: entry || null, clients: [], state, count: 0 });
      const row = rows.get(pool);
      if (id && !row.clients.includes(id)) row.clients.push(id);
      if (state === "live" || (state === "ended" && row.state === "recent")) row.state = state;
      row.count += count;
    };
    for (const [pool, ways] of this.flowNow().direct) for (const way of ways) add(pool, way.id, way.active ? "live" : "ended");
    const pinned = this.trace?.pinned ? String(this.trace.key) : "";
    const clients = ConsumerCards.of(this.top);
    const called = (pool) => {
      for (const c of clients) for (const call of c.calls || []) if (String(call.pool) === pool) add(pool, String(c.id), "recent", Number(call.count) || 0);
    };
    if (pinned.startsWith("client:")) {
      const client = clients.find((c) => `client:${c.id}` === pinned);
      for (const call of client?.calls || []) add(String(call.pool), String(client.id), "recent", Number(call.count) || 0);
    } else if (pinned.startsWith("model:")) {
      const key = pinned.slice("model:".length);
      for (const [pool, entry] of catalog) if (PoolBoard.key(entry) === key) called(pool);
    } else if (pinned.startsWith("direct:")) {
      const pool = pinned.slice("direct:".length);
      called(pool);
      add(pool, 0, "recent");
    }
    return [...rows.values()];
  }

  // Switch levels in words: each window's share left, the shortest window first — "30% (5h) · 20% (7d)". No level — nothing: the
  // pool goes on only when the row refuses.
  static levelsText(levels) {
    return Object.entries(levels || {}).map(([seconds, pct]) => [Number(seconds), Number(pct)])
      .filter(([seconds, pct]) => seconds > 0 && pct > 0).sort((a, b) => a[0] - b[0])
      .map(([seconds, pct]) => `${pct}% (${LimitWindow.span(seconds)})`).join(" · ");
  }

  // "Pool settings" under the rows, shut until opened (the owner, 2026-10-12: back on the pool's
  // card — they left with the main board's pool cards in 1.3.486): the window the pool states to its
  // clients, blank for "not stated", and the switch that takes the smallest window its rows' models
  // report instead. Under them, what the pool states now (`statedHtml`).
  settingsHtml(pool) {
    const open = this.settings.has(pool.id);
    const head = `<button class="pb-settings-head${open ? " open" : ""}" type="button" data-pb-settings aria-expanded="${open}" data-t="pb-settings">`
      + `${escapeHtml(t("poolSettings"))}</button>`;
    if (!open) return head;
    const stated = pool.contextLength ? String(pool.contextLength) : "";
    return `${head}<div class="pb-settings" data-t="pb-settings-panel">
        <label class="pb-window" title="${escapeHtml(t("poolWindowHint"))}"><span>${escapeHtml(t("topologyCloudContextLength"))}</span>
          <input type="number" min="1" step="1" inputmode="numeric" data-pb-pool-window data-t="pb-pool-window" value="${escapeHtml(stated)}" placeholder="${escapeHtml(t("topologyCloudContextEmpty"))}"></label>
        <label class="pb-check" title="${escapeHtml(t("poolWindowAutoHint"))}"><input type="checkbox" data-pb-pool-window-auto data-t="pb-pool-window-auto"${pool.contextAuto ? " checked" : ""}>`
      + `<span>${escapeHtml(t("poolWindowAuto"))}</span></label>
        ${this.statedHtml(pool)}
      </div>`;
  }

  // What the pool states to its clients in GET /v1/models — the controller's word (`window`,
  // rust/crates/admin/src/topology/windows.rs annotate_pool_windows), never worked out here: a number, or that it
  // states none. A reading without the word says nothing rather than "none".
  statedHtml(pool) {
    if (!pool || !Object.prototype.hasOwnProperty.call(pool, "window")) return "";
    const told = PoolBoard.windowText(pool.window);
    return told
      ? `<p class="pb-stated" data-t="pb-pool-window-stated" data-t-state="stated" title="${escapeHtml(String(pool.window))}">${escapeHtml(t("pbPoolWindowStated", { window: told }))}</p>`
      : `<p class="pb-stated none" data-t="pb-pool-window-stated" data-t-state="none">${escapeHtml(t("pbPoolWindowNone"))}</p>`;
  }

  // The proxy's last switches between the pool's rows, newest first.
  events(pool) {
    return (this.runtime().events || []).filter((e) => e.poolId === pool.id).slice(-5).reverse();
  }

  historyHtml(pool, events) {
    const name = (id) => {
      const row = (pool.steps || []).find((s) => s.id === id);
      return row ? this.rowName(row) : String(id || "—");
    };
    return `<div class="pb-history" data-t="pb-history">${events.map((e) => `<div><time>${escapeHtml(Dating.of(lang).clock(Number(e.at)))}</time>`
      + `${escapeHtml(name(e.from))} → ${escapeHtml(name(e.to))}</div>`).join("")}</div>`;
  }

  modelsHtml() {
    // The head says the models' queue — one for every model — and opens its two fields at the top of the column.
    const policy = this.top?.proxyPolicy, { unread } = this;
    const head = this.head(t("topologyModelsLabel"), unread.whenKnown("clients", this.queue.buttonHtml(policy)));
    // The accounts stand in the pools' file, their keys in one more: a file that has not read is said over the column.
    const panel = unread.whenKnown("clients", this.queue.panelHtml(policy)) + unread.html("pools", "keys");
    const accounts = this.top?.cloudAccounts || [];
    const reading = this.reading(), { machines, uses, closed } = reading;
    if (!accounts.length && !machines.length) return PoolBoard.column("models", head, panel + unread.whenKnown("pools", `<p class="pb-empty" data-t="pb-no-models">${escapeHtml(t("pbNoModels"))}</p>`), { list: false });
    // Accounts and machines in one list, in the order the controller keeps for both (ServerOrder); while it names none of them,
    // the accounts first and the machines after, as this column has always stood.
    const cards = this.sources.sorted([
      ...accounts.map((a) => ({ key: ServerOrder.key("cloud", a.id), html: () => this.accountHtml(a, uses, closed) })),
      ...machines.map((g) => ({ key: ServerOrder.key("node", g.key), html: () => this.live.keep(MachineTiles.live(g), this.machineHtml(g, reading)) })),
    ], (card) => card.key);
    return PoolBoard.column("models", head, panel + cards.map((card) => PoolBoard.seat(card.key, card.html())).join(""));
  }

  // A machine is its video cards, each with the models that stand or start there (pool-tiles.js, issue #754).
  machineHtml(group, reading) {
    const page = { switches: this.switches, entryName: (key) => this.entryNameOf(key) };
    return new MachineTiles({ group, reading, page, open: this.expanded.has(MachineTiles.live(group)) }).html();
  }

  // An account's card, as the mockup draws it (the owner, 2026-10-14): its name, and at the right what it says of itself — a lamp
  // lit while it is connected, amber while it waits for a sign-in or a key —; a subscription's limits as one line of meters;
  // a row for each model. The "＋ model" stands in the head, quiet until the card is pointed at; opened, its list takes
  // the card's foot.
  accountHtml(account, uses, closed = new Map()) {
    const id = escapeHtml(account.id);
    const subscription = PoolCards.subscription(account);
    // A test alias reads its original's limits and catalogue (CloudSources.quota_owner).
    const owner = String(account.testAliasOf || account.id);
    const shown = this.shownOf(account);
    const reads = subscription && !!account.hasCredential;
    if (reads) this.readUsage(owner);
    fetchModelSpeeds();   // the proxy's measured speed of each model, one reading for the whole column (issue #30)
    const rows = shown.map((model) => this.accountModelHtml(account, model, uses, closed)).join("");
    // None added: said, with the way to add one, rather than a card that reads as "no models".
    const none = shown.length ? "" : `<p class="pb-src-empty" data-t="pb-models-none">${t("pbModelsNone", {}, true)}</p>`;
    const picking = this.picking?.accountId === account.id;
    const name = escapeHtml(String(account.name || account.id));
    const word = account.hasCredential ? t("cloudConnected") : PoolCards.unsigned(account);
    return `<article class="pb-card pb-src${shown.length ? "" : " empty"}" data-pb-account="${id}" data-t="pb-account" data-t-id="${id}">
      <div class="pb-src-head">${PoolParts.gripHtml()}<b title="${name}">${name}</b>${PoolParts.closedHtml(closed.get(`account:${account.id}`))}${picking ? "" : this.addModelHtml(account)}
        <span class="pb-src-note" data-t="pb-account-state" data-t-state="${account.hasCredential ? "connected" : "waiting"}"><i class="pb-led${account.hasCredential ? "" : " wait"}" aria-hidden="true"></i>${escapeHtml(word)}</span>
      </div>
      ${this.issuesHtml(account, subscription)}
      ${reads ? this.limitsHtml(owner, account, shown) : ""}
      ${rows}${none}${picking ? this.pickerHtml(account, owner, shown) : ""}
    </article>`;
  }

  // The models on an account's card: the ones the controller says were added to it
  // (`addedModels`), then any a pool's row names.
  shownOf(account) {
    const named = [];
    for (const pool of this.top?.pools || []) {
      for (const row of pool.steps || []) {
        if (row.kind === "account" && row.accountId === account.id && !named.includes(row.model)) named.push(row.model);
      }
    }
    return PoolBoard.shown(this.top?.addedModels?.[account.id] || [], named);
  }

  // Whether the Models column has a model a cable may go to: a machine's, or one an account's card shows.
  modelsThere(reading) {
    return reading.machines.length > 0 || (this.top?.cloudAccounts || []).some((account) => this.shownOf(account).length > 0);
  }

  // "＋ model" in an account's head: it opens the account's list in place (pickerHtml).
  addModelHtml(account) {
    const id = escapeHtml(account.id);
    return `<button class="pb-add-model" type="button" data-pb-add-model="${id}" data-t="pb-add-model" data-t-id="${id}">${CaravanIcon.html("add")} ${escapeHtml(t("pbAddModel"))}</button>`;
  }

  // "＋ model" open: a search over the account's list and the models it finds, each a button that
  // puts it on the card. The field keeps its place while the board is drawn again (redraw); what
  // is typed redraws the list under it alone (find).
  pickerHtml(account, owner, shown) {
    const id = escapeHtml(account.id);
    const query = String(this.picking?.query || "");
    return `<div class="pb-picker" data-pb-picker="${id}" data-t="pb-picker" data-t-id="${id}">
      <div class="pb-picker-head">
        <input class="pb-picker-find" type="search" data-pb-pick-query data-t="pb-pick-query" value="${escapeHtml(query)}"
          placeholder="${escapeHtml(t("poolStepFind"))}" aria-label="${escapeHtml(t("poolStepFind"))}" autocomplete="off" spellcheck="false">
        <button class="pb-tool" type="button" data-pb-pick-close data-t="pb-pick-close" title="${escapeHtml(t("topologyClose"))}" aria-label="${escapeHtml(t("topologyClose"))}">${CaravanIcon.html("close")}</button>
      </div>
      <div class="pb-picker-body" data-pb-pick-body>${this.pickBodyHtml(account, owner, shown, query)}</div>
    </div>`;
  }

  // The models the search finds, and what the board knows of the list instead of an empty one: no
  // sign-in, being read, unreadable, never read, no chat model in it, all of it on the card
  // already, nothing found.
  pickBodyHtml(account, owner, shown, query) {
    const catalogue = account.hasCredential ? this.catalogue(owner) : null;
    const pick = PoolBoard.candidates(catalogue, shown, query);
    const rows = pick.models.map((m) => {
      const model = escapeHtml(String(m.id));
      const window = PoolBoard.windowText(m.contextLength);
      return `<button class="pb-pick-model" type="button" data-pb-pick-model="${model}" data-t="pb-pick-model" data-t-id="${model}">`
        + `<code>${model}</code>${window ? `<small>${escapeHtml(window)}</small>` : ""}</button>`;
    }).join("");
    const typed = pick.typed ? `<button class="pb-pick-model typed" type="button" data-pb-pick-model="${escapeHtml(pick.typed)}" data-t="pb-pick-typed">`
      + `${CaravanIcon.html("add")} ${escapeHtml(t("pbModelTyped", { model: pick.typed }))}</button>` : "";
    const word = !account.hasCredential ? PoolCards.unsigned(account)
      : catalogue?.loading ? t("pbCatalogueReading")
      : catalogue?.error ? t("pbCatalogueFailed")
      : !pick.chat && catalogue?.fetchedAt == null ? t("pbCatalogueNotYet")
      : !pick.chat ? t("pbCatalogueEmpty")
      : !pick.free ? t("pbModelsAllAdded")
      : query.trim() && !pick.models.length ? t("pbModelsNoMatch")
      : pick.more ? t("pbModelsMore", { n: String(pick.more) }) : "";
    const note = word ? `<div class="pb-picker-note" data-t="pb-pick-note"${catalogue?.error ? ` title="${escapeHtml(catalogue.error)}"` : ""}>${catalogue?.error ? CaravanIcon.html("warn") + " " : ""}${escapeHtml(word)}</div>` : "";
    return `${rows ? `<div class="pb-picker-list">${rows}</div>` : ""}${note}${typed}`;
  }

  // What the breaker tripped for the account and the routed errors of the last day: said on the card
  // itself, where the rows that call the account stand — a fault hidden behind a fold reads as none.
  issuesHtml(account, subscription) {
    fetchUpstreamErrors();
    const said = cloudApiIssuesHtml(account, subscription) + upstreamErrorsHtml(account.id);
    return said ? `<div class="pb-account-issues" data-t="pb-account-issues">${said}</div>` : "";
  }

  // A subscription's limits, once on its card (the owner, 2026-10-13: "crowded and motley" — each of its models
  // drew the same two bars): the provider's word when the limit is reached, and the windows as one line of meters, each with
  // what is left (2026-10-14: the mockup's line, in place of two tall bars). Where a model's pool steps aside, and where it stops, is the
  // model's own and stands in the strip, on the tall bars (`levelsHtml`); the red tick on a meter is where the card's models stop.
  limitsHtml(owner, account, models) {
    const bars = subscriptionMetersHtml(owner, { stops: this.stopsOf(account, models) });
    return bars ? `<div class="pb-limits" data-t="pb-limits">${bars}</div>` : "";
  }

  // The levels at which the models of a card stop, by the window's length in seconds, each level once and the smallest first:
  // the ticks on its meters. A model nobody set stops at the controller's default (`levelsOf`), so the ticks are the levels
  // the card's models hold, never a guess.
  stopsOf(account, models) {
    const found = {};
    for (const model of models) {
      for (const [seconds, pct] of Object.entries(this.levelsOf(account.id, model).stopAt || {})) {
        if (Number(pct) > 0) (found[seconds] ||= new Set()).add(Number(pct));
      }
    }
    return Object.fromEntries(Object.entries(found).map(([seconds, levels]) => [seconds, [...levels].sort((a, b) => a - b)]));
  }

  // The same bars with a model's two levels and their handles (usage-stats.js): its own pair, or the controller's
  // default; the proxy's last judgement of the model carries the banner "stopped" or "steps aside". No reading, no bars.
  levelsHtml(account, owner, model) {
    const levels = this.levelsOf(account.id, model);
    const step = this.stepOf(account.id, model);
    return subscriptionUsageHtml(owner, { step: { accountId: account.id, model,
      switchAt: levels.switchAt || {}, stopAt: levels.stopAt || {}, switchMax: levels.max,
      switchReached: step.switchReached || null, stopReached: step.stopReached || null } });
  }

  // The name a client calls a model by, as the entry says it (`liveCatalog`, rust/crates/rules/src/entry_models.rs), by the model's key:
  // a model two accounts offer is called with its account after it — `gpt-6-luna (chatgpt-subscription)` — so the model's own id names
  // neither of them. The board's reader is saved and drawn by this name, because it is the name the rule reads (`EntryModels::wired`);
  // a reader cable that sent the bare id was refused as a name the caravan does not know on the live board (2026-11-07). "" for a model
  // no client can call: the entry offers it under no name.
  entryNameOf(key) {
    const entry = (this.top?.liveCatalog || []).find((m) => PoolBoard.key(m) === key);
    return entry ? String(entry.id) : "";
  }

  // A row of a pool that names the model: it carries the proxy's last judgement of the model's levels.
  stepOf(accountId, model) {
    return (this.top?.pools || []).flatMap((p) => p.steps || [])
      .find((s) => s.kind === "account" && s.accountId === accountId && s.model === model) || {};
  }

  // A model on an account's card: a line — its name, and at the right the marks that are news: where its pool goes on to the
  // next row (its switch level), that the pool has stepped aside or stopped it, that no pool uses it. What
  // it is for (the pools that use it), and its two levels on the bars, stand in the strip. The ✕ takes it off the card while no
  // pool uses it; its handle stands in the row's left edge, and both show when the row is pointed at.
  accountModelHtml(account, model, uses, closed = new Map()) {
    const key = PoolBoard.key({ accountId: account.id, model });
    const step = this.stepOf(account.id, model);
    const unlisted = step.unlisted ? `<span class="pool-step-unlisted" title="${escapeHtml(t("cloudModelUnlisted"))}">${CaravanIcon.html("warn")}</span>` : "";
    // ✕ takes the model off the card while no row names it; a model in a pool keeps its place.
    const free = !uses.get(key)?.length;
    const remove = free ? `<button class="pb-tool del pb-model-remove" type="button" data-pb-model-remove data-t="pb-model-remove"`
      + ` title="${escapeHtml(t("pbModelRemove", { model }))}" aria-label="${escapeHtml(t("pbModelRemove", { model }))}">${CaravanIcon.html("delete")}</button>` : "";
    const marks = PoolBoard.workChipHtml(this.workOf(account.id, model)) + PoolBoard.switchChipHtml(this.levelsOf(account.id, model))
      + PoolBoard.levelTagHtml(step) + PoolParts.closedHtml(closed.get(PoolParts.denyKey(key)))
      + (free ? PoolParts.unusedHtml() : "") + remove;
    // The proxy's measured speed, a quiet line under the name; no measure — no line (issue #30).
    const speed = modelSpeedHtml(model);
    return `<div class="pb-model${speed ? " with-speed" : ""}" data-pb-model data-pb-key="${escapeHtml(key)}" data-pb-node="model:${escapeHtml(key)}" data-account="${escapeHtml(account.id)}" data-model="${escapeHtml(model)}" data-name="${escapeHtml(model)}" data-entry-name="${escapeHtml(this.entryNameOf(key))}" data-t="pb-model" data-t-id="${escapeHtml(key)}">
      ${PoolParts.pullHtml("model")}
      <span class="pb-model-head">${PoolParts.modelGrabHtml()}<span class="pb-model-name" title="${escapeHtml(model)}"><code>${escapeHtml(model)}</code>${unlisted}</span><span class="pb-chips">${marks}</span></span>
      ${speed ? `<div class="pb-model-speed">${speed}</div>` : ""}
    </div>`;
  }

  // What a key's model does, on its card (`workOf`): its jobs' marks, the words in the hover — or "?" while nobody said it,
  // for then its pools promise their clients nothing of their work, and the card says so rather than look like one that
  // does. A model whose type fixes its work, or a controller that says nothing of it, — nothing.
  static workChipHtml(work) {
    if (!work) return "";
    const jobs = work.said.filter((job) => Object.hasOwn(JOB_MARKS, job));
    if (!jobs.length) {
      return `<span class="pb-chip pb-work unsaid" data-t="pb-model-work" data-t-state="unsaid" title="${escapeHtml(t("pbWorkUnsaidHint"))}">${CaravanIcon.html("unknown")}</span>`;
    }
    return `<span class="pb-chip pb-work" data-t="pb-model-work" data-t-state="said" title="${escapeHtml(jobs.map((job) => t(JOB_LABELS[job])).join(", "))}">`
      + `${jobs.map((job) => JOB_MARKS[job]).join("")}</span>`;
  }

  // Where a model's pool goes on to the next row, on the model's card: "switch 20% (7d)", each window with a switch level above
  // its stop (at the stop the switch changes nothing, `subscriptionLimitRowHtml`) — and nothing for a model with none. The hover
  // says it as the pool's row in the panel does (pool-panel.js).
  static switchChipHtml(levels) {
    const above = Object.fromEntries(Object.entries(levels?.switchAt || {}).filter(([seconds, pct]) => Number(pct) > Number(levels?.stopAt?.[seconds] || 0)));
    const said = PoolBoard.levelsText(above);
    return said ? `<span class="pb-chip" data-t="pb-model-switch" title="${escapeHtml(t("pbTurnLeft", { levels: said }))}">${escapeHtml(t("pbChipSwitch", { levels: said }))}</span>` : "";
  }

  // A model whose pool has stepped aside or stopped it says so on its card, in a word: the stop first — at both levels the
  // model is stopped. The long word, as a row's pill says it, stands in the hover; the strip says why, with the time it resets.
  // A level that was not reached says nothing.
  static levelTagHtml(step) {
    const [look, chip, word] = step?.stopReached?.resetAt ? ["stop", "pbChipStopped", "poolStopReached"]
      : step?.switchReached?.resetAt ? ["reserve", "pbChipYielding", "poolSwitchReached"] : [];
    return look ? `<span class="pb-status ${look}" data-t="pb-model-level" data-t-state="${look}" title="${escapeHtml(t(word))}">${CaravanIcon.html(look === "stop" ? "stop" : "threshold-switch")} ${escapeHtml(t(chip))}</span>` : "";
  }

  // ── the cables ──────────────────────────────────────────────────────

  // The cables a request runs through now, or ran through a moment ago, read from the monitor's rows (pool-flow.js) by the clock that stamped them.
  flowNow() {
    return PoolFlow.of({ pools: this.top?.pools }, this.agents(), this.controllerNow() * 1000);
  }

  // The drops on the cables follow the monitor, which is read a few times a second: a reading that would light the same
  // cables as the last drawing did costs nothing, and one that changes them draws the cables anew.
  paintFlow() {
    if (!this.root || !this.top || this.flowNow().signature === this.flowDrawn) return false;
    this.drawCables();
    return true;
  }

  // ── the models' queues (model-queue.js) ─────────────────────────────

  // Each model's queue now, from the monitor's rows of requests: who holds its slots, who waits and until when — by the clock that stamped them.
  queues() {
    return ModelQueue.of(this.agents(), (item) => this.queueKey(item), (group) => (this.slots() || {})[group], this.controllerNow() * 1000);
  }

  // The local model a request is on now, by its key on the board: the queues' own rule (ModelQueue.keyOf), which a machine's page reads too.
  queueKey(item) {
    return ModelQueue.keyOf(item, this.top?.pools);
  }

  // The queue of a model in the panel; a model whose queue is empty says that too (ModelQueue with nobody in it). Its slots are the
  // proxy's count for the model's queue, found by the name the controller gives its output (`slotGroup`) while no request names it.
  // An assembly of an on-demand group says under the head of those who wait the one line of why they do (issue #304: the controller says the reason and
  // names the model by the very output id the board keys its card by), or in its place the countdown to the card coming to it (`OnDemandSwap`, issue
  // #743); and it names the messages of its machine's page (issue #746). `why` — whether that line is told here: the phrase over the queue may have said
  // it; `serves` — whether the model's engine answers and has places to count (model-panel.js).
  queueLiveHtml(key, reading = this.reading(), { serves = true, why = true } = {}) {
    const { groups } = reading.states, swap = groups.swap(key);
    return reading.queue(key).html((request) => this.rowOf(request), (id) => this.poolName(id), why ? groups.reason(key) : "", swap?.html() || "", serves);
  }

  // The name a pool is shown by — its id while it has none, as everywhere on the board. A model a client calls straight is a pool
  // of one row the cloud file does not keep (rust/crates/rules/src/entry_models.rs, LiveModels): it is named as the clients name the
  // model, from `liveCatalog` — its id (`live:mm:3a5…`) stood beside the client in a model's queue (2026-10-27).
  poolName(id) {
    const pool = (this.top?.pools || []).find((p) => String(p.id) === String(id));
    if (pool) return String(pool.name || id);
    const live = (this.top?.liveCatalog || []).find((m) => String(m.pool) === String(id));
    return String(live?.id || id);
  }

  // The slots of a model's queue as the proxy counted them (`slotTotals`, by the output's `slotGroup`), or null: nobody said.
  slotsOf(key) {
    const group = String(key).startsWith("out:") ? this.output(String(key).slice(4))?.out?.slotGroup : "";
    const said = group ? Number((this.slots() || {})[group]) : 0;
    return said > 0 ? said : null;
  }

  // The number of the row a request that goes on would go to: the next row of its pool the proxy said was ready — or null, and the
  // strip says "on" without a number.
  rowOf(request) {
    const pool = (this.top?.pools || []).find((p) => String(p.id) === request.pool);
    const steps = pool?.steps || [];
    const from = steps.findIndex((s) => String(s.id) === request.row);
    const words = this.runtime().pools?.[request.pool]?.steps || [];
    const next = steps.findIndex((s, i) => i > from && words.some((w) => w.stepId === s.id && w.reason === "ready"));
    return from >= 0 && next >= 0 ? next + 1 : null;
  }

  // The monitor's beat: every part of the page that reads otherwise than it was drawn is written over in its place (pool-live.js), from the newest
  // picture of the caravan. The panel below has its own seconds, and most beats change nothing else. The cables follow when a dot they end at has moved.
  // Nothing while something is in the hand: the next beat writes it.
  paintLive() {
    if (!this.root?.querySelectorAll || !this.top || this.busy) return 0;
    if (topology) this.know(topology);
    const reading = this.reading(), painted = this.live.paint(this.root, this.parts(reading));
    if (!painted) return this.paintDock(reading);
    this.ring(this.flowing);
    this.lightPath(reading);
    const moved = this.ends.some(([dot, left, top]) => { const now = dot.getBoundingClientRect(); return Math.abs(now.left - left) >= 1 || Math.abs(now.top - top) >= 1; });
    if (moved || this.drops.length) this.drawCables(reading);
    return painted;
  }

  // A field of the queue let go, or the one name for the cloud providers: saved as the proxy's policy when its turn comes, by the policy the controller keeps by
  // then (issue #772). The page is drawn by the answer to the last of them: drawn by an earlier one, a field let go since would show what it held before.
  // A field has told what it holds at its turn, as a pool's has (`saveField`); refused, it holds what the controller keeps already.
  savePolicy(settings, field) {
    const { value } = field, mine = this.policySaved = this.policySaved.catch(() => null).then(async () => {
      this.told.set(field, value);
      const reply = await settings.save(field, this.top?.proxyPolicy, value), proxyPolicy = reply?.config?.policy;
      if (!reply) this.told.set(field, field.value);
      if (proxyPolicy) { setTopology({ ...topology, proxyPolicy }); this.know(topology); this.pending = true; }
      if (this.pending && this.policySaved === mine) this.applied(topology);
      return reply;
    });
    return mine;
  }

  // The cables the board shows (the owner, 2026-10-27: "the cables only when we draw them, OR when a block is selected, OR when
  // requests run"): the pinned card's path (`path`) and every cable a request runs through now or ran through a moment ago
  // (pool-flow.js) — each from its output's dot to its input's dot, measured where both stand now. None at rest: what a client
  // may call is said on its card, and a cable for each would be every client to every pool. The reader block is the one cable
  // drawn at rest, because a wiring is what the operator named and not a path a request has run through: a reader with a name
  // has a cable even when nothing has been read yet. «Напрямую» is drawn first: its rows
  // are where some of them end. One that cannot be placed is named in `drops` with what is missing — never left out without a
  // word. One that carries a request now has its drops (cable-flow.js) and rings its two dots; one that did a moment ago is lit.
  drawCables(said) {
    const cols = this.root?.querySelector?.("[data-pb-cols]");
    const svg = cols?.querySelector("[data-pb-cables]");
    this.drops = [];
    this.ends = [];
    // With no layer to draw on, the path is still lit and the strip still follows it.
    if (!cols || !svg || !this.top) { this.lightPath(said); return 0; }
    const reading = said || this.reading(), now = this.now();
    this.paintDirect(reading);
    const flow = this.flowNow();
    const path = this.trace?.pinned ? PoolBoard.path(this.top, this.trace.key) : null;
    const ringed = new Set();
    CableFlow.round("pb:");    // the drops of a cable this drawing does not carry go down, not off (cable-flow.js); its own keys only
    const origin = cols.getBoundingClientRect();
    const at = (el) => {
      const r = el.getBoundingClientRect();
      this.ends.push([el, r.left, r.top]);
      return { x: r.left + r.width / 2 - origin.left, y: r.top + r.height / 2 - origin.top };
    };
    const parts = [];
    for (const key of new Set([...(path?.cables || []), ...flow.active, ...flow.recent, ...ReaderBlock.wiredKeys(this.top?.reader)])) {
      const cable = this.cableOf(key);
      if (!cable) continue;
      const from = cols.querySelector(cable.from), to = cols.querySelector(cable.to);
      if (!from || !to) { if (!cable.quiet) this.drops.push({ what: key, from: !!from, to: !!to }); continue; }
      if (flow.active.has(key)) { ringed.add(from); ringed.add(to); }
      parts.push(PoolBoard.cableHtml(at(from), at(to), cable.attrs, cable.lit, cable.title, PoolBoard.flowOf(flow, key), now, key, cable.cuts, flow.stage?.get(key) || ""));
    }
    svg.innerHTML = parts.join("") + CableFlow.ghosts(now, "pb:");
    this.ring(ringed);
    this.flowDrawn = flow.signature;
    this.lightPath(reading);
    return parts.length;
  }

  // Where a cable runs, by its key (the keys PoolFlow lights and `path` lists): the dot it leaves and the dot it enters, as the
  // columns find them, what the drawing marks it with, its hint, whether it is lit as the row that serves now, and whether a click
  // cuts it — only a pool's row is cabled by hand; a client calls what it names. Null for a key that names no cable of the
  // board. `quiet` — an end known to be missing and said in its own place: a row whose model is gone says so on itself
  // (pool-step.js); a client the board no longer has has no card here.
  cableOf(key) {
    const esc = (v) => (globalThis.CSS?.escape ? globalThis.CSS.escape(String(v)) : String(v));
    const [kind, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    if (kind === "client") {
      const who = id.slice(0, id.indexOf("/")), pool = id.slice(id.indexOf("/") + 1);
      const client = ConsumerCards.of(this.top).find((c) => String(c.id) === who);
      const straight = !(this.top?.pools || []).some((p) => String(p.id) === pool);
      return { from: `[data-pb-node="client:${esc(who)}"] [data-pb-anchor]`,
        to: straight ? `[data-pb-direct="${esc(pool)}"] [data-pb-direct-in]` : `[data-pb-pool="${esc(pool)}"] > [data-pb-in]`,
        attrs: `data-pb-cable="call" data-pb-client-id="${escapeHtml(who)}" data-pb-cable-key="${escapeHtml(key)}"`,
        title: `${client ? String(client.label || "") : "?"} → ${this.poolName(pool)}`, lit: false, cuts: false, quiet: !client };
    }
    if (kind === "direct") {
      const entry = (this.top?.liveCatalog || []).find((m) => String(m.pool) === id);
      const target = PoolBoard.key(entry);
      return { from: `[data-pb-direct="${esc(id)}"] [data-pb-direct-out]`, to: `[data-pb-key="${esc(target)}"] [data-pb-in]`,
        attrs: `data-pb-cable="direct" data-pb-cable-key="${escapeHtml(key)}"`, title: `${t("pbDirect")} → ${this.poolName(id)}`,
        lit: false, cuts: false, quiet: !target };
    }
    if (kind === ReaderBlock.PREFIX) {
      // The board names one reader, so this cable has no pool in its key: it goes from the row to the model card the name
      // resolves to. Nothing named: no cable, and that is said as the absence it is — a line to nowhere would draw the
      // operator's absence as a path. `quiet` because the row names the reader on itself: a drop here would be the same fact
      // twice.
      const name = this.top?.reader?.name || "";
      if (!name) return null;
      // The name is the entry's (`entryNameOf`): two accounts' rows of one model share their id, never their entry name.
      return { from: `[data-t="${ReaderBlock.HOOKS.row}"] [data-pb-out]`, to: `[data-pb-model][data-entry-name="${esc(name)}"] [data-pb-in]`,
        attrs: `data-pb-cable="${ReaderBlock.PREFIX}" data-pb-cable-key="${escapeHtml(key)}"`,
        title: `${t("pbReaderHead")} → ${name}`, lit: false, cuts: true, quiet: true };
    }
    if (kind !== "row") return null;
    const [poolId, rowId] = id.split("/");
    const pool = (this.top?.pools || []).find((p) => String(p.id) === poolId);
    const row = (pool?.steps || []).find((r) => String(r.id) === rowId);
    const target = PoolBoard.key(row);
    if (!target) return null;
    const runtime = this.runtime();
    const serving = runtime.available ? runtime.pools?.[pool.id]?.selectedStepId : null;
    return { from: `[data-pb-pool="${esc(pool.id)}"] [data-pb-row="${esc(row.id)}"] [data-pb-out]`, to: `[data-pb-key="${esc(target)}"] [data-pb-in]`,
      attrs: `data-pb-cable="row" data-pool="${escapeHtml(pool.id)}" data-row="${escapeHtml(row.id)}" data-pb-cable-key="${escapeHtml(key)}"`,
      title: `${pool.name || pool.id} → ${this.rowName(row)}`, lit: serving === row.id, cuts: true, quiet: !this.targetKnown(row) };
  }

  // The dots at the two ends of the cables that carry a request now have the ring (cables.css, .flowing); the ones a
  // cable carried through a moment ago lose it.
  ring(dots) {
    for (const dot of this.flowing) if (!dots.has(dot)) dot.classList?.remove("flowing");
    for (const dot of dots) dot.classList?.add("flowing");
    this.flowing = dots;
  }

  // What a cable's key says in the reading: "active" while a request runs through it, "recent" for a moment after.
  static flowOf(flow, key) {
    return flow.active.has(key) ? "active" : flow.recent.has(key) ? "recent" : "";
  }

  // The path through a card (the owner, 2026-10-12: "it is hard to see where the cables go"): from the card up to the clients that
  // reach it and down to the models it reaches — never sideways, so a model two pools share lights its own way up, not the other
  // pool's clients. Since 1.3.675 a client reaches what it called over three days (`calls`, the journal's): a pool, or a model
  // straight through its row of «Напрямую» — every pool and model is open to it, and a path to each would light the whole board.
  // Node keys are the cards' `data-pb-node`: client:<client id>, pool:<id>, row:<pool>/<row>, direct:<pool of one row>, model:<key>;
  // cable keys are the ones cableOf reads: client:<client id>/<pool>, row:<pool>/<row>, direct:<pool of one row>.
  static path(top, key) {
    const nodes = new Set(), cables = new Set();
    const clients = ConsumerCards.of(top);
    const pools = new Map((top?.pools || []).map((p) => [String(p.id), p]));
    const catalog = new Map((top?.liveCatalog || []).map((m) => [String(m.pool), m]));
    const callers = (pool) => clients.filter((c) => (c.calls || []).some((call) => String(call.pool) === pool));
    const [kind, ...rest] = String(key || "").split(":");
    const id = rest.join(":");
    const up = (node) => {
      if (nodes.has(node) && node !== key) return;
      nodes.add(node);
      const [k, ...r] = node.split(":");
      const v = r.join(":");
      if (k === "pool" || k === "direct") {
        for (const c of callers(v)) { nodes.add(`client:${c.id}`); cables.add(`client:${c.id}/${v}`); }
      } else if (k === "row") {
        up(`pool:${v.split("/")[0]}`);
      } else if (k === "model") {
        for (const [pid, pool] of pools) {
          for (const row of pool.steps || []) {
            if (PoolBoard.key(row) === v) { cables.add(`row:${pid}/${row.id}`); up(`row:${pid}/${row.id}`); }
          }
        }
        for (const [pool, entry] of catalog) {
          if (PoolBoard.key(entry) === v && callers(pool).length) { cables.add(`direct:${pool}`); up(`direct:${pool}`); }
        }
      }
    };
    const down = (node) => {
      nodes.add(node);
      const [k, ...r] = node.split(":");
      const v = r.join(":");
      if (k === "client") {
        const client = clients.find((c) => String(c.id) === v);
        for (const call of client?.calls || []) {
          const pool = String(call.pool);
          if (pools.has(pool)) { cables.add(`client:${v}/${pool}`); down(`pool:${pool}`); }
          else if (catalog.has(pool)) { cables.add(`client:${v}/${pool}`); down(`direct:${pool}`); }
        }
      } else if (k === "pool") {
        for (const row of pools.get(v)?.steps || []) down(`row:${v}/${row.id}`);
      } else if (k === "row") {
        const [pid, rid] = v.split("/");
        const row = (pools.get(pid)?.steps || []).find((x) => x.id === rid);
        const target = PoolBoard.key(row);
        if (target) { cables.add(`row:${v}`); nodes.add(`model:${target}`); }
      } else if (k === "direct") {
        const target = PoolBoard.key(catalog.get(v));
        if (target) { cables.add(`direct:${v}`); nodes.add(`model:${target}`); }
      }
    };
    if (!kind || !id) return { nodes, cables };
    up(key);
    down(key);
    return { nodes, cables };
  }

  // The lit path laid on the drawn board: its cards and cables marked (`tracing`, `on-path`). Pinned by a
  // click (`traced`), it stays until Esc or a click on it again, and only then does the rest step back —
  // the stylesheet's rule (pool-board.css; the owner, 2026-10-27: "do not make the other blocks transparent
  // when I only point at a block"); else it follows the pointer and lights, taking nothing away. A pinned path shows
  // only its own cables (`path-alone`, the owner, 2026-10-18: "hide the other cables while blocks are
  // selected, so they cannot be seen or clicked — they are hard to see anyway, and when I want to let the
  // selection go I sometimes hit them": a click on a cable cuts it). Only while a card of the path is on the
  // board: a pin on a card that is gone dims everything, as it did, and does not take the cables away as well.
  lightPath(reading) {
    const root = this.root?.querySelector?.("[data-pb-root]");
    if (!root) return;
    const path = this.trace && !this.drag?.moved ? PoolBoard.path(this.top, this.trace.key) : null;
    root.classList.toggle("tracing", !!path);
    root.classList.toggle("traced", !!this.trace?.pinned);
    let lit = 0;
    for (const el of root.querySelectorAll("[data-pb-node]")) {
      const on = !!path?.nodes.has(el.dataset.pbNode);
      el.classList.toggle("on-path", on);
      if (on) lit += 1;
    }
    for (const el of root.querySelectorAll("[data-pb-cable-key]")) el.classList.toggle("on-path", !!path?.cables.has(el.dataset.pbCableKey));
    root.classList.toggle("path-alone", !!this.trace?.pinned && lit > 0);
    this.paintDock(reading);
  }

  // ── the panel below (pool-dock.js) ──────────────────────────────────

  // What the board points at changes: a card under the pointer, a pinned one, or none. The panel goes on telling of the last card for a moment after the
  // pointer left it (PoolDock.LINGER), let go; then it says the hint again.
  point(trace) {
    const set = this.win?.setTimeout?.bind(this.win) || setTimeout, clear = this.win?.clearTimeout?.bind(this.win) || clearTimeout;
    clear(this.leftTimer);
    this.left = trace || !this.trace ? null : { key: this.trace.key, pinned: false };
    this.trace = trace;
    if (this.left) this.leftTimer = set(() => { this.left = null; this.paintDock(); }, PoolDock.LINGER);
  }

  // What the panel reads now: the card the board points at, its name, the route lit across the columns and its details. Nothing pointed at, or what is
  // pointed at gone from the board — null, and the panel says the hint.
  dockReader(reading = this.reading()) {
    const at = this.trace || this.left, aim = PoolDock.aim(at?.key), about = aim ? this.dockAbout(aim) : null;
    return about ? { aim, pinned: !!at.pinned, ...about, route: this.routeOf(at.key), detailsHtml: this.dockDetailsHtml(aim, reading) } : null;
  }

  dockHtml(reading = this.reading()) {
    // With no machine and the accounts' file not read (unread-lists.js) nobody knows that there is no account: the panel does not say to connect the first one.
    const bare = !this.unread.isUnknown("pools") && !reading.machines.length && !(this.top?.cloudAccounts || []).length;
    const { since } = this.silence, silence = since === null ? null : { since: this.controllerNow(since), now: this.controllerNow(this.now()) };
    return this.dock.html(this.dockReader(reading), bare, silence);
  }

  // The panel written over where it stands: what reads the same stays the same element, so a field typed in it keeps its focus and its words.
  paintDock(reading = this.reading()) {
    if (!this.root?.querySelectorAll) return 0;
    return this.live.paint(this.root, new Map([[PoolDock.LIVE, () => this.dockHtml(reading)]]));
  }

  // A card by what the strip says first: its name, and what stands under it.
  dockAbout({ kind, id }) {
    if (kind === "client") {
      const c = ConsumerCards.of(this.top).find((x) => String(x.id) === id);
      return c ? { name: String(c.label || ""), subHtml: `<span class="pb-key">${CaravanIcon.html("key")} …${escapeHtml(String(c.keyTail || ""))}</span>` } : null;
    }
    if (kind === "direct") {
      const entry = this.liveEntry(id);
      const where = entry ? this.targetOf(PoolBoard.key(entry))?.where || "" : "";
      return entry ? { name: String(entry.id), subHtml: escapeHtml([t("pbDirect"), where].filter(Boolean).join(" · ")) } : null;
    }
    if (kind === "pool") {
      const pool = (this.top?.pools || []).find((x) => String(x.id) === id);
      return pool ? { name: String(pool.name || pool.id), subHtml: PoolParts.kindHtml(pool.kind) } : null;
    }
    const target = this.targetOf(id);
    return target ? { name: target.name, subHtml: (target.icon ? CaravanIcon.html(target.icon) + " " : "") + escapeHtml(target.where) } : null;
  }

  // A model called straight, by the id of its pool of one row (`live:…`): what `liveCatalog` says of it, or null.
  liveEntry(pool) {
    return (this.top?.liveCatalog || []).find((m) => String(m.pool) === String(pool)) || null;
  }

  // A model's key (PoolBoard.key) as the strip says it: its name, and where it stands — its account, or
  // its machine (PoolParts.where). A key the board does not know is not a model of it.
  targetOf(key) {
    if (key.startsWith("acc:")) {
      const [accountId, ...rest] = key.slice(4).split("/");
      const account = this.account(accountId);
      return { name: rest.join("/"), icon: "cloud", where: account ? String(account.name || account.id) : accountId };
    }
    if (key.startsWith("out:")) {
      const found = this.output(key.slice(4));
      return found ? { name: this.cells().name(found.out), icon: "machines", where: PoolParts.where(found.out, found.group) } : { name: key.slice(4), where: "" };
    }
    return null;
  }

  // The route of a card, by column: the clients that reach it, its pools, its models — the lit path (path) said in names, in the
  // order of the board. A model two accounts offer is told by its account.
  routeOf(key) {
    const { nodes } = PoolBoard.path(this.top, key);
    const ids = (prefix) => [...nodes].filter((n) => n.startsWith(prefix)).map((n) => n.slice(prefix.length));
    const clientIds = new Set(ids("client:")), pools = new Set(ids("pool:"));
    const targets = ids("model:").map((k) => this.targetOf(k)).filter(Boolean);
    const models = targets.map((x) => (targets.filter((y) => y.name === x.name).length > 1 ? `${x.name} · ${x.where}` : x.name)).sort();
    return [
      { label: t("topologyClientsSection"), names: ConsumerCards.of(this.top).filter((c) => clientIds.has(String(c.id))).map((c) => String(c.label || "")) },
      { label: t("pbPoolsSection"), names: (this.top?.pools || []).filter((x) => pools.has(String(x.id))).map((x) => String(x.name || x.id)) },
      { label: t("topologyModelsLabel"), names: models },
    ];
  }

  // A pool in the panel: a phrase for each of its rows (pool-panel.js), and beside them what can be done with it — a new row, its settings, its switch
  // history. Its wrapper carries the pool, so the handlers find it by `closest("[data-pb-pool]")` as they did on its card.
  poolDetailsHtml(pool, reading = this.reading()) {
    const events = this.events(pool), open = this.history.has(pool.id) && events.length > 0;
    const history = events.length
      ? `<button class="pb-history-toggle${open ? " open" : ""}" type="button" data-pb-history aria-expanded="${open}" data-t="pb-history-toggle">${escapeHtml(t("poolHistory"))}</button>` : "";
    return new PoolPanel(reading.steps(pool), { levels: (account, model) => PoolBoard.levelsText(this.levelsOf(account, model).switchAt),
      side: `${this.settingsHtml(pool)}${history}${open ? this.historyHtml(pool, events) : ""}` }).html();
  }

  // A model in the strip. A subscription's: the account's two limit bars with the model's own levels and their handles
  // (levelsHtml) — the model's name for the proxy's word on them, "stopped" or "steps aside", above the bars —; an account
  // with no limits to read says its state instead. A machine's: model-panel.js. The handles are found by their own attributes,
  // so the handlers need no wrapper here.
  modelDetailsHtml(key, reading = this.reading()) {
    if (key.startsWith("acc:")) {
      const [accountId, ...rest] = key.slice(4).split("/");
      const account = this.account(accountId);
      if (!account) return "";
      const owner = String(account.testAliasOf || account.id);
      const reads = PoolCards.subscription(account) && !!account.hasCredential;
      const bars = reads ? this.levelsHtml(account, owner, rest.join("/")) : "";
      const note = account.hasCredential ? t("cloudConnected") : PoolCards.unsigned(account);
      return `<div class="pb-dock-levels" data-t="pb-dock-levels">${bars || `<p class="pb-dock-note">${escapeHtml(note)}</p>`}</div>`
        + PoolBoard.workFieldHtml(account.id, rest.join("/"), this.workOf(accountId, rest.join("/")));
    }
    if (key.startsWith("out:")) {
      const found = reading.output(key.slice(4));
      return found ? new ModelPanel({ out: found.out, machine: found.group, reading, page: { switches: this.switches,
        queue: (told) => this.queueLiveHtml(key, reading, told), side: this.unread.whenKnown("clients", this.queue.sideHtml(this.top?.proxyPolicy)) } }).html() : "";
    }
    return "";
  }

  // "What it does" of a key's model in the strip (`workOf`): one of the jobs the controller offers, or "not said". Several
  // jobs kept (a file written by hand, the API) are said as they are, not as the first of them; choosing one replaces them.
  static workFieldHtml(accountId, model, work) {
    if (!work) return "";
    const word = (job) => t(JOB_LABELS[job] || job);
    const several = work.said.length > 1;
    const chosen = several ? null : (work.said[0] || "");
    const kept = several ? `<option value="" selected disabled>${escapeHtml(work.said.map(word).join(", "))}</option>` : "";
    const options = [["", t("pbWorkUnsaid")], ...work.offered.map((job) => [job, word(job)])]
      .map(([value, text]) => `<option value="${escapeHtml(value)}"${value === chosen ? " selected" : ""}>${escapeHtml(text)}</option>`).join("");
    return `<label class="pb-dock-work" data-t="pb-dock-work" data-t-state="${work.said.length ? "said" : "unsaid"}"><span>${escapeHtml(t("pbWork"))}</span>`
      + `<select class="pb-work-field" data-pb-work data-pb-work-account="${escapeHtml(accountId)}" data-pb-work-model="${escapeHtml(model)}"`
      + ` title="${escapeHtml(t("pbWorkHint"))}">${kept}${options}</select></label>`;
  }

  // The details of the card in the strip. A client's links, tests and errors stand here, in one wrapper
  // that carries its id: the handlers find the client by it, as they did on its card (`display:
  // contents` — the wrapper has no box, the parts flow in the strip's columns).
  dockDetailsHtml({ kind, id }, reading) {
    if (kind === "model") return this.modelDetailsHtml(id, reading);
    if (kind === "pool") {
      const pool = (this.top?.pools || []).find((x) => String(x.id) === id);
      return pool ? this.poolDetailsHtml(pool, reading) : "";
    }
    if (kind === "direct") {
      const entry = this.liveEntry(id);
      return entry ? this.modelDetailsHtml(PoolBoard.key(entry), reading) : "";
    }
    if (kind !== "client") return "";
    const c = ConsumerCards.of(this.top).find((x) => String(x.id) === id);
    if (!c) return "";
    return `<div class="pb-dock-client" data-pb-client="${escapeHtml(String(c.id))}" data-t="pb-dock-client">${this.asksHtml(c)}${this.probesHtml(c)}${this.missesHtml(c)}</div>`;
  }

  // The pointer over a card: its path, unless one is pinned or a cable, a row or a card is in the hand. The strip
  // under the pointer, when it is not pinned, is inert: the pointer is on whatever stands under it. The cards that pass under a
  // pointer that has not moved, because the board scrolled across beneath it (`bringIn`), are not pointed at: the path stays
  // on the card the person was on until the pointer moves again.
  hover(event) {
    if (this.settling) {
      if (!PoolReveal.moved(this.settling, event.clientX, event.clientY)) return;
      this.settling = null;
    }
    if (this.trace?.pinned || this.drag || this.carry?.busy || this.cardCarry?.busy) return;
    const key = event.target.closest?.("[data-pb-node]")?.dataset.pbNode || null;
    if ((this.trace?.key || null) === key) return;
    this.point(key ? { key, pinned: false } : null);
    this.lightPath();
    this.scheduleReveal(key);
  }

  // The pointer rests on a card: after a moment the board brings what its path leads to, beyond the edge of a column or of the
  // window, into view (the owner, 2026-10-18, pool-reveal.js). Going on to another card, or off the cards, ends the wait.
  scheduleReveal(key) {
    const set = this.win?.setTimeout?.bind(this.win) || setTimeout, clear = this.win?.clearTimeout?.bind(this.win) || clearTimeout;
    clear(this.revealTimer);
    this.revealTimer = 0;
    if (!key) return;
    const mine = set(() => { if (this.revealTimer === mine) this.revealTimer = 0; this.reveal(key); }, PoolReveal.DELAY);
    this.revealTimer = mine;
  }

  // The path of `key` followed: the box across and the columns up or down move so that the cards of the path that stood out of view
  // come into it (PoolReveal.plan). Not while the pointer has gone on to another card, or something is in the hand, or the person
  // is scrolling themselves.
  reveal(key) {
    const box = this.root?.querySelector?.("[data-pb-root]");
    if (!box || !this.top || this.trace?.key !== key || this.busy) return false;
    if (this.now() - this.userScrolled < PoolReveal.QUIET) return false;
    const input = this.revealInput(box, key);
    return input ? this.bringIn(box, PoolReveal.plan(input)) : false;
  }

  // Where the cards of a path stand now, in the screen's numbers: the card under the pointer, the other cards of its path (only
  // what counts of each), the room of every column's body, the box, the window and the strip under the columns (its top is the
  // floor: the columns end above it, issue #8).
  revealInput(box, key) {
    const path = PoolBoard.path(this.top, key);
    const rect = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, right: r.right ?? r.left + r.width, top: r.top, bottom: r.bottom ?? r.top + r.height }; };
    const columns = {};
    for (const body of this.root?.querySelectorAll?.("[data-pb-scroll]") || []) { const r = rect(body); columns[body.dataset.pbScroll] = { top: r.top, bottom: r.bottom }; }
    let hovered = null;
    const anchors = [];
    for (const el of this.root?.querySelectorAll?.("[data-pb-node]") || []) {
      const id = el.dataset.pbNode, column = el.closest?.("[data-pb-scroll]")?.dataset.pbScroll;
      if (!column || (id !== key && !path.nodes.has(id))) continue;
      if (id === key) hovered = { column, rect: rect(el) };
      else anchors.push({ column, rect: PoolReveal.anchor(id, rect(el)) });
    }
    if (!hovered) return null;
    const dock = this.root?.querySelector?.("[data-pb-dock]"), b = rect(box);
    return { screen: { width: Number(this.win?.innerWidth) || Infinity, height: Number(this.win?.innerHeight) || Infinity },
      box: { left: b.left, right: b.right }, floor: dock ? rect(dock).top : null, hovered, columns, anchors, side: PoolReveal.side(key) };
  }

  // The plan done, smoothly (at once for a person who asked for less motion). A move that would change nothing — the box cannot
  // scroll that way, the column stands at its end — is not made. Across, the cards move under a pointer that stands still: it
  // is told to `hover` as the place to leave from.
  bringIn(box, plan) {
    const calm = !!this.win?.matchMedia?.("(prefers-reduced-motion: reduce)")?.matches, behavior = calm ? "auto" : "smooth";
    const go = (el, side, delta) => {
      const wide = side === "left", now = wide ? el.scrollLeft : el.scrollTop, room = wide ? el.scrollWidth - el.clientWidth : el.scrollHeight - el.clientHeight;
      const to = Math.max(0, Math.min(room, now + delta));
      if (!(Math.abs(to - now) >= 1)) return false;
      if (el.scrollTo) el.scrollTo({ [side]: to, behavior });
      else if (wide) el.scrollLeft = to;
      else el.scrollTop = to;
      return true;
    };
    let moved = false;
    if (plan.dx && go(box, "left", plan.dx)) { moved = true; this.settling = { ...this.pointer }; }
    for (const body of this.root?.querySelectorAll?.("[data-pb-scroll]") || []) {
      const dy = plan.dy[body.dataset.pbScroll];
      if (dy && go(body, "top", dy)) moved = true;
    }
    return moved;
  }

  // A click on a card — not on one of its controls — pins its path; on the pinned card, lets it go. A click that is on
  // neither the pinned card nor its strip lets the pin go too (the owner, 2026-10-14: "I click another pool, or an empty
  // place between the blocks, and the focus does not leave"): on an empty place of the board, or in a text field of
  // another card — the field takes the keyboard's focus, and the path must not stay lit on the old card. A click on
  // another card's own place pins that card instead; a button of any card does its own work and leaves the pin.
  pin(event) {
    const target = event.target;
    const key = target.closest?.("[data-pb-node]")?.dataset.pbNode || null;
    const held = this.trace?.pinned ? this.trace.key : null;
    if (target.closest?.("button, input, select, textarea, a, label, [data-pb-out], [data-pb-in], [data-pb-grab], [data-pool-grip], [data-pb-card-grip], [data-level-account]")) {
      return held && key && key !== held && PoolBoard.isField(target) ? this.letGo() : false;
    }
    if (!key) return held && PoolBoard.emptyPlace(target) ? this.letGo() : false;
    this.point(held === key ? null : { key, pinned: true });
    this.drawCables();
    this.scheduleReveal(null);
    if (this.trace) this.reveal(key);       // a click is meant: the path is followed at once, as it was after the pointer rested
    return true;
  }

  letGo() {
    this.point(null);
    this.drawCables();
    return true;
  }

  static isField(target) {
    return ["INPUT", "SELECT", "TEXTAREA"].includes(String(target?.tagName || "").toUpperCase());
  }

  // The board's own ground: its columns, with the gaps between the cards and the heads over them, and the box that
  // holds them. Not the strip, the chooser or a window — they stand beside the columns, in the box.
  static emptyPlace(target) {
    return !!target.closest?.("[data-pb-cols]") || !!target.matches?.("[data-pb-root]");
  }

  // Whether the board has what a row's cable would go to: its account, or its output.
  targetKnown(row) {
    if (row.kind === "account") return !!this.account(row.accountId);
    if (row.kind === "output") return !!this.output(row.output);
    return false;
  }

  // A cable: its wide twin the pointer finds — on a cable a click cuts, a pool's row's —, and the line. `flow` is what the
  // monitor says of it: "active" — a request runs through it, its drops run over it (cable-flow.js) —, "recent" — one did a
  // moment ago —, or "". Either one lights the line, as the row that serves does.
  static cableHtml(a, b, attrs, lit, title, flow = "", now = 0, key = "", cuts = true, stage = "") {
    const d = PoolBoard.curve(a, b);
    return `<g ${attrs}><title>${escapeHtml(String(title || ""))}</title>${cuts ? `<path class="pb-cable-hit" d="${d}"></path>` : ""}`
      + `<path class="pb-cable${lit || flow ? " lit" : ""}" d="${d}"></path>${flow === "active" ? CableFlow.twin(d, "", now, { key: key ? `pb:${key}` : "", from: a, to: b, stage }) : ""}</g>`;
  }

  drawSoon() {
    const later = this.win?.requestAnimationFrame?.bind(this.win) || ((fn) => setTimeout(fn, 0));
    later(() => this.drawCables());
  }

  // ── the page ────────────────────────────────────────────────────────

  // The board stands in `container`, which the page keeps: its listeners are bound once, and every
  // drawing after that only replaces what is inside.
  mount(container) {
    if (!container) return;
    this.root = container;
    if (!container.dataset.pbBound) {
      container.dataset.pbBound = "1";
      // The columns scroll, each on its own (1.3.548): a carry that leans on the edge of its column scrolls it, and moves the cables of what it carries. A card
      // sways only a little: a column cuts what stands out of it.
      const scroller = (list) => list?.closest?.("[data-pb-scroll]") || container.querySelector?.("[data-pb-root]");
      const carried = { win: this.win, doc: this.doc, scroller, sway: PoolBoard.SWAY, onMove: () => this.drawCables(), onRest: () => this.rested() };
      this.carry = new StepCarry(container, { ...carried, onSort: (poolId, ids, from) => this.sortRows(poolId, ids, from) });
      this.cardCarry = new StepCarry(container, { ...carried, parts: PoolBoard.CARDS, onSort: (kind, ids, from) => this.saveOrder(kind, ids, from) });
      this.actions.edits.askBeforeLeaving(this.win, [this.carry, this.cardCarry]);
      container.addEventListener("pointerdown", (event) => this.press(event));
      container.addEventListener("click", (event) => { this.click(event); });
      container.addEventListener("change", (event) => { this.change(event); });
      container.addEventListener("input", (event) => {
        const slider = event.target.closest?.("[data-level-account]");
        if (slider) previewSwitchLevel(slider);
        if (event.target.closest?.("[data-pb-pick-query]")) this.find(event.target.value);
        if (event.target.closest?.("[data-pb-choose-query]")) this.chooseFind(event.target.value);
        if (event.target.closest?.("[data-pb-deny-query]")) this.denyFind(event.target.value);
      });
      container.addEventListener("keydown", (event) => this.key(event));
      this.win?.addEventListener?.("keydown", (event) => this.escape(event));
      // The path under the pointer lights as it moves; it goes dark when the pointer leaves the board.
      container.addEventListener("pointerleave", () => {
        this.scheduleReveal(null);
        if (!this.trace || this.trace.pinned) return;
        this.point(null);
        this.lightPath();
      });
      // Where the pointer is, for the board to leave from when it scrolls across under it (`bringIn`); and the person's own
      // scrolling, which the board does not fight (`reveal`). A pointer that moves is no longer a still one.
      container.addEventListener("pointermove", (event) => {
        this.pointer = { x: Number(event.clientX) || 0, y: Number(event.clientY) || 0 };
        if (this.settling && PoolReveal.moved(this.settling, event.clientX, event.clientY)) this.settling = null;
      }, { passive: true });
      for (const kind of ["wheel", "touchmove"]) container.addEventListener(kind, () => { this.userScrolled = this.now(); }, { passive: true });
      // A pool's field let go: the drawing that waited for it lands (`typing`) once the focus has
      // moved on — to another of them, and it waits on.
      container.addEventListener("focusout", (event) => {
        if (!event.target.closest?.("[data-pb-pool-name],[data-pb-pool-window],[data-pb-work],[data-pb-queue-field],[data-pb-client-name]")) return;
        (this.win?.setTimeout?.bind(this.win) || setTimeout)(() => this.settled(), 0);
      });
      // A model of the list is pressed with the search field keeping the focus: the page's drawing
      // waits for that field (topology-render.js) and, let go between press and click, would put a
      // new button under the pointer before the click lands on the old one.
      container.addEventListener("mousedown", (event) => {
        if (event.target.closest?.("[data-pb-pick-model]")) event.preventDefault?.();
      });
      this.win?.addEventListener?.("resize", () => this.drawCables());
      // A column scrolls on its own, and a cable runs from dot to dot: the dots moved, so the cables are drawn again,
      // once a frame however many scroll events come.
      container.addEventListener("scroll", (event) => { if (event.target?.matches?.("[data-pb-scroll]")) this.scrolled(event.target); }, { capture: true, passive: true });
      container.addEventListener("pointerover", (event) => this.hover(event));
      READING_LANDED.add(() => this.redraw());
      // The monitor read: the cables that carry a request now run their drops (pool-flow.js), and every part that reads otherwise is written over.
      ACTIVITY_SEEN.add(() => { this.paintFlow(); this.paintLive(); });
    }
    const box = container.querySelector?.("[data-pb-root]");
    if (box && this.scroll) {
      box.scrollTop = this.scroll.top;
      box.scrollLeft = this.scroll.left;
      PoolBoard.scrollColumns(container, this.scroll.columns);
    }
    this.settle(this.keyboard);
    this.drawSoon();
  }

  // What a drawing of the whole board must not make jump: the button the keyboard is on, and where the rings are in their turn.
  settle(address) {
    PoolLive.focus(this.root, address);
    PoolLive.turn(this.root);
  }

  // One drawing of the cables per frame, however many scroll events a column sends. A column that is not at its top is
  // `scrolled`: its head, which stands over the body that scrolls, then has a line under it (pool-board.css).
  scrolled(column = null) {
    column?.classList?.toggle("scrolled", Number(column.scrollTop) > 0);
    if (this.scrollQueued) return;
    this.scrollQueued = true;
    this.nextFrame(() => { this.scrollQueued = false; this.drawCables(); });
  }

  // The board alone drawn anew — a reading landed, a card opened. While something is held the
  // drawing waits for its release (settled), and a level's handle is told to wait for it too.
  redraw() {
    if (this.busy || this.typing() || this.pressed()) {
      this.pending = true;
      if (switchDrag.active) switchDrag.deferred = true;
      return;
    }
    const el = this.root?.querySelector?.("[data-pb-root]");
    if (!el) return;
    // A reading that lands while a search field is typed in keeps the field and its caret.
    const field = this.doc?.activeElement;
    const kept = PoolBoard.FINDS.find(([mark]) => field?.matches?.(mark))?.[1] || null;
    const caret = kept ? [field.selectionStart, field.selectionEnd] : null;
    const tops = PoolBoard.columnScrolls(el), address = PoolLive.addressOf(field, this.root);
    el.innerHTML = this.inner();
    PoolBoard.scrollColumns(el, tops);
    if (kept) this.focusField(kept, caret);
    else this.settle(address);
    this.drawSoon();
  }

  // The board's search fields — the account's list under "＋ model", the chooser's and the window of a client's refusals: the mark a
  // field is known by, and where it is found again in the board drawn anew.
  static FINDS = [["[data-pb-pick-query]", "[data-pb-picker] [data-pb-pick-query]"],
    ["[data-pb-choose-query]", "[data-pb-chooser] [data-pb-choose-query]"], ["[data-pb-deny-query]", "[data-pb-deny] [data-pb-deny-query]"]];

  // A pool's name or its window being typed: the board's own drawing waits until the field lets
  // go (`focusout`, bound on mount). A reading that landed mid-number drew the field anew with what
  // the controller keeps, and the digits typed so far went with it. A model's "What it does" holds
  // it too: drawn anew, its list would close under the pointer. The page's drawing waits for any
  // field already (topology-render.js).
  typing() {
    return !!this.doc?.activeElement?.matches?.("[data-pb-pool-name],[data-pb-pool-window],[data-pb-work],[data-pb-queue-field],[data-pb-client-name]");
  }

  // A field is typed in and holds what nobody has been told of: the answer to another edit, drawn now, would take it away. One that has been sent, by Enter or
  // by an arrow, holds nothing of the kind with the focus still in it, and its answer is drawn at once.
  unsent() {
    const field = this.doc?.activeElement;
    return this.typing() && field.value !== (this.told.get(field) ?? field.defaultValue ?? field.value);
  }

  // What the pointer held is let go: the drawings that waited for it land now — the board's own,
  // and the page's (topology-render.js deferred it while the board was busy).
  settled() {
    if (this.busy) return;
    if (this.pending) {
      this.pending = false;
      this.redraw();
    }
    flushPendingTopologyRender();
  }

  // ── what the operator does ──────────────────────────────────────────

  // A door of the controller asked, one edit after another (pool-edits.js): the answer draws the board, a refusal is said and answered with null. `row` — the
  // pool's row that `body` edits, as the page shows it when the person means it.
  send(path, body, row = this.actions.stored(body.poolId)?.steps.find(({ id }) => id === (body.rowId || body.stepId))) {
    const { edits } = this.actions;
    return row ? edits.row(body.poolId, row, path, body) : edits.send(path, () => body);
  }

  async click(event) {
    // A click on an output lists where its cable can go. The click that ends a carried cable never
    // comes here (`OwnClick`).
    const opener = PoolBoard.opener(event.target);
    if (opener) {
      event.stopPropagation?.();
      return this.openChooser(opener);
    }
    // A click anywhere but in the chooser closes it; a button still does its own work, a card's free
    // place only closes the list — it does not pin a path as well.
    const closed = this.chooser && !event.target.closest?.("[data-pb-chooser]") ? this.closeChooser() : null;
    const el = event.target.closest?.("[data-pb-add-pool],[data-pb-arrange],"
      + "[data-pb-row-remove],[data-pb-pool-copy],[data-pb-pool-delete],[data-pb-history],[data-pb-settings],[data-pb-copy-url],[data-pb-tests],[data-pb-probe],[data-pb-probe-close],"
      + "[data-pb-queue-open],[data-pb-client-name-open],[data-pb-deny-open],[data-pb-deny-close],[data-pb-move-delete],[data-pb-move-keep],"
      + "[data-pb-more],[data-od-list-press],[data-pb-cable],[data-api-retry],[data-upstream-fold],[data-sub-banner-fold],"
      + "[data-pb-add-model],[data-pb-pick-model],[data-pb-pick-close],[data-pb-model-remove],"
      + "[data-pb-choose],[data-pb-choose-close],[data-pb-bypass]");
    // The window of a client's refusals closes on a click beside its box, as on "Done".
    if (!el && this.denying && event.target.matches?.("[data-pb-deny]")) return this.closeDeny();
    if (!el) return closed || this.pin(event) || null;
    event.stopPropagation?.();
    if (el.hasAttribute("data-pb-choose")) return this.choose(el.dataset.pbChoose);
    // The reader's bypass switch (issue #283): the board's fact flips, the name stays; the entry gates the reading by the
    // same fact the block draws, so what a client gets and what the toggle says cannot part.
    if (el.hasAttribute("data-pb-bypass")) return this.toggleBypass();
    if (el.hasAttribute("data-pb-choose-close")) return this.closeChooser();
    if (el.hasAttribute("data-pb-arrange")) return this.arrange();
    if (el.hasAttribute("data-pb-queue-open")) { this.queue.open = !this.queue.open; return this.redraw(); }
    if (el.hasAttribute("data-pb-client-name-open")) { this.clientName.open = !this.clientName.open; return this.redraw(); }
    const poolId = el.closest("[data-pb-pool]")?.dataset.pbPool || "";
    const rowId = el.closest("[data-pb-row]")?.dataset.pbRow || "";
    if (el.hasAttribute("data-api-retry")) return this.send("/api/cloud-api-health/retry", { key: el.dataset.apiRetry });
    // The 24h cloud-error line unfolds its list (issue #9); the fold is per account (ui.upstreamErrorsOpen), so the redraw keeps it.
    if (el.hasAttribute("data-upstream-fold")) { toggleUpstreamErrors(el.dataset.upstreamFold); return this.redraw(); }
    // The red plan-limit banner unfolds its details (issue #24); the fold is per account (ui.subBannerOpen), so the redraw keeps it.
    if (el.hasAttribute("data-sub-banner-fold")) { toggleSubBanner(el.dataset.subBannerFold); return this.redraw(); }
    if (el.hasAttribute("data-pb-add-pool")) return this.addPool();
    if (el.hasAttribute("data-pb-deny-open")) return this.openDeny(el.closest("[data-pb-client]")?.dataset.pbClient || "");
    if (el.hasAttribute("data-pb-deny-close")) return this.closeDeny();
    if (el.hasAttribute("data-pb-move-delete")) return this.answerMove(true);
    if (el.hasAttribute("data-pb-move-keep")) return this.answerMove(false);
    if (el.hasAttribute("data-pb-row-remove")) return this.removeRow(poolId, rowId);
    if (el.hasAttribute("data-pb-pool-copy")) return this.copyPool(poolId);
    if (el.hasAttribute("data-pb-pool-delete")) return this.actions.remove(poolId);
    if (el.hasAttribute("data-pb-history")) { this.toggle(this.history, poolId); return this.redraw(); }
    if (el.hasAttribute("data-pb-settings")) { this.toggle(this.settings, poolId); return this.redraw(); }
    if (el.hasAttribute("data-pb-copy-url")) return this.copyUrl();
    if (el.hasAttribute("data-pb-tests")) { this.toggle(this.tests, el.closest("[data-pb-client]")?.dataset.pbClient || ""); return this.redraw(); }
    if (el.hasAttribute("data-pb-probe")) return this.runProbe(el.closest("[data-pb-client]")?.dataset.pbClient || "", el.dataset.pbProbe);
    if (el.hasAttribute("data-pb-probe-close")) return this.closeProbe();
    if (el.hasAttribute("data-od-list-press")) return this.switches.press(el);
    if (el.hasAttribute("data-pb-more")) { this.toggle(this.expanded, el.dataset.pbMore); return this.redraw(); }
    if (el.hasAttribute("data-pb-add-model")) return this.openPicker(el.dataset.pbAddModel);
    if (el.hasAttribute("data-pb-pick-close")) return this.closePicker();
    if (el.hasAttribute("data-pb-pick-model")) return this.addModel(el.dataset.pbPickModel);
    if (el.hasAttribute("data-pb-model-remove")) {
      const model = el.closest("[data-pb-model]");
      return this.removeModel(model?.dataset.account || "", model?.dataset.model || "");
    }
    return this.cut(el);
  }

  // ── the models on the right ─────────────────────────────────────────

  // "＋ model" opens the account's list in its card, the search field ready to type in; one list is
  // open at a time. A list the controller had not read, or could not, is asked for again.
  openPicker(accountId) {
    const account = this.account(accountId);
    if (!account) return null;
    const owner = String(account.testAliasOf || account.id);
    const known = this.catalogues.get(owner);
    if (known && (known.error || (!known.loading && known.fetchedAt == null && !(known.models || []).length))) this.catalogues.delete(owner);
    this.picking = { accountId: account.id, query: "" };
    this.redraw();
    this.focusFind();
    return true;
  }

  closePicker() {
    if (!this.picking) return null;
    this.picking = null;
    this.letGoFind();
    this.redraw();
    return true;
  }

  // What is typed redraws the found models alone: the whole card drawn again would take the field
  // away mid-word.
  find(query) {
    if (!this.picking) return;
    this.picking.query = String(query || "");
    const account = this.account(this.picking.accountId);
    const body = this.root?.querySelector?.("[data-pb-picker] [data-pb-pick-body]");
    if (account && body) body.innerHTML = this.pickBodyHtml(account, String(account.testAliasOf || account.id), this.shownOf(account), this.picking.query);
  }

  // In the search field Enter puts the first model found on the card (or the typed id, when nothing
  // is found), and Escape closes the list.
  key(event) {
    if (this.probe && event.key === "Escape") {
      event.preventDefault?.();
      return this.closeProbe();
    }
    // In the chooser's search Enter picks the first place it finds that can be picked, and Escape
    // closes it.
    if (this.chooser && event.target.closest?.("[data-pb-choose-query]")) {
      if (event.key === "Escape") {
        event.preventDefault?.();
        return this.closeChooser();
      }
      if (event.key !== "Enter") return null;
      event.preventDefault?.();
      const first = this.root?.querySelector?.("[data-pb-chooser] [data-pb-choose]:not([disabled])");
      return first ? this.choose(first.dataset.pbChoose) : null;
    }
    if (!this.picking || !event.target.closest?.("[data-pb-pick-query]")) return null;
    if (event.key === "Escape") {
      event.preventDefault?.();
      return this.closePicker();
    }
    if (event.key !== "Enter") return null;
    event.preventDefault?.();
    const first = this.root?.querySelector?.("[data-pb-picker] [data-pb-pick-model]");
    return first ? this.addModel(first.dataset.pbPickModel) : null;
  }

  // The model goes on the card; the list closes with the answer. Refused — the list stays open, and
  // the toast says why.
  async addModel(model) {
    const was = this.picking;
    if (!was || !model) return null;
    this.picking = null;
    const res = await this.send("/api/pools/add-model", { accountId: was.accountId, model });
    if (!res) {
      this.picking = was;
      this.redraw();
      return null;
    }
    this.letGoFind();
    return res;
  }

  removeModel(accountId, model) {
    if (!accountId || !model) return null;
    return this.send("/api/pools/remove-model", { accountId, model });
  }

  focusFind(caret = null) {
    this.focusField("[data-pb-picker] [data-pb-pick-query]", caret);
  }

  // A search field of the board takes the focus, its caret where it was — at the end, when new.
  focusField(selector, caret = null) {
    const field = this.root?.querySelector?.(selector);
    if (!field) return;
    field.focus?.();
    const end = String(field.value || "").length;
    field.setSelectionRange?.(caret?.[0] ?? end, caret?.[1] ?? end);
  }

  // The search field lets go of the focus: the page's drawing waited for it (topology-render.js,
  // topologyInteractionActive) and lands when it does.
  letGoFind() {
    this.letGoField("[data-pb-pick-query]");
  }

  letGoField(selector) {
    const field = this.doc?.activeElement;
    if (field?.matches?.(selector)) field.blur?.();
  }

  toggle(set, key) {
    if (set.has(key)) set.delete(key); else set.add(key);
  }

  async change(event) {
    const queueField = event.target.closest?.("[data-pb-queue-field]");
    if (queueField) return this.savePolicy(this.queue, queueField);
    const nameField = event.target.closest?.("[data-pb-client-name]");
    if (nameField) return this.savePolicy(this.clientName, nameField);
    const slider = event.target.closest?.("[data-level-account]");
    if (slider) return saveSwitchLevel(slider, (top) => this.applied(top), () => this.redraw());
    const deny = event.target.closest?.("[data-pb-deny-key]");
    if (deny) return this.toggleDeny(deny.dataset.pbDenyKey, !!deny.checked);
    const twin = event.target.closest?.("[data-pb-move-twin]");
    if (twin) {
      if (twin.checked) this.moveKept.delete(twin.dataset.pbMoveTwin); else this.moveKept.add(twin.dataset.pbMoveTwin);
      return this.paintMoveButton();
    }
    const work = event.target.closest?.("[data-pb-work]");
    if (work) return this.saveWork(work);
    const probeModel = event.target.closest?.("[data-pb-probe-model]");
    if (probeModel) {
      this.probeModel.set(String(probeModel.closest("[data-pb-client]")?.dataset.pbClient || ""), String(probeModel.value || ""));
      this.paintDock();
      return true;
    }
    const [mark, key] = PoolBoard.FIELDS.find(([one]) => event.target.closest?.(one)) || [];
    return key ? this.saveField(event.target.closest(mark), key) : null;
  }

  // "What it does" chosen on a key model's strip: one job, or "not said" — an empty list takes the word back. The field lets
  // go first, so the drawing that waited for it (`typing`) lands with the answer. Refused, the board is drawn with what the
  // controller keeps, and the toast says why (`send`).
  async saveWork(field) {
    const value = String(field.value || "");
    field.blur?.();
    const res = await this.send("/api/pools/model-jobs", { accountId: field.dataset.pbWorkAccount || "", model: field.dataset.pbWorkModel || "",
      jobs: value ? [value] : [] });
    if (!res) this.redraw();
    return res;
  }

  // The fields of a pool: its name, the window it states and that window's switch.
  static FIELDS = [["[data-pb-pool-name]", "name"], ["[data-pb-pool-window]", "contextLength"], ["[data-pb-pool-window-auto]", "contextAuto"]];

  // A pool's field let go, saved by the pool cards' door — that field alone, over whatever the pool holds by then. A name left blank is the one it has; a blank
  // window is "I state nothing", not zero: the controller keeps none then. Not saved (a number below 1), the toast says why, and the field shows what the
  // pool holds — unless something else has been typed into it by then. The field has told it when the save's turn comes, not before: of three steps of an arrow
  // the answer to the first would put the field back.
  async saveField(field, key) {
    const poolId = field.closest("[data-pb-pool]")?.dataset.pbPool || "", box = key === "contextAuto", { value } = field;
    const shown = () => (box ? !!field.checked : String(field.value || "").trim()), said = shown();
    const res = await this.actions.save(poolId, (pool) => {
      this.told.set(field, value);
      return { [key]: key === "name" ? said || pool.name : said };
    });
    const pool = this.actions.stored(poolId);
    if ((res && res !== PoolEdits.NOTHING) || !pool || shown() !== said) return res;
    Object.assign(field, box ? { checked: !!pool[key] } : { value: String(pool[key] || "") });
    this.told.set(field, field.value);
    return res;
  }

  // "+ New pool": an empty pool named by the controller ("Pool", "Pool 2"…); its name waits in
  // the field, chosen, for the operator to type over it.
  async addPool() {
    return this.nameIt(await this.send("/api/pools/create", {}));
  }

  // "⧉" on a pool's head (the owner, 2026-10-29: a button that copies a pool already made): the copy stands under it.
  async copyPool(poolId) {
    return this.nameIt(await this.send("/api/pools/copy", { id: poolId }));
  }

  // A pool the board has just made takes the keyboard in its name: the name is what its clients will call it by.
  nameIt(res) {
    const id = res?.pool?.id;
    const esc = (v) => (globalThis.CSS?.escape ? globalThis.CSS.escape(String(v)) : String(v));
    const field = id ? this.root?.querySelector?.(`[data-pb-pool="${esc(id)}"] [data-pb-pool-name]`) : null;
    field?.focus?.();
    field?.select?.();
    return res;
  }

  async removeRow(poolId, rowId) {
    const pool = this.actions.stored(poolId);
    const index = (pool?.steps || []).findIndex((s) => s.id === rowId);
    if (index < 0) return null;
    const sure = await this.confirm(t("pbRowRemoveText", { n: String(index + 1), row: this.rowName(pool.steps[index]), pool: pool.name || pool.id }),
      { title: t("poolStepRemove"), danger: true, confirmLabel: t("poolStepRemove") });
    if (!sure) return null;
    return this.send("/api/pools/remove-step", { poolId, stepId: rowId }, pool.steps[index]);
  }

  // A click on a pool's row's cable cuts it, after one question that names both of its ends. A client's cable and a cable of
  // «Напрямую» are what was called: nothing to cut (cableHtml gives them no place for a click).
  //
  // A reader cable is cut the same way, and the answer is the absence written back: the name is set to nothing, not to an
  // empty name, so the wiring reads as the absence it is (`EntryModels::reader` in rust/crates/rules/src/entry_models.rs).
  async cut(el) {
    if (el.dataset.pbCable === "row") {
      const pool = this.actions.stored(el.dataset.pool);
      const index = (pool?.steps || []).findIndex((s) => s.id === el.dataset.row);
      if (index < 0) return null;
      const sure = await this.confirm(t("pbCutRowText", { n: String(index + 1), pool: pool.name || pool.id, target: this.rowName(pool.steps[index]) }),
        { title: t("pbCutTitle"), danger: true, confirmLabel: t("pbCutTitle") });
      return sure ? this.send("/api/pools/connect-row", { poolId: pool.id, rowId: el.dataset.row, target: null }, pool.steps[index]) : null;
    }
    if (el.dataset.pbCable === ReaderBlock.PREFIX) {
      const named = this.top?.reader?.name || "";
      if (!named) return null;
      const sure = await this.confirm(t("pbReaderCutText", { reader: named }),
        { title: t("pbCutTitle"), danger: true, confirmLabel: t("pbCutTitle") });
      return sure ? this.send("/api/board/reader", ReaderBlock.body(null)) : null;
    }
    return null;
  }

  // The reader's bypass switch (issue #283): flip the board's fact, and say nothing of the name — another window may have named another reader since this page
  // read it (issue #772). The answer's topology redraws the block from the board, not from a guess.
  async toggleBypass() {
    return this.send("/api/board/reader", ReaderBlock.switched(!ReaderBlock.bypassOn(this.top?.reader)));
  }

  // ── carrying a cable ────────────────────────────────────────────────

  // How far a press travels before it is a cable: one that stays is a click, and a click on an
  // output lists where its cable can go (the chooser).
  static SLOP = 5;
  // Where a cable in the hand leans on an edge of the board, and how fast the board scrolls then
  // (the owner, 2026-10-12: "a cable cannot be drawn to a cell off the screen, above or below").
  static EDGE = 56;
  static SCROLL = 18;
  // How far a carried card may go to either side of its column, in px: it is carried along the column, and a column cuts
  // what stands out of it.
  static SWAY = 10;

  // What each kind of cable lands on: a pool row's on a model — and a model's on a pool, or on the Pools column for a pool of
  // its own; a model's input (1.3.587) does what its handle does. A client draws no cable since 1.3.675: it calls what it
  // names. The reader block's row lands on a model too, because a reader is a model the operator names, not a place.
  static ONTO = {
    row: ["[data-pb-model]"],
    "new-row": ["[data-pb-model]"],
    model: ["[data-pb-row]", "[data-pb-pool]", "[data-pb-pools-drop]"],
  };

  // What a kind lands on. The reader block's kind is read from `ReaderBlock.PREFIX` here, at the call, and not as a key of
  // the table above: a class field that reads another module at the moment the class is defined is a load-order trap — when
  // the reader block is entered first (through pool-flow.js), `ReaderBlock` is still being initialised and the key becomes an
  // error, not a hole. Said here because `landing` below is the only place the table is read.
  static onto(kind) {
    return PoolBoard.ONTO[kind] || (kind === ReaderBlock.PREFIX ? ["[data-pb-model]"] : null);
  }
  // The kinds whose cable the pointer holds by its left end: it ends at the card's input, which stays where it is.
  static REVERSE = new Set(["model"]);

  // The output an element belongs to: a dot or a model's handle itself, or the dot of the "＋" row it
  // lies in (newOutHtml) — a press and a click find it alike.
  static opener(el) {
    return el?.closest?.("[data-pb-out]") || el?.closest?.("[data-pb-grab]")?.querySelector?.("[data-pb-out]") || null;
  }

  // What an output starts: its kind and where it comes from — a pool's row (the pool alone, for its "＋"), a model with the name
  // the board shows it by, or the reader block's row, which comes from the board and not from a pool. An output of any other
  // kind starts nothing: a cable of a kind nobody lands would hang in the hand.
  static source(dot) {
    if (dot?.hasAttribute?.("data-pb-in")) return PoolBoard.pulled(dot);
    const kind = dot?.dataset?.pbOut;
    if (kind === "model") return PoolBoard.modelSource(dot.closest("[data-pb-model]"));
    if (kind === ReaderBlock.PREFIX) return { kind, from: {} };
    if (kind !== "row" && kind !== "new-row") return null;
    return { kind, from: { poolId: dot.closest("[data-pb-pool]")?.dataset.pbPool || "", rowId: dot.closest("[data-pb-row]")?.dataset.pbRow || "" } };
  }

  // A model's cable: its target — an account's model, or a local model's output — with the name the board shows it by. A card that is none starts nothing.
  static modelSource(card) {
    if (!card) return null;
    const target = card.dataset.output ? { output: card.dataset.output } : { accountId: card.dataset.account || "", model: card.dataset.model || "" };
    return { kind: "model", from: { target, name: card.dataset.name || "" } };
  }

  // The input dot an element belongs to: where a cable is pulled from (1.3.587). A press on it and a press on an output are told apart by
  // `press`, which asks for an output first.
  static puller(el) {
    return el?.closest?.("[data-pb-in]") || null;
  }

  // What an input dot starts when it is pulled: its model's cable. A pool's input is where the clients' calls come in, and
  // nothing is pulled from it since 1.3.675; a dot on no model starts nothing.
  static pulled(dot) {
    const model = dot.closest?.("[data-pb-model]");
    return model ? PoolBoard.modelSource(model) : null;
  }

  // A place of the board as `ask` takes it: a pool, a model with its name — or the Pools column, a new pool.
  // A row of a pool (issue #43) also says which side of it the pointer is on, so the new row stands beside it.
  static placeOf(el, y) {
    if (el?.hasAttribute?.("data-pb-row")) {
      const r = el.getBoundingClientRect?.();
      return { pool: el.closest?.("[data-pb-pool]")?.dataset.pbPool || "", row: el.dataset.pbRow,
               before: r && Number.isFinite(y) ? y < r.top + r.height / 2 : false };
    }
    if (el?.hasAttribute?.("data-pb-pool")) return { pool: el.dataset.pbPool };
    if (el?.hasAttribute?.("data-pb-model")) {
      return { target: el.dataset.output ? { output: el.dataset.output } : { accountId: el.dataset.account, model: el.dataset.model },
        name: el.dataset.name || "", entry: el.dataset.entryName || "" };
    }
    if (el?.hasAttribute?.("data-pb-pools-drop")) return { newPool: true };
    return {};
  }

  // What joining an output to a place asks of the controller — one door for a cable carried there and
  // for a place picked in the chooser. The model's name goes along: a pool still called "Pool", with no
  // cable yet, takes it as its own (rust/crates/admin/src/cloud/pools.rs; the owner, 2026-10-12: "a pool of one model
  // named after the model"). A place its kind does not land on asks nothing.
  //
  // A reader cable asks the board's door with the name the entry calls the model it landed on (`entryNameOf`), and with nothing
  // else: the page does not decide whether that name may be a reader. `EntryModels::can_write` does, before the write, and the answer
  // it gives is the same answer a request gets (rust/crates/admin/src/cloud/pool_edits.rs). A page that checked the promise here would
  // be the fact read a second way, and the board could accept what the entry refuses. A model the entry offers under no name is asked
  // by its key, which is no client's name: the door refuses it in the rule's words, where the bare id could name another account's
  // model of the same id — a guess.
  static ask(kind, from, to) {
    if (kind === ReaderBlock.PREFIX && to?.target && to.name) return ["/api/board/reader", ReaderBlock.body(to.entry || PoolBoard.key(to.target))];
    if (kind === "new-row" && to?.target) return ["/api/pools/add-row", { poolId: from.poolId, target: to.target, nameAfter: to.name || "" }];
    if (kind === "row" && to?.target) {
      return ["/api/pools/connect-row", { poolId: from.poolId, rowId: from.rowId, target: to.target, nameAfter: to.name || "" }];
    }
    if (kind === "model" && to?.pool) return ["/api/pools/add-row", { poolId: to.pool, target: from.target, nameAfter: from.name || "",
      ...(to.row ? { at: { row: to.row, before: !!to.before } } : {}) }];
    if (kind === "model" && to?.newPool) return ["/api/pools/create", { target: from.target, nameAfter: from.name || "" }];
    return null;
  }

  // How hard the pointer leans on an edge of a box along one axis: 0 inside, harder the nearer the
  // edge, 1 at it and past it, negative toward the start. A box too small to lean in leans nowhere.
  static edgeLean(at, low, high, edge = PoolBoard.EDGE) {
    if (!(high - low > 2 * edge)) return 0;
    if (at < low + edge) return -Math.min(1, (low + edge - at) / edge);
    if (at > high - edge) return Math.min(1, (at - (high - edge)) / edge);
    return 0;
  }

  // A press on an output — its dot, a "＋" row anywhere on it, a model's handle — becomes a cable
  // once it travels; one that stays is a click, and `click` opens the chooser. A press on a level's
  // handle holds the board still until it is let go (usage-stats.js, switchDrag).
  press(event) {
    if (event.target.closest?.("[data-level-account]")) {
      switchDrag.begin(() => this.settled());
      switchDrag.deferred = true;
      return;
    }
    const dot = PoolBoard.opener(event.target) || PoolBoard.puller(event.target);
    if (!dot || event.button !== 0 || this.drag) return;
    const source = PoolBoard.source(dot);
    if (!source) return;
    event.preventDefault?.();
    // A model's cable is drawn from its other end: it ends at the model's input, and the pointer holds
    // the end that goes to a pool.
    const anchor = source.kind === "model" ? dot.closest("[data-pb-model]")?.querySelector?.("[data-pb-in]") || dot : dot;
    const at = { x: event.clientX, y: event.clientY };
    this.drag = { ...source, dot: anchor, pointerId: event.pointerId, start: at, pointer: at, moved: false, over: null,
      lean: { x: 0, y: 0 }, scrollFrame: 0 };
    this.win.addEventListener("pointermove", this.onMove);
    this.win.addEventListener("pointerup", this.onUp);
    this.win.addEventListener("pointercancel", this.onUp);
    this.win.addEventListener("keydown", this.onKey);
  }

  // The cable follows the pointer once the press has travelled; the place it would land on lights,
  // and near an edge the board scrolls under it.
  follow(event) {
    const drag = this.drag;
    if (!drag || (drag.pointerId !== undefined && event.pointerId !== drag.pointerId)) return;
    drag.pointer = { x: event.clientX, y: event.clientY };
    if (!drag.moved) {
      if (Math.hypot(drag.pointer.x - drag.start.x, drag.pointer.y - drag.start.y) <= PoolBoard.SLOP) return;
      drag.moved = true;
      this.closeChooser();
      this.root?.querySelector?.("[data-pb-root]")?.classList.add(`dragging-${drag.kind}`);
      this.lightPath();
    }
    this.track();
    this.lean();
  }

  // The loose cable drawn to the pointer, and the place under the pointer lit. It has a layer of its own, above
  // the columns: the drawn cables run under the cards and show in the gutters, a cable in the hand shows all the
  // way to the pointer. One that leaves the strip (a pool's "＋ row", a set's "＋ model") comes out of the strip's
  // top edge, where the columns end.
  track() {
    const drag = this.drag;
    const cols = this.root?.querySelector?.("[data-pb-cols]");
    const svg = cols?.querySelector("[data-pb-live-layer]");
    if (!drag?.moved || !cols || !svg) return;
    const origin = cols.getBoundingClientRect();
    const r = drag.dot.getBoundingClientRect();
    const floor = drag.dot.closest?.("[data-pb-dock]") ? Math.min(origin.bottom, drag.dot.closest("[data-pb-dock]").getBoundingClientRect().top) : Infinity;
    const dot = { x: r.left + r.width / 2 - origin.left, y: Math.min(r.top + r.height / 2, floor) - origin.top };
    const hand = { x: drag.pointer.x - origin.left, y: drag.pointer.y - origin.top };
    const d = PoolBoard.REVERSE.has(drag.kind) ? PoolBoard.curve(hand, dot) : PoolBoard.curve(dot, hand);
    let live = svg.querySelector("[data-pb-hand]");
    if (!live) {
      svg.insertAdjacentHTML("beforeend", `<path class="pb-cable live" data-pb-hand d="${d}"></path>`);
      live = svg.querySelector("[data-pb-hand]");
    }
    live?.setAttribute("d", d);
    const target = this.landing(drag.pointer.x, drag.pointer.y);
    if (target !== drag.over) {
      drag.over?.classList.remove("pb-drop", "pb-drop-before", "pb-drop-after");
      target?.classList.add("pb-drop");
      drag.over = target;
    }
    // Beside a row (issue #43): the marker shows which side of it the new row would stand.
    if (target?.hasAttribute?.("data-pb-row")) {
      const r = target.getBoundingClientRect();
      const before = drag.pointer.y < r.top + r.height / 2;
      target.classList.toggle("pb-drop-before", before);
      target.classList.toggle("pb-drop-after", !before);
    }
  }

  // Near an edge of the board's box — the part of it on the screen — the cable leans on it, and the
  // board scrolls that way frame by frame while it does.
  lean() {
    const drag = this.drag;
    const box = this.root?.querySelector?.("[data-pb-root]");
    if (!drag?.moved || !box) return;
    const r = box.getBoundingClientRect();
    const wide = Number(this.win.innerWidth) || r.right, high = Number(this.win.innerHeight) || r.bottom;
    // Across, the board scrolls; up and down, the column the pointer is over: in the gutter between two, nothing leans.
    drag.column = this.columnAt(drag.pointer.x);
    const c = drag.column?.getBoundingClientRect?.();
    drag.lean = {
      x: PoolBoard.edgeLean(drag.pointer.x, Math.max(r.left, 0), Math.min(r.right, wide)),
      y: c ? PoolBoard.edgeLean(drag.pointer.y, Math.max(c.top, 0), Math.min(c.bottom, high)) : 0,
    };
    if ((drag.lean.x || drag.lean.y) && !drag.scrollFrame) drag.scrollFrame = this.nextFrame(() => this.scrollStep(drag));
  }

  // The column whose width the pointer is in, whatever lies over its foot (the strip): the one a cable that leans on the
  // top or the bottom scrolls. The strip's own lists keep their scroll by the same mark, and are no column.
  columnAt(x) {
    for (const col of this.root?.querySelectorAll?.("[data-pb-scroll]") || []) {
      const r = col.getBoundingClientRect();
      if (x >= r.left && x <= r.right && !col.closest?.("[data-pb-dock]")) return col;
    }
    return null;
  }

  // One frame of it: the board scrolls across, the column up or down, the page when neither can; at the
  // end every way it leans, it stops until the pointer moves again.
  scrollStep(drag) {
    drag.scrollFrame = 0;
    const box = this.root?.querySelector?.("[data-pb-root]");
    if (this.drag !== drag || !box) return;
    const col = drag.column;
    const dx = Math.round(drag.lean.x * PoolBoard.SCROLL), dy = Math.round(drag.lean.y * PoolBoard.SCROLL);
    const was = [box.scrollLeft, col ? col.scrollTop : 0, this.win.scrollX, this.win.scrollY];
    box.scrollLeft += dx;
    if (col) col.scrollTop += dy;
    if (box.scrollLeft === was[0] && (col ? col.scrollTop : 0) === was[1]) this.win.scrollBy?.(dx, dy);
    const now = [box.scrollLeft, col ? col.scrollTop : 0, this.win.scrollX, this.win.scrollY];
    if (now.every((v, i) => v === was[i])) return;
    this.track();
    this.lean();
  }

  nextFrame(fn) {
    return (this.win?.requestAnimationFrame?.bind(this.win) || ((f) => setTimeout(f, 16)))(fn);
  }

  // The element a cable would land on at (x, y): the nearest of its kind's places under the pointer.
  landing(x, y) {
    const el = this.doc?.elementFromPoint?.(x, y);
    if (!el || !this.drag) return null;
    for (const onto of PoolBoard.onto(this.drag.kind) || []) {
      const hit = el.closest?.(onto);
      if (hit) return hit;
    }
    return null;
  }

  // Letting go: a press that never travelled was a click, and leaves the chooser to it. A cable lands
  // on the place under the pointer; let go anywhere else, it is gone.
  async release(event) {
    const drag = this.drag;
    if (!drag || (drag.pointerId !== undefined && event.pointerId !== undefined && event.pointerId !== drag.pointerId)) return null;
    if (!drag.moved) {
      this.endDrag();
      return null;
    }
    // The click that ends a carried cable is the cable's: on the output it left, it would open the chooser over the cable just drawn.
    OwnClick.swallow(this.win);
    // What the cable lands on is read before the board is let go: letting go may draw it anew.
    // A pool's new row comes cabled in one write (/api/pools/add-row with its target): there is
    // no open row left behind when the cable is not drawn.
    const target = event.type === "pointercancel" ? null : this.landing(event.clientX, event.clientY);
    const ask = target ? PoolBoard.ask(drag.kind, drag.from, PoolBoard.placeOf(target, event.clientY)) : null;
    this.endDrag();
    return ask ? this.send(...ask) : null;
  }

  endDrag() {
    const drag = this.drag;
    this.drag = null;
    this.win.removeEventListener("pointermove", this.onMove);
    this.win.removeEventListener("pointerup", this.onUp);
    this.win.removeEventListener("pointercancel", this.onUp);
    this.win.removeEventListener("keydown", this.onKey);
    if (drag?.scrollFrame) this.win.cancelAnimationFrame?.(drag.scrollFrame);
    drag?.over?.classList.remove("pb-drop", "pb-drop-before", "pb-drop-after");
    const root = this.root?.querySelector?.("[data-pb-root]");
    // The reader kind is not a key of `ONTO` (see `onto`), so the class a reader drag adds has to be named here too:
    // otherwise the dashed outline stays on the models after the cable is let go.
    root?.classList.remove(...[...Object.keys(PoolBoard.ONTO), ReaderBlock.PREFIX].map((kind) => `dragging-${kind}`));
    root?.querySelector("[data-pb-hand]")?.remove();
    if (drag?.moved) this.lightPath();
    this.settled();
  }

  // ── the chooser ─────────────────────────────────────────────────────

  // A click on an output lists where its cable can go (1.3.503; the owner, 2026-10-12: "a cable
  // cannot be drawn to a cell off the screen"): every place its kind lands on, wherever it stands on
  // the board, with a search over them. The place the cable goes to now is marked and cannot be
  // picked again. The list stands by the output it was opened from, in the board's scrolled box, and
  // scrolls with it; it opens upward when there is more room above.
  static CHOOSER_WIDTH = 320;
  static CHOOSER_TITLES = { row: "pbChooseModel", "new-row": "pbChooseModel", model: "pbChooseModelPool" };
  // An empty list says what is missing, in the column's own words.
  static CHOOSER_EMPTY = { row: "pbNoModels", "new-row": "pbNoModels" };

  openChooser(dot) {
    const source = PoolBoard.source(dot);
    const box = this.root?.querySelector?.("[data-pb-root]");
    if (!source || !box) return null;
    // A name being typed is saved first, as a click anywhere else would save it.
    if (this.typing()) this.doc.activeElement.blur?.();
    const r = dot.getBoundingClientRect(), b = box.getBoundingClientRect();
    const below = b.bottom - r.bottom, above = r.top - b.top;
    const up = below < 300 && above > below;
    const left = r.left - b.left + box.scrollLeft;
    const x = Math.max(box.scrollLeft + 8, Math.min(left, box.scrollLeft + box.clientWidth - PoolBoard.CHOOSER_WIDTH - 8));
    const y = (up ? r.top - 6 : r.bottom + 6) - b.top + box.scrollTop;
    this.chooser = { ...source, query: "", at: { x: Math.round(x), y: Math.round(y), up } };
    this.showChooser();
    this.focusField("[data-pb-chooser] [data-pb-choose-query]");
    return true;
  }

  // The chooser put on the board as it stands: the board is not drawn anew for it.
  showChooser() {
    const box = this.root?.querySelector?.("[data-pb-root]");
    this.root?.querySelector?.("[data-pb-chooser]")?.remove();
    if (box && this.chooser) box.insertAdjacentHTML("beforeend", this.chooserHtml());
  }

  closeChooser() {
    if (!this.chooser) return null;
    this.chooser = null;
    this.letGoField("[data-pb-choose-query]");
    this.root?.querySelector?.("[data-pb-chooser]")?.remove();
    return true;
  }

  chooserHtml() {
    const c = this.chooser;
    if (!c) return "";
    const title = t(PoolBoard.CHOOSER_TITLES[c.kind] || "pbChooseModel");
    return `<div class="pb-chooser${c.at?.up ? " up" : ""}" data-pb-chooser role="dialog" aria-label="${escapeHtml(title)}" data-t="pb-chooser"`
      + ` data-t-state="${escapeHtml(c.kind)}" style="left: ${Number(c.at?.x) || 0}px; top: ${Number(c.at?.y) || 0}px">
      <div class="pb-chooser-head"><b>${escapeHtml(title)}</b>
        <button class="pb-tool" type="button" data-pb-choose-close data-t="pb-choose-close" title="${escapeHtml(t("topologyClose"))}" aria-label="${escapeHtml(t("topologyClose"))}">${CaravanIcon.html("close")}</button></div>
      <input class="pb-picker-find" type="search" data-pb-choose-query data-t="pb-choose-query" value="${escapeHtml(String(c.query || ""))}"
        placeholder="${escapeHtml(t("pbChooseFind"))}" aria-label="${escapeHtml(t("pbChooseFind"))}" autocomplete="off" spellcheck="false">
      <div class="pb-chooser-list" data-pb-choose-body>${this.chooseBodyHtml()}</div>
    </div>`;
  }

  chooseBodyHtml() {
    const c = this.chooser;
    if (!c) return "";
    const found = PoolBoard.found(this.choices(c.kind, c.from), c.query);
    const rows = found.list.map((x) => `<button class="pb-choice${x.now ? " now" : ""}" type="button" data-pb-choose="${escapeHtml(x.key)}"`
      + ` data-t="pb-choice" data-t-id="${escapeHtml(x.key)}"${x.now ? ` disabled title="${escapeHtml(t("pbChooseNow"))}"` : ""}>`
      + `<span class="pb-choice-name">${x.now ? `${CaravanIcon.html("done")} ` : ""}${x.key === "pool:new" ? CaravanIcon.html("add") + " " : ""}${escapeHtml(x.label)}</span>${x.hint ? `<small>${x.icon ? CaravanIcon.html(x.icon) + " " : ""}${escapeHtml(x.hint)}</small>` : ""}</button>`).join("");
    const word = !found.total ? t(PoolBoard.CHOOSER_EMPTY[c.kind] || "pbChooseNoMatch")
      : !found.list.length ? t("pbChooseNoMatch")
        : found.more ? t("pbModelsMore", { n: String(found.more) }) : "";
    return `${rows}${word ? `<div class="pb-picker-note" data-t="pb-choose-note">${escapeHtml(word)}</div>` : ""}`;
  }

  // The choices a search finds — by name or by line, in any case — at most PICK_ROWS of them, with
  // what the rest count and what the whole list counts: an empty list and nothing found are two facts.
  static found(choices, query = "", limit = PoolBoard.PICK_ROWS) {
    const want = String(query || "").trim().toLowerCase();
    const hit = want ? choices.filter((c) => `${c.label} ${c.hint || ""}`.toLowerCase().includes(want)) : choices;
    return { list: hit.slice(0, limit), more: Math.max(0, hit.length - limit), total: choices.length };
  }

  // Where an output's cable can go: each place with the key the list knows it by, its name and its line, the place `ask` takes,
  // and whether a cable goes there now — the pool's models, the model's pools. A model is offered a pool of its own first.
  choices(kind, from) {
    const top = this.top || {};
    const pools = top.pools || [];
    const cells = this.cells();
    const line = (pool) => (pool.steps || []).map((row) => this.modelName(row, cells)).filter(Boolean).join(", ");
    if (kind === "row" || kind === "new-row") {
      // A model the pool has in a row already is marked too: twice in one pool, it would be tried twice.
      const held = new Set((pools.find((p) => p.id === from.poolId)?.steps || []).map((s) => PoolBoard.key(s)).filter(Boolean));
      return this.targets(cells).map((x) => ({ ...x, now: held.has(x.key) }));
    }
    if (kind === "model") {
      const key = PoolBoard.key(from.target);
      return [{ key: "pool:new", label: t("pbChooseNewPool", { name: String(from.name || "") }), hint: "", to: { newPool: true }, now: false },
        ...pools.map((p) => ({ key: `pool:${p.id}`, label: String(p.name || p.id), hint: line(p), to: { pool: p.id },
          now: (p.steps || []).some((s) => PoolBoard.key(s) === key) }))];
    }
    return [];
  }

  // A row's model by the name the board shows it by: an account's model id, a local model's name.
  modelName(row, cells = this.cells()) {
    if (row?.kind === "account") return String(row.model || "");
    if (row?.kind !== "output") return "";
    const found = this.output(row.output);
    return found ? cells.name(found.out) : String(row.output);
  }

  // Every model a row can be cabled to: the models on each account's card, then each machine's — its entry's models and its
  // engines', by name (machines).
  targets(cells = this.cells()) {
    const out = [];
    for (const account of this.top?.cloudAccounts || []) {
      for (const model of this.shownOf(account)) {
        out.push({ key: PoolBoard.key({ accountId: account.id, model }), label: model, icon: "cloud", hint: account.name || account.id,
          to: { target: { accountId: account.id, model }, name: model } });
      }
    }
    for (const group of this.machines()) {
      for (const model of group.outs || []) {
        const name = cells.name(model);
        out.push({ key: PoolBoard.key({ output: model.id }), label: name, icon: "machines", hint: PoolParts.where(model, group),
          to: { target: { output: model.id }, name } });
      }
    }
    return out;
  }

  // What is typed redraws the list alone: the field keeps its place and its caret.
  chooseFind(query) {
    if (!this.chooser) return;
    this.chooser.query = String(query || "");
    const body = this.root?.querySelector?.("[data-pb-chooser] [data-pb-choose-body]");
    if (body) body.innerHTML = this.chooseBodyHtml();
  }

  // A place picked: the cable is drawn there, as if carried. Refused — the list comes back, and the
  // toast says why.
  async choose(key) {
    const was = this.chooser;
    const choice = was ? this.choices(was.kind, was.from).find((x) => x.key === key && !x.now) : null;
    const ask = choice ? PoolBoard.ask(was.kind, was.from, choice.to) : null;
    if (!ask) return null;
    this.closeChooser();
    const res = await this.send(...ask);
    if (!res) {
      this.chooser = was;
      this.showChooser();
    }
    return res;
  }

  // Esc anywhere on the page: the window of a client's refusals closes, else the chooser, else a pinned path lets go — one at a
  // time, and none while something is carried (its own Esc gives it back) or after a field has taken the Esc. The window of the
  // move waits for its answer.
  escape(event) {
    if (event.key !== "Escape" || event.defaultPrevented || this.drag || this.carry?.busy || this.cardCarry?.busy) return null;
    if (this.denying) {
      event.preventDefault?.();
      return this.closeDeny();
    }
    if (this.chooser) {
      event.preventDefault?.();
      return this.closeChooser();
    }
    if (!this.trace?.pinned) return null;
    event.preventDefault?.();
    return this.letGo();
  }

  // ── carrying a card ─────────────────────────────────────────────────

  // Routing's cards as StepCarry carries them (1.3.503): a card's seat in its column, the column,
  // the grip in the card's head, the card's id, the column's kind, the card that travels.
  static CARDS = {
    item: ".pb-seat",
    list: "[data-pb-list]",
    grip: "[data-pb-card-grip]",
    idOf: (seat) => seat.dataset.pbSeat,
    ownerOf: (list) => list.dataset.pbList,
    card: (seat) => seat.firstElementChild,
  };

  // Where each column's order is kept: the pools' in the cloud file, the clients' and the models' cards' in the board's layout
  // (rust/crates/admin/src/board_layout.rs, ClientOrder and ServerOrder). The list of the models' cards may name what the column does not
  // show — a machine gone for now, a card the main board has — and each of those keeps its place (`merged`).
  static ORDERS = {
    pools: (board, ids, from) => board.actions.sortPools(ids, from),
    clients: (board, ids) => board.send("/api/consumers/order", { order: ids.map(String) }),
    models: (board, ids) => board.send("/api/topology/server-order", { order: ServerOrder.merged(board.sources.current(), ids) }),
  };

  // The order a card's carry left behind, saved; the answer draws the board. Refused — the toast says
  // why, and the board is drawn from what the controller keeps.
  async saveOrder(kind, ids, from) {
    const res = await PoolBoard.ORDERS[kind]?.(this, ids, from) ?? null;
    if (!res) this.redrawAfterCarry();
    return res;
  }

  // A row's new place in its pool, saved by the pool cards' door (pools.js) — refused, drawn back the same way.
  async sortRows(poolId, ids, from) {
    const res = await this.actions.sort(poolId, ids, from);
    if (!res) this.redrawAfterCarry();
    return res;
  }

  redrawAfterCarry() { this.pending = true; }   // the order the controller did not keep read as saved: drawn again once the carry has let go (`onRest`)

  // "Arrange by the cables" (the owner, 2026-10-12): the models of each account in the order the pools' rows name them — the
  // controller's (/api/pools/arrange). The cables then run alongside one another more than across.
  async arrange() {
    const res = await this.send("/api/pools/arrange", {});
    if (res) this.notify(t("pbArranged"));
    return res;
  }
}

export const POOL_BOARD = new PoolBoard();
