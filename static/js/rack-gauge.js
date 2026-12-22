import { CaravanIcon } from "./caravan-icons.js";
// One clock for the whole machine. Reports may replace every lane while the clock keeps its deadline.
import { RackHealth } from "./rack-health.js";
import { RackFace } from "./rack-face.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { escapeHtml as esc } from "./utils.js";

export class RackGauge {
  static keys = ["rackFree", "rackLeft", "machineColLoad", "machineColMemory", "machineColPower"];
  static reserve = 20 * 2 ** 30;

  static room(free) {
    return Number.isFinite(free) ? Math.max(0, free - RackGauge.reserve) : null;
  }

  static shortage(free, bytes) {
    return Number.isFinite(free) && Number.isFinite(bytes) ? Math.max(0, bytes + RackGauge.reserve - free) : null;
  }

  static size(bytes) {
    return RackFace.amount(bytes);
  }

  // The drawer and cache card retain their own GiB precision, including sub-MiB files.
  static folderSize(bytes) {
    if (!Number.isFinite(bytes)) return t("trainUnknown");
    const gb = bytes / 2 ** 30;
    const numbers = Counting.of(lang);
    const n = gb && Math.abs(gb) < 0.001 ? gb.toExponential(2)
      : numbers.figure(Math.abs(gb) >= 10 ? Math.round(gb * 10) / 10 : gb);
    return t("trainGib", { n });
  }

  static header() {
    const button = (action, key, icon) => `<button type="button" data-rack-step="${action}" aria-label="${esc(t(key))}" title="${esc(t(key))}">${RackFace.icon(icon)}</button>`;
    const options = [3, 5, 10, 15].map(seconds => `<option value="${seconds}"${seconds === 5 ? " selected" : ""}>${esc(t("talkSeconds", {seconds}))}</option>`).join("");
    const choices = RackGauge.keys.map((key, i) => `<button type="button" data-rack-choice="${i}">${esc(t(key))}</button>`).join("");
    return `<div class="rack-header"><strong class="rack-title">${esc(t("machineMapTitle"))}</strong>`
      + `<div class="rack-columns"><span>${esc(t("rackDevice"))}</span><span>${esc(t("rackPlacement"))}</span></div>`
      + `<div class="rack-switch">${button(-1, "rackPrev", "prev")}<button type="button" data-rack-menu aria-expanded="false" title="${esc(t("rackPeriod"))}">`
      + `<span data-rack-name>${esc(t("rackFree"))}</span>${RackFace.icon("down")}<span class="rack-ticks">${RackGauge.keys.map(() => "<i></i>").join("")}</span></button>`
      + `${button(1, "rackNext", "next")}${button(0, "riverPause", "pause")}</div>`
      + `<div class="rack-menu" hidden>${choices}<label>${esc(t("rackPeriod"))}<select data-rack-period>${options}</select></label></div></div>`;
  }

  static display(lane) {
    const unit = lane.device === "card" ? 2 ** 20 : 2 ** 30;
    const blocks = (lane.diskView?.blocks || lane.blocks).map(block => {
      const size = RackGauge.size(block.value * unit);
      const figure = (block.ghostOf ? "≈" : "") + size;
      const title = block.figure ? block.title?.replace(block.figure, figure) : block.title;
      const caption = block.compact || block.assembly || block.name;
      const amount = (block.ghostOf ? "≈" : "") + RackFace.amount(block.value * unit, false);
      return { ...block, figure, amount, caption, title: caption && caption !== block.name ? `${caption} · ${title}` : title };
    });
    const display = { ...lane, blocks };
    const side = lane.deviceName == null ? null : RackGauge.side(lane);
    return { ...display, rack: { ...lane.rack, side, facts: RackGauge.facts(display) } };
  }

  static side(lane) {
    const capacity = lane.total > 0 ? RackFace.amount(lane.total * (lane.device === "card" ? 2 ** 20 : 2 ** 30), false) : "—";
    return `<span class="ui-lane-side"${lane.nameAttrs || ""} title="${esc(lane.side)}">${esc(lane.deviceName)}</span>`
      + `<span class="rack-capacity">${esc(capacity)}</span><small>${esc(lane.temperature || "")}</small>`;
  }

