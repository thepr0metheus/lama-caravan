// The board of the hardware page (the owner's choice «А», issue #109): the machine's parts where they stand and the links between them, a link's
// thickness its speed. The places are worked out from the parts' roles, not drawn by hand: the cards on top, the processor and its memory in the
// middle, what hangs on the processor's own lanes on the right, the chipsets down from the processor, SATA disks on the left, network cards along
// the bottom, arrays at the right edge with a dashed line to each of their disks. A Mac's chip is one taller box with its processor, graphics and
// neural engine inside, its ports and its USB controller above it, its network cards under it. A route dragged from one part to another
// (#118, 2А) lights its links and parts and fades the rest; its narrowest hop is framed orange, a hop not known dashed, and the advice's «!»
// steps aside while it is shown, so orange means one thing.
import { t } from "./i18n.js";
import { escapeHtml } from "./utils.js";
import { HardwareSpeeds } from "./hardware-speeds.js";

export class HardwareBoard {
  static W = 220;
  static H = 64;
  static GAP_X = 140;
  static GAP_Y = 96;
  static PAD = 16;
  static CARD_GAP = 160;
  /** A chip's box, and the boxes of its processor, graphics and neural engine inside it. */
  static CHIP_H = 176;
  static BLOCK_H = 40;
  static BLOCK_GAP = 4;
  /** How many letters of a part's name fit on its box. */
  static TITLE_FITS = 28;
  static SUB_FITS = 34;
  /** How many letters of a slot fit its badge, and how wide one is there. */
  static BADGE_FITS = 14;
  static BADGE_LETTER = 6.6;

  /** `flagged`: the links an advice stands on, each with the advice's title, which its «!» says on a hover. `route`: the route shown
   *  (`HardwareRoute.between`), or null. `drag`: a drag under way, `{from, at}` — the part it started on and where the pointer is in the board's
   *  units (null where the page cannot say) — or null. `slots`: the slot each part sits in, `{slot, source}` by its id (HardwareSlots), drawn
   *  as a badge at its box's bottom right. */
  constructor(facts, { chosen = "", flagged = new Map(), route = null, drag = null, slots = new Map() } = {}) {
    this.facts = facts;
    this.chosen = chosen;
    this.flagged = flagged;
    this.route = route;
    this.drag = drag;
    this.slots = slots;
    // Where the route's narrowest hop and its hops not known stand: a link's id or a part's.
    this.narrow = route && route.narrowest >= 0 ? route.hops[route.narrowest].at : "";
    this.unknown = new Set(route ? route.hops.filter((hop) => !(hop.gbs > 0)).map((hop) => hop.at) : []);
    this.places = this.layout();
  }

  /** The marks of a link's label or a part on a route: on it or faded, the narrowest hop, a hop not known. */
  routeMarks(id, on) {
    if (!this.route) return "";
    return (on ? " hw-on" : " hw-faded") + (this.narrow === id ? " hw-narrow" : "") + (this.unknown.has(id) ? " hw-unknown-hop" : "");
  }

  /** The switches down from the processor, each after the one it hangs from. */
  chain() {
    const order = [];
    const visit = (from) => {
      for (const edge of this.facts.edges.filter((each) => each.from === from && this.facts.node(each.to)?.role === "switch")) {
        order.push(this.facts.node(edge.to));
        visit(edge.to);
      }
    };
    visit("cpu");
    return order;
  }

