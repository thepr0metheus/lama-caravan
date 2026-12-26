// /benchmarks — the caravan's models against the public benchmarks (issue #31, the owner:
// «отдельная страница ... с бенчмарками всех наших моделей — локальных и облачных»).
//
// One table with a source switch, not a page per source: the owner compares OUR models across
// groups, and the groups are the page's spine; a source is a lens on the same table. The default
// lens is «Our models» — any model as the center, the others better/worse per group, and ONLY
// where source and version match (bench-compare.js holds that rule). The source lenses show the
// whole leaderboard the source publishes, our rows marked.
//
// The catalogue comes from the server (one Rust table); the words come from the shared dictionary
// by the catalogue's keys. Under every benchmark's name stand the kinds of work it shows, and a
// legend says what each kind means (bench-kinds.js, issue #332). Absence is blank or «no data», never a zero and never a «—» drawn as a
// measurement. The two charts are LiveBench's: quality vs cost on a log axis with the value
// frontier and a click's kill zone, and cost ranked cheap-first with an «Add a model…» picker.
import { BenchCompare } from "./bench-compare.js";
import { BenchKinds } from "./bench-kinds.js";
import { BenchCostBars, BenchScatter, ScatterMath } from "./bench-charts.js";
import { HeaderMachines } from "./header-machines.js";
import { HeaderFit } from "./header-fit.js";
import { applyLanguage, applyTheme, initLanguage, onLangChange, setupLangSelect, t } from "./i18n.js";
import { api, escapeHtml, fillVersionChipFromHealth, markPageState, toast } from "./utils.js";

//: How often the page looks again while the sources are reading, and how long it keeps looking.
const POLL_MS = 4000;
const POLL_MAX = 40;

export class BenchmarksPage {
  constructor(doc, { getJson } = {}) {
    this.doc = doc;
    this.getJson = getJson || ((url, opts) => api(url, opts));
    this.data = null;
    this.tab = "ours";
    this.centerId = null;
    this.chartSource = "livebench";
    this.chartKey = "livebench_overall";
    this.clicked = null;
    this.barAdded = new Set();
    this.pollToken = 0;
    this.error = "";
  }

  // ---- reading -----------------------------------------------------------------

  async load() {
    try {
      const data = await this.getJson("/api/benchmarks/page");
      this.data = data && data.ok ? data : null;
      this.error = this.data ? "" : t("benchLoadFailed");
    } catch (_) {
      this.data = null;
      this.error = t("benchLoadFailed");
    }
    if (this.data && !this.centerId && this.data.models.length) this.centerId = this.data.models[0].id;
    this.paint();
    if (!this.data) return;
    await this.askSources();
    this.pollWhileLoading();
  }

  // How the sources stand now. Asked this, the caravan reads anew those that are due — not read yet, old, or failed a while ago — so an
  // open page needs no order of its own, and one who may only look has it as well (#776). No answer leaves the page what it has.
  async askSources() {
    const had = this.data.sources;
    let said = null;
    try {
      said = await this.getJson("/api/benchmarks/page/status");
    } catch (_) { /* the page shows what it has */ }
    if (!said || !said.ok) return;
    const ended = Object.entries(said.sources).some(([id, now]) => now.state !== "loading" && now.state !== (had[id] || {}).state);
    if (ended) {
      // Read to its end since the page was: its numbers came with it, and the page has the older ones.
      await this.look();
      return;
    }
    this.data.sources = said.sources;
    this.paint();
  }

  // The page's answer anew; the last good one stays when none comes.
  async look() {
    try {
      const data = await this.getJson("/api/benchmarks/page");
      if (data && data.ok) {
        this.data = data;
        this.paint();
      }
    } catch (_) { /* keep the last good answer */ }
  }

  sourcesLoading() {
    const sources = this.data ? this.data.sources : {};
    return Object.values(sources).some((s) => s.state === "loading");
  }

