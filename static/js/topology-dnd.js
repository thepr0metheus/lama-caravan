// The delegated pointer/click router for the whole board, and the route whose details stand open.
import { appConfirm } from "./dialogs.js";
import {
  highlightTopologyCable,
  scheduleClearTopologyCableHighlight,
  topologyProxyClass,
  topologyRouteClass,
} from "./cables.js";
import {
  closeChartModal,
  closeRouteActivityModal,
  openChartModal,
  openRouteActivityModal,
} from "./charts.js";
import {
  addBoardProvider,
  cancelCloudAccountWindow,
  closeCloudProviderModal,
  cloudDeleteWords,
  copyCloudCabinetCode,
  deleteCloudAccount,
  saveCloudAccount,
  signOutCloudCabinet,
  startCloudCabinetPair,
  startCloudOauthLogin,
  copyCloudDeviceCode,
  submitCloudCabinetPaste,
} from "./cloud.js";
import { renameTopologyAgent } from "./remote-cells.js";
import { openRequestHistory } from "./history.js";
import { t } from "./i18n.js";
import { closeConfirmModal } from "./llama-edit.js";
import { setTopology, topology, ui } from "./state.js";
import { drawRouteTokenHistory, loadRouteLatency, loadRouteModelCard, loadRouteTokenHistory } from "./topology-activity.js";
import { editTopologyClientAlias } from "./topology-modals.js";
import { bindIncidentsModal } from "./topology-nodes.js";
import { renderTopology } from "./topology-render.js";
import {
  fetchUsageStats,
  refreshUsageReading,
  saveApiPrice,
  saveLocalPricing,
  usageStatsApiPriceEdit,
  usageStatsData,
} from "./usage-stats.js";
import { $, api, pill, toast } from "./utils.js";

// Delete a client from the route detail, asked first: its key stops opening the entry in the same write, and a program that
// still calls with it is refused from then on. A client is named by its id (2026-11-07), never by a number.
async function deleteClientRoute(routeId) {
  const route = (topology?.proxies || []).find((p) => String(p.id) === String(routeId));
  if (!route) return;
  const name = String(route.label || "");
  if (!await appConfirm(t("consumerDeleteText", { name }),
                        { title: t("consumerDeleteTitle", { name }), danger: true, confirmLabel: t("deleteAction") })) return;
  try {
    const res = await api("/api/agent-proxies/route-delete", {
      method: "POST", body: JSON.stringify({ routeId: String(routeId) }),
    });
    if (res.topology) setTopology(res.topology);
    renderTopology();
    toast(t("consumerDeleted", { name }));
  } catch (err) { toast(err.message); }
}

