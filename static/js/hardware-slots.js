// Which slot of its board a card or an NVMe disk sits in (issue #118, the owner's choice «1Б»: a schematic of the board's slots). The scout cannot
// see a slot's name: a board's firmware names none. The reference (HardwareBoards) knows each slot's socket, whose lanes it is on and whose lanes
// it takes; the scout's reading knows where a part hangs — a part whose root port is the processor's sits in one of the processor's slots, a part
// behind a chipset in one of the chipset's — and how many lanes it works on. From the two, HardwareSlots works out which slots fit a part, which
// another part holds, and why a slot does not fit, in words; HardwareSlotScheme draws them in the part's panel. When exactly one free slot fits a
// part, the reference names it (source "table"), which can leave one slot for another part; it is worked out again on every reading and never
// written down. What an admin wrote (a note, POST /api/fleet/hardware/note) wins. Two parts left with the same one slot get neither: the
// reference cannot say which.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { HardwareFacts } from "./hardware-facts.js";
import { HardwareBoards, HardwareSpeeds } from "./hardware-speeds.js";

export class HardwareSlots {
  /** The words of a part by the socket it takes: the part itself, and one such part. */
  static WHO = { x16: { the: "hardwareSlotTheCard", one: "hardwareSlotACard" }, m2: { the: "hardwareSlotTheDisk", one: "hardwareSlotADisk" } };

  constructor(facts) {
    this.facts = facts;
    // The board's row in the reference; null when the board is not there, and its slots are written by hand only.
    this.board = HardwareBoards.of(facts?.hardware?.board);
    this.parts = (facts?.nodes || []).map((node) => this.partOf(node)).filter(Boolean);
    // Part id → {slot, source}: what an admin wrote ("hand"), or the one free slot that fits it ("table").
    this.placed = new Map();
    for (const part of this.parts) if (part.written) this.placed.set(part.id, { slot: this.canonical(part.written), source: "hand" });
    if (this.board) this.settle();
  }

  /** A part that sits in a slot: its slot note names the socket it takes (HardwareFacts.slotNote). Where it hangs and how many lanes it works
   *  on are its PCIe link's; a part with none is not placed here, and its slot is written by hand. */
  partOf(node) {
    const field = (node.editable || []).find((each) => each.field === "slot" && each.socket);
    const uplink = field ? this.facts.edges.find((edge) => edge.to === node.id && edge.kind === "pcie") : null;
    if (!uplink) return null;
    return { id: node.id, title: node.title, socket: field.socket, note: `${field.key}|slot`, root: uplink.from === "cpu" ? "cpu" : "chipset",
             width: Number(uplink.width) || null, written: String(this.facts.note(field.key).slot ?? "").trim() };
  }

  part(id) { return this.parts.find((each) => each.id === id) || null; }
  slot(id) { return this.board?.slots.find((each) => each.id === id) || null; }

  /** Whether the part's slot is chosen on the board's schematic: the board is in the reference and the part sits in one of its slots. */
  knows(id) { return Boolean(this.board && this.part(id)); }

  /** The reference's own spelling of a slot written by hand in another case; other words stay as they were written. */
  canonical(words) { return this.board?.slots.find((each) => each.id.toLowerCase() === words.toLowerCase())?.id || words; }

  /** The parts other than `except` placed in the slot `id`. */
  holders(id, except = null) { return this.parts.filter((each) => each !== except && this.placed.get(each.id)?.slot === id); }

  /** Whether a part holds one of the board's slots: a slot written in words the reference does not know is somewhere on the board, nobody knows where. */
  seated(part) { return Boolean(this.slot(this.placed.get(part.id)?.slot)); }

  /** Names the slots the reference leaves only one of, pass by pass: a part named can leave one slot for another. */
  settle() {
    for (let pass = 0; pass < this.parts.length; pass += 1) {
      const claims = new Map();
      for (const part of this.parts.filter((each) => !this.placed.has(each.id))) {
        const free = this.board.slots.filter((slot) => !this.why(part, slot) && !this.holders(slot.id, part).length);
        if (free.length === 1) claims.set(free[0].id, [...(claims.get(free[0].id) || []), part]);
      }
      const named = [...claims].filter(([, parts]) => parts.length === 1);
      for (const [slot, [part]] of named) this.placed.set(part.id, { slot, source: "table" });
      if (!named.length) return;
    }
  }