  // Every source read anew, by the button; a refusal is said to who pressed it.
  async refresh() {
    try {
      await this.getJson("/api/benchmarks/page/refresh", { method: "POST", body: {} });
    } catch (err) {
      toast(err.message);
    }
    await this.look();
    this.pollWhileLoading();
  }

  // One poll at a time: a newer load replaces the older one's token, as the /hf queue does.
  async pollWhileLoading() {
    const token = ++this.pollToken;
    for (let i = 0; i < POLL_MAX && token === this.pollToken; i += 1) {
      if (!this.sourcesLoading()) return;
      await new Promise((resolve) => setTimeout(resolve, POLL_MS));
      if (token !== this.pollToken) return;
      await this.look();
    }
  }

  // ---- the catalogue's readers ---------------------------------------------------

  catalogue() { return (this.data && this.data.catalogue) || { groups: [], benches: [], sources: [], resources: [] }; }

  benchesOf(source) { return this.catalogue().benches.filter((b) => b.source === source); }

  readerSources() { return this.catalogue().sources.filter((s) => this.data && this.data.sources[s.id] && this.data.sources[s.id].state !== "cache"); }

  reading(source) { return (this.data && this.data.readings && this.data.readings[source]) || { snapshot: "", rows: [] }; }

  ourSlugs() { return new Set((this.data ? this.data.models : []).map((m) => m.slug)); }

  bench(key) { return this.catalogue().benches.find((b) => b.key === key); }

  words(bench) { return `${t(bench.descKey)}\n${t(bench.anchorsKey)}`; }

  kinds() { return new BenchKinds(this.catalogue()); }

  // ---- painting ------------------------------------------------------------------

  paint() {
    const root = this.doc.getElementById("benchmarksRoot");
    if (!root) return;
    if (!this.data) {
      root.innerHTML = `<div class="bench-empty" data-t="bench-empty">${escapeHtml(this.error || t("benchLoading"))}</div>`;
      return;
    }
    root.innerHTML = this.introHtml() + this.kinds().legendHtml() + this.sourcesHtml() + this.tabsHtml() + this.tabHtml()
      + this.chartsHtml() + this.resourcesHtml();
  }

  introHtml() {
    const checked = this.catalogue().checked || "";
    return `<section class="bench-sect" data-t="bench-intro"><h2>${escapeHtml(t("benchIntroTitle"))}</h2>`
      + `<p>${escapeHtml(t("benchIntroLead"))}</p><p class="bench-rule">${escapeHtml(t("benchIntroRule"))}</p>`
      + `<div class="bench-intro-tools"><button type="button" class="bench-btn" data-t="bench-refresh" data-act="refresh">${escapeHtml(t("benchRefresh"))}</button>`
      + `<span class="bench-muted">${escapeHtml(t("benchChecked", { date: checked }))}</span></div></section>`;
  }

  sourcesHtml() {
    const chips = this.catalogue().sources.map((source) => {
      const state = (this.data.sources || {})[source.id] || { state: "cache" };
      // A cache keeps its numbers and says beside them why it was not read the last time: the index of Artificial Analysis does (#776).
      const failed = state.state === "error" || (state.state === "cache" && Boolean(state.error));
      const shown = failed ? "error" : state.state;
      const word = t(`benchState_${shown}`) || shown;
      const detail = failed
        ? t("benchSourceError", { why: state.error || "" })
        : state.rows ? t("benchSourceRows", { n: state.rows }) : "";
      const snapshot = state.snapshot ? t("benchSourceSnapshot", { date: state.snapshot }) : "";
      const title = [word, detail, snapshot].filter(Boolean).join(" · ");
      return `<span class="bench-src-chip is-${escapeHtml(shown)}" data-t="bench-source-chip" data-t-id="${escapeHtml(source.id)}" title="${escapeHtml(title)}">`
        + `<a href="${escapeHtml(source.url)}">${escapeHtml(source.name)}</a> <small>${escapeHtml(word)}</small></span>`;
    }).join("");
    return `<section class="bench-sect" data-t="bench-sources"><h3>${escapeHtml(t("benchSourcesTitle"))}</h3><div class="bench-src-list">${chips}</div></section>`;
  }