  /** Where each part stands, `{x, y, w, h}` by id, and the board's own size under `board`. */
  layout() {
    const { W, H, GAP_X, GAP_Y, PAD } = HardwareBoard;
    const f = this.facts;
    const places = new Map();
    const put = (id, x, y, h = H) => places.set(id, { x, y, w: W, h });
    // The arrays stand half a gap beyond the right column: close enough for the board to fit beside the panel.
    const left = PAD; const center = left + W + GAP_X; const right = center + W + GAP_X; const edge = right + W + GAP_X / 2;
    // The cards, and a chip's ports and USB controller, along the top: far enough apart for the label of the path between two cards.
    const tops = [...f.ofRole("card"), ...f.ofRole("top")];
    const row = tops.length * W + Math.max(0, tops.length - 1) * HardwareBoard.CARD_GAP;
    const start = Math.max(PAD, center + W / 2 - row / 2);
    tops.forEach((node, at) => put(node.id, start + at * (W + HardwareBoard.CARD_GAP), PAD));
    const top = PAD + (tops.length ? H + GAP_Y : 0);
    // A chip's box is taller: the memory and what hangs on the right stand level with its middle.
    const chipH = f.node("cpu")?.blocks ? HardwareBoard.CHIP_H : H + 20;
    const lift = (chipH - (H + 20)) / 2;
    put("ram", left, top + lift, H + 20);
    put("cpu", center, top, chipH);
    let sideBottom = top;
    f.ofRole("side").forEach((node, at) => { put(node.id, right, top + lift + at * (H + 24)); sideBottom = top + lift + at * (H + 24) + H; });
    let y = top + chipH + GAP_Y;
    const chain = this.chain();
    chain.forEach((node) => { put(node.id, center, y); y += H + GAP_Y; });
    const chainTop = top + chipH + GAP_Y;
    let sataY = chainTop - 8;
    const sata = f.ofRole("sata");
    for (const node of sata) { put(node.id, left, sataY); sataY += H + 20; }
    let behindY = Math.max(sideBottom + 40, chain.length ? chainTop + (chain.length - 1) * (H + GAP_Y) : chainTop);
    const behind = f.ofRole("behind");
    for (const node of behind) { put(node.id, right, behindY); behindY += H + 24; }
    // The network along the bottom: under the chipsets from the left, or straight under the processor when there is no chipset.
    const lowest = Math.max(top + chipH, sideBottom, chain.length ? y - GAP_Y + H : 0, sata.length ? sataY : 0, behind.length ? behindY : 0);
    const net = f.ofRole("net");
    const netStart = chain.length ? left + W / 2 : Math.max(PAD, center + W / 2 - (net.length * (W + 30) - 30) / 2);
    net.forEach((node, at) => put(node.id, netStart + at * (W + 30), lowest + GAP_Y * 0.8));
    for (const node of f.ofRole("array")) {
      const members = f.edges.filter((each) => each.from === node.id).map((each) => places.get(each.to)).filter(Boolean);
      const middle = members.length ? members.reduce((sum, place) => sum + place.y + place.h / 2, 0) / members.length : top;
      let at = middle - (H + 16) / 2;
      while ([...places.values()].some((place) => place.x === edge && Math.abs(place.y - at) < H + 24)) at += H + 24;
      put(node.id, edge, at, H + 16);
    }
    const all = [...places.values()];
    places.set("board", { x: 0, y: 0, w: Math.max(...all.map((place) => place.x + place.w)) + PAD, h: Math.max(...all.map((place) => place.y + place.h)) + PAD });
    return places;
  }

  /** Where the line from the middle of `from` towards the middle of `to` leaves `from`'s box. */
  static rim(from, to) {
    const cx = from.x + from.w / 2; const cy = from.y + from.h / 2;
    const dx = to.x + to.w / 2 - cx; const dy = to.y + to.h / 2 - cy;
    if (!dx && !dy) return [cx, cy];
    const scale = Math.min(dx ? (from.w / 2) / Math.abs(dx) : Infinity, dy ? (from.h / 2) / Math.abs(dy) : Infinity);
    return [cx + dx * scale, cy + dy * scale];
  }

  /** A link's look by its speed: its width grows with the logarithm of GB/s, its colour by bands. */
  static stroke(gbs) {
    if (!(gbs > 0)) return { width: 2, tier: "unknown" };
    const tier = gbs >= 30 ? "t5" : gbs >= 10 ? "t4" : gbs >= 2 ? "t3" : gbs >= 0.4 ? "t2" : "t1";
    return { width: Math.max(1.6, Math.min(9.5, 3 + Math.log2(gbs))), tier };
  }

  static cut(words, fits) {
    const text = String(words || "");
    return text.length > fits ? `${text.slice(0, fits - 1)}…` : text;
  }

  /** The words of a link's label: what it is, its speed or "not known", and what was measured of it, when it was. */
  static label(edge) {
    if (edge.kind === "p2p") return [edge.words, ""];
    const speed = edge.gbs ? t("hardwareGbs", { n: HardwareSpeeds.said(edge.gbs) }) : t("hardwareNotKnown");
    return edge.measured ? [edge.words, speed, t("hardwareMeasuredShort", { gbs: HardwareSpeeds.said(edge.measured.gbs) })] : [edge.words, speed];
  }

