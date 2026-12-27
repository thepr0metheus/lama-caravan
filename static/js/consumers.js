import { CaravanIcon } from "./caravan-icons.js";
// The consumers of the entry on the board: a name and its own key (the owner, 2026-10-11: the caravan
// speaks the OpenAI API as a company's gateway does; 2026-10-12: one cable goes on from a client to
// Routing).
//
// A consumer calls one address with its key; `GET /v1/models` lists every pool and every model that
// runs, but what is blocked for the client, and a request's `model` picks one (rust/crates/proxy/src/front.rs,
// rust/crates/rules/src/entry_models.rs — the owner, 2026-10-27: "every client we make has every model and
// every pool"). The board makes it with a name, shows the key once beside the address and the models,
// and afterwards only the key's last four characters. A lost key is replaced, never shown again. What
// is blocked for it is set on its card in Routing (pool-board.js); this card carries the client's
// recent requests.
import { appConfirm, appCopies, appPrompt } from "./dialogs.js";
import { t } from "./i18n.js";
import { CONSUMER_ACCESS } from "./consumer-access.js";
import { EntryClients } from "./entry-clients.js";
import { setTopology, topology, ui } from "./state.js";
import { topologyProxyActivity, topologyStateHealthClasses } from "./topology-activity.js";
import { renderTopology } from "./topology-render.js";
import { UnreadLists } from "./unread-lists.js";
import { api, copyText, escapeHtml, toast } from "./utils.js";

export class ConsumerCards {
  constructor({ call = api, confirm = appConfirm, ask = appPrompt, give = appCopies, notify = toast,
    copy = copyText, access = null, apply = (top) => { setTopology(top); renderTopology(); }, admin = () => ui.accountRole === "admin" } = {}) {
    // Whether the reader may change a client: a viewer reads the column with no button in it that the controller would refuse (issue #787).
    this.admin = admin;
    this.call = call;
    this.confirm = confirm;
    this.ask = ask;
    this.give = give;
    this.notify = notify;
    this.copy = copy;
    this._access = access;
    this.apply = apply;
    // The rows that show how their program is connected, by the client's id: closed unless asked (it took 315 px of a client nobody connected).
    this.howto = new Set();
  }

  // The entry's own desk (consumer-access.js), read when it is used: the two modules and the
  // board's renderer import one another, and a value taken at load could still be unset.
  get access() {
    return this._access || CONSUMER_ACCESS;
  }

  // The consumers in the topology — the routes of kind "consumer" — in the operator's order (1.3.503:
  // carried by the grip in Routing, kept by the controller — rust/crates/admin/src/board_layout.rs,
  // ClientOrder, by the clients' ids since 2026-11-07): the ones the order names first, in its order, then the rest by name, as
  // before there was an order.
  static of(top) {
    const order = (top?.layout?.clientOrder || []).map(String);
    const rank = (p) => { const at = order.indexOf(String(p.id)); return at < 0 ? Infinity : at; };
    // The built-in client stands first, whatever the order (the owner, 2026-10-27: "at the top of the clients"). Two clients
    // that are no built-in one rank equal there (Infinity - Infinity is NaN, which goes on to the next).
    const own = (a, b) => EntryClients.rank(a) - EntryClients.rank(b);
    return (top?.proxies || []).filter((p) => p.kind === "consumer")
      .sort((a, b) => own(a, b) || (rank(a) - rank(b)) || String(a.label || "").localeCompare(String(b.label || "")));
  }

  // A client by its record's id: what it is known by since 2026-11-07, when the number it had went (it had no port of its own).
  consumer(id) {
    return ConsumerCards.of(topology).find((p) => String(p.id) === String(id)) || null;
  }

  // The three actions at the end of a client's line — a new key, a name, a ✕ but for the last of a built-in kind (`stays`) — for who may take them.
  actsHtml(id, { stays = false } = {}) {
    if (!this.admin()) return "";
    const rename = escapeHtml(t("consumerRename")), remove = escapeHtml(t("consumerDelete"));
    return `<span class="consumer-acts">
          <button class="consumer-act quiet" type="button" data-consumer-key="${id}" data-t="consumer-new-key">${escapeHtml(t("consumerNewKey"))}</button>
          <button class="consumer-act quiet" type="button" data-consumer-rename="${id}" data-t="consumer-rename" title="${rename}" aria-label="${rename}">${CaravanIcon.html("edit")}</button>
          ${stays ? "" : `<button class="consumer-act quiet consumer-del" type="button" data-consumer-delete="${id}" data-t="consumer-delete" title="${remove}" aria-label="${remove}">${CaravanIcon.html("close")}</button>`}
        </span>`;
  }