  tabsHtml() {
    const tabs = [{ id: "ours", name: t("benchTabOurs") }, ...this.readerSources().map((s) => ({ id: s.id, name: s.name }))];
    const buttons = tabs.map((tab) => `<button type="button" class="bench-tab${this.tab === tab.id ? " is-on" : ""}" data-t="bench-tab" data-t-id="${escapeHtml(tab.id)}" data-act="tab" aria-pressed="${this.tab === tab.id}">${escapeHtml(tab.name)}</button>`).join("");
    return `<div class="bench-tabs" data-t="bench-tabs" role="tablist">${buttons}</div>`;
  }

  tabHtml() {
    if (this.tab === "ours") return this.oursHtml();
    return this.sourceHtml(this.tab);
  }

  // ---- «Our models»: the center and the groups -------------------------------------

  oursHtml() {
    const models = this.data.models;
    if (!models.length) return `<section class="bench-sect" data-t="bench-ours"><div class="bench-empty" data-t="bench-empty">${escapeHtml(t("benchNoModels"))}</div></section>`;
    const options = models.map((m) => `<option value="${escapeHtml(m.id)}"${m.id === this.centerId ? " selected" : ""}>${escapeHtml(m.name)}${m.kind === "cloud" ? ` · ${escapeHtml(m.account || "")}` : ""}</option>`).join("");
    const center = `<div class="bench-center" data-t="bench-center"><label for="benchCenterSel">${escapeHtml(t("benchCenterLabel"))}</label>`
      + `<select id="benchCenterSel" data-act="center">${options}</select></div>`;
    const groups = this.catalogue().groups.map((group) => this.groupHtml(group, models)).join("");
    return `<section class="bench-sect" data-t="bench-ours">${center}${groups}</section>`;
  }

  groupHtml(group, models) {
    const benches = this.catalogue().benches.filter((b) => b.group === group.id);
    const keys = benches.map((b) => b.key);
    const kinds = this.kinds();
    const ordered = BenchCompare.ordered(models, this.centerId, keys);
    const summary = BenchCompare.groupSummary(models, this.centerId, keys);
    const head = ordered.map((m) => {
      const tally = summary.get(m.id) || { better: 0, worse: 0 };
      const isCenter = m.id === this.centerId;
      const counts = isCenter ? "" : `<small class="bench-tally">${t("benchTally", { better: tally.better, worse: tally.worse })}</small>`;
      return `<th class="bench-model-col${isCenter ? " is-center" : ""}" data-t="bench-model-col" data-t-id="${escapeHtml(m.id)}">`
        + `<span class="bench-model-name">${escapeHtml(m.name)}</span>`
        + `<small class="bench-model-kind">${escapeHtml(t(m.kind === "cloud" ? "benchModelCloud" : "benchModelLocal"))}</small>${counts}${this.linksHtml(m)}</th>`;
    }).join("");
    const rows = benches.map((bench) => {
      const cells = ordered.map((m) => {
        const value = m.values ? m.values[bench.key] : undefined;
        const centerValue = this.centerId && m.id !== this.centerId
          ? (models.find((x) => x.id === this.centerId) || {}).values
          : undefined;
        const verdict = m.id === this.centerId ? "" : BenchCompare.verdict(centerValue ? centerValue[bench.key] : undefined, value);
        const text = BenchCompare.cellText(value, bench.unit);
        const title = value ? this.valueTitle(value) : t("benchNoData");
        return `<td class="bench-cell${verdict ? ` is-${verdict}` : ""}${m.id === this.centerId ? " is-center" : ""}" data-t="bench-cell" data-t-id="${escapeHtml(`${m.id}:${bench.key}`)}" title="${escapeHtml(title)}">${escapeHtml(text)}</td>`;
      }).join("");
      const version = bench.version ? ` <small class="bench-version">${escapeHtml(bench.version)}</small>` : "";
      return `<tr data-t="bench-row" data-t-id="${escapeHtml(bench.key)}"><th class="bench-bench-col" title="${escapeHtml(this.words(bench))}">`
        + `<a href="${escapeHtml(bench.url)}">${escapeHtml(bench.name)}</a>${version}${kinds.chipsHtml(bench)}</th>${cells}</tr>`;
    }).join("");
    return `<div class="bench-group" data-t="bench-group" data-t-id="${escapeHtml(group.id)}"><h3 title="${escapeHtml(t(group.descKey))}">${escapeHtml(t(group.labelKey))}</h3>`
      + `<div class="bench-table-scroll"><table class="bench-table"><thead><tr><th></th>${head}</tr></thead><tbody>${rows}</tbody></table></div></div>`;
  }

