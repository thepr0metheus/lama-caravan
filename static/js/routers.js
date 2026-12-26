import { helpTip, t } from "./i18n.js";
import { topology } from "./state.js";
import { topologyRouterActivity, topologyStateHealthClasses } from "./topology-activity.js";
import { UnreadLists } from "./unread-lists.js";
import { escapeHtml } from "./utils.js";

// Routing on the main board (2026-10-12): the pools stand in Routing, and the main board keeps
// the clients, this card, the machines and the cloud providers. The clients' cables come into the
// card on its left; from its right, cables go to the machines and the providers its pools lead to
// (the owner, 2026-10-12; cables.js, PoolReach). It is small (the owner, 2026-10-13: "small and tidy,
// without listing everything inside"): its name and two numbers — how many clients there are, every one of which goes on to
// Routing since 1.3.675 (it was "4/6", the clients with a cable of all, while a client had to be cabled to a set), and how
// many pools there are.
// The pools' names stand in Routing, a click opens it (topology-dnd.js).
// It lights while a client's request runs — a client's or a port of the old kind that feeds it.
// A router with no outputs says so in words in place of the pools' count (issue #114, routerOutputsState).
export function renderTopologyRouterCard(router) {
  const clients = (topology?.proxies || []).filter((p) => String(p.kind || "") === "consumer");
  const activity = topologyRouterActivity(router);
  const pools = topology?.pools || [], unread = new UnreadLists(topology);
  const outputs = routerOutputsState(router);
  const after = outputs === "counted"
    ? `${escapeHtml(t("topologyLlamaServersSection"))} ${unread.count("pools", pools.length)}` : escapeHtml(t(ROUTER_OUTPUTS_WORDS[outputs]));
  return `
    <article class="topology-card router-card ${escapeHtml(topologyStateHealthClasses(activity))}" data-router-id="${escapeHtml(router.id)}" data-topology-router="${escapeHtml(router.id)}" data-t="board-routing-card" role="button" tabindex="0" title="${escapeHtml(t("rtTitleOpenRouting"))}">
      <span class="topology-handle input router-input" data-topology-router-input="1" data-router-id="${escapeHtml(router.id)}" title="${escapeHtml(t("rtTitleClientsIn"))}"></span>
      <span class="topology-handle output router-output" data-topology-router-output="1" data-router-id="${escapeHtml(router.id)}" aria-hidden="true"></span>
      <div class="topology-card-head">
        <strong>${escapeHtml(t("topologyRouterTitle"))}</strong>${helpTip("topologyRoutingHelp")}
        <span class="router-meta${outputs === "counted" ? "" : " no-outputs"}" data-t="board-routing-counts" data-t-state="${outputs}">${escapeHtml(t("topologyClientsSection"))} ${unread.count("clients", clients.length)} · ${after}</span>
      </div>
    </article>`;
}

// What Routing's card says of its router's outputs — no pool, no model of a machine or of an engine — by the state
// routerOutputsState names. Until issue #114 the controller kept a router with none with a made-up one, `o1` «llama :8080» on
// 127.0.0.1:8080; now it keeps none, and the absence is said here, never drawn as a count that reads like any other.
//   counted — the router has outputs, or does not say what it has (no list, no claim; so is a router in a file the caravan has not read, unread-lists.js): the
//             pools' count stands;
//   nowhere — no outputs, and the entry calls nothing at all now (its list is read, and empty): a request has nowhere to go;
//   none    — no outputs, and the entry still calls a subscription's own model, or its list was not read: the router alone is
//             said to have none.
// The board draws the card anew when either fact moves: the outputs follow the pools, the machines' models and the engines'
// (topology-render.js's `cloud`, `entry` and `engines` parts), and `entry` holds the entry's list.
// Functions, not a class: a rule with no state, read by this card alone.
const ROUTER_OUTPUTS_WORDS = { none: "rtNoOutputs", nowhere: "rtNoOutputsNowhere" };
export function routerOutputsState(router, top = topology) {
  if (!Array.isArray(router?.outputs) || router.outputs.length || new UnreadLists(top).isUnknown("clients")) return "counted";
  return Array.isArray(top?.entryModels) && !top.entryModels.length ? "nowhere" : "none";
}
