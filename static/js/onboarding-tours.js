import { CaravanIcon } from "./caravan-icons.js";
// Tour definitions for the main board (index), a machine's page, the cell editor (the tr- form, shown in the
// Settings tab of a cell's block) and the standalone Routing page. Strings live in onboarding-strings.js, every
// language (scripts/check_tour_i18n.py).
import { BOARD_VIEW } from "./board-view.js";
import { LANGS, messages, onLanguageLoaded } from "./i18n-data.js";
import { lang, setLang, t } from "./i18n.js";
import { autoStartOnce, createTour, initTourButtons } from "./onboarding.js";
import { TOUR_STRINGS } from "./onboarding-strings.js";

// Merge tour strings into each language table as it arrives. Not a one-shot
// loop any more: tables load on demand, so at import time only English exists
// and a later language would have got the tour in English forever.
onLanguageLoaded((code, table) => {
  const dict = TOUR_STRINGS[code];
  if (dict) Object.assign(table, dict);
});

// Interface-language picker embedded into the welcome step: switches the
// whole app language (setLang) and re-renders the tour in place.
function langPicker(body, api) {
  const wrap = document.createElement("div");
  wrap.className = "ob-langs";
  wrap.innerHTML = `<div class="ob-langs-head">${t("tourLangPick")}</div>`
    + `<div class="ob-langs-grid">`
    + LANGS.map((l) => `<button type="button" class="ob-lang${l.code === lang ? " selected" : ""}"`
      + ` data-ob-lang="${l.code}">${CaravanIcon.html("language")} ${l.label}</button>`).join("")
    + `</div>`;
  wrap.addEventListener("click", async (ev) => {
    const btn = ev.target.closest("[data-ob-lang]");
    if (!btn) return;
    // The words of a language are read from a file of their own: drawn before they come, the card stood in the language chosen last time (#669).
    await setLang(btn.dataset.obLang);
    api.rerender();
  });
  body.appendChild(wrap);
}

function labels() {
  return { next: t("tourNext"), back: t("tourBack"), done: t("tourDone"), skip: t("tourSkip") };
}

function indexSteps() {
  return [
    { center: true, title: t("tourIxWelcomeT"), body: t("tourIxWelcomeB"), onRender: langPicker },
    { center: true, title: t("tourIxWhyT"), body: t("tourIxWhyB") },
    { anchor: ".topology-board", title: t("tourIxBoardT"), body: t("tourIxBoardB") },
    // The whole column: the step tells of the button that makes a client, over the cards.
    { anchor: ".board-col:has(#topologyClients)", title: t("tourIxClientsT"), body: t("tourIxClientsB") },
    { anchor: "#topologyProxies", title: t("tourIxProxiesT"), body: t("tourIxProxiesB") },
    // A step stands on a card of its section: the machines' on a machine's card. The pools stand in Routing (2026-10-12): its
    // card's step tells. A cell's life and a new cell are the machine's page's (machineSteps): the main board draws no cell.
    { anchor: "#topologyLlamaServers .node-card", title: t("tourIxServersT"), body: t("tourIxServersB") },
    { anchor: "[data-t=\"header-pages\"]", title: t("tourIxModelsT"), body: t("tourIxModelsB") },
    { anchor: "#usageStatsBtn", title: t("tourIxStatsT"), body: t("tourIxStatsB") },
    { anchor: "#topologyRequestHistoryBtn", title: t("tourIxHistoryT"), body: t("tourIxHistoryB") },
    { anchor: ".monitor-drawer", title: t("tourIxMonitorT"), body: t("tourIxMonitorB") },
    { center: true, title: t("tourIxDoneT"), body: t("tourIxDoneB") },
  ];
}