  /** Why `slot` cannot hold `part`, as the key and the values of its words; null when it can. */
  why(part, slot) {
    const who = HardwareSlots.WHO[part.socket];
    if (slot.socket !== part.socket) return { key: slot.socket === "m2" ? "hardwareSlotWhyM2" : "hardwareSlotWhyX16", vars: {} };
    if (slot.root !== part.root) return { key: slot.root === "cpu" ? "hardwareSlotWhyCpu" : "hardwareSlotWhyChipset", vars: { who: t(who.the) } };
    if (part.width > slot.lanes) return { key: "hardwareSlotWhyLanes", vars: { lanes: slot.lanes, who: t(who.the), width: part.width } };
    return this.robs(part, slot) || this.robbed(part, slot);
  }

  /** `slot` in use takes lanes from a slot in use, and leaves it none, or fewer than the part there works on. */
  robs(part, slot) {
    if (!slot.takes) return null;
    const { from, leaves } = slot.takes;
    const there = this.occupant(from, part, slot);
    if (!there || (leaves > 0 && !(there.width > leaves))) return null;
    return leaves === 0 ? { key: "hardwareSlotWhyOff", vars: { slot: from, who: there.who } }
      : { key: "hardwareSlotWhyLeaves", vars: { slot: from, n: leaves, who: there.who, width: there.width } };
  }

  /** A slot in use takes `slot`'s lanes, and leaves it none, or fewer than `part` works on. */
  robbed(part, slot) {
    for (const other of this.board.slots.filter((each) => each.takes?.from === slot.id)) {
      const leaves = other.takes.leaves;
      const there = this.occupant(other.id, part, slot);
      if (!there || (leaves > 0 && !(part.width > leaves))) continue;
      return leaves === 0 ? { key: "hardwareSlotWhyOffBy", vars: { slot: other.id, who: there.who } }
        : { key: "hardwareSlotWhyLeftBy", vars: { slot: other.id, who: there.who, n: leaves, width: part.width } };
    }
    return null;
  }

  /** Who surely sits in the slot `id` while `part` sits in `slot`, `{who, width}`: the parts placed in it; else one of the parts of its kind not
   *  yet seated, when they are as many as its kind's free slots (two cards on the processor's lanes fill both of its ×16 slots). Null when
   *  nobody need sit there. */
  occupant(id, part, slot) {
    const held = this.holders(id, part);
    if (held.length) return { who: held.map((each) => each.title).join(", "), width: Math.max(0, ...held.map((each) => each.width || 0)) || null };
    const target = this.slot(id);
    if (!target || id === slot.id) return null;
    const kin = (each) => each.socket === target.socket && each.root === target.root;
    const room = this.board.slots.filter((each) => kin(each) && each.id !== slot.id && !this.holders(each.id, part).length);
    const waiting = this.parts.filter((each) => each !== part && kin(each) && !this.seated(each));
    if (!waiting.length || waiting.length < room.length) return null;
    const widths = waiting.map((each) => each.width);
    return { who: t(HardwareSlots.WHO[target.socket].one), width: widths.every(Boolean) ? Math.min(...widths) : null };
  }

  /** Every slot of the board for the part `id`, `{slot, state, why, held}`: `mine` (its own), `ok` (free, and it fits), `taken` (another part
   *  holds it) or `no` (`why` it does not fit). */
  options(id) {
    const part = this.part(id);
    if (!part || !this.board) return [];
    const own = this.placed.get(part.id)?.slot;
    return this.board.slots.map((slot) => {
      const held = this.holders(slot.id, part);
      const why = own === slot.id ? null : this.why(part, slot);
      return { slot, held, why, state: own === slot.id ? "mine" : why ? "no" : held.length ? "taken" : "ok" };
    });
  }

  /** What a slot is to the part, in words. */
  static stateWords({ state, held, why }) {
    if (state === "mine") return t("hardwareSlotMine");
    if (state === "taken") return t("hardwareSlotTaken", { who: held.map((each) => each.title).join(", ") });
    if (state === "no") return t("hardwareSlotNoFit", { why: t(why.key, why.vars) });
    return t("hardwareSlotFits");
  }

  /** A slot in words: whose lanes, its link, and whose lanes it takes or gives up. */
  line(slot) {
    const shares = [];
    if (slot.takes) shares.push(t(slot.takes.leaves ? "hardwareSlotLeaves" : "hardwareSlotTurnsOff", { slot: slot.takes.from, n: slot.takes.leaves }));
    for (const other of this.board.slots.filter((each) => each.takes?.from === slot.id)) {
      shares.push(t(other.takes.leaves ? "hardwareSlotNarrowWhile" : "hardwareSlotOffWhile", { slot: other.id, n: other.takes.leaves }));
    }
    if (slot.root === "chipset") shares.push(t("hardwareSlotSharesUplink"));
    else if (!shares.length) shares.push(t("hardwareSlotSharesNone"));
    return [t(slot.root === "cpu" ? "hardwareSlotWhereCpu" : "hardwareSlotWhereChipset"), HardwareSlots.link(slot), ...shares].join(" · ");
  }

