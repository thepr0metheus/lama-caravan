import { CaravanIcon } from "./caravan-icons.js";
// Model name parsing, bench/AA-score caches, pricing and daily stats fetches.
import { renderTopologyCloudProviders } from "./cloud.js";
import { renderModelSelects } from "./form.js";
import { HfQuant } from "./hf-repo-view.js";
import { t } from "./i18n.js";
import { topology, ui } from "./state.js";
import { _topologyRenderPending, markTopologyRenderPending, renderTopology, topologyInteractionActive } from "./topology-render.js";
import { $, api } from "./utils.js";

export let proxyDailyStats = {};  // route label -> { total, failed }
export let modelPricing = {};    // model name -> { inputPer1M, outputPer1M, provider }
export let aaScores = {};        // model name -> Artificial Analysis Intelligence Index (best-effort)

/**
 * The cached benchmark scores of models, asked of the controller in batches. A drawing of the board asks for the model of every cell it
 * draws, and each ask was a request of its own: a machine's page with 51 cells sent 29 GET /api/hf/bench-search at once when it opened
 * (issue #94). Now every name a drawing asks for waits until the drawing's task ends and goes in one GET /api/hf/bench-search-many, CHUNK
 * names a request. `cache` holds each answer — the scores, or null for none — and is what the board's chips and the picker read;
 * `pending` holds the names asked and not answered yet; `waiting` what to draw again once a name's scores come. A failed request keeps
 * its names as none, as the single ask did, so a failing controller is not asked again at every drawing; a name the controller left out
 * of its answer (past its most) is kept as nothing and asked again by the next drawing. Every exit takes its names out of `pending`.
 */
export class BenchSearch {
  /** Names a request carries: its address stays far under what a proxy takes (8 KB), and under the 100 the controller looks up at once. */
  static CHUNK = 40;

  /** `ask` (names) → the controller's answer, {ok, found: {name: scores or null}}; `later` (run) runs `run` when the task asking ends. */
  constructor({ ask = BenchSearch.request, later = (run) => queueMicrotask(run) } = {}) {
    this.cache = new Map();
    this.pending = new Set();
    this.waiting = new Map();
    this.queued = [];
    this.ask = ask;
    this.later = later;
  }

  static request(names) {
    return fetch(`/api/hf/bench-search-many?${names.map((name) => `q=${encodeURIComponent(name)}`).join("&")}`).then((r) => r.json());
  }

  /** The scores of `key` wanted: asked with the others of this task unless its answer is kept or on its way. `drawn` runs when an answer
   *  brings it scores — once for all the names of one answer that want the same drawing, which `as` names (the function itself unless
   *  told). Says whether the name went into a request. */
  want(key, drawn = () => {}, as = drawn) {
    if (!key || this.cache.has(key)) return false;
    if (!this.waiting.has(key)) this.waiting.set(key, new Map());
    this.waiting.get(key).set(as, drawn);
    if (this.pending.has(key)) return false;
    this.pending.add(key);
    this.queued.push(key);
    if (this.queued.length === 1) this.later(() => this.flush());
    return true;
  }

  /** The names queued, asked CHUNK at a time. */
  flush() {
    const names = this.queued.splice(0);
    const asks = [];
    for (let at = 0; at < names.length; at += BenchSearch.CHUNK) asks.push(this.answer(names.slice(at, at + BenchSearch.CHUNK)));
    return Promise.all(asks);
  }

  /** One request for `names`, and what its answer says of each. */
  async answer(names) {
    let found = null;
    try {
      const said = await this.ask(names);
      found = said?.ok === true && said.found && typeof said.found === "object" ? said.found : null;
    } catch {
      found = null;
    }
    const redraws = new Map();
    for (const name of names) {
      this.pending.delete(name);
      const told = found !== null && Object.hasOwn(found, name);
      // Refused or failed: none, as the single ask kept it. Left out of an answer: nothing kept, the next drawing asks again.
      if (found === null || told) this.cache.set(name, told && found[name]?.ok ? found[name] : null);
      if (told && found[name]?.ok) for (const [as, drawn] of this.waiting.get(name) || []) redraws.set(as, drawn);
      this.waiting.delete(name);
    }
    for (const drawn of redraws.values()) drawn();
  }
}

export const BENCH_SEARCH = new BenchSearch();
export const serverBenchCache = BENCH_SEARCH.cache; // modelLabel → bench data | null
export const _serverBenchPending = BENCH_SEARCH.pending;

export function topologyCrownSvg(className = "") {
  return CaravanIcon.html("priority", 0, className);
}

export function topologyModelIcon() {
  return CaravanIcon.html("models", 0, "model-ico");
}