// A machine's page (BoardView, /machine?host=…; the owner, 2026-10-27: "check the tour on this page"): steps on its own parts.
// It ran the main board's tour — clients and Routing it does not have, and a ring around the whole page.
function machineSteps() {
  return [
    { center: true, title: t("tourMcWelcomeT"), body: t("tourMcWelcomeB"), onRender: langPicker },
    { anchor: ".machine-tools", title: t("tourMcToolsT"), body: t("tourMcToolsB") },
    { anchor: "[data-machine-map]", title: t("tourMcMapT"), body: t("tourMcMapB") },
    { anchor: "[data-t=\"machine-build\"]", title: t("tourMcBuildT"), body: t("tourMcBuildB") },
    { anchor: "#machine-edge-builds", title: t("tourMcChosenT"), body: t("tourMcChosenB") },
    { anchor: "#machine-edge-models", title: t("tourMcModelsT"), body: t("tourMcModelsB") },
    // The engines block moved to /engines (the owner, 2026-11-17): the step says where it stands now, centered — the page no longer draws it.
    { center: true, title: t("tourMcEnginesT"), body: t("tourMcEnginesB") },
    { anchor: "#machine-edge-disk", title: t("tourMcDiskT"), body: t("tourMcDiskB") },
    // The incidents moved to /engines too (the owner, 2026-11-17): the step says where they stand now, centered — the page no longer draws them.
    { center: true, title: t("tourMcIncidentsT"), body: t("tourMcIncidentsB") },
    { anchor: "#machine-edge-disk", title: t("tourMcActivityT"), body: t("tourMcActivityB") },
    { center: true, title: t("tourMcDoneT"), body: t("tourMcDoneB") },
  ];
}

// The editor's tour runs while the editor stands in the place of the table of a build's Settings step («Service fields», #650, #752), so its
// steps stand on what is there, in its order: the way back to the table, the service fields with the model, its place, its memory and the
// tools, the assembly fields with the model's companions, the own words, the launch command, and Apply. A step on a part that is hidden
// there is dropped by the tour without a word (tour-place.js TourTarget.shown): round 2 of #650 hid the runner's switch, the tabs, the field
// grid's box and the old command panels, and the tour lost four of its twelve steps. scripts/test_js_onboarding_tours.py holds every anchor
// to a box of that half. A pair's select is hidden behind its switch, so its steps stand on their rows (2026-10-27). A step that tells of the
// fields under a heading holds them with it, as far as the next heading (`until`, #669). The last step holds the whole Settings step: Apply and
// Discard stand under the command, and only once something is changed (issue #195) — the step says where, and what Apply does; where the window is
// lower than the step, that end of it is what is seen (`end`).
function configSteps(pfx) {
  const form = "#llamaRemoteEditForm", until = `${form} .tr-block-head`;
  return [
    { anchor: ".setting-back > [data-cell-settings-fields]", title: t("tourCfgValuesT"), body: t("tourCfgValuesB") },
    { anchor: `${until}[data-tr-block="service"]`, until, title: t("tourCfgServiceT"), body: t("tourCfgServiceB") },
    { anchor: `${form} .model-file-field`, title: t("tourCfgModelT"), body: t("tourCfgModelB") },
    { anchor: `#${pfx}-computeTarget`, title: t("tourCfgComputeT"), body: t("tourCfgComputeB") },
    { anchor: `#${pfx}-modelInsight`, title: t("tourCfgInsightT"), body: t("tourCfgInsightB") },
    { anchor: `.panel:has(> #${pfx}-asideVramBar)`, title: t("tourCfgVramT"), body: t("tourCfgVramB") },
    { anchor: `${until}[data-tr-block="build"]`, until, title: t("tourCfgBuildT"), body: t("tourCfgBuildB") },
    { anchor: `${form} .companion-field:has(#${pfx}-MMPROJ_FILE)`, title: t("tourCfgMmprojT"), body: t("tourCfgMmprojB") },
    { anchor: `${form} .companion-field:has(#${pfx}-SPEC_DRAFT_MODEL_FILE)`, title: t("tourCfgSpecT"), body: t("tourCfgSpecB") },
    { anchor: `${until}[data-tr-block="own"]`, until, title: t("tourCfgOwnT"), body: t("tourCfgOwnB") },
    { anchor: '.settings-room[data-cws-half="fields"] .setting-command', title: t("tourCfgLineT"), body: t("tourCfgLineB") },
    { anchor: ".launch-stage:has(#cellEditor)", end: true, title: t("tourCfgStartT"), body: t("tourCfgStartB") },
  ];
}