  touching() {
    if (!this.chosen) return new Set();
    return new Set(this.facts.edges.filter((edge) => edge.from === this.chosen || edge.to === this.chosen || edge.id === this.chosen).map((edge) => edge.id));
  }

  edgeHtml(edge, touch) {
    const from = this.places.get(edge.from); const to = this.places.get(edge.to);
    if (!from || !to) return "";
    const [x1, y1] = HardwareBoard.rim(from, to); const [x2, y2] = HardwareBoard.rim(to, from);
    const look = HardwareBoard.stroke(edge.gbs);
    const kind = edge.kind === "array" ? "array" : edge.kind === "p2p" ? "p2p" : look.tier;
    const onRoute = this.route?.edges.has(edge.id);
    const dim = this.route ? (onRoute ? " hw-route" : " hw-dim") : touch.size && !touch.has(edge.id) ? " hw-dim" : "";
    const glow = this.flagged.has(edge.id) && !this.route ? `<line class="hw-glow" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke-width="${look.width + 7}"/>` : "";
    const width = ["array", "p2p"].includes(kind) ? 1.8 : look.width;
    return `${glow}<line class="hw-link hw-${kind}${dim}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke-width="${width}"/>`
      + `<line class="hw-hit" data-edge="${escapeHtml(edge.id)}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"><title>${escapeHtml(edge.rows.map((row) => row.filter(Boolean).join(": ")).join("\n"))}</title></line>`;
  }

  labelHtml(edge, touch) {
    if (edge.kind === "array") return "";
    const from = this.places.get(edge.from); const to = this.places.get(edge.to);
    if (!from || !to) return "";
    const [x1, y1] = HardwareBoard.rim(from, to); const [x2, y2] = HardwareBoard.rim(to, from);
    const [top, bottom, measured = ""] = HardwareBoard.label(edge);
    const width = Math.max(top.length * 6.4, bottom.length * 6.8, measured.length * 6.4) + 18;
    const height = measured ? 46 : bottom ? 32 : 20;
    // While a route is shown, orange is its narrowest hop alone: the advice's «!» steps aside until the route is taken away.
    const flag = this.flagged.has(edge.id) && !this.route;
    const marks = this.route ? this.routeMarks(edge.id, this.route.edges.has(edge.id)) : touch.has(edge.id) ? " hw-on" : "";
    return `<g class="hw-label${flag ? " hw-flag" : ""}${marks}" data-edge="${escapeHtml(edge.id)}" data-t="hardware-link" data-t-id="${escapeHtml(edge.id)}" transform="translate(${(x1 + x2) / 2} ${(y1 + y2) / 2})">`
      + `<rect x="${-width / 2}" y="${-height / 2}" width="${width}" height="${height}" rx="7"/>`
      + `<text x="0" y="${-height / 2 + 13}" text-anchor="middle">${escapeHtml(top)}</text>`
      + (bottom ? `<text class="hw-speed" x="0" y="${-height / 2 + 27}" text-anchor="middle">${escapeHtml(bottom)}</text>` : "")
      + (measured ? `<text class="hw-measured" x="0" y="${-height / 2 + 41}" text-anchor="middle">${escapeHtml(measured)}</text>` : "")
      + (flag ? `<g class="hw-bang" transform="translate(${-width / 2} ${-height / 2})"><title>${escapeHtml(this.flagged.get(edge.id) || "")}</title>`
        + `<circle r="8"/><text x="0" y="4" text-anchor="middle">!</text></g>` : "")
      + "</g>";
  }