  // The card lights while the client's request runs, as an agent's row does, and its cable leaves
  // from the handle on its right (cables.js) to Routing, where the pools and models it calls stand.
  // One line says who it is — its name, its key's last four characters,
  // when it last called — with its three actions at the end, quiet until the card is pointed at or
  // holds the focus (the owner, 2026-10-12: as clean as Routing's card, with nothing lost); under
  // it, its requests.
  cardHtml(p) {
    const name = escapeHtml(String(p.label || ""));
    const tail = String(p.keyTail || "");
    const paused = ["paused", "drain"].includes(String(p.mode || "open"));
    const id = escapeHtml(String(p.id || ""));
    const lit = topologyStateHealthClasses(topologyProxyActivity(p));
    return `<article class="topology-card consumer-card${paused ? " paused" : ""}${lit ? ` ${lit}` : ""}" data-t="board-consumer-card" data-t-id="${id}"
      data-topology-proxy="1" data-proxy-id="${id}">
      <span class="topology-handle output consumer-out" data-topology-proxy-output="1" data-proxy-id="${id}" aria-hidden="true"></span>
      <div class="consumer-head">
        <strong class="consumer-name">${name}</strong>
        <span class="consumer-key" data-t="consumer-key" title="${escapeHtml(t("consumerKeyTitle"))}">${CaravanIcon.html("key")} …${escapeHtml(tail)}</span>${this.access.seenHtml(p.lastRequestAt)}
        ${this.actsHtml(id)}
      </div>
      ${this.activityHtml(p)}
    </article>`;
  }

  // The client's recent requests, one row of the activity chart on its own card (the owner,
  // 2026-10-12: the strip under the clients said the same, apart from them). charts.js
  // drawClientActivity draws it by the client's name — the name the requests carry; a click opens
  // every client's, ⤢ (topology-dnd.js binds [data-open-route-activity]).
  activityHtml(p) {
    return `<canvas class="consumer-activity" data-consumer-activity="${escapeHtml(String(p.label || ""))}" data-open-route-activity`
      + ` data-t="consumer-activity" data-t-id="${escapeHtml(String(p.id || ""))}" width="320" height="16"`
      + ` title="${escapeHtml(t("consumerActivityTitle"))}"></canvas>`;
  }

  // The lane's top: the address every consumer is given, with copy and change; the built-in client under it, then a line, then
  // the other clients (the owner, 2026-10-27: "at the top of the clients, under a dividing line"). With a built-in client the
  // entry has no off switch: the client is not deleted, and it calls only through the entry. Under the line, when no client
  // stands there and no client of the old kind follows (`others`), what the place is for.
  laneHtml(top, { others = false } = {}) {
    const all = ConsumerCards.of(top);
    const own = all.filter((p) => EntryClients.builtin(p)), rest = all.filter((p) => !EntryClients.builtin(p));
    const entry = `<div class="consumer-entry">${this.access.entryHtml(top?.entry, { stays: own.length > 0, admin: this.admin() })}</div>`;
    if (!own.length) return entry + rest.map((p) => this.cardHtml(p)).join("");
    const empty = rest.length || others ? "" : `<p class="consumer-empty" data-t="consumer-others-none">${this.admin() ? t("consumerOthersNone", {}, true) : escapeHtml(t("consumerNoneYet"))}</p>`;
    return entry + this.blockHtml(own, top)
      + `<div class="consumer-divider" role="separator" data-t="consumer-divider"><span>${escapeHtml(t("consumerOthers"))}</span></div>`
      + rest.map((p) => this.cardHtml(p)).join("") + empty;
  }