  linksHtml(model) {
    const links = model.links || {};
    const items = [["aa", "AA"], ["hf", "HF"], ["lmarena", "Arena"], ["livebench", "LB"], ["vals", "Vals"]]
      .filter(([key]) => links[key])
      .map(([key, label]) => `<a href="${escapeHtml(links[key])}" title="${escapeHtml(t("benchLinkTitle", { name: label }))}">${escapeHtml(label)}</a>`);
    return items.length ? `<span class="bench-links" data-t="bench-links">${items.join(" ")}</span>` : "";
  }

  valueTitle(value) {
    const parts = [];
    if (value.version) parts.push(value.version);
    if (value.snapshot) parts.push(value.snapshot);
    if (value.source) parts.push(value.source);
    if (typeof value.cost === "number") parts.push(`$${value.cost.toFixed(2)}/${t("benchPerTask")}`);
    if (value.note) parts.push(value.note);
    return parts.join(" · ");
  }

  // ---- a source's own leaderboard ---------------------------------------------------

  sourceHtml(sourceId) {
    const source = this.catalogue().sources.find((s) => s.id === sourceId);
    const reading = this.reading(sourceId);
    const benches = this.benchesOf(sourceId);
    const state = (this.data.sources || {})[sourceId] || {};
    if (!reading.rows.length) {
      const why = state.state === "error" ? t("benchSourceError", { why: state.error || "" }) : t("benchSourceEmpty");
      return `<section class="bench-sect" data-t="bench-source-view"><div class="bench-empty" data-t="bench-empty">${escapeHtml(why)}</div></section>`;
    }
    const ours = this.ourSlugs();
    const kinds = this.kinds();
    const head = benches.map((b) => `<th class="bench-bench-col" title="${escapeHtml(this.words(b))}"><a href="${escapeHtml(b.url)}">${escapeHtml(b.name)}</a>${b.version ? ` <small class="bench-version">${escapeHtml(b.version)}</small>` : ""}${kinds.chipsHtml(b)}</th>`).join("");
    const rows = reading.rows.map((row) => {
      const cells = benches.map((bench) => {
        const value = row.values ? row.values[bench.key] : undefined;
        const text = BenchCompare.cellText(value, bench.unit);
        return `<td class="bench-cell" data-t="bench-cell" title="${escapeHtml(value ? this.valueTitle(value) : t("benchNoData"))}">${escapeHtml(text)}</td>`;
      }).join("");
      return `<tr class="${ours.has(row.slug) ? "is-ours" : ""}" data-t="bench-source-row" data-t-id="${escapeHtml(row.slug)}"><th class="bench-model-col">${escapeHtml(row.name)}</th>${cells}</tr>`;
    }).join("");
    const foot = `${source ? source.name : sourceId} · ${t("benchSourceSnapshot", { date: reading.snapshot || "—" })} · <a href="${escapeHtml(source ? source.url : "#")}">${escapeHtml(source ? source.url : "")}</a>`;
    return `<section class="bench-sect" data-t="bench-source-view"><div class="bench-table-scroll"><table class="bench-table"><thead><tr><th></th>${head}</tr></thead><tbody>${rows}</tbody></table></div>`
      + `<div class="bench-foot">${foot}</div></section>`;
  }