export function topologyProjectorIcon() {
  return CaravanIcon.html("projector", 0, "model-ico");
}

export function parseModelName(path) {
  const file = String(path || "").split("/").pop().replace(/\.gguf$/i, "");
  if (!file) return null;
  // The quant is the dictionary's rule (HfQuant.fromName, contract/hf_quant.json — issue #217): this file kept a third
  // pattern of its own, and it had drifted (it read a bare Q4 the /hf rule never read, and lost the UD- prefix as the
  // server's did). The label is cut at the quant case-insensitively: the rule answers uppercase, the name may not.
  const quant = HfQuant.fromName(file);
  const size = file.match(/\b\d+(?:\.\d+)?x?\d*B\b/i)?.[0] || "";
  // Detect instruction-tuned / chat variant from common suffixes
  const variantMatch = file.match(/[_-](it|instruct|chat|instruction)(?:[_-]|$)/i);
  const variant = variantMatch ? variantMatch[1].toLowerCase() : "";
  let label = quant ? file.slice(0, file.toLowerCase().indexOf(quant.toLowerCase())) : file;
  label = label.replace(/[-_\s]+$/, "").replace(/_/g, " ").trim() || file;
  return { file, label, quant, size, variant };
}

// The words that tell a model from its sibling and stand only in its repository's name, not in the file's (the repository is the first folder of
// the path: `<repo>/<author>/<quant>/<file>`). ISTA-DASLab's Coder repository (`Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF`) names its package after
// the base model — `Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf` — so the one word that tells the Coder from the base stood in the grey
// folder line only, and the owner (2026-10-18: "I do not see the Coder model for Strata") looked for it on the name's line and did not find it.
// Only the words listed here: a repository's name holds many that its files leave out (the author's, GGUF, the size), and each of them as a
// chip would be noise. A word counts whole (`Coder`, not `Decoder`), in any case.
const REPO_WORDS = ["Coder"];
export function repoOnlyWords(path) {
  const parts = String(path || "").split("/");
  const file = parts.pop() || "";
  const repo = parts.length ? parts[0] : "";
  const has = (text, word) => new RegExp(`(?:^|[^a-z0-9])${word}(?:[^a-z0-9]|$)`, "i").test(text);
  return REPO_WORDS.filter((word) => has(repo, word) && !has(file, word));
}

export function _modelBenchKey(modelPath) {
  const parsed = parseModelName(modelPath);
  if (!parsed?.file) return null;
  let key = parsed.file;
  // The quant's cut is case-insensitive: the dictionary's rule answers uppercase (issue #217), the name may not.
  if (parsed.quant) key = key.slice(0, key.toLowerCase().indexOf(parsed.quant.toLowerCase()));
  key = key.replace(/[-_\s]+$/, "").toLowerCase();
  // Drop quant-pack markers that sit between the base name and the quant
  // (mradermacher "i1"/imatrix; a bare "UD" with no quant the rule could read). Without this,
  // "Qwen3.6-35B-A3B-UD-Q4_K_S" keyed as "…-a3b-ud" and failed to match the base
  // model's cached benchmarks, so different quants of the same model would
  // inconsistently show a rating. A UD- quant the rule reads carries its prefix away whole.
  key = key.replace(/[-_](ud|i1|imat|imatrix)$/i, "").replace(/[-_\s]+$/, "");
  return key;
}

// A cell's card asks for its model's scores (topology-nodes.js): the board is drawn again once, when an answer brings any.
export function fetchServerBenchIfNeeded(modelPath) {
  BENCH_SEARCH.want(_modelBenchKey(modelPath), renderTopology);
}

// The picker's rows ask for their models' scores (form.js): its form is drawn again once however many rows got scores in one answer. A
// name too short to look up is the controller's to refuse, and it answers none.
export function fetchPickerBenchBatch(items, pfx) {
  const drawn = () => renderModelSelects(pfx);
  for (const item of items) {
    if (item.value && item.kind === "model") BENCH_SEARCH.want(_modelBenchKey(item.value), drawn, `picker:${pfx}`);
  }
}


// Human-readable input modalities for a llama-server. Prefers the authoritative
// /props.modalities reported by the backend; falls back to the mmproj-presence
// heuristic ("vision likely") when the server hasn't reported modalities yet.
export function modalitiesText(llama, tx) {
  const m = llama?.modalities;
  if (m && typeof m === "object") {
    const on = [];
    if (m.vision) on.push(`${CaravanIcon.html("vision")} vision`);
    if (m.audio) on.push(`${CaravanIcon.html("audio")} audio`);
    if (m.video) on.push(`${CaravanIcon.html("video")} video`);
    return on.length ? on.join(" · ") : (tx ? tx("topologyTextOnly") : "text only");
  }
  return llama?.mmproj
    ? (tx ? tx("topologyOn") : "on")
    : (tx ? tx("topologyOff") : "off");
}