  // A built-in client's card: its name, its key and when it last called, with a new key and a new name, and a ✕ while another of its
  // kind stands (the owner: "no need to delete it, and no need to turn it off"); how many models it sees, when the block does not say
  // it (`live`); then its requests — or, until its first one, how its program is connected to it.
  builtinHtml(p, top, { live = true } = {}) {
    const id = escapeHtml(String(p.id || ""));
    const lit = topologyStateHealthClasses(topologyProxyActivity(p));
    const fresh = !Number(p.lastRequestAt);
    const kind = EntryClients.kind(p);
    // The last of its kind stays: the caravan would make it again at its next start (BuiltinClient.audit).
    const sole = ConsumerCards.of(top).filter((c) => EntryClients.kind(c) === kind).length < 2;
    const sees = EntryClients.sees(p, top?.entryModels);
    const open = this.howto.has(String(p.id));
    const howto = `<button class="consumer-act consumer-howto" type="button" data-consumer-howto="${id}" data-t="consumer-howto" aria-expanded="${open}">`
      + `${escapeHtml(t(open ? "consumerHowToHide" : "consumerHowTo"))}</button>`;
    return `<article class="topology-card consumer-card builtin${lit ? ` ${lit}` : ""}" data-t="board-consumer-card" data-t-id="${id}" data-t-state="builtin"
      data-builtin="${escapeHtml(kind)}" data-topology-proxy="1" data-proxy-id="${id}">
      <span class="topology-handle output consumer-out" data-topology-proxy-output="1" data-proxy-id="${id}" aria-hidden="true"></span>
      <div class="consumer-head">
        <strong class="consumer-name">${escapeHtml(String(p.label || ""))}</strong>
        <span class="consumer-key" data-t="consumer-key" title="${escapeHtml(t("consumerKeyTitle"))}">${CaravanIcon.html("key")} …${escapeHtml(String(p.keyTail || ""))}</span>${this.access.seenHtml(p.lastRequestAt)}
        ${this.actsHtml(id, { stays: sole })}
      </div>
      ${live ? `<div class="consumer-line" data-t="consumer-live" data-t-state="${sees}">${ConsumerCards.liveHtml(p, top?.entryModels)}</div>` : ""}
      ${fresh ? `<div class="consumer-line">${howto}</div>${open ? this.connectHtml(p, top?.entry) : ""}` : this.activityHtml(p)}
    </article>`;
  }

  // The built-in client in a block of its own (the owner, 2026-11-01): its program's name and how many models it sees, then its
  // row, with its key and its cable. Two of them, made while there could be many, stand in the one block, and what they do not see
  // alike is said on their rows.
  blockHtml(clients, top) {
    const all = top?.entryModels, kind = EntryClients.kind(clients[0]);
    const oneLive = new Set(clients.map((p) => ConsumerCards.seesText(p, all))).size === 1;
    return `<section class="consumer-block" data-t="consumer-block" data-t-id="${escapeHtml(kind)}">
      <div class="consumer-block-head">
        <strong class="consumer-block-name">${escapeHtml(EntryClients.KINDS[kind].name)}</strong>
        <span class="consumer-chip" data-t="consumer-builtin" title="${escapeHtml(t("consumerBuiltinTitle"))}">${escapeHtml(t("consumerBuiltinChip"))}</span>
        ${oneLive ? `<span data-t="consumer-live" data-t-state="${EntryClients.sees(clients[0], all)}">${ConsumerCards.liveHtml(clients[0], all)}</span>` : ""}
      </div>
      ${clients.map((p) => this.builtinHtml(p, top, { live: !oneLive })).join("")}
    </section>`;
  }

  // How many models the built-in client sees (EntryClients.sees), as Routing's card says it: "Sees all 20", "Sees 17 of 20". Not
  // read — said as not known, never as none.
  static liveHtml(p, all) {
    const state = EntryClients.sees(p, all);
    if (state === "unknown") return `<span class="consumer-live unknown">${escapeHtml(t("consumerLiveUnknown"))}</span>`;
    if (state === "none") return `<span class="consumer-live none">${escapeHtml(t("consumerLiveNone"))}</span>`;
    return `<span class="consumer-live">${escapeHtml(ConsumerCards.seesText(p, all))}</span>`;
  }

  // "Sees all 20", "Sees 17 of 20", "Sees 0 of 20": a client's count against what a client blocked for nothing sees — the words of
  // the main board's built-in card and of Routing's every card. Only "all" says all: a client that sees nothing is not drawn as
  // one that sees everything. Not read — not known.
  static seesText(p, all) {
    const state = EntryClients.sees(p, all);
    if (state === "unknown") return t("pbClientModelsUnknown");
    return state === "all" ? t("pbClientSeesAll", { all: String(all.length) })
      : t("pbClientSeesSome", { n: String(p.models.length), all: String(all.length) });
  }