// Routing is three columns (pool-board.js; the owner, 2026-10-12, and since 1.3.675 without sets): one step for each, «Напрямую»
// on the top of the pools' column, and the models' queue at the head of the last (1.3.663).
function routingSteps() {
  return [
    { center: true, title: t("tourKbWelcomeT"), body: t("tourKbWelcomeB"), onRender: langPicker },
    { anchor: "[data-t='pb-clients']", title: t("tourKbClientsT"), body: t("tourKbClientsB") },
    { anchor: "[data-t='pb-direct']", title: t("tourKbDirectT"), body: t("tourKbDirectB") },
    { anchor: "[data-t='pb-pools']", title: t("tourKbPoolsT"), body: t("tourKbPoolsB") },
    { anchor: "[data-t='pb-models']", title: t("tourKbModelsT"), body: t("tourKbModelsB") },
    { anchor: "[data-t='pb-queue-settings']", title: t("tourKbQueueT"), body: t("tourKbQueueB") },
  ];
}

/** Every tour by its page, for the tests that hold each step to what its page draws (scripts/test_js_onboarding_tours.py). */
export const TOURS = { index: indexSteps, machine: machineSteps, config: () => configSteps("tr"), routing: routingSteps };

function currentSteps() {
  // The editor is shown when its node stands outside its hidden home — in the Settings tab of a cell's block
  // (issue #195 removed the dialog whose opening used to pick this tour).
  const editor = document.getElementById("cellEditor");
  const trOpen = !!editor && !editor.closest("[hidden]");
  if (trOpen) return configSteps("tr");
  if (window.ROUTER_STANDALONE) return routingSteps();
  if (BOARD_VIEW.isMachine) return machineSteps();
  return indexSteps();
}

function startTour() {
  createTour({ steps: currentSteps, labels }).start();
}

export function initOnboarding() {
  initTourButtons({ title: () => t("tourBtnTitle"), onClick: startTour });
  const pageKey = window.ROUTER_STANDALONE ? "routing" : BOARD_VIEW.isMachine ? "machine" : "index";
  const contentReady = window.ROUTER_STANDALONE
    ? () => !document.getElementById("appLoader") && !!document.querySelector("[data-pb-root]")
    : BOARD_VIEW.isMachine
      ? () => !document.getElementById("appLoader") && !!document.querySelector("[data-machine-head]")
      : () => !document.getElementById("appLoader") && !!document.querySelector(".topology-board");
  autoStartOnce(pageKey, contentReady, () => {
    // Don't interrupt if the user already opened something.
    if (document.querySelector(".ob-root")) return;
    startTour();
  });
  watchEditorFirstOpen();
}

// The cell editor has its own detailed tour — auto-run it the FIRST time the editor is shown in a cell's
// Settings tab (the node leaving its hidden home is that showing; afterwards the page's Tour button re-runs it while the editor
// stands there — the editor's header, with a ? of its own, is not drawn in the tab: fold.css, #650).
function watchEditorFirstOpen() {
  const KEY = "caravanTourSeen:config";
  if (localStorage.getItem(KEY)) return;
  const home = document.getElementById("cellEditorHome");
  if (!home) return;
  const obs = new MutationObserver(() => {
    if (localStorage.getItem(KEY)) { obs.disconnect(); return; }
    // The node still in its home is not shown; a mount takes it out, and a sending home puts it back.
    const editor = document.getElementById("cellEditor");
    if (!editor || home.contains(editor)) return;
    localStorage.setItem(KEY, "1");
    obs.disconnect();
    // Give the form a beat to render its fields so more steps have anchors.
    // That beat is also a window: someone who starts editing inside it has
    // moved past needing a tour, and the tour would steal their click.
    // Listeners arm HERE — after the opening click's pointerdown — so the
    // click that opened the editor cannot cancel its own nudge.
    let interacted = false;
    const note = () => { interacted = true; unhook(); };
    const unhook = () => {
      document.removeEventListener("pointerdown", note, true);
      document.removeEventListener("keydown", note, true);
    };
    document.addEventListener("pointerdown", note, true);
    document.addEventListener("keydown", note, true);
    setTimeout(() => {
      unhook();
      if (!interacted && !document.querySelector(".ob-root")) startTour();
    }, 900);
  });
  obs.observe(home, { childList: true });
}