let _lastProxyDailyStatsJson = "";
export async function fetchProxyDailyStats() {
  try {
    const data = await api("/api/proxy-daily-stats");
    if (data?.routes) {
      // This runs after EVERY topology poll — an unconditional render here was
      // the source of the board's per-tick full rebuilds (measured 9 rebuilds
      // per 10 polls on an idle fleet). The counts only move when requests
      // actually flow, so render only when the payload changed.
      const fresh = JSON.stringify(data.routes);
      if (fresh === _lastProxyDailyStatsJson) return;
      _lastProxyDailyStatsJson = fresh;
      proxyDailyStats = data.routes;
      if (topologyInteractionActive()) markTopologyRenderPending();
      else renderTopology();
    }
  } catch (_) { /* non-critical */ }
}

export function formatPricePer1M(v) {
  if (v === null || v === undefined || isNaN(v)) return "";
  if (v === 0) return "$0";
  const s = v >= 100 ? v.toFixed(0)
          : v >= 10  ? v.toFixed(1)
          : v >= 1   ? v.toFixed(2)
          : v >= 0.1 ? v.toFixed(3)
          :             v.toFixed(4);
  return "$" + s.replace(/(\.\d*?)0+$/, "$1").replace(/\.$/, "");
}

export async function fetchModelPricing() {
  try {
    const data = await api("/api/model-pricing");
    if (data?.pricing && typeof data.pricing === "object") {
      modelPricing = data.pricing;
      ui._lastCloudProvidersKey = "";  // force cloud panel re-render
      if (topology) renderTopologyCloudProviders();
    }
  } catch (_) { /* non-critical */ }
}

// Artificial Analysis Intelligence Index for cloud models shown in the Servers
// panel. Models are resolved in waves: the backend looks them up in its cache and
// scrapes a capped number of misses per call, so we keep pumping the queue until
// every visible model is either scored or confirmed to have no AA page. Each model
// shows a pulsing ★ placeholder until it resolves. Callers list exposed models
// first so they get the limited live-scrape budget before the rest.
export const _aaBad = new Set();      // model ids confirmed to have no AA rating
export let _aaQueue = [];             // model ids awaiting resolution (priority order)
export let _aaPumpActive = false;     // a pump wave is scheduled or in flight
export const _AA_BATCH = 40;          // ids per backend call

export function requestAaScores(modelIds) {
  let added = false;
  for (const id of modelIds) {
    if (!id || id in aaScores || _aaBad.has(id) || _aaQueue.includes(id)) continue;
    _aaQueue.push(id);
    added = true;
  }
  if (added) _scheduleAaPump();
}
export function _scheduleAaPump(delay = 150) {
  if (_aaPumpActive) return;   // a wave is already running; it picks up new queue items
  _aaPumpActive = true;
  setTimeout(_aaPump, delay);
}
export function _aaDrainResolved() {
  _aaQueue = _aaQueue.filter((id) => !(id in aaScores) && !_aaBad.has(id));
}
export async function _aaPump() {
  _aaDrainResolved();
  if (!_aaQueue.length) { _aaPumpActive = false; return; }
  const batch = _aaQueue.slice(0, _AA_BATCH);
  try {
    const res = await api("/api/aa-scores", { method: "POST", body: JSON.stringify({ models: batch }) });
    let changed = false;
    for (const [id, v] of Object.entries(res?.scores || {})) {
      if (aaScores[id] !== v) { aaScores[id] = v; changed = true; }
    }
    for (const id of (res?.misses || [])) {
      if (!_aaBad.has(id)) { _aaBad.add(id); changed = true; }
    }
    if (changed && topology) renderTopology();
  } catch (_) { /* non-critical — leave items queued for a later attempt */ }
  _aaDrainResolved();
  if (_aaQueue.length) { setTimeout(_aaPump, 150); }  // next wave until all resolve
  else { _aaPumpActive = false; }
}
// Badge next to a cloud model: gold score once known, pulsing grey ★ while we're
// still resolving it, nothing once we've confirmed it has no AA page.
export function aaBadgeHtml(model) {
  if (!model) return "";
  const v = aaScores[model];
  if (v != null) return `<span class="router-prov-model-aa" title="Artificial Analysis Intelligence Index — higher = smarter">${CaravanIcon.html("score")} ${v}</span>`;
  if (_aaBad.has(model)) return "";
  return `<span class="router-prov-model-aa is-pending" title="Loading rating…">${CaravanIcon.html("score")}</span>`;
}