  nodeHtml(node) {
    const place = this.places.get(node.id);
    if (!place) return "";
    const { x, y, w, h } = place;
    const ends = this.route ? [this.route.from, this.route.to] : this.drag ? [this.drag.from] : [];
    const chosen = (node.id === this.chosen ? " hw-chosen" : "") + (ends.includes(node.id) ? " hw-end" : "")
      + (this.route ? this.routeMarks(node.id, this.route.nodes.has(node.id)).replace(" hw-on", "") : "");
    const words = node.blocks ? HardwareBoard.blocksHtml(node, place)
      : `<text class="hw-title" x="${x + 12}" y="${y + h / 2 - 1}">${escapeHtml(HardwareBoard.cut(node.title, HardwareBoard.TITLE_FITS))}</text>`
        + `<text class="hw-sub" x="${x + 12}" y="${y + h / 2 + 15}">${escapeHtml(HardwareBoard.cut(node.sub, HardwareBoard.SUB_FITS))}</text>`;
    return `<g class="hw-node hw-${escapeHtml(node.role)}${chosen}" data-node="${escapeHtml(node.id)}" data-t="hardware-node" data-t-id="${escapeHtml(node.id)}" tabindex="0" role="button" aria-label="${escapeHtml(node.title)}">`
      + `<rect class="hw-box" x="${x}" y="${y}" width="${w}" height="${h}" rx="9"/>`
      + `<text class="hw-tag" x="${x + w - 10}" y="${y + 15}" text-anchor="end">${escapeHtml(node.tag || "")}</text>`
      + words + this.badgeHtml(node, place) + "</g>";
  }

  /** The slot a part sits in (issue #118), on its box's bottom edge at the right, below its second line: written by hand or named by the
   *  reference, coloured as the panel's chip of where it came from. Nothing for a part whose slot nobody named. */
  badgeHtml(node, { x, y, w, h }) {
    const chosen = this.slots.get(node.id);
    if (!chosen) return "";
    const words = HardwareBoard.cut(chosen.slot, HardwareBoard.BADGE_FITS);
    const width = Math.round(words.length * HardwareBoard.BADGE_LETTER + 14);
    const source = chosen.source === "table" ? "table" : "hand";
    return `<g class="hw-slot-badge hw-slot-badge-${source}" data-t="hardware-slot-badge" data-t-id="${escapeHtml(node.id)}" data-t-state="${source}">`
      + `<rect x="${x + w - width - 10}" y="${y + h - 9}" width="${width}" height="18" rx="9"/>`
      + `<text x="${x + w - width / 2 - 10}" y="${y + h + 4}" text-anchor="middle">${escapeHtml(words)}</text></g>`;
  }

  /** A chip's box: its name on top, and inside it its processor, graphics and neural engine, each with its cores where the chip said them. */
  static blocksHtml(node, { x, y, w }) {
    const { BLOCK_H, BLOCK_GAP } = HardwareBoard;
    return `<text class="hw-title" x="${x + 12}" y="${y + 24}">${escapeHtml(HardwareBoard.cut(node.title, HardwareBoard.TITLE_FITS))}</text>`
      + node.blocks.map(([title, sub], at) => {
        const top = y + 36 + at * (BLOCK_H + BLOCK_GAP);
        return `<g class="hw-block"><rect x="${x + 10}" y="${top}" width="${w - 20}" height="${BLOCK_H}" rx="6"/>`
          + `<text class="hw-block-title" x="${x + 20}" y="${top + (sub ? 17 : 25)}">${escapeHtml(title)}</text>`
          + (sub ? `<text class="hw-sub" x="${x + 20}" y="${top + 32}">${escapeHtml(HardwareBoard.cut(sub, HardwareBoard.SUB_FITS))}</text>` : "")
          + "</g>";
      }).join("");
  }

  html() {
    const board = this.places.get("board");
    const touch = this.touching();
    const edges = this.facts.edges;
    return `<svg class="hw-board" data-t="hardware-board" viewBox="0 0 ${board.w} ${board.h}" width="${board.w}" role="group" aria-label="${escapeHtml(t("hardwarePageTitle"))}">`
      + edges.map((edge) => this.edgeHtml(edge, touch)).join("")
      + this.facts.nodes.map((node) => this.nodeHtml(node)).join("")
      + edges.map((edge) => this.labelHtml(edge, touch)).join("")
      + this.dragHtml()
      + "</svg>";
  }

  /** The line from the part a drag started on to where the pointer is. It takes no clicks, so the part under the pointer stays found. */
  dragHtml() {
    const from = this.drag && this.places.get(this.drag.from);
    if (!from) return "";
    const [x1, y1] = [from.x + from.w / 2, from.y + from.h / 2];
    const [x2, y2] = this.drag.at || [x1, y1];
    return `<line class="hw-drag" id="hwDragLine" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`;
  }
}