  /** "PCIe 5.0 ×16". */
  static link(slot) { return HardwareSpeeds.pcieWords(HardwareSpeeds.gtsOf(slot.gen), slot.lanes); }

  /** The board as the processor's panel names it: "ASUSTeK ROG CROSSHAIR X870E HERO"; "" for a machine that named none. */
  boardName() {
    const board = this.facts?.hardware?.board || {};
    return [board.maker && HardwareFacts.maker(board.maker), board.name].filter(Boolean).join(" ");
  }

  /** Why a part's slot is written by hand: its board is not in the reference, or the machine named no board. */
  unknownWords() {
    const name = this.boardName();
    return name ? t("hardwareSlotBoardUnknown", { board: name }) : t("hardwareSlotBoardUnread");
  }
}

/**
 * The row «Slot on the board» of a part's panel, for a board the reference knows: the slot chosen and where it came from, a schematic of the
 * board's slots laid out from its row in the reference — the processor's block and its slots, then the chipset's and its; a slot of a ×16 socket
 * is long, an M.2 one short — and under it a status line that says, of the slot under the pointer, its line and why it fits or not. Free slots
 * that fit glow, the slots other parts hold carry their names, the rest are dim. An admin clicks one that glows to choose it (the page saves it as
 * the part's note), or writes another slot by hand; a viewer reads.
 */
export class HardwareSlotScheme {
  static W = 300;
  static PAD = 4;
  /** Where the bars start right of the block's edge: the line of the lanes runs down there. */
  static INDENT = 18;
  static BLOCK_H = 22;
  static BAR_H = { x16: 22, m2: 18 };
  /** An M.2 slot's bar is shorter than a ×16 one's, as on the board. */
  static M2_SHARE = 0.75;
  static GAP = 6;
  static GROUP_GAP = 12;
  /** How wide a letter of a bar's words is, at its font: how many letters the bar holds. */
  static LETTER = 6.3;
  /** The blocks, in their order down the schematic, and their words. */
  static ROOTS = [{ root: "cpu", key: "hardwareSlotBlockCpu" }, { root: "chipset", key: "hardwareSlotBlockChipset" }];

  /** `chip`: how the page draws where a figure comes from (HardwarePage.chip); `form`: the page's form for writing a slot by hand, when open. */
  constructor(slots, id, { admin = false, label = "", form = "", chip = (source) => escapeHtml(source) } = {}) {
    this.slots = slots;
    this.part = slots.part(id);
    this.admin = admin;
    this.label = label;
    this.form = form;
    this.chip = chip;
  }

  /** Where each block and each slot's bar stand, `{blocks, bars, height}`, worked out from the board's row alone. */
  layout() {
    const { W, PAD, INDENT, BLOCK_H, BAR_H, M2_SHARE, GAP, GROUP_GAP } = HardwareSlotScheme;
    const blocks = [];
    const bars = [];
    let y = PAD;
    for (const { root, key } of HardwareSlotScheme.ROOTS) {
      const own = this.slots.board.slots.filter((slot) => slot.root === root);
      if (!own.length) continue;
      if (blocks.length) y += GROUP_GAP;
      const block = { root, key, x: PAD, y, w: W - 2 * PAD, h: BLOCK_H, bars: [] };
      y += BLOCK_H + GAP;
      for (const slot of own) {
        const h = BAR_H[slot.socket] || BAR_H.m2;
        const full = W - 2 * PAD - INDENT;
        const bar = { slot, x: PAD + INDENT, y, w: slot.socket === "x16" ? full : Math.round(full * M2_SHARE), h };
        block.bars.push(bar);
        bars.push(bar);
        y += h + GAP;
      }
      y -= GAP;
      blocks.push(block);
    }
    return { blocks, bars, height: y + PAD };
  }