export let topologyRouteDetail = null;
export function bindTopologyDragAndDrop() {
  // "Add Cloud Provider" button is now rendered dynamically — handled via delegation below
  const historyBtn = $("topologyRequestHistoryBtn");
  if (historyBtn) historyBtn.addEventListener("click", () => openRequestHistory());
  // Route Activity expand modal. Bound once per element: the clients' strip (index.html) outlives
  // every render, and a listener added on each one would open the window as many times.
  document.querySelectorAll("[data-open-route-activity]").forEach((el) => {
    if (el.dataset.routeActivityBound) return;
    el.dataset.routeActivityBound = "1";
    el.addEventListener("click", () => openRouteActivityModal(el.dataset.routeNode || null));
  });
  $("routeActivityClose")?.addEventListener("click", closeRouteActivityModal);
  $("routeActivityOverlay")?.addEventListener("click", (e) => {
    if (e.target === $("routeActivityOverlay")) closeRouteActivityModal();
  });
  // Chart expand modals (GPU History, Token Speed, VRAM, Power)
  document.querySelectorAll("[data-open-chart]").forEach((el) => {
    el.addEventListener("click", () => openChartModal(el.dataset.openChart));
  });
  $("chartExpandClose")?.addEventListener("click", closeChartModal);
  $("chartExpandOverlay")?.addEventListener("click", (e) => {
    if (e.target === $("chartExpandOverlay")) closeChartModal();
  });
  // Incidents modal
  bindIncidentsModal();
  // account modal
  // ×, Cancel and the backdrop take back an account this window made for a
  // sign-in that never finished (cloud.js, cancelCloudAccountWindow).
  const cancelAccountWindow = () => { cancelCloudAccountWindow().catch((err) => toast(err.message)); };
  document.querySelector("[data-cloud-close]")?.addEventListener("click", cancelAccountWindow);
  document.querySelector("[data-cloud-cancel]")?.addEventListener("click", cancelAccountWindow);
  document.querySelector("[data-topology-cloud-overlay]")?.addEventListener("click", (event) => {
    if (event.target?.dataset?.topologyCloudOverlay !== undefined) cancelAccountWindow();
  });
  document.querySelector("[data-cloud-done]")?.addEventListener("click", closeCloudProviderModal);
  document.querySelector("[data-cloud-save]")?.addEventListener("click", () => {
    saveCloudAccount().catch((err) => toast(err.message));
  });
  document.querySelector("[data-cloud-delete-account]")?.addEventListener("click", () => {
    const acct = ui.topologyCloudForm
      ? (topology?.cloudAccounts || []).find((a) => a.id === ui.topologyCloudForm.accountId)
      : null;
    $("confirmTitle").textContent = t("topologyCloudDeleteAccount");
    // What the delete does, said by cloud.js where it is pinned by value.
    $("confirmText").textContent = cloudDeleteWords(acct);
    $("confirmMeta").hidden = true;
    $("confirmPath").textContent = "";
    $("confirmDelete").textContent = t("topologyCloudDeleteAccount");
    $("confirmDelete").classList.add("danger");
    ui.pendingConfirm = () => { closeConfirmModal(); deleteCloudAccount().catch((err) => toast(err.message)); };
    $("confirmOverlay").hidden = false;
  });
  document.querySelectorAll("[data-cloud-field]").forEach((input) => {
    const evt = input.tagName === "SELECT" ? "change" : "input";
    input.addEventListener(evt, () => {
      if (!ui.topologyCloudForm) return;
      const field = input.dataset.cloudField;
      const value = input.value;
      if (field === "authMode") { ui.topologyCloudForm.authMode = value; renderTopology(); return; }
      ui.topologyCloudForm[field] = value;
    });
  });
  document.querySelector("[data-cloud-oauth-login]")?.addEventListener("click", () => {
    startCloudOauthLogin().catch((err) => toast(err.message));
  });
  // The code goes with the operator to OpenAI's page: copied on the link's click, and on a click on the
  // code itself or Enter/Space while it has the focus (the operator, 2026-10-08). The page takes THIS tab
  // (2026-10-17), so the copy is awaited before the tab goes: a copy the unload cuts is a code the operator
  // does not have. A click with a modifier is the browser's own, a new tab it is.
  document.querySelector("[data-cloud-device-open]")?.addEventListener("click", async (e) => {
    if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) { copyCloudDeviceCode(); return; }
    e.preventDefault();
    const href = e.currentTarget.href;
    await copyCloudDeviceCode();
    window.location.assign(href);
  });
  const deviceCode = document.querySelector("[data-cloud-device-code]");
  deviceCode?.addEventListener("click", () => { copyCloudDeviceCode(); });
  deviceCode?.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); copyCloudDeviceCode(); }
  });
  // The cabinet's sign-in: the pairing, the paste fallback, the sign-out. The code copies on its own click,
  // as the device code does; the QwenCloud link needs no binding — it takes this tab as it stands.
  document.querySelector("[data-cloud-cabinet-pair]")?.addEventListener("click", () => {
    startCloudCabinetPair().catch((err) => toast(err.message));
  });
  document.querySelector("[data-cloud-cabinet-paste-submit]")?.addEventListener("click", () => {
    submitCloudCabinetPaste().catch((err) => toast(err.message));
  });
  document.querySelector("[data-cloud-cabinet-signout]")?.addEventListener("click", () => {
    signOutCloudCabinet().catch((err) => toast(err.message));
  });
  const cabinetCode = document.querySelector("[data-cloud-cabinet-code]");
  cabinetCode?.addEventListener("click", () => { copyCloudCabinetCode(); });
  cabinetCode?.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); copyCloudCabinetCode(); }
  });
  // The ↻ of what the key's provider says, in the account's window (cloud.js KEY_REPORTS): its attribute names the reading and holds the account.
  for (const [attribute, kind] of [["data-or-limits-refresh", "openrouter"], ["data-api-costs-refresh", "apiCosts"], ["data-ds-balance-refresh", "deepseek"], ["data-cabinet-refresh", "cabinet"]]) {
    const button = document.querySelector(`.cloud-window [${attribute}]`);
    button?.addEventListener("click", () => refreshUsageReading(kind, button.getAttribute(attribute)));
  }
  // picker
  document.querySelector("[data-cloud-picker-close]")?.addEventListener("click", closeCloudProviderModal);
  document.querySelector("[data-cloud-picker-overlay]")?.addEventListener("click", (event) => {
    if (event.target?.dataset?.cloudPickerOverlay !== undefined) closeCloudProviderModal();
  });
  document.querySelectorAll("[data-pick-type]").forEach((tile) => {
    tile.addEventListener("click", () => { if (!tile.disabled) addBoardProvider(tile.dataset.pickType); });
  });
  document.querySelector("[data-cloud-picker-change]")?.addEventListener("click", () => {
    ui.topologyCloudPickerOpen = true;
    ui.topologyCloudModalOpen = false;
    ui.topologyCloudForm = null;
    renderTopology();
  });
  // ── Usage & spend statistics modal (open button is static in the header) ──
  document.querySelector("[data-usage-stats-close]")?.addEventListener("click", () => {
    ui.usageStatsModalOpen = false; renderTopology();
  });
  document.querySelector("[data-usage-stats-overlay]")?.addEventListener("click", (event) => {
    if (event.target?.dataset?.usageStatsOverlay !== undefined) { ui.usageStatsModalOpen = false; renderTopology(); }
  });
  document.querySelectorAll("[data-usage-stats-days]").forEach((el) => {
    el.addEventListener("click", () => {
      ui.usageStatsDays = Number(el.dataset.usageStatsDays) || 30;
      ui.usageStatsExpanded = "";
      fetchUsageStats();
    });
  });
  document.querySelectorAll("[data-usage-stats-scope]").forEach((el) => {
    el.addEventListener("click", () => {
      ui.usageStatsScope = el.dataset.usageStatsScope;
      ui.usageStatsExpanded = "";
      renderTopology();
    });
  });
  document.querySelectorAll("[data-usage-stats-model]").forEach((el) => {
    const toggle = () => {
      const k = el.dataset.usageStatsModel;
      ui.usageStatsExpanded = ui.usageStatsExpanded === k ? "" : k;
      renderTopology();
    };
    el.addEventListener("click", toggle);
    el.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") { e.preventDefault(); toggle(); }
    });
  });
  document.querySelectorAll("[data-usage-stats-rate]").forEach((el) => {
    el.addEventListener("input", () => {
      ui.usageStatsRateEdit = ui.usageStatsRateEdit
        || { ...((usageStatsData && usageStatsData.rate) || { inputPer1M: 0, outputPer1M: 0 }) };
      ui.usageStatsRateEdit[el.dataset.usageStatsRate] = Number(el.value) || 0;
    });
  });
  document.querySelector("[data-usage-stats-rate-save]")?.addEventListener("click", saveLocalPricing);
  // Per-model API price editor (cloud / subscription drill-down)
  document.querySelectorAll("[data-us-apiprice]").forEach((el) => {
    el.addEventListener("input", () => {
      const model = el.dataset.usApipriceModel;
      const cur = usageStatsApiPriceEdit[model] || {};
      cur[el.dataset.usApiprice] = Number(el.value) || 0;
      usageStatsApiPriceEdit[model] = cur;
    });
    // Don't let clicks inside the editor toggle the row collapse.
    el.addEventListener("click", (e) => e.stopPropagation());
  });
  document.querySelectorAll("[data-us-price-row]").forEach((el) => {
    el.addEventListener("click", (e) => e.stopPropagation());
  });
  document.querySelectorAll("[data-us-apiprice-save]").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      saveApiPrice(el.dataset.usApipriceSave);
    });
  });
  document.querySelector("[data-topology-route-detail-close]")?.addEventListener("click", () => {
    topologyRouteDetail = null;
    renderTopology();
  });
  // The route window's tabs. The first visit to the "model card" tab asks
  // the port; after that, the answer lives in the window's record, and
  // switching tabs doesn't lose it — asking again is done with the ⟳
  // button, so every tab click doesn't hit a live port.
  document.querySelectorAll("[data-route-detail-tab]").forEach((button) => {
    button.addEventListener("click", () => {
      if (!topologyRouteDetail) return;
      const tab = button.dataset.routeDetailTab === "model" ? "model" : "details";
      const first = tab === "model" && !topologyRouteDetail.modelCard;
      topologyRouteDetail.tab = tab;
      renderTopology();
      if (first) loadRouteModelCard();
      else if (tab === "details") drawRouteTokenHistory();
    });
  });
  document.querySelector("[data-route-model-card-refresh]")?.addEventListener("click", () => {
    loadRouteModelCard();
  });
  document.querySelectorAll("[data-token-range]").forEach((button) => {
    button.addEventListener("click", () => {
      if (!topologyRouteDetail) return;
      topologyRouteDetail.range = button.dataset.tokenRange;
      renderTopology();
      loadRouteTokenHistory();
      loadRouteLatency();
    });
  });
  document.querySelector("[data-topology-route-detail-overlay]")?.addEventListener("click", (event) => {
    if (event.target?.dataset?.topologyRouteDetailOverlay !== undefined) {
      topologyRouteDetail = null;
      renderTopology();
    }
  });
  // The route detail used to show statistics only: a client named by a slip was seen there and could be deleted nowhere near.
  document.querySelectorAll("[data-route-detail-delete]").forEach((button) => button.addEventListener("click", () => {
    topologyRouteDetail = null;
    deleteClientRoute(button.dataset.routeDetailDelete || "");
  }));
  // ── Router card → Routing, in this tab (the owner, 2026-10-17: it was a new tab) ──────────────
  document.querySelectorAll("[data-topology-router]").forEach((card) => {
    const open = (event) => {
      if (event.target?.closest?.(".topology-handle, .inline-tip, .tip-trigger")) return;
      window.location.assign("/routing");
    };
    card.addEventListener("click", open);
    card.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") { event.preventDefault(); open(event); }
    });
  });
  document.querySelectorAll("[data-agent-rename]").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      renameTopologyAgent(btn.dataset.agentRenameClient, btn.dataset.agentRename,
                          btn.dataset.agentRenameName);
    });
  });
  document.querySelectorAll("[data-client-rename]").forEach((btn) => {
    btn.addEventListener("click", () => {
      editTopologyClientAlias(btn.dataset.clientRename, btn.dataset.clientName).catch((err) => toast(err.message));
    });
  });
  document.querySelectorAll("[data-topology-route-handle]").forEach((handle) => {
    handle.addEventListener("mouseenter", () => {
      highlightTopologyCable(topologyRouteClass(handle.dataset.hostId, handle.dataset.agentId, handle.dataset.routeRole));
    });
    handle.addEventListener("mouseleave", scheduleClearTopologyCableHighlight);
    // Cables auto-connect from assignments — handles are visual anchors only,
    // no manual drag-to-connect.
  });
  document.querySelectorAll("[data-topology-route-detail]").forEach((row) => {
    // `tab` names the tab to open on. Without one, the same route keeps the
    // tab it was on and a different route starts on its details.
    const open = (tab = null) => {
      const proxyId = row.dataset.topologyRouteDetail || "";
      const clientIp = row.dataset.clientIp || "";
      // The client's id is its key (2026-11-07): the proxy the board has under the route's proxyId, none when it has none.
      const proxy = (topology?.proxies || []).find((p) => p.id === proxyId);
      const routeId = proxy ? String(proxy.id) : "";
      const changedRoute = !topologyRouteDetail || topologyRouteDetail.proxyId !== proxyId;
      topologyRouteDetail = {
        proxyId,
        routeId,
        routeLabel: proxy?.label || "",
        clientIp,
        clientName: row.dataset.clientName || "",
        range: (topologyRouteDetail && !changedRoute) ? topologyRouteDetail.range : "all",
        // The tab and any card already fetched are kept as long as the SAME
        // route is open: closing the window and reopening it just to get
        // back to what was being read isn't work the operator should have to
        // do. A different route starts fresh: someone else's card on its tab
        // would be a lie.
        tab: tab || ((topologyRouteDetail && !changedRoute) ? topologyRouteDetail.tab : "details"),
        modelCard: (topologyRouteDetail && !changedRoute) ? topologyRouteDetail.modelCard : null,
      };
      renderTopology();
      loadRouteTokenHistory();
      loadRouteLatency();
      // Opened straight onto the Model card, the port is asked as on that
      // tab's first visit; a card already fetched stays until ⟳.
      if (topologyRouteDetail.tab === "model" && !topologyRouteDetail.modelCard) loadRouteModelCard();
    };
    row.addEventListener("click", (event) => {
      if (event.target?.closest?.("[data-topology-route-handle]")) return;
      open();
    });
    // 🪟 asks the port: the window opens on the Model card — what the port
    // answers a client now, beside the figure the board computed for it.
    row.querySelector("[data-route-model-card]")?.addEventListener("click", (event) => {
      event.stopPropagation();
      open("model");
    });
    row.addEventListener("keydown", (event) => {
      // The row's own keys only. Enter on a button inside it (📏, 🪟, the
      // port chip) is that button's click — and the row's preventDefault
      // cancelled it, opening the details in its place.
      if (event.target !== row) return;
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        open();
      }
    });
  });
  // (Output handles are cable anchors only — outputs are auto-derived from providers,
  // so there's no manual retarget drag anymore.)
  document.querySelectorAll("[data-topology-client-edit]").forEach((button) => {
    button.addEventListener("click", () => {
      editTopologyClientAlias(button.dataset.hostId, button.dataset.currentName).catch((err) => toast(err.message));
    });
  });
  document.querySelectorAll("[data-topology-proxy]").forEach((proxyCard) => {
    proxyCard.addEventListener("mouseenter", () => {
      highlightTopologyCable(topologyProxyClass(proxyCard.dataset.proxyId));
    });
    proxyCard.addEventListener("mouseleave", scheduleClearTopologyCableHighlight);
  });
}