  // How Open WebUI is connected, until it first calls: where in Open WebUI, the entry's address with copy, and its key — given
  // here, shown once (the key the caravan made it with was shown to nobody). An entry that is off says so: the line above opens it. A viewer reads the
  // same steps without what only an administrator does in them, and who gives the key.
  connectHtml(p, entry) {
    const url = String(entry?.url || ""), admin = this.admin();
    const step = (n, html) => `<li><span class="consumer-step" aria-hidden="true">${n}</span><span class="consumer-step-body">${html}</span></li>`;
    const address = url
      ? `<span class="consumer-step-label">${escapeHtml(t("consumerConnectAddress"))}</span><code class="consumer-url">${escapeHtml(url)}</code>`
        + `<button class="consumer-act" type="button" data-cv-entry-copy data-t="consumer-connect-copy">${escapeHtml(t("consumerCopyEntry"))}</button>`
      : `<span class="consumer-step-label">${escapeHtml(t("consumerConnectAddress"))}</span><span class="consumer-live none">${escapeHtml(t(admin ? "consumerConnectNoEntry" : "consumerEntryOff"))}</span>`;
    const give = admin ? `<button class="consumer-act give" type="button" data-consumer-first-key="${escapeHtml(String(p.id || ""))}" data-t="consumer-give-key">${escapeHtml(t("consumerConnectGiveKey"))}</button>` : "";
    const key = `<span class="consumer-step-label">${escapeHtml(t("consumerConnectKey"))}</span>${give}<span class="consumer-step-note">${escapeHtml(t(admin ? "consumerConnectOnce" : "consumerConnectAsk"))}</span>`;
    return `<div class="consumer-connect" data-t="consumer-connect">
      <b>${escapeHtml(t("consumerConnectTitle"))}</b>
      <ol class="consumer-steps">${step(1, t("consumerConnectWhere", {}, true))}${step(2, address)}${step(3, key)}</ol>
      <small class="consumer-step-note">${escapeHtml(t("consumerConnectVoice"))}</small>
    </div>`;
  }

  // ＋ — a name, then the key once. The entry first: a consumer has no other way in. It sees every
  // pool and every model that runs at once (the owner, 2026-10-27: "everything, at once"); what it
  // must not call is closed on its card in Routing.
  async create() {
    if (!(await this.entryReady())) return null;
    const raw = await this.ask(t("consumerNameAsk"), { text: t("consumerNameText"), placeholder: "Hermes" });
    const name = String(raw ?? "").trim();
    if (!name) return null;
    const res = await this.send("/api/consumers/create", { name }, "");
    if (res) await this.showKey(res);
    return res;
  }

  // A client has no other way in. While nobody has read the clients' file, whether the entry is set up is in it: set up here again, it would be another one.
  async entryReady() {
    if (String(topology?.entry?.url || "")) return true;
    const unread = new UnreadLists(topology);
    if (unread.isUnknown("clients")) {
      this.notify(unread.words("clients"));
      return false;
    }
    this.notify(t("entryNeedsSetupFirst"));
    const set = await this.access.setupEntry();
    return !!set && !!String(topology?.entry?.url || "");
  }

  // The key, this once, with the two other values the consumer needs: the address and the models its key calls — or that none runs yet. The window stays over what is copied out of
  // it: closing it loses the key for good. OpenCode's setting is there for any client, since the caravan does not know which program takes the key (#786) — but for Open WebUI,
  // which is one — and while the entry has no address there is none to give.
  async showKey(res) {
    const mine = this.consumer(res?.routeId);
    const model = (mine?.models || []).length ? mine.models.join(", ") : t("consumerNoModels");
    const name = String(res?.name || ""), key = String(res?.key || ""), address = String(res?.entryUrl || topology?.entry?.url || "");
    const copies = [{ label: t("consumerCopyKey"), text: key, said: t("consumerKeyCopied") }], opencode = address && !EntryClients.builtin(mine);
    if (opencode) copies.push({ label: t("consumerCopyOpencode"), text: ConsumerCards.opencodeSetting(address, EntryClients.chatPools(mine, topology?.pools)), said: t("consumerOpencodeCopied") });
    await this.give(t("consumerKeyShownText", { name, key, address, model }),
      { title: t("consumerKeyShownTitle", { name }), cancelLabel: t("consumerDone"), copies, copy: this.copy, note: opencode ? t("consumerOpencodeNote") : "" });
  }