  // ---- the two charts -----------------------------------------------------------------

  chartSources() {
    return this.readerSources().filter((s) => this.reading(s.id).rows.some((row) => Object.values(row.values || {}).some((v) => typeof v.cost === "number")));
  }

  chartKeys(source) {
    const rows = this.reading(source).rows;
    return this.benchesOf(source).filter((b) => rows.some((row) => {
      const v = row.values ? row.values[b.key] : undefined;
      return v && typeof v.cost === "number" && typeof v.value === "number";
    }));
  }

  chartsHtml() {
    const sources = this.chartSources();
    if (!sources.length) return `<section class="bench-sect" data-t="bench-charts"><h3>${escapeHtml(t("benchChartsTitle"))}</h3><div class="bench-empty" data-t="bench-empty">${escapeHtml(t("benchNoCostPoints"))}</div></section>`;
    if (!sources.some((s) => s.id === this.chartSource)) this.chartSource = sources[0].id;
    const keys = this.chartKeys(this.chartSource);
    if (keys.length && !keys.some((b) => b.key === this.chartKey)) this.chartKey = keys[0].key;
    const sourceOpts = sources.map((s) => `<option value="${escapeHtml(s.id)}"${s.id === this.chartSource ? " selected" : ""}>${escapeHtml(s.name)}</option>`).join("");
    const keyOpts = keys.map((b) => `<option value="${escapeHtml(b.key)}"${b.key === this.chartKey ? " selected" : ""}>${escapeHtml(b.name)}</option>`).join("");
    const bench = this.bench(this.chartKey);
    const unit = bench ? bench.unit : "%";
    const points = ScatterMath.points(this.reading(this.chartSource).rows, this.chartKey);
    const scatter = new BenchScatter({ points, unit });
    const ours = this.ourSlugs();
    const barPoints = points.filter((p) => ours.has(p.slug) || this.barAdded.has(p.slug));
    const bars = new BenchCostBars({ points: barPoints, unit });
    const addable = points.filter((p) => !ours.has(p.slug) && !this.barAdded.has(p.slug));
    const addOpts = addable.map((p) => `<option value="${escapeHtml(p.slug)}">${escapeHtml(p.name)}</option>`).join("");
    const reading = this.reading(this.chartSource);
    const source = this.catalogue().sources.find((s) => s.id === this.chartSource);
    const excluded = reading.rows.length - points.length;
    const foot = `${source ? source.name : this.chartSource} · ${t("benchSourceSnapshot", { date: reading.snapshot || "—" })}`
      + (excluded > 0 ? ` · ${t("benchExcluded", { n: excluded })}` : "");
    return `<section class="bench-sect" data-t="bench-charts"><h3>${escapeHtml(t("benchChartsTitle"))}</h3>`
      + `<div class="bench-chart-tools">`
      + `<label>${escapeHtml(t("benchSourceLabel"))} <select data-act="chart-source" data-t="bench-chart-source">${sourceOpts}</select></label>`
      + `<label>${escapeHtml(t("benchBenchmarkLabel"))} <select data-act="chart-key" data-t="bench-chart-key">${keyOpts}</select></label></div>`
      + `<div class="bench-chart-grid">`
      + `<div class="bench-chart-card"><h4>${escapeHtml(t("benchScatterTitle"))}</h4><p class="bench-muted">${escapeHtml(t("benchScatterLead"))}</p>`
      + `<div data-t="bench-scatter" data-act="scatter">${scatter.html(this.clicked) || `<div class="bench-empty">${escapeHtml(t("benchNoCostPoints"))}</div>`}</div>`
      + `<p class="bench-muted">${escapeHtml(t("benchKillZoneHint"))}</p></div>`
      + `<div class="bench-chart-card"><h4>${escapeHtml(t("benchBarsTitle"))}</h4><p class="bench-muted">${escapeHtml(t("benchBarsLead"))}</p>`
      + (bars.html() || `<div class="bench-empty">${escapeHtml(t("benchNoCostPoints"))}</div>`)
      + `<label class="bench-add">${escapeHtml(t("benchAddModel"))} <select data-act="bar-add" data-t="bench-bars-add"><option value="">…</option>${addOpts}</select></label></div>`
      + `</div><div class="bench-foot" data-t="bench-chart-foot">${foot}</div></section>`;
  }