  static facts(lane) {
    const words = [lane.label, lane.side, lane.detail, lane.foot, lane.badge, ...lane.blocks.filter(b => !["free","reserve"].includes(b.tone)).map(b => b.title)].filter(Boolean);
    if (lane.shelf) {
      words.push(t("rackReserve", { reserve: RackGauge.size(RackGauge.reserve), room: RackGauge.size(RackGauge.room(lane.freeBytes)) }));
    }
    const left = Number.isFinite(lane.needBytes) && Number.isFinite(lane.freeBytes) ? lane.freeBytes - lane.needBytes : null;
    const disk = lane.shelf && Number.isFinite(lane.freeBytes) ? ` data-disk-free="${lane.freeBytes}"` : "";
    return (lane.shelf ? new RackHealth(lane.drives).html() : "")
      + `<span class="rack-now"${Number.isFinite(lane.freeBytes) ? "" : ` title="${esc(t("noData"))}"`}${disk}>${lane.estimatedFree ? "≈" : ""}${Number.isFinite(lane.freeBytes) ? esc(RackGauge.size(lane.freeBytes)) : "—"}</span>`
      + `<span class="rack-left">${left == null ? "—" : esc(RackGauge.size(left))}</span>`
      + `<span class="rack-open">${esc(t("rackOpen"))}</span>`
      + `<span class="rack-missing" title="${esc(t("noData"))}">—</span>`
      + `<span class="rack-warning" data-status="${esc(lane.foot || lane.badge || "")}">${esc(left < 0 ? t("trainShort", {size:RackGauge.size(-left)}) : lane.foot || lane.badge || "")}</span>`
      + (lane.diskView?.legend() || "")
      + `<div hidden class="rack-notes">${lane.diskView?.table() || ""}${words.map(word => `<p${word === lane.side ? lane.noteAttrs || "" : ""}>${esc(word)}</p>`).join("")}</div>`;
  }

  constructor(detach = () => {}) {
    this.detach = detach;
    this.index = 0;
    this.seconds = 5;
    this.paused = false;
  }

  mount(map, opened = false) {
    this.opened = opened;
    if (this.map !== map) {
      this.map = map;
      if (!map) return this.stop();
      map.onpointerover = e => {
        if (e.pointerType === "touch" || this.detail) return;
        const tip = e.target.closest(".ui-lane")?.querySelector(".rack-smart");
        if (tip?.showPopover && !tip.matches(":popover-open")) tip.showPopover();
      };
      map.onpointerout = e => {
        const lane = e.target.closest(".ui-lane");
        if (lane && !lane.contains(e.relatedTarget)) lane.querySelector(".rack-smart")?.hidePopover?.();
      };
      map.onchange = ({target}) => {
        if (!target.matches("[data-rack-period]")) return;
        this.seconds = Number(target.value);
        this.arm();
      };
      if (!this.events) this.start(map.ownerDocument);
    }
    this.paint();
  }

  start(doc) {
    this.events = new AbortController();
    const signal = this.events.signal;
    doc.addEventListener("keydown", e => this.key(e), {signal, capture:true});
    doc.addEventListener("pointerdown", e => {
      if (this.menu && !e.target.closest(".rack-menu,[data-rack-menu]")) this.toggle(false, false);
    }, {signal, capture:true});
    doc.addEventListener("focusin", e => {
      if (this.menu && !e.target.closest(".rack-menu,[data-rack-menu]")) this.toggle(false, false);
    }, {signal});
    doc.addEventListener("visibilitychange", () => this.arm(), {signal});
    doc.defaultView.addEventListener("pagehide", e => {
      if (e.persisted) clearTimeout(this.timer);
      else this.stop();
    }, {signal});
    doc.defaultView.addEventListener("pageshow", e => { if (e.persisted) this.arm(); }, {signal});
    this.observer = new MutationObserver(() => {
      if (!this.map?.isConnected) this.mount(null);
    });
    this.observer.observe(doc.body, {childList:true, subtree:true});
    this.arm();
  }

  stop() {
    clearTimeout(this.timer);
    if (this.events) this.detach();
    this.events?.abort();
    this.events = null;
    this.observer?.disconnect();
    this.detail = null;
    this.menu = false;
    this.map = null;
  }