  /** A block and the line of its lanes down to each of its slots. */
  static blockHtml({ key, x, y, w, h, bars }) {
    const bus = x + HardwareSlotScheme.INDENT / 2;
    const last = bars.at(-1);
    return `<g class="hw-slot-block"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="5"/>`
      + `<text x="${x + 8}" y="${y + h / 2 + 4}">${escapeHtml(t(key))}</text>`
      + (last ? `<path class="hw-slot-bus" d="M${bus} ${y + h} V${last.y + last.h / 2}${bars.map((bar) => ` M${bus} ${bar.y + bar.h / 2} H${bar.x}`).join("")}"/>` : "")
      + "</g>";
  }

  /** A slot's bar: its name and what is in it (or its link), in the state it is in for the part. */
  barHtml({ slot, x, y, w, h }, option) {
    const who = option.state === "mine" ? this.part.title : option.held.map((each) => each.title).join(", ");
    const label = `${slot.id} · ${who || HardwareSlots.link(slot)}`;
    const fits = Math.max(4, Math.floor((w - 14) / HardwareSlotScheme.LETTER));
    const words = label.length > fits ? `${label.slice(0, fits - 1)}…` : label;
    const said = `${slot.id}: ${HardwareSlots.stateWords(option)}`;
    const pick = option.state === "ok" && this.admin
      ? ` data-slot-pick="${escapeHtml(slot.id)}" data-slot-note="${escapeHtml(this.part.note)}" role="button" tabindex="0"` : ' role="img"';
    return `<g class="hw-slot hw-slot-${option.state}" data-t="hardware-slot" data-t-id="${escapeHtml(slot.id)}" data-t-state="${option.state}"`
      + ` data-slot-hover="${escapeHtml(slot.id)}"${pick} aria-label="${escapeHtml(said)}">`
      + `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="4"/><text x="${x + 7}" y="${y + h / 2 + 4}">${escapeHtml(words)}</text></g>`;
  }

  svg() {
    const { blocks, bars, height } = this.layout();
    const options = new Map(this.slots.options(this.part.id).map((option) => [option.slot.id, option]));
    return `<svg class="hw-slot-scheme" data-t="hardware-slot-scheme" data-slot-part="${escapeHtml(this.part.id)}" viewBox="0 0 ${HardwareSlotScheme.W} ${height}"`
      + ` role="group" aria-label="${escapeHtml(t("hardwareSlotScheme", { board: this.slots.boardName() }))}">`
      + blocks.map((block) => HardwareSlotScheme.blockHtml(block)).join("")
      + bars.map((bar) => this.barHtml(bar, options.get(bar.slot.id))).join("") + "</svg>";
  }

  /** The status line: of the slot `id`, what it is to the part and its line; with no slot, how to choose one. */
  statusHtml(id) {
    const option = this.part ? this.slots.options(this.part.id).find((each) => each.slot.id === id) : null;
    if (!option) return escapeHtml(t(this.admin ? "hardwareSlotHint" : "hardwareSlotHintViewer"));
    return `<b>${escapeHtml(id)}</b> — ${escapeHtml(HardwareSlots.stateWords(option))}<br>${escapeHtml(this.slots.line(option.slot))}`;
  }

  /** The slot chosen and where it came from: written by hand (an admin may take it away), named by the reference, or not chosen. */
  valueHtml() {
    const chosen = this.slots.placed.get(this.part.id);
    const value = chosen ? `<b>${escapeHtml(chosen.slot)}</b> ${this.chip(chosen.source)}`
        + (chosen.source === "table" ? ` <span class="hw-slot-only">${escapeHtml(t("hardwareSlotOnlyOne"))}</span>` : "")
      : `<span class="hw-slot-none">${escapeHtml(t("hardwareSlotNone"))}</span>`;
    const clear = chosen?.source === "hand" && this.admin
      ? ` <button type="button" class="hw-slot-link" data-slot-clear="${escapeHtml(this.part.note)}" data-t="hardware-slot-clear">${escapeHtml(t("hardwareSlotClear"))}</button>` : "";
    return `<span class="hw-slot-value" data-t="hardware-slot-value" data-t-state="${chosen ? chosen.source : "none"}">${value}${clear}</span>`;
  }

  html() {
    const other = this.form || (this.admin
      ? `<div><button type="button" class="hw-slot-link" data-note-edit="${escapeHtml(this.part.note)}" data-t="hardware-slot-other">${escapeHtml(t("hardwareSlotOther"))}</button></div>` : "");
    return `<div class="hw-slot-row"><div class="hw-slot-head"><span>${escapeHtml(this.label)}</span>${this.valueHtml()}</div>${this.svg()}`
      + `<p class="hw-slot-status" id="hwSlotStatus" data-t="hardware-slot-status">${this.statusHtml("")}</p>${other}</div>`;
  }
}