  resourcesHtml() {
    const items = this.catalogue().resources.map((r) => `<li data-t="bench-resource"><a href="${escapeHtml(r.url)}">${escapeHtml(r.name)}</a> <small>${escapeHtml(r.url)}</small></li>`).join("");
    return `<section class="bench-sect" data-t="bench-resources"><h3>${escapeHtml(t("benchResourcesTitle"))}</h3>`
      + `<p class="bench-muted">${escapeHtml(t("benchResourcesLead"))}</p><ul class="bench-resources">${items}</ul></section>`;
  }

  // ---- wiring --------------------------------------------------------------------------

  bind() {
    this.doc.addEventListener("click", (event) => {
      const target = event.target;
      const menu = this.doc.getElementById("userMenu");
      if (target.closest("#userChipBtn") && menu) menu.hidden = !menu.hidden;
      else if (!target.closest("#userChip") && menu) menu.hidden = true;
      if (target.closest("#userMenuLogout")) api("/api/auth/logout", { method: "POST", body: {} }).then(() => { this.doc.defaultView.location.href = "/login"; });
      const tab = target.closest('[data-act="tab"]');
      if (tab) {
        this.tab = tab.dataset.tId;
        this.paint();
        return;
      }
      if (target.closest('[data-act="refresh"]')) {
        this.refresh();
        return;
      }
      const point = target.closest('[data-t="bench-scatter-point"]');
      if (point) {
        const slug = point.dataset.tId;
        this.clicked = this.clicked === slug ? null : slug;
        this.paint();
      }
    });
    this.doc.addEventListener("change", (event) => {
      const target = event.target;
      const act = target.dataset ? target.dataset.act : "";
      if (act === "center") {
        this.centerId = target.value;
        this.paint();
      } else if (act === "chart-source") {
        this.chartSource = target.value;
        this.clicked = null;
        this.barAdded = new Set();
        this.paint();
      } else if (act === "chart-key") {
        this.chartKey = target.value;
        this.clicked = null;
        this.paint();
      } else if (act === "bar-add" && target.value) {
        this.barAdded.add(target.value);
        this.paint();
      }
    });
  }

  async loadAccount() {
    try {
      const me = await api("/api/auth/me");
      const chip = this.doc.getElementById("userChip");
      const name = this.doc.getElementById("userChipName");
      if (chip && name && me.authenticated) {
        chip.hidden = false;
        name.textContent = `${me.user || ""}${me.role === "viewer" ? t("userViewerSuffix") : ""}`;
      }
    } catch (_) { /* the chip stays hidden */ }
  }
}

// Entry point only; all page state belongs to BenchmarksPage, so a second page/test has its own.
document.addEventListener("DOMContentLoaded", async () => {
  await initLanguage(); applyTheme(); applyLanguage(); setupLangSelect(); fillVersionChipFromHealth();
  const page = new BenchmarksPage(document); page.bind(); onLangChange(() => page.paint());
  new HeaderMachines({ get: api, words: t }).bind();
  new HeaderFit().start();
  markPageState("ready");
  await page.load();
  await page.loadAccount();
});