  arm() {
    clearTimeout(this.timer);
    if (this.map && !this.map.ownerDocument.hidden && !this.paused && !this.detail && !this.menu) {
      this.timer = setTimeout(() => this.tick(), this.seconds * 1000);
    }
  }

  tick() {
    if (!this.paused && !this.menu && !this.detail) this.step(!this.opened && this.index === 0 ? 2 : 1);
  }

  step(delta) {
    const count = RackGauge.keys.length;
    this.index = (this.index + delta + count) % count;
    this.paint();
    this.arm();
  }

  paint() {
    const map = this.map;
    if (!map) return;
    const name = map.querySelector("[data-rack-name]");
    if (!name) return;
    map.dataset.metric = RackGauge.keys[this.index];
    name.textContent = t(map.dataset.metric);
    map.querySelectorAll(".rack-ticks i").forEach((dot, i) => dot.classList.toggle("on", i === this.index));
    const pause = map.querySelector('[data-rack-step="0"]');
    pause.innerHTML = RackFace.icon(this.paused ? "play" : "pause");
    pause.title = t(this.paused ? "riverResume" : "riverPause");
    pause.setAttribute("aria-label", pause.title);
    map.classList.toggle("rack-empty", !this.opened);
    const trigger = map.querySelector("[data-rack-menu]");
    trigger.setAttribute("aria-expanded", String(!!this.menu));
    map.querySelector(".rack-menu").hidden = !this.menu;
    map.querySelectorAll("[data-rack-choice]").forEach((item,i) => item.setAttribute("aria-pressed", String(i === this.index)));
    map.querySelector("[data-rack-period]").value = this.seconds;
    for (const head of map.querySelectorAll(".ui-lane-head")) {
      head.tabIndex = 0;
      head.setAttribute("role", "button");
    }
    this.details();
  }

  toggle(open, focus = true) {
    this.menu = open;
    this.step(0);
    if (focus) this.map.querySelector(open ? '[data-rack-choice][aria-pressed="true"]' : "[data-rack-menu]")?.focus({preventScroll:true});
  }

  key(e) {
    if (e.key === "Escape" && !this.detail) {
      for (const tip of this.map?.querySelectorAll(".rack-smart[popover]") || []) tip.hidePopover?.();
    }
    if (this.menu) {
      if (e.key === "Escape") { e.preventDefault(); this.toggle(false); }
      return;
    }
    if (e.key === "Escape" && this.detail) {
      e.preventDefault();
      return this.close();
    }
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey || this.detail ||
        e.target.closest('input,select,textarea,[contenteditable],dialog,[role="dialog"],.train-controls,[data-quant-carousel],[data-machine-grip],.ui-menu,.edge-panel')) return;
    if (["Enter", " "].includes(e.key) && e.target.matches(".ui-lane-head")) {
      e.preventDefault();
      e.target.click();
    } else if (["ArrowLeft", "ArrowRight"].includes(e.key)) {
      e.preventDefault();
      this.step(e.key === "ArrowLeft" ? -1 : 1);
    }
  }

  click(e) {
    if (e.target.closest("[data-rack-menu]")) return this.toggle(!this.menu);
    const choice = e.target.closest("[data-rack-choice]");
    if (choice) { this.index = Number(choice.dataset.rackChoice); return this.toggle(false); }
    const control = e.target.closest("[data-rack-step]");
    if (control) {
      const delta = Number(control.dataset.rackStep);
      if (!delta) this.paused = !this.paused;
      return this.step(delta);
    }
    if (e.target.closest("[data-rack-close]")) return this.close();
    const lane = e.target.closest(".ui-lane");
    if (!lane || e.target.closest("button,[data-machine-chart]")) return;
    lane.querySelector(".rack-smart")?.hidePopover?.();
    this.detail = lane.dataset.tId;
    this.details();
    this.arm();
  }

  close() {
    this.map.querySelector(".rack-detail")?.remove();
    this.lane()?.querySelector(".ui-lane-head")?.focus({preventScroll:true});
    this.detail = null;
    this.arm();
  }

  lane() {
    return [...this.map.querySelectorAll(".ui-lane")].find(el => el.dataset.tId === this.detail);
  }

  details() {
    if (!this.detail) return;
    const lane = this.lane();
    if (!lane) return this.close();
    let box = this.map.querySelector(".rack-detail");
    if (!box) {
      box = this.map.ownerDocument.createElement("div");
      box.className = "rack-detail";
      box.innerHTML = `<button type="button" data-rack-close>${CaravanIcon.html("back")} ${esc(t("engineAddBack"))}</button><div></div>`;
      this.map.append(box);
      box.firstChild.focus({preventScroll:true});
    }
    const body = box.lastChild;
    const smart = lane.querySelector(".rack-smart");
    const info = (smart ? `<div class="rack-smart">${smart.innerHTML}</div>` : "") + lane.querySelector(".rack-notes").innerHTML;
    const facts = [".rack-now", ".rack-left", ".train-caption", ".rack-warning"].map((selector,i) => {
      if (i === 1 && !this.opened) return "";
      const fact = lane.querySelector(selector);
      const text = fact?.title || fact?.textContent;
      return text ? `<p>${i < 2 ? esc(t(RackGauge.keys[i])) : ""} ${esc(text)}</p>` : "";
    }).join("");
    const free = lane.querySelector(".rack-now").dataset.diskFree;
    const short = RackGauge.shortage(free == null ? null : Number(free), this.fileBytes);
    const gap = short > 0 ? `<p>${esc(t("rackGap", { size: RackGauge.size(this.fileBytes), gap: RackGauge.size(short) }))}</p>` : "";
    if (body.innerHTML !== info + facts + gap) body.innerHTML = info + facts + gap;
  }
}

