// #659. The controller has already merged overlapping spans and divided the model and KV.
// A wagon is a handle, not another term in the sum of weights.
import { AliasRoles } from "./alias-roles.js";
import { RamForecast } from "./ram-forecast.js";
import { RackFace } from "./rack-face.js";
import { RackGauge } from "./rack-gauge.js";
import { PartPlace, PartRows } from "./part-places.js";
import { t, errorWords } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class TrainView {
  constructor({ answer, forecast = false, inspection, node, aliases = [], inputs = {} }) {
    this.train = answer.train;
    this.bound = answer.needVsBound;
    const { layout, memory } = this.train;
    Object.assign(this, { forecast, layout, memory, inspection, node, inputs, aliases });
    this.rows = PartRows.train(answer, inspection.facts?.parts, aliases);
    this.gpus = (node?.gpus || []).filter((gpu) => gpu.available !== false);
  }

  static size(bytes) {
    return RackGauge.size(bytes);
  }

  static gpu(n) { return `GPU ${n}`; }

  static target(row) {
    const at = row.part.now;
    if (!at) return "";
    if (at.place === "card") return String(at.card);
    return at.place === "ram" ? "ram" : `shelf:${row.shelves[0] || "cache"}`;
  }

  static place(id) {
    const at = PartPlace.ofLane(id);
    if (!at) return t("partWhereUnknown");
    if (at.place === "disk") return at.shelf === "work" ? PartPlace.shelf("work") : t("trainCache");
    return PartPlace.words(at.place, at.card);
  }

  static tint(index) { return `train-tone-${index % 6}`; }

  /** Companions may refer to the same physical file. Mask matches already belong to modelBytes. */
  files() {
    const seen = new Set();
    return this.rows.filter((row) => {
      if (!row.part.whole && !["model", "file", "projector", "draft"].includes(row.kind)) return false;
      if (!row.path) return true;
      if (seen.has(row.path)) return false;
      seen.add(row.path);
      return true;
    });
  }

  /** Allocate only whole, known contributions within a measured subtotal. Remainders stay grouped:
   *  the browser does not know the byte spans of partial layers or intersections. */
  pieces(id) {
    if (id === "ram" && this.ram.conflict) return [];
    const mem = this.memory;
    const lane = mem.cards.find((one) => String(one.card) === id);
    const list = [];
    const add = (row, bytes) => {
      if (Number.isFinite(bytes) && bytes > 0) list.push({ text: row?.words || t("trainOther"), bytes, index: row ? this.rows.indexOf(row) : 5 });
    };
    const model = this.rows[0];
    const here = this.rows.filter((row) => row !== model && TrainView.target(row) === id);
    if (id.startsWith("shelf:")) {
      // Older controllers only gave raw matches. Never sum those for overlapping masks.
      const masks = here.filter((one) => one.kind === "part");
      for (const row of here) {
        if (row.kind === "part" && mem.diskParts) add(row, mem.diskParts[row.key]);
        else if (row.kind !== "part" || masks.length === 1) add(row, row.bytes);
      }
      return list;
    }
    if (!lane && id !== "ram") return list;
    if (lane) {
      const inside = mem.inWeights;
      const row = inside?.card === lane.card && here.find((one) => one.key === inside.aliasId && one.kind === "part");
      const bytes = row && inside.bytes > 0 && inside.bytes <= lane.weightsBytes && inside.bytes <= row.bytes ? inside.bytes : 0;
      add(model, bytes ? lane.weightsBytes - bytes : lane.weightsBytes);
      if (bytes) add(row, bytes);
    }
    const cache = lane ? lane.cacheBytes : mem.ramCacheBytes;
    if (cache > 0) list.push({ text: "KV", bytes: cache, index: 1 });
    let left = lane ? lane.partsBytes : mem.ramWeightsBytes ?? mem.ramLowerBytes;
    const take = (row, bytes) => {
      if (left != null && bytes != null && bytes <= left) { add(row, bytes); left -= bytes; }
    };
    const files = this.files();
    for (const row of here.filter((one) => files.includes(one))) take(row, row.bytes);
    if (!lane && !this.layout.cards.length) take(model, mem.weightsBytes);
    if (!lane && mem.ramDenseBytes != null) take(model, mem.ramDenseBytes);
    const masks = here.filter((row) => row.kind === "part" && row.key !== mem.inWeights?.aliasId);
    const total = PartRows.total(masks);
    if (total != null && total <= left) for (const row of masks) take(row, row.bytes);
    else if (!lane && mem.residentExpertsBytes != null) take(masks.length === 1 ? masks[0] : null, mem.residentExpertsBytes);
    add(null, left);
    return list;
  }

  capacity(id) {
    const gpu = this.gpus.find((one) => String(one.index) === id);
    if (gpu) return gpu.memoryTotalMiB * 2 ** 20;
    if (id === "ram") return this.node.cpu?.ram?.totalGb * 2 ** 30;
    const cache = this.node.modelCache;
    return (id === "shelf:work" ? cache?.work : cache)?.disk?.totalBytes;
  }

  warning(id) {
    const lane = this.memory.cards.find(one => String(one.card) === id);
    if (id === "ram" && this.inspection.holds && !this.forecast) return "";
    const replacing = lane && this.inspection.holds;
    if (replacing && (!this.forecast || lane.totalBytes === 0 && lane.releaseMiB == null)) return "";
    if (replacing && !Number.isFinite(lane.releaseMiB)) return t("trainNoRelease");
    const short = lane ? lane.shortGiB : id === "ram" ? this.train.ramShortGiB : null;
    const gap = short > 0 ? t("trainShort", { size: TrainView.size(short * 2 ** 30) }) : "";
    if (!lane) return gap;
    const release = replacing && lane.releaseMiB > 0 ? t("trainRelease", { size: TrainView.size(lane.releaseMiB * 2 ** 20) }) : "";
    const missing = !Number.isFinite(lane.freeMiB) ? t("trainNoFree") : lane.totalBytes == null ? t("trainNoTotal") : "";
    return [gap, release, missing].filter(Boolean).join(" · ");
  }

  remaining(id) {
    const lane = this.memory.cards.find(one => String(one.card) === id);
    if (lane && Number.isFinite(lane.freeMiB) && Number.isFinite(lane.totalBytes)) {
      if (this.inspection.holds && (!this.forecast || !Number.isFinite(lane.releaseMiB))) return t("rackNoPlan");
      const release = this.inspection.holds ? lane.releaseMiB : 0;
      return TrainView.size((lane.freeMiB + release) * 2 ** 20 - lane.totalBytes);
    }
    if (id === "ram" && (!this.inspection.holds || this.forecast)) {
      const margin = this.ram.margin;
      if (margin != null) return RamForecast.size(margin * 2 ** 20);
    }
    return t("rackNoPlan");
  }

  get ram() { return new RamForecast(this.memory, this.bound); }

  strip(id, message = "", live = null, previous = "") {
    const list = this.pieces(id);
    const capacity = this.capacity(id);
    const advice = message || this.warning(id);
    const ram = id === "ram" ? this.ram.words() : "";
    if (!list.length && !advice && !ram) return "";
    const label = (item) => `${item.text} · ${TrainView.size(item.bytes)}`;
    // A plan describes contributions, not measured occupancy. Keep the live bar until this lane changes.
    const forecast = ram || list.map(label).join(" · ");
    const caption = forecast ? `<div class="train-caption"${ram ? ` title="${esc(this.ram.words(true))}"` : ""}>${esc(previous || t("trainForecast"))} · ${esc(forecast)}</div>` : "";
    if (live && (this.train === live.train || JSON.stringify(list) === JSON.stringify(live.pieces(id)))) return caption;
    const segments = capacity > 0 ? list.map((item) => {
      const width = item.bytes / capacity * 100;
      return `<span class="${TrainView.tint(item.index)}" data-train-segment="${item.index}" style="width:${width}%" title="${esc(label(item))}"></span>`;
    }).join("") : "";
    return `<div class="train-length">${segments}${caption}</div><span hidden>${esc(advice)}</span>`;
  }

  /** The controller resolves the current engine ID. Older plans only have the local catalog. */
  takesValue(row, at) {
    if (row.part.missingCommand) return false;
    const verdict = row.part.verdict(at);
    if (verdict?.takesValue !== undefined) return verdict.takesValue;
    const alias = this.aliases.find((one) => one.id === row.part.aliasId);
    const words = alias?.commands?.[this.train.engineId]?.places?.[at.place];
    return words ? words.some((word) => word.includes("{v}")) : !!row.part.unit;
  }

  cardLabel(index) {
    const name = this.gpus.find(gpu => gpu.index === index)?.name?.replace(/^NVIDIA (GeForce )?/, "");
    return [TrainView.gpu(index), name].filter(Boolean).join(" · ");
  }

  /** One press of «−» or «+» away from the number of a part: the number it leads to, and the bound of the alias where it leads nowhere (null:
   *  there is a way). Counted from what the person has already, typed or saved. NaN: there is no number yet. */
  stepped(row, delta) {
    const { min, max } = this.aliases.find((one) => one.id === row.part.aliasId)?.template || {};
    const number = Number(this.inputs[row.key] || AliasRoles.valueWord(this.train.values?.[row.key]) || NaN);
    const next = Math.min(Math.max(Number((number + delta).toFixed(9)), min ?? -Infinity), max ?? Infinity);
    return { next, bound: (next - number) * delta <= 0 ? (delta < 0 ? min : max) : null };
  }

  amountInput(row, example) {
    const id = esc(row.key);
    const value = esc(this.inputs[row.key] ?? "");
    const input = `<input data-machine-own data-train-value="${id}" type="number" value="${value}" aria-label="${esc(t("trainValue"))}" placeholder="${esc(String(example ?? t("trainValue")))}">`;
    // The controller names a unit by its own word, the page by the reader's: a step asks only whether there is one.
    if (!row.part.unit) return input;
    const step = (delta, key, icon, end) => {
      const { bound } = this.stepped(row, delta);
      const why = bound === null ? "" : t(end, { n: t("trainGib", { n: bound }) });
      return `<button type="button" data-machine-own data-train-adjust="${id}/${delta}" value="${delta}" aria-label="${esc([t(key), why].filter(Boolean).join(" · "))}"`
        + `${why ? ` title="${esc(why)}" aria-disabled="true"` : ""}>${RackFace.icon(icon)}</button>`;
    };
    return `<span class="train-step">${step(-1, "rackStepDown", "minus", "rackStepMin")}${input}${esc(t("trainGib", {n:""}).trim())}${step(1, "rackStepUp", "plus", "rackStepMax")}</span>`;
  }

  wagon(row, i, forecast) {
    const here = TrainView.target(row);
    const where = row.kind === "model" && this.layout.cards.length ? this.layout.cards.map(TrainView.gpu).join(" + ") : TrainView.place(here);
    const changed = forecast && this.train.changes?.some((change) => change.aliasId ? change.aliasId === row.key : change.kind === row.kind);
    const grip = row.movable ? `role="button" tabindex="0" data-machine-part="${esc(this.inspection.id)}" data-machine-part-kind="train:${esc(row.key)}"` : "";
    const refusal = row.part?.missingCommand ? `<div>${esc(row.part.stillWords())}</div>` : "";
    const asks = row.kind === "part" && (row.part.unit || row.part.places?.some((lane) => this.takesValue(row, lane)));
    const saved = this.train.values?.[row.key];
    const example = saved && typeof saved === "object" ? saved.value : saved;
    const input = asks ? this.amountInput(row, example) : "";
    const expert = row.part.role === AliasRoles.EXPERTS_IN_RAM_GIB;
    const label = expert || row.words === t("pmExpertsInRamGib") ? t("rackExperts") : row.words;
    const budget = row.kind === "part" && here === "ram" && this.memory.residentExpertsBytes != null
      && this.rows.filter(one => one.kind === "part" && TrainView.target(one) === "ram").length === 1
      ? ` · ${esc(t("rackBudget"))} ${esc(TrainView.size(this.memory.residentExpertsBytes))}` : "";
    const stayed = forecast && ["projector", "draft"].includes(row.kind) && here === "ram" && this.train.changes.some((change) => change.kind === "model");
    const cards = this.layout.cards.map(index => this.cardLabel(index)).join(" + ") || where;
    const place = row.kind === "model"
      ? `<button type="button" data-machine-own data-train-cards aria-expanded="false" title="${esc(cards)}">${esc(cards)} ${RackFace.icon("down")}</button>`
      : `<b>${esc(stayed ? t("trainStayed") : where)}</b>`;
    const summary = expert && here === "ram" ? t("rackBudget") : TrainView.size(row.bytes);
    return `<div class="train-wagon ${TrainView.tint(i)}${changed ? " is-changing" : ""}" title="${esc(row.words)}${budget}" data-wagon="${esc(row.key)}" ${grip}>`
      + `<strong>${RackFace.icon("part")} ${esc(label)}</strong><div>${esc(summary)} ${row.kind === "model" ? "" : place}</div>`
      + (row.kind === "model" ? place : input) + refusal + `</div>`;
  }

  button(action, text, value = "", active = false, reason = "") {
    const blocked = action === "second" && reason;
    return `<button type="button" data-machine-own data-train-action="${action}" value="${esc(String(value))}" aria-pressed="${active}" title="${esc(reason)}"${blocked ? " disabled" : ""}>${esc(text)}</button>`
      + (blocked ? ` <span class="train-refusal">${esc(reason)}</span>` : "");
  }

  options(second) {
    const { partners, modes, adjustable } = this.layout;
    return partners?.find((partner) => partner.card === second) || { modes, adjustable };
  }

  static panel(editor, view) {
    if (editor.unsupported) return `<span>${esc(t(editor.local ? "machineSizeUnknown" : "trainNoParts"))}</span>`;
    if (!view && editor.pending) return `<span>${esc(t("loading"))}</span>`;
    if (!view) return editor.local && editor.initial ? TrainView.pickCard(editor.node) : `<span role="alert">${esc(editor.failure)}</span>`;
    const forecast = !!(editor.draft || editor.hover);
    const wagons = view.rows.map((row, i) => view.wagon(row, i, forecast)).join(`<i class="train-link" aria-hidden="true"></i>`);
    const sum = TrainView.size(view.files().reduce((sum, row) => row.bytes == null ? NaN : sum + row.bytes, 0));
    const status = forecast || editor.local ? t("trainForecast") : t("trainCurrent");
    const title = editor.inspection.title || editor.inspection.name;
    const full = `${title} · ${t("trainTotal")} ${sum} · ${status}`;
    return `<div class="train-head" data-train-head tabindex="0" title="${esc(full)}"><b>${RackFace.icon("train")} ${esc(t("rackTrain"))}</b>`
      + `<strong>${esc(RackFace.name(editor.inspection.cell, title))}</strong></div><div class="train-wagons">${wagons}</div>`
      + `<div class="train-controls"${editor.cardsOpen ? "" : " hidden"}><button type="button" data-train-close>${esc(t("rackDismiss"))}</button>${view.controls()}</div>`;
  }

  static pickCard(node) {
    const buttons = (node.gpus || []).filter(gpu => gpu.available !== false).map(({ index }) =>
      `<button type="button" data-machine-own data-train-action="main" value="${esc(String(index))}">${esc(TrainView.gpu(index))}</button>`);
    return `<div class="train-head"><b>${esc(t("rackTrain"))}</b><strong>${buttons.length ? esc(t("trainExplicit")) : ""}</strong></div>`
      + `<div class="train-wagons"><div class="train-wagon" data-wagon="model"><strong>${esc(t("model"))}</strong>`
      + `<div>${buttons.join(" ")}</div></div></div>`;
  }

  /** What a start on this plan runs, in one string: between two plans with the same one a restart changes nothing. The controller writes the
   *  command; of an engine it writes none for, the values and where the parts lie say it. */
  static launch({ train, parts }) {
    const { engineId, argv, values } = train;
    const { trainLayout, ...config } = train.config;
    const words = Object.entries(values || {}).map(([id, value]) => [id, AliasRoles.valueWord(value)]);
    return JSON.stringify([engineId, Object.entries(config).sort(), argv || [trainLayout, words.sort(), (parts || []).map((part) => part.now)]]);
  }

  controls() {
    const { cards, primary, modes, mode, adjustable, shares } = this.layout;
    const pair = cards.length === 2;
    const buttons = this.gpus.map(({ index }) => this.button("main", TrainView.gpu(index), index, index === primary));
    buttons.push(this.button("ram", t("partPlaceRam"), "", !cards.length));
    const others = this.gpus.filter(({ index }) => index !== primary);
    const next = primary == null ? [] : others.map(({ index }) => {
      const choice = this.options(index);
      return choice.reason || choice.modes?.length ? this.button("second", TrainView.gpu(index), index, index === cards[1], choice.reason ? errorWords({ error: choice.reason, ...choice }) : "") : "";
    }).filter(Boolean);
    if (pair) next.push(this.button("single", t("trainSingle")));
    let html = `<div>${esc(t("trainMain"))} ${buttons.join("")}</div>`;
    if (next.length) html += `<div>${esc(t("trainSecond"))} ${next.join("")}</div>`;
    if (!pair) return html;
    const names = { auto: t("trainAuto"), layer: t("trainLayer"), row: t("trainRow"), tensor: t("trainTensor") };
    const supported = modes.map((kind) => this.button("mode", names[kind] || kind, kind, kind === mode || kind === "auto", kind));
    html += `<div>${esc(t("trainMode"))} ${supported.join("")}</div>`;
    if (adjustable) {
      const fraction = shares ? shares[0] / (shares[0] + shares[1]) : this.memory.share;
      const value = fraction == null ? 50 : Math.round(fraction * 100);
      html += `<div><label>${esc(t("trainShare"))} <input data-machine-own data-train-ratio type="range" min="1" max="99" value="${value}"><output>${shares ? esc(shares.join(" ∶ ")) : esc(t("trainAuto"))}</output></label>`
        + `${this.button("auto", t("trainAuto"), "", !shares)}</div>`;
    }
    return html;
  }

  modelChange(action, input) {
    const { cards, primary, mode, shares } = this.layout;
    const n = Number(input);
    const change = { kind: "model" };
    if (action === "ram") return { ...change, place: "ram" };
    if (action === "single") return { ...change, cards: [primary] };
    const reverse = action === "main" && cards.length === 2 && n === cards[1];
    if (action === "main" && !reverse) return { ...change, cards: [n] };
    change.cards = reverse ? [n, primary] : action === "second" ? [primary, n] : cards;
    const choice = this.options(change.cards[1]);
    if (choice.reason) throw Object.assign(new Error(choice.reason), { data: choice });
    if (choice.modes?.[0] !== "auto") {
      change.mode = action === "mode" ? input : choice.modes.includes(mode) ? mode : choice.modes[0];
      if (action === "share") change.shares = [n, 100 - n];
      else if (choice.adjustable && action !== "auto" && shares) change.shares = reverse ? [...shares].reverse() : shares;
    }
    return change;
  }
}
