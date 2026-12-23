// #659. One fixed launch or saved cell owns one proposal. A hover never writes a config. Only the latest
// complete proposal from the controller can replace it, including values and engine ID.
import { OwnLine } from "./own-line.js";
import { RackFace } from "./rack-face.js";
import { MachineDrawer } from "./machine-drawer.js";
import { AliasRoles } from "./alias-roles.js";
import { TrainCarry } from "./part-places.js";
import { RackGauge, RackPosition } from "./rack-gauge.js";
import { DraftTrain, PlacePreview } from "./place-preview.js";
import { SavedRun } from "./saved-run.js";
import { TrainCommit } from "./train-commit.js";
import { TrainSteps } from "./train-steps.js";
import { TrainView } from "./train-view.js";
import { errorWords, t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class MachineTrain {
  constructor({ write, saved = () => {}, config }) {
    Object.assign(this, { write, saved, config });
    this.gauge = new RackGauge(() => {
      this.key = "";
      this.panel = null;
      this.place.mount(null);
      this.reset();
    });
    this.place = new PlacePreview(write, () => this.draw());
    this.steps = new TrainSteps(this);
    this.serial = 0;
    this.key = "";
    this.reset();
  }

  reset() {
    this.interrupt();
    this.selected = "";
    this.cardsOpen = false;
    this.press?.abort();
    this.tap = null;
    this.pickAgain = false;
    this.revision = 0;
    this.position = null;
    this.changed = false;
    this.current = this.draft = this.hover = null;
    this.laneId = this.failure = "";
    // `asked`: a finished gesture whose plan is not taken yet. `own`: the board has not read my save back yet.
    this.pending = this.dropped = this.saving = this.asked = this.own = false;
    this.inputs = {};
    // `mine`: the change made here, while it waits to be laid over a record another hand saved (TrainCommit.again).
    this.mine = this.address = this.proposal = this.hoverRequest = null;
    this.report = "";
    this.unsupported = this.stale = false;
    this.release?.();
    this.release = null;
  }

  remember(root) {
    const rack = root.querySelector?.(".machine-map");
    if (rack && this.panel && rack.contains(this.panel)) this.position = new RackPosition(rack);
  }

  /** The record the board holds of the assembly shown, drawn or not: the page waits with its drawing while a text field has the keyboard (topology-render.js), and
   *  what is weighed and saved here waits for no drawing (#750). One the board has no more is as it was drawn: the controller answers for it. */
  static held(node, { id, server }) {
    return node?.servers?.find((one) => String(one.cellId) === id) || server;
  }

  mountBuild(builder, doc) {
    const shown = builder.drawn.inspection;
    const admin = builder.admin();
    const node = builder.trainNode();
    const inspection = admin && shown && shown.id === builder.inspected ? { ...shown, server: MachineTrain.held(node, shown) } : null;
    const launch = admin && node && builder.trainLaunch();
    const local = launch && launch.host === node.id ? new DraftTrain(builder, launch) : null;
    const target = inspection && node ? PlacePreview.of(builder, inspection) : null;
    return this.mount(doc, inspection || local, node, inspection || local ? builder.aliasesRead().data?.aliases : [], target, builder.drawn.estimate);
  }

  mount(root, inspection, node, aliases = [], target = null, estimate = null) {
    const panel = root?.querySelector?.("[data-machine-train]");
    const map = root?.querySelector?.("[data-machine-map]");
    this.gauge.mount(map, !!inspection || !!target);
    this.estimate = estimate;
    if (map) {
      map.onkeydown = e => {
        if (e.key === "Escape" && this.selected) { this.selected = ""; this.draw(); }
      };
      map.onclick = event => {
        if (event.target.closest("[data-machine-chart]")) return;
        const lane = event.target.closest(".ui-lane");
        if (!this.selected || !lane) return this.gauge.click(event);
        event.stopPropagation();
        const carry = this.carry(this.inspection.id, this.selected);
        this.selected = "";
        if (carry) {
          carry.hover(MachineTrain.laneId(lane));
          carry.drop();
        }
      };
    }
    const server = inspection?.server;
    const local = inspection instanceof DraftTrain ? inspection : null;
    const key = panel && local ? local.key : panel && server?.slotConfig && node ? JSON.stringify([node.id, inspection.id, server.engineId, server.ownLine, server.slotConfig, server.slotValues, server.cacheModels]) : "";
    const run = key && !local ? SavedRun.of(node.id, inspection.id) : null;
    run?.see(server);
    Object.assign(this, { root, panel, inspection, node, aliases, run });
    if (panel) {
      // The keyboard stands here when its button is gone: the head would open its hint.
      Object.assign(panel, { tabIndex: -1, role: "group", ariaLabel: t("rackTrain") });
      panel.onkeydown = event => {
        if (event.key === "Escape" && event.target.matches("[data-train-head]")) {
          event.target.blur();
          return;
        }
        if (event.key === "Escape" && this.cardsOpen) {
          event.preventDefault();
          this.cards(false);
        } else map?.onkeydown(event);
        if (event.key === " ") this.steps.press(event.target);
      };
      panel.onkeyup = event => { if (event.key === " ") this.steps.release(event.target); };
      panel.onfocusout = event => {
        const to = event.relatedTarget;
        if (to && to !== panel && !to.closest(".train-controls,[data-train-cards]") && this.cardsOpen) this.cards(false, false);
      };
      panel.onpointerdown = event => {
        this.steps.press(event.pointerType === "touch" || event.button ? null : event.target);
        this.rememberPress(event);
      };
      panel.onpointerup = event => this.steps.release(event.target);
      panel.onclick = (event) => {
        if (event.target.closest("[data-train-builds]")) {
          event.stopPropagation();
          const tab = panel.ownerDocument.querySelector("#machine-edge-builds");
          if (tab) {
            MachineDrawer.show(tab, "pinned");
            tab.querySelector(".edge-label").focus({preventScroll:true});
          }
          return;
        }
        if (event.target.closest("[data-train-cards]")) return this.cards(!this.cardsOpen);
        if (event.target.closest("[data-train-close]")) return this.cards(false);
        const adjust = event.target.closest(TrainSteps.BUTTON);
        if (adjust) return this.steps.make(adjust);
        const button = event.target.closest("[data-train-action]");
        const wagon = this.wagonOf(event.target);
        if (!button && !wagon) return;
        if (event.pointerType === "touch" || (wagon && event.pointerType)) {
          const tap = this.tap;
          this.tap = null;
          if (!tap || tap.pointerId !== event.pointerId || !tap.matches(button || wagon)) return;
        }
        if (button) return this.act(button.dataset.trainAction, button.value);
        this.chooseWagon(wagon);
      };
      panel.oninput = ({ target }) => {
        if (target.dataset.trainValue) {
          this.edit(target.dataset.trainValue, target.value);
        }
        if (target.hasAttribute("data-train-ratio")) target.nextElementSibling.textContent = `${target.value} ∶ ${100 - target.value}`;
      };
      panel.onchange = ({ target }) => {
        if (target.dataset.trainValue) return this.recheck(target.dataset.trainValue);
        if (target.hasAttribute("data-train-ratio")) return this.act("share", target.value);
      };
    }
    const report = (key || target) && JSON.stringify([inspection?.holds, server?.pid, server?.pids, server?.gpuMem, node.online, node.enginePackages, node.cpu?.ram?.totalGb, node.cpu?.ram?.usedGb, node.cpu?.ram?.availableGb,
      (node.gpus || []).map((gpu) => [gpu.index, gpu.uuid, gpu.available, gpu.name, gpu.computeCapability, gpu.memoryFreeMiB, gpu.memoryUsedMiB, gpu.memoryTotalMiB])]);
    this.place.mount(target, node?.id, report);
    // What I saved or applied stands on the screen already. Only its basis is new, and it is weighed behind it.
    const own = this.own && key && key !== this.key && this.address?.hostId === node.id && this.address.cellId === (local ? undefined : inspection.id);
    if (own) {
      Object.assign(this, { key, local, own: false, report: null });
      this.initial = local ? this.request(this.current, local.stops) : this.question(server);
    }
    if (key === this.key && this.local?.lock === local?.lock) {
      // A start begins with no new plan: what it runs is the plan of what is saved, known already.
      if (this.current) this.keep(this.current);
      this.draw();
      if (this.position && panel) this.position.restore(panel.parentElement);
      this.position = null;
      this.latest = report;
      if (!own && local?.planned && this.current && !this.refreshing && !this.stale && local.builder.plan.forecast !== this.current.train) {
        local.measured(this.current.train);
      }
      return this.refresh(!!local);
    }
    // A change not applied here outlives a record another hand saved (TrainCommit.again), and the next one, saved before the change is laid over the first.
    const { current, proposal, inputs, asked } = this;
    const mine = !local && this.address?.hostId === node?.id && this.address?.cellId === inspection?.id ? this.mine || { current, proposal, inputs, asked } : null;
    this.key = key;
    this.reset();
    this.local = local;
    this.initial = null;
    this.report = this.latest = report;
    if (!key) return this.draw();
    if (local) return this.local.open(this);
    this.address = { hostId: node.id, cellId: inspection.id, train: true };
    this.initial = this.question(server);
    return mine ? new TrainCommit(this).again(mine) : this.preview();
  }

  /** What the board's record says is saved, as the controller is asked about it. */
  question({ slotConfig, slotValues, engineId }) {
    const config = { ...slotConfig };
    delete config[AliasRoles.KEY];
    return { ...this.address, config, ...(slotValues ? { values: slotValues } : {}), ...(engineId ? { engineId } : {}) };
  }

  /** The plan of what is saved. The page learns from it what a process runs (SavedRun). */
  keep(answer) {
    this.current = answer;
    this.run?.note("train", TrainView.launch(answer));
  }

  validate(answer) {
    const train = answer?.train;
    if (!train?.layout || !train.memory) throw answer?.error ? answer : new Error(t("trainUnconfirmed"));
    this.local?.validate(train, this.initial);
  }

  cards(open, focus = true) {
    this.cardsOpen = open;
    this.selected = "";
    this.draw();
    const trigger = this.panel.querySelector("[data-train-cards]");
    const menu = this.panel.querySelector(".train-controls");
    if (!menu || !trigger) return;
    trigger.setAttribute("aria-expanded", String(open));
    menu.hidden = !open;
    if (focus) (open ? menu.querySelector('[aria-pressed="true"]') || menu.firstElementChild : trigger).focus({preventScroll:true});
  }

  wagonOf(target) {
    return target && !target.closest("input,button,.train-step") ? target.closest("[data-machine-part]") : null;
  }

  chooseWagon(wagon) {
    if (!this.carry(this.inspection.id, wagon.dataset.wagon)) return;
    this.pickAgain = false;
    this.selected = this.selected === wagon.dataset.wagon ? "" : wagon.dataset.wagon;
    this.draw();
  }

  // The controller may change placement permissions without changing the wagon's markup.
  wagonPlan() {
    const answer = this.draft || this.current;
    return JSON.stringify([answer?.train, answer?.parts, this.saving, this.stale, this.node?.online,
      this.node?.gpus?.map(gpu => [gpu.index, gpu.available])]);
  }

  // A redraw can lose a mouse click but Chrome retargets a tap to the new button.
  // Validate the release at the finger and the subsequent click against the original choice.
  rememberPress(event) {
    if (event.button || !event.isPrimary) return;
    const touch = event.pointerType === "touch";
    const button = event.target.closest(touch ? "[data-train-action]" : ".train-commit button");
    this.tap = null;
    const wagon = this.wagonOf(event.target);
    if (!wagon && (!button?.dataset.trainAction || (!touch && button.dataset.trainAction === "retry"))) return;
    this.press?.abort();
    const press = this.press = new AbortController();
    const options = { capture: true, signal: press.signal };
    const doc = (wagon || button).ownerDocument;
    const { pointerId } = event;
    const { address, revision } = this;
    doc.addEventListener("pointercancel", cancel => {
      if (cancel.pointerId !== pointerId) return;
      press.abort();
      if (wagon) this.draw();
    }, options);
    if (wagon) {
      const plan = this.wagonPlan();
      const matches = target => target === wagon && this.address === address && this.wagonPlan() === plan;
      // A catalog may add another file wagon. Paint it after the native click, or on cancellation.
      this.holdWagon = () => wagon.isConnected && matches(wagon);
      press.signal.addEventListener("abort", () => { this.holdWagon = null; }, { once: true });
      doc.addEventListener("pointerup", up => {
        if (up.pointerId !== pointerId) return;
        press.abort();
        const target = doc.elementFromPoint(up.clientX, up.clientY)?.closest("[data-machine-part]");
        if (matches(target)) {
          this.tap = { pointerId, matches };
          return;
        }
        if (target?.dataset.wagon === wagon.dataset.wagon && this.wagonPlan() !== plan) this.pickAgain = true;
        this.draw();
      }, options);
      return;
    }
    const action = button.dataset.trainAction;
    const value = button.value;
    const matches = target => target?.dataset.trainAction === action && target.value === value
      && this.address === address && (action === "cancel" || this.revision === revision) && this.panel?.contains(target);
    doc.addEventListener("pointerup", up => {
      if (up.pointerId !== pointerId) return;
      press.abort();
      const target = doc.elementFromPoint(up.clientX, up.clientY)?.closest("[data-train-action]");
      if (!matches(target)) return;
      if (touch) this.tap = { pointerId, matches };
      else if (!button.isConnected) this.act(action, value);
    }, options);
  }

  interrupt() {
    this.serial++;
    if (this.refreshing) this.report = null;
    this.refreshing = this.applyAfter = false;
  }

  // Coalesce ticks while a gesture is outstanding. A refresh must never replace an edit or save.
  async refresh(retry = false) {
    if (!this.address || this.refreshing || this.pending || this.saving || this.hover) return;
    if (this.report === this.latest && !(retry && this.stale)) return;
    this.report = this.latest;
    const stamp = ++this.serial;
    this.refreshing = true;
    if (this.local) {
      this.local.measured(this.current?.train || null, true);
      this.draw();
    }
    try {
      // Replay the gesture as well as its input so changes and changedBytes survive the refresh.
      const response = await this.write("/api/cell-ram-plan", this.draft ? this.proposal : this.initial, this.local ? AbortSignal.timeout(15000) : undefined);
      if (stamp !== this.serial) return;
      this.validate(response);
      if (this.draft) {
        if (JSON.stringify([this.draft.train, this.draft.needVsBound]) !== JSON.stringify([response.train, response.needVsBound])) {
          this.revision++;
          this.changed = true;
          this.applyAfter = false;
        }
        this.draft = response;
      } else {
        this.keep(response);
        this.local?.measured(response.train, this.report !== this.latest);
      }
      if (this.stale) this.failure = "";
      this.stale = false;
    } catch (error) {
      if (stamp === this.serial) { this.failure = error; this.stale = true; this.applyAfter = false; }
    } finally {
      if (stamp === this.serial) {
        this.refreshing = false;
        this.draw();
        if (this.report !== this.latest) await this.refresh();
        else if (this.applyAfter) {
          this.applyAfter = false;
          await this.save();
        }
      }
    }
  }

  // Compare every visible edit with the actual proposal, even when a different gesture
  // produced it. A legacy scalar and a placed value both carry a command word.
  get dirty() {
    const values = (this.draft || this.current)?.train.values;
    return new Set(Object.keys(this.inputs).filter((id) => this.inputs[id] !== AliasRoles.valueWord(values?.[id])));
  }

  edit(id, value) {
    this.applyAfter = false;
    this.inputs[id] = value;
    // Do not detach the active input on a keystroke. A real change event commits the word.
    new TrainCommit(this).typed();
    if (!this.dirty.size && !this.pending && !this.failure) this.draw();
  }

  /** The lane a number typed for this part is checked in: where the part lies, if that lane takes a number. Null: it wants a lane first. */
  checkedIn(id) {
    const view = this.view(this.draft || this.current);
    const row = view?.rows.find((one) => one.key === id);
    const at = row?.part.now;
    return at && view.takesValue(row, at) ? at : null;
  }

  recheck(id) {
    if (this.saving || (!this.dirty.has(id) && !this.failure && !this.pending)) return;
    const at = this.checkedIn(id);
    if (!at) return;
    const { place, card } = at;
    return this.preview({ kind: "part", aliasId: id, place, ...(card == null ? {} : { card }), value: this.inputs[id] });
  }

  get failure() { return typeof this.problem === "string" ? this.problem : this.problem ? errorWords(this.problem) : ""; }
  set failure(reason) { this.problem = reason; }

  view(answer = this.hover || this.draft || this.current) {
    return answer && new TrainView({ answer, forecast: answer !== this.current, inspection: this.inspection || {}, node: this.node, aliases: this.aliases, inputs: this.inputs });
  }

  carry(cellId, key) {
    if (this.saving || (this.local && !this.local.active) || cellId !== this.inspection?.id) return null;
    const row = this.view(this.draft || this.current)?.rows.find((one) => one.key === key);
    return row?.movable ? new TrainCarry(this, row) : null;
  }

  request(answer, evict = this.initial?.evict) {
    if (!answer && this.local) return this.initial;
    const { config, values, engineId } = answer.train;
    return { ...this.address, config, ...(values ? { values } : {}), engineId, ...(evict ? { evict } : {}) };
  }

  clearHover() {
    this.interrupt();
    this.hover = null;
    this.laneId = this.failure = "";
    this.dropped = this.pending = false;
    this.draw();
    this.refresh(true);
  }

  reject(reason, target = "") {
    this.interrupt();
    this.pending = false;
    this.hover = null;
    this.laneId = target;
    this.failure = reason;
    this.draw();
  }

  async preview(placement, target = "", over = placement && this.request(this.draft || this.current)) {
    if (this.local && !this.local.active) return;
    this.interrupt();
    const stamp = this.serial;
    const body = placement ? { ...over, placement } : this.initial;
    if (placement && body.evict && !this.local.keepsStops(placement, this.draft || this.current)) delete body.evict;
    this.hover = null;
    this.failure = "";
    this.laneId = target;
    this.pending = true;
    this.dropped = !target;
    this.asked = !!placement && (this.asked || !target);
    this.draw();
    try {
      const answer = await this.write("/api/cell-ram-plan", body, this.local ? AbortSignal.timeout(15000) : undefined);
      if (this.serial !== stamp) return;
      // Saved cells get a positive signal from the controller. A broken reply or a refused edit is still an error.
      if (!this.local && !placement && !this.current && !this.draft && OwnLine.of(this.inspection.server)
          && body.engineId && answer?.trainUnsupported === body.engineId && !answer.error && !answer.train) return this.withoutParts();
      if (this.local?.unsupported(this, body, answer)) return this.withoutParts();
      this.validate(answer);
      this.stale = false;
      this.pending = false;
      if (!placement) {
        this.keep(answer);
        this.local?.measured(answer.train, this.report !== this.latest);
      } else if (this.dropped) this.adopt(answer, body);
      else { this.hover = answer; this.hoverRequest = body; }
      this.draw();
      await this.refresh();
    } catch (error) {
      if (this.serial !== stamp) return;
      if (this.local?.unsupported(this, body, error)) return this.withoutParts();
      const card = this.local?.suggested;
      if (!placement && this.local && !this.local.planned && card != null && !this.initial.placement
          && ["trainFirst", "trainExplicit", "trainGpu"].includes((error?.data || error)?.key)) {
        this.initial = { ...this.initial, placement: { kind: "model", cards: [Number(card)] } };
        return this.preview();
      }
      this.reject(error, target);
    }
  }

  withoutParts() {
    this.unsupported = true;
    this.pending = false;
    this.address = null;
    this.local?.measured(null, false, true);
    this.draw();
  }

  adopt(answer, body) {
    this.revision++;
    this.changed = this.asked = false;
    // A saved assembly brought back to what is saved has nothing to apply. A new one has: its first choice is saved nowhere.
    const same = !this.local && TrainView.launch(answer) === TrainView.launch(this.current);
    this.draft = same ? null : answer;
    this.proposal = same ? null : body;
    // When a move explicitly selects a constant command, no numeric input applies there.
    const id = body.placement.aliasId;
    if (id && Object.hasOwn(this.inputs, id)) {
      const view = this.view(answer);
      const row = view.rows.find((one) => one.key === id);
      if (row && !view.takesValue(row, body.placement)) delete this.inputs[id];
    }
  }

  acceptHover() {
    this.dropped = true;
    this.asked = !!this.laneId;
    if (this.hover) { this.adopt(this.hover, this.hoverRequest); this.hover = null; }
    this.draw();
    this.refresh();
  }

  act(action, value) {
    if (this.saving || (this.local && !this.local.active)) return;
    if (action === "cancel") {
      this.cardsOpen = this.changed = this.asked = false;
      this.inputs = {};
      this.selected = "";
      this.draft = this.proposal = this.report = this.mine = null;
      return this.clearHover();
    }
    if (action === "retry") {
      if (this.stale) return this.refresh(true);
      return this.local && !this.initial ? this.local.open(this) : this.mine ? new TrainCommit(this).again(this.mine) : this.preview();
    }
    if (!this.current && !this.draft && this.local && this.initial && action === "main") {
      return this.preview({ kind: "model", cards: [Number(value)] });
    }
    if (this.pending) return;
    if (action === "main" && (!this.local || this.view()?.layout.cards.length > 1) && this.view()?.layout.primary === Number(value)) return;
    if (action === "save") return this.save();
    try { return this.preview(this.view().modelChange(action, value)); }
    catch (error) { this.asked = true; this.reject(error); }
  }

  ready(plan) { return this.local?.ready(this, plan) ?? false; }

  async save() {
    if (!this.draft || this.dirty.size || this.failure || this.pending || this.saving || this.hover) return;
    if (this.stale) return this.refresh(true);
    if (this.refreshing || this.report !== this.latest) {
      this.applyAfter = true;
      return this.refresh();
    }
    return new TrainCommit(this).apply();
  }

  static laneId(lane) {
    return lane.dataset.t === "machine-map-shelf" ? `shelf:${lane.dataset.tId}` : lane.dataset.tId.replace(/^gpu-/, "");
  }

  draw() {
    if (!this.panel) return;
    const editor = this.view();
    new TrainCommit(this, editor).paint();
    for (const wagon of this.panel.querySelectorAll?.("[data-machine-part]") || []) {
      wagon.setAttribute("aria-pressed", String(this.selected === wagon.dataset.wagon));
      wagon.onkeydown = event => {
        if (event.target === wagon && ["Enter", " "].includes(event.key)) { event.preventDefault(); this.chooseWagon(wagon); }
      };
    }
    this.panel.querySelector?.("[data-train-cards]")?.setAttribute?.("aria-expanded", String(this.cardsOpen));
    const chosen = this.selected && this.carry(this.inspection.id, this.selected);
    const live = this.inspection?.holds && this.view(this.current);
    const placing = this.place.target && !this.draft && !this.hover;
    const waiting = this.pending || this.stale || this.dirty.size > 0;
    const view = waiting ? null : placing ? this.view(this.place.answer) : editor;
    const previous = view && (placing ? this.place.stale : this.local && this.refreshing) ? t("trainPrevious") : "";
    const detail = view && (!live || view.forecast) ? view.ram.words(true) : "";
    const estimate = this.root.querySelector?.(".launch-estimate > span");
    if (estimate && this.estimate) {
      // A train gesture can move the model away from the cards named in the map's saved estimate.
      const words = this.local && !view ? t("trainUnconfirmed")
        : detail && (this.hover || this.draft || (this.local && !this.local.planned)) ? detail : this.estimate.words(detail);
      estimate.textContent = [previous, words].filter(Boolean).join(" · ") || t("pathEstimateNone");
    }
    for (const lane of this.root.querySelectorAll('[data-t="machine-map-lane"],[data-t="machine-map-shelf"]')) {
      const id = MachineTrain.laneId(lane);
      if (chosen) lane.dataset.trainTarget = chosen.at(id).may ? "ok" : "no";
      else delete lane.dataset.trainTarget;
      const left = lane.querySelector(".rack-left");
      const warning = lane.querySelector(".rack-warning");
      if (left && warning) {
        left.dataset.base ??= left.textContent;
        warning.dataset.base ??= warning.textContent;
        const unused = view && /^\d+$/.test(id) && !view.layout.cards.some(card => String(card) === id)
          && !view.memory.cards.some(one => String(one.card) === id);
        const estimate = unused ? lane.querySelector(".rack-now")?.textContent : view ? view.remaining(id) : left.dataset.base;
        const unknown = !estimate || estimate === "—" || estimate === t("rackNoPlan");
        left.textContent = unknown ? "—" : estimate;
        if (unknown) left.title = t(unused ? "noData" : "rackNoPlan");
        else if (previous && !unused) {
          left.title = previous;
          left.insertAdjacentHTML("afterbegin", `<span role="img" aria-label="${esc(previous)}">${RackFace.icon("refresh")}</span> `);
        } else left.removeAttribute("title");
        const advice = view?.warning(id);
        const covered = this.local && (id === "ram" || /^\d+$/.test(id));
        warning.textContent = advice || (covered ? warning.dataset.status || "" : detail && id === "ram" ? "" : warning.dataset.base);
        if (advice) warning.dataset.forecast = "";
        else delete warning.dataset.forecast;
      }
      const html = view?.strip(id, this.laneId === id ? this.failure : "", live, previous) || "";
      let strip = lane.querySelector("[data-train-strip]");
      if (!html) { strip?.remove(); continue; }
      if (!strip) {
        strip = lane.ownerDocument.createElement("div");
        strip.dataset.trainStrip = id;
        lane.appendChild(strip);
      }
      strip.className = this.laneId === id && this.failure ? "is-refused" : this.hover || this.draft ? "is-forecast" : "";
      if (strip.trainHtml !== html) { strip.innerHTML = html; strip.trainHtml = html; }
    }
    this.gauge.fileBytes = view?.memory.modelBytes;
    this.gauge.details();
  }
}