// The poll can redraw just the rack or replace the whole page. Use the same bookmarks for both.
export class RackPosition {
  static panes = [".train-wagons", ".train-controls", ".train-head", ".train-note", ".train-said", ".rack-detail"];
  static panel = "[data-machine-train]";

  constructor(root) {
    this.scroll = RackPosition.panes.map(selector => {
      const el = root.querySelector(selector);
      return [selector, el?.scrollLeft, el?.scrollTop];
    });
    const el = root.ownerDocument?.activeElement;
    if (!el || !root.contains(el)) return;
    this.train = !!el.closest(RackPosition.panel);
    const key = ["machineTrain", "trainValue", "trainAction", "trainRatio", "wagon", "rackStep", "rackMenu", "rackChoice", "trainCards", "trainClose", "trainBuilds", "trainHead", "trainAdjust", "rackPeriod", "rackClose"]
      .find(name => el.dataset[name] !== undefined);
    if (key) {
      this.selector = `[data-${key.replace(/[A-Z]/g, ch => "-" + ch.toLowerCase())}]`;
      this.matches = next => next.dataset[key] === el.dataset[key] && (key !== "trainAction" || next.value === el.value);
      if (key === "trainValue" || key === "trainRatio") this.input = el;
    }
    if (el.matches(".ui-lane-head")) {
      const id = el.closest(".ui-lane").dataset.tId;
      this.selector = ".ui-lane-head";
      this.matches = next => next.closest(".ui-lane").dataset.tId === id;
    }
  }

  restore(root) {
    if (this.selector) {
      const next = [...root.querySelectorAll(this.selector)].find(this.matches);
      if (next) {
        if (this.input && this.input !== next) {
          next.replaceWith(this.input);
          if (this.input.hasAttribute("data-train-ratio")) {
            this.input.nextElementSibling.textContent = `${this.input.value} ∶ ${100 - this.input.value}`;
          } else {
            // The field keeps its caret, not a figure its editor has let go of.
            this.input.placeholder = next.placeholder;
            if (this.input.value !== next.value) this.input.value = next.value;
          }
        }
        (this.input || next).focus({preventScroll:true});
      }
    }
    // The button went with its change, or cannot be pressed now: the keyboard stays in the panel.
    const doc = root.ownerDocument;
    if (this.train && doc.activeElement === doc.body) (root.matches(RackPosition.panel) ? root : root.querySelector(RackPosition.panel))?.focus({preventScroll:true});
    for (const [selector, x, y] of this.scroll) {
      if (x || y) root.querySelector(selector)?.scrollTo(x,y);
    }
  }
}