  // opencode.json for an OpenCode that reads its models from the entry by itself (2.6.0, https://opencode.ai/docs/providers, "Gateway model discovery"): the entry's address and the names of
  // the client's pools, no key, which /connect asks for. The names hold OpenCode on the pool chosen in it: with none in the file, while the caravan is silent or the key is wrong, it begins
  // a new talk with a free cloud model of its own and says nothing. Nothing stands under a name: that comes from the list, and grew old in the file. Single models come and go, so the list
  // alone names them. The provider keeps the id of the files given before: OpenCode calls a model "caravan/<name>" in its own settings. In the
  // "openrouter" form it takes a model's window and whether it reads pictures from the entry's list (rules/src/entry_models/answer.rs); in the "openai" form, names alone.
  // The entry lists its models at /v1/models alone. An address saved without a path (the caravan takes it, and questions come through it) gets the /v1 the list needs.
  // ?show=accepted asks for what the entry hands on under a name. The plain list says what a model promises, and OpenCode takes its silence for «no»: it kept a picture from
  // a pool and had no thinking levels for it. OpenCode counts `path` from the host's root, so the address's own path stands in it.
  static opencodeSetting(address, pools) {
    const baseURL = /^https?:\/\/[^/]+\/*$/.test(address) ? `${address.replace(/\/+$/, "")}/v1` : address;
    const path = `${baseURL.replace(/^https?:\/\/[^/]+\/*/, "/").replace(/\/+$/, "")}/models?show=accepted`;
    const models = pools.length ? { models: Object.fromEntries(pools.map((name) => [name, {}])) } : {};
    return JSON.stringify({
      $schema: "https://opencode.ai/config.json",
      providers: { caravan: { name: "Caravan", package: "@opencode/ai/providers/openai-compatible", settings: { baseURL }, discovery: { format: "openrouter", path }, ...models } },
    }, null, 2);
  }

  // The built-in client's first key, from its card's steps: the one it was made with was shown to nobody, so there is nothing
  // to lose and no window to ask first.
  async firstKey(id) {
    const res = await this.send("/api/consumers/key", { routeId: String(id) }, "");
    if (res) await this.showKey(res);
    return res;
  }

  // A new key: the old one stops working in the same write, so the window says it first.
  async newKey(id) {
    const p = this.consumer(id);
    if (!p) return null;
    const sure = await this.confirm(t("consumerNewKeyText", { name: p.label }),
      { title: t("consumerNewKeyTitle", { name: p.label }), danger: true, confirmLabel: t("consumerNewKey") });
    if (!sure) return null;
    const res = await this.send("/api/consumers/key", { routeId: String(id) }, "");
    if (res) await this.showKey(res);
    return res;
  }

  async rename(id) {
    const p = this.consumer(id);
    if (!p) return null;
    const raw = await this.ask(t("consumerRename"), { value: String(p.label || "") });
    const name = String(raw ?? "").trim();
    if (!name || name === p.label) return null;
    return this.send("/api/agent-proxies/route-policy", { routeId: String(id), label: name }, t("consumerRenamed", { name }), true);
  }

  async remove(id) {
    const p = this.consumer(id);
    if (!p) return null;
    const sure = await this.confirm(t("consumerDeleteText", { name: p.label }),
      { title: t("consumerDeleteTitle", { name: p.label }), danger: true, confirmLabel: t("deleteAction") });
    if (!sure) return null;
    return this.send("/api/agent-proxies/route-delete", { routeId: String(id) }, t("consumerDeleted", { name: p.label }));
  }

  // One request and the board that follows it: the answer's topology, or a fresh read for a
  // door that answers none.
  async send(path, body, said, fetchTopology = false) {
    let res;
    try {
      res = await this.call(path, { method: "POST", body: JSON.stringify(body) });
    } catch (err) {
      this.notify(err.message);
      return null;
    }
    const top = res?.topology || (fetchTopology ? await this.call("/api/topology").catch(() => null) : null);
    if (top) this.apply(top);
    if (said) this.notify(said);
    return res;
  }

  // The lane's buttons, bound once on the lane: its cards are drawn anew on every render.
  // How a row's program is connected, shown or put away.
  toggleHowto(id) {
    const key = String(id);
    if (!this.howto.delete(key)) this.howto.add(key);
    this.apply(topology);
  }

  bind(lane) {
    if (!lane || lane.dataset.consumersBound) return;
    lane.dataset.consumersBound = "1";
    lane.addEventListener("click", (e) => {
      const btn = e.target.closest?.("[data-consumer-key],[data-consumer-rename],[data-consumer-delete],[data-consumer-first-key],"
        + "[data-consumer-howto],[data-cv-entry-setup],[data-cv-entry-copy],[data-cv-entry-off]");
      if (!btn) return;
      e.stopPropagation();
      if (btn.dataset.consumerHowto) this.toggleHowto(btn.dataset.consumerHowto);
      else if (btn.hasAttribute("data-cv-entry-setup")) this.access.setupEntry();
      else if (btn.hasAttribute("data-cv-entry-copy")) this.access.copyEntry();
      else if (btn.hasAttribute("data-cv-entry-off")) this.access.turnOffEntry();
      else if (btn.dataset.consumerFirstKey) this.firstKey(btn.dataset.consumerFirstKey);
      else if (btn.dataset.consumerKey) this.newKey(btn.dataset.consumerKey);
      else if (btn.dataset.consumerRename) this.rename(btn.dataset.consumerRename);
      else this.remove(btn.dataset.consumerDelete);
    });
  }
}

export const CONSUMER_CARDS = new ConsumerCards();
