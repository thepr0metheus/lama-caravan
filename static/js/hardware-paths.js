// The paths under the board of the hardware page (the owner's choice «А + пути из Б», issue #109): how fast a model comes from a disk to a card,
// how a card reads layers left in RAM, how two cards reach each other, how the cores read memory, how a model comes over the network. A path goes
// as fast as its narrowest hop, and that hop is named. A hop whose speed is not known makes the path not known: never a guess. And the advice: what
// the machine's own figures say could go faster. On a Mac built on one chip the graphics read the model from the one memory, and a disk on a
// Thunderbolt port is a path of its own.
import { t } from "./i18n.js";
import { DecodeSpeed } from "./decode-speed.js";
import { HardwareFacts } from "./hardware-facts.js";
import { HardwareSpeeds } from "./hardware-speeds.js";

export class HardwarePaths {
  /** The size of the model a path's time is told for, GB. */
  static MODEL_GB = 20;

  constructor(facts) { this.facts = facts; }

  /** The model a path's time is told for: MODEL_GB, or on one chip as much as its graphics may take, when that is less. */
  modelGb() {
    const share = this.facts.memory?.shareBytes;
    return share > 0 ? Math.max(1, Math.min(HardwarePaths.MODEL_GB, Math.floor(share / 2 ** 30))) : HardwarePaths.MODEL_GB;
  }

  /** The link a part hangs by: the edge that ends at it. */
  uplink(id) { return this.facts.edges.find((edge) => edge.to === id && edge.kind !== "array" && edge.kind !== "p2p") || null; }

  /** The cards, the one with the widest link first. */
  cards() {
    return this.facts.ofRole("card").map((node) => ({ node, ...this.cardHop(node) }))
      .sort((one, other) => (other.gbs || 0) - (one.gbs || 0));
  }

  /** A card as a hop: what was measured of its link to the memory, else what its link works at. */
  cardHop(node) {
    const link = this.uplink(node.id);
    return link?.measured ? { name: node.title, gbs: link.measured.gbs, source: "measured" } : { name: node.title, gbs: link?.gbs ?? null, source: "seen" };
  }

  /** What a disk reads at: what was measured; else its rated reading, never more than its link carries. Not known without either. */
  diskRead(node) {
    if (node.measured) return { gbs: node.measured.gbs, source: "measured", cap: null };
    return this.rated(node, "read");
  }

  /** What a disk writes at: its rated writing, never more than its link carries. Not known without it: nothing measures a write. */
  diskWrite(node) { return this.rated(node, "write"); }

  /** A disk's passport figure (`way`: read | write) under what its link carries. */
  rated(node, way) {
    const link = this.uplink(node.id)?.gbs ?? null;
    const rated = node.passport?.[way] || null;
    if (!rated) return { gbs: null, source: "unknown", cap: link };
    return { gbs: link ? Math.min(rated, link) : rated, source: node.passport.source, cap: link };
  }

  /** How an array's figure comes from its members' (issue #118). RAID 0 stripes the data: its members read and write side by side, each its
   *  share, so it goes at its slowest member's pace times their number. RAID 1 mirrors it: a stream is read from one member and a write goes
   *  to all of them at once, so it reads and writes like its slowest member. `together`: the members work at once, and those behind one
   *  chipset share its link to the processor; `adds`: their paces add up. Any other level, and LVM, lays the data out in a way this page
   *  does not work out: not known, never a guess. */
  static ARRAY_RULES = {
    raid0: { name: "striped", read: { together: true, adds: true }, write: { together: true, adds: true } },
    raid1: { name: "mirrored", read: { together: false, adds: false }, write: { together: true, adds: false } },
  };

  /** What an array reads at: what was measured; else what its members read, by its level's rule (`worked`, kept beside a measurement for the
   *  array's panel). `why` tells a path that the level's rule is what is missing. */
  arrayRead(node) {
    const worked = this.arrayFigure(node, "read", (member) => (member.role === "array" ? this.arrayRead(member) : this.diskRead(member)));
    if (node.measured) return { gbs: node.measured.gbs, source: "measured", worked, why: "" };
    return { gbs: worked.gbs, source: worked.source, worked, why: worked.missing === "rule" ? t("hardwareArrayPathUnknown") : "" };
  }

  /** What an array writes at: its members' rated writing, by its level's rule. */
  arrayWrite(node) {
    return this.arrayFigure(node, "write", (member) => (member.role === "array" ? this.arrayWrite(member) : this.diskWrite(member)));
  }

  /** What its members' links pass, by its level's rule for reading: the frame an array's reading stands in. */
  arrayLinks(node) {
    return this.arrayFigure(node, "read", (member) => (member.role === "array" ? this.arrayLinks(member)
      : { gbs: this.uplink(member.id)?.gbs ?? null, source: "seen" }));
  }

  /** The members of an array, as the board links them: its disks, or the arrays it is built of. A disk the board does not draw has no
   *  edge: arrayFigure counts these against the disks the scout named, so none goes missing unsaid. */
  arrayMembers(node) {
    return this.facts.edges.filter((edge) => edge.from === node.id && edge.kind === "array").map((edge) => this.facts.node(edge.to)).filter(Boolean);
  }

  /** The chipsets' links the members share on their way to the processor — the one into the processor and any between two chipsets — each
   *  with the members behind it and the share each gets. */
  shares(members) {
    const behind = new Map();
    for (const member of members) {
      for (const link of this.facts.chainUp(member.id).filter((edge) => edge.shared)) behind.set(link, [...(behind.get(link) || []), member]);
    }
    return [...behind].map(([link, under]) => ({ link, members: under, each: link.gbs > 0 ? link.gbs / under.length : null }));
  }

  /** An array's figure from what `each` says of its members (`{gbs, source}`), by its level's rule for `way` (read | write): the `rule`
   *  (striped | mirrored | unknown), each member's figure, the slowest one, the `pace` each member goes at, and the shared link that `held`
   *  them back when one does. Not known, with `missing` saying why: the level's rule (`rule`), a disk of the array not on the board
   *  (`unseen`), a member's figure (`member`), the speed of a link the members share (`link`). */
  arrayFigure(node, way, each) {
    const level = HardwarePaths.ARRAY_RULES[String(node.array?.level || "").toLowerCase()];
    const members = this.arrayMembers(node);
    const figures = members.map((member) => ({ member, ...each(member) }));
    const shares = level?.[way].together ? this.shares(members) : [];
    const missing = !level ? "rule" : !members.length || members.length !== (node.array?.disks || []).length ? "unseen"
      : figures.some((figure) => !(figure.gbs > 0)) ? "member" : shares.some((share) => !(share.each > 0)) ? "link" : "";
    const rule = level?.name || "unknown";
    if (missing) return { gbs: null, source: "unknown", rule, missing, figures, slowest: null, pace: null, held: null };
    const slowest = Math.min(...figures.map((figure) => figure.gbs));
    const held = shares.filter((share) => share.each < slowest).sort((one, other) => one.each - other.each)[0] || null;
    const pace = held ? held.each : slowest;
    const source = ["measured", "hand", "table"].find((kind) => figures.some((figure) => figure.source === kind)) || figures[0].source;
    return { gbs: level[way].adds ? pace * members.length : pace, source, rule, missing, figures, slowest, pace, held };
  }

  /** Where models can come from: the arrays, then the disks in none, each with what it reads at. */
  sources() {
    const inArrays = new Set(this.facts.edges.filter((edge) => edge.kind === "array").map((edge) => edge.to));
    const arrays = this.facts.ofRole("array").map((node) => ({ node, read: this.arrayRead(node) }));
    const disks = this.facts.nodes.filter((node) => node.passport !== undefined && !inArrays.has(node.id)).map((node) => ({ node, read: this.diskRead(node) }));
    // A disk nothing is mounted from holds no model to load.
    return [...arrays, ...disks].filter(({ node }) => node.mounted);
  }

  /** A path: its hops `{name, gbs, source}`, its speed (the narrowest hop's, or null when one is not known), which hop that is, and what it means;
   *  `unknown` says what to do when a hop is not known (by default: write the disk's rated speed). */
  static path(key, title, hops, effect, unknown = "") {
    const known = hops.every((hop) => hop.gbs > 0);
    const gbs = known ? Math.min(...hops.map((hop) => hop.gbs)) : null;
    const narrowest = known && hops.length > 1 ? hops.findIndex((hop) => hop.gbs === gbs) : -1;
    return { key, title, hops, gbs, narrowest, effect: known ? effect(gbs) : unknown || t("hardwarePathUnknown") };
  }

  /** "about 6 s", "about 2 min 51 s" for a model of `gb`. */
  static loadTime(gbs, gb = HardwarePaths.MODEL_GB) {
    const seconds = HardwareSpeeds.seconds(gb, gbs);
    if (seconds === null) return "";
    if (seconds < 90) return t("hardwareSeconds", { n: Math.max(1, Math.round(seconds)) });
    const minutes = Math.floor(seconds / 60);
    return t("hardwareMinutes", { m: minutes, s: Math.round(seconds - minutes * 60) });
  }

  /** The memory as a hop: what the cores measured of it, when they did — a path goes at what was measured, the worked-out figure stands on the
   *  link — else its worked-out figure. */
  ramHop() {
    const memory = this.facts.memory || {};
    const copied = this.facts.measured("memory");
    return copied ? { name: memory.name || "RAM", gbs: copied.gbs, source: "measured" }
      : { name: memory.name || "RAM", gbs: memory.gbs || null, source: memory.source || "unknown" };
  }

  list() {
    const memory = this.facts.memory || {};
    const ram = this.ramHop();
    const cards = this.cards();
    const gb = this.modelGb();
    const load = (gbs) => t("hardwarePathLoadEffect", { gb, time: HardwarePaths.loadTime(gbs, gb) });
    const paths = [];
    for (const { node, read } of this.sources()) {
      const source = { name: node.title, gbs: read.gbs, source: read.source };
      const card = cards[0];
      const hops = card ? [source, ram, this.cardHop(card.node)] : [source, ram];
      const title = card ? t("hardwarePathLoad", { source: node.title, card: card.node.title }) : t("hardwarePathLoadRam", { source: node.title });
      paths.push(HardwarePaths.path(`load:${node.id}`, title, hops, load, read.why));
    }
    for (const card of cards) {
      paths.push(HardwarePaths.path(`layers:${card.node.id}`, t("hardwarePathLayers", { card: card.node.title }),
        [ram, this.cardHop(card.node)], () => t("hardwarePathLayersEffect")));
    }
    for (const edge of this.facts.edges.filter((each) => each.kind === "p2p")) {
      const [one, other] = [this.facts.node(edge.from), this.facts.node(edge.to)];
      const hops = [this.cardHop(one)];
      if (!edge.direct) hops.push({ ...ram, name: t("hardwarePathThroughRam") });
      hops.push(this.cardHop(other));
      paths.push(HardwarePaths.path(`pair:${edge.id}`, `${one.title} ↔ ${other.title}`, hops,
        () => (edge.direct ? t("hardwarePathPairDirect") : t("hardwarePathPairThrough"))));
    }
    const cores = () => t(ram.source === "measured" ? "hardwarePathCoresMeasured" : "hardwarePathCoresEffect");
    // The graphics read the one memory by their own way: what the processor's cores copied is not their pace, Apple's figure is.
    const graphics = { name: memory.name || "RAM", gbs: memory.gbs || null, source: memory.source || "unknown" };
    paths.push(this.facts.isChip() ? this.chipPath(graphics, gb) : HardwarePaths.path("cores", t("hardwarePathCores"), [ram], cores));
    for (const node of this.facts.nodes.filter((each) => each.nic?.speedMbps > 0 || (each.nic && each.measured))) {
      const net = node.measured ? { name: t("hardwarePathNetwork", { nic: node.nic.name }), gbs: node.measured.gbs, source: "measured" }
        : { name: t("hardwarePathNetwork", { nic: node.nic.name }), gbs: HardwareSpeeds.network(node.nic.speedMbps), source: "seen" };
      paths.push(HardwarePaths.path(`net:${node.id}`, t("hardwarePathNetworkTitle", { nic: node.nic.name }), [net, ram], load));
    }
    for (const node of this.facts.nodes.filter((each) => each.ports)) {
      const port = { name: node.portName, gbs: this.uplink(node.id)?.gbs ?? null, source: "seen" };
      paths.push(HardwarePaths.path(`port:${node.id}`, t("hardwarePathPort", { kind: node.portName }), [port, ram],
        (gbs) => (node.used ? load(gbs) : t("hardwarePathPortEmpty"))));
    }
    return paths;
  }

  /** On one chip the graphics read the model straight from the one memory, no PCIe on the way: a token reads the whole model once. */
  chipPath(ram, gb) {
    return HardwarePaths.path("chip", t("hardwarePathChip"), [ram], (gbs) => t("hardwarePathChipEffect", { gb, tps: DecodeSpeed.said(gbs / gb) }),
      t("hardwarePathChipUnknown"));
  }
}

/** The way between any two parts, dragged one onto the other on the board (#118, the owner's choice 2А): from the first part up its links to
 *  the processor, through the memory, and down the links to the second — data between two devices goes through the memory, unless two cards
 *  reach each other directly. A part that was measured goes at what was measured all the way to the memory: a disk read past the cache, a
 *  card's copies and the network's pull went through the links on the way. An array goes at what it reads at: its disks share the work, so
 *  their links are not hops one after another. A hop not known makes the route not known, and the narrowest hop is named. Each hop says where
 *  it stands on the board (`at`: a link or a part), so the board can frame it. */
export class HardwareRoute {
  constructor(facts) {
    this.facts = facts;
    this.paths = new HardwarePaths(facts);
  }

  /** Whether a route may start or end at a part: anything but a chipset or a bridge, which only pass data on. */
  static endpoint(node) { return Boolean(node) && node.role !== "switch"; }

  /** The links from a part up to the processor (`HardwareFacts.chainUp`); an array's are its own links to its disks and theirs, each once. */
  climb(id) {
    if (this.facts.node(id)?.role === "array") {
      const all = new Map();
      for (const edge of this.facts.edges.filter((each) => each.from === id && each.kind === "array")) {
        all.set(edge.id, edge);
        for (const up of this.climb(edge.to)) all.set(up.id, up);
      }
      return [...all.values()];
    }
    return this.facts.chainUp(id);
  }

  /** A part's own pace, before its links: an array's or a disk's reading, a network card's link, a card's measured copies; null when the part
   *  has none of its own (an unmeasured card goes at its link, a port at its line). */
  own(node) {
    if (node.role === "array") return { ...this.paths.arrayRead(node), name: node.title, at: node.id };
    if (node.passport !== undefined) return { ...this.paths.diskRead(node), name: node.title, at: node.id };
    if (node.role === "card") {
      const hop = this.paths.cardHop(node);
      return hop.source === "measured" ? { ...hop, at: this.paths.uplink(node.id)?.id || node.id } : null;
    }
    if (!node.nic) return null;
    const name = t("hardwarePathNetwork", { nic: node.nic.name });
    if (node.measured) return { name, gbs: node.measured.gbs, source: "measured", at: node.id };
    const gbs = node.nic.speedMbps > 0 ? HardwareSpeeds.network(node.nic.speedMbps) : null;
    return gbs ? { name, gbs, source: "seen", at: node.id } : { name: t("hardwareRouteNoLink", { nic: node.nic.name }), gbs: null, source: "unknown", at: node.id };
  }

  /** A link as a hop, named by the part it leads to: what was measured of it, else what it works at. */
  linkHop(edge) {
    const name = [this.facts.node(edge.to)?.title, edge.words].filter(Boolean).join(" · ");
    return edge.measured ? { name, gbs: edge.measured.gbs, source: "measured", at: edge.id } : { name, gbs: edge.gbs ?? null, source: edge.source, at: edge.id };
  }

  /** The hops from a part to the memory: what was measured of it, the whole way; else its own pace and then each link up. None for the memory
   *  and the processor themselves. */
  side(id) {
    const node = this.facts.node(id);
    if (!node || id === "ram" || id === "cpu") return [];
    const own = this.own(node);
    if (own?.source === "measured" || node.role === "array") return own ? [own] : [];
    const links = this.climb(id).filter((edge) => edge.kind !== "memory").map((edge) => this.linkHop(edge));
    return own ? [own, ...links] : links;
  }

  /** The route from one part to another: a path (`HardwarePaths.path`) with its ends, the links it takes and the parts it passes; null when one
   *  of the two cannot be an end. */
  between(from, to) {
    const one = this.facts.node(from); const other = this.facts.node(to);
    if (from === to || !HardwareRoute.endpoint(one) || !HardwareRoute.endpoint(other)) return null;
    const pair = this.facts.edges.find((edge) => edge.kind === "p2p" && edge.direct && new Set([edge.from, edge.to, from, to]).size === 2) || null;
    const memory = this.facts.edges.find((edge) => edge.kind === "memory") || null;
    const card = (node) => ({ ...this.paths.cardHop(node), at: this.paths.uplink(node.id)?.id || node.id });
    const hops = pair ? [card(one), card(other)] : [...this.side(from), { ...this.paths.ramHop(), at: memory?.id || "ram" }, ...this.side(to).reverse()];
    const links = (pair ? [pair, this.paths.uplink(from), this.paths.uplink(to)] : [...this.climb(from), ...this.climb(to), memory]).filter(Boolean);
    const missing = [...new Set(hops.filter((hop) => !(hop.gbs > 0)).map((hop) => hop.name))].join(", ");
    const path = HardwarePaths.path(`route:${from}:${to}`, `${one.title} → ${other.title}`, hops, (gbs) => this.effect(one, other, gbs, pair),
      t("hardwareRouteUnknown", { hops: missing }));
    return { ...path, from, to, edges: new Set(links.map((edge) => edge.id)), nodes: new Set([from, to, ...links.flatMap((edge) => [edge.from, edge.to])]) };
  }

  /** What a route's speed means: a model loaded from a disk, over the network or from what a port holds, two cards reaching each other, a card
   *  reading layers left in the memory, the cores reading it; between two other devices, that the data goes through the memory. Nothing more
   *  to say of the rest. */
  effect(one, other, gbs, pair) {
    const gb = this.paths.modelGb();
    const load = () => t("hardwarePathLoadEffect", { gb, time: HardwarePaths.loadTime(gbs, gb) });
    const source = (node) => node.role === "array" || node.passport !== undefined || Boolean(node.nic);
    const takes = (node) => ["card", "ram", "cpu"].includes(node.role);
    const roles = new Set([one.role, other.role]);
    const port = [one, other].find((node) => node.ports);
    if (port) return port.used ? load() : t("hardwarePathPortEmpty");
    if ((source(one) && takes(other)) || (source(other) && takes(one))) return load();
    if (one.role === "card" && other.role === "card") return t(pair ? "hardwarePathPairDirect" : "hardwarePathPairThrough");
    if (roles.has("ram") && roles.has("card")) return t("hardwarePathLayersEffect");
    if (roles.has("ram") && roles.has("cpu")) return t(this.paths.ramHop().source === "measured" ? "hardwarePathCoresMeasured" : "hardwarePathCoresEffect");
    return roles.has("ram") || roles.has("cpu") ? "" : t("hardwareRouteViaMemory");
  }
}

/** What the machine's own figures say could go faster: each advice names the part and the link it stands on. */
export class HardwareAdvice {
  constructor(facts) { this.facts = facts; }

  list() { return [this.memory(), ...this.network(), ...this.cards(), ...this.shared(), ...this.unseenDisks(), this.unified()].filter(Boolean); }

  /** Modules sold faster than they run: a profile (EXPO, XMP) left off in the firmware. */
  memory() {
    const m = this.facts.memory;
    if (!m?.rated || !Number.isFinite(m.mts) || m.rated <= m.mts || !m.gbs) return null;
    return { id: "memory", node: "ram", edge: "cpu~ram", title: t("hardwareHintMemoryTitle", { now: m.mts, rated: m.rated }),
             text: t("hardwareHintMemoryText", { now: m.mts, rated: m.rated, gbs: HardwareSpeeds.said(m.gbs), ratedGbs: HardwareSpeeds.said(m.ratedGbs),
                                                 pct: Math.round((m.ratedGbs / m.gbs - 1) * 100) }) };
  }

  /** A network card whose link came up below what it takes: the cable or the switch's port. */
  network() {
    return this.facts.nodes.filter((node) => node.nic?.speedMbps > 0 && node.nic.mostMbps > node.nic.speedMbps).map((node) => ({
      id: `net:${node.id}`, node: node.id, edge: this.facts.edgesOf(node.id)[0]?.id || "",
      title: t("hardwareHintNetTitle", { nic: node.nic.name, now: node.nic.speedMbps, most: node.nic.mostMbps }),
      text: t("hardwareHintNetText", { most: node.nic.mostMbps, now: node.nic.speedMbps }) }));
  }

  /** A card on fewer lanes than it takes, because its slot gives no more. */
  cards() {
    return this.facts.ofRole("card").map((node) => ({ node, edge: this.facts.edges.find((edge) => edge.to === node.id && edge.kind === "pcie") }))
      .filter(({ edge }) => edge?.width && edge.widthMax > edge.width && edge.slotWidth && edge.slotWidth < edge.widthMax)
      .map(({ node, edge }) => ({ id: `lanes:${node.id}`, node: node.id, edge: edge.id,
        title: t("hardwareHintLanesTitle", { card: node.title, width: edge.width, most: edge.widthMax }),
        text: t("hardwareHintLanesText", { slot: edge.slotWidth, gbs: HardwareSpeeds.said(edge.gbs),
                                           full: HardwareSpeeds.said(edge.gbs * (edge.widthMax / edge.width)) }) }));
  }

  /** A disk inside the chip whose maker's speed nobody wrote: it shows no line, so every path from it is "not known" until someone does. */
  unseenDisks() {
    return this.facts.nodes.filter((node) => node.inside && !node.passport && !node.measured).map((node) => ({
      id: `unseen:${node.id}`, node: node.id, edge: this.facts.edgesOf(node.id)[0]?.id || "",
      title: t("hardwareHintFabricTitle", { disk: node.title }), text: t("hardwareHintFabricText") }));
  }

  /** One memory for the processor, the graphics, the neural engine and the system: the graphics take only part of it, and a model must fit. */
  unified() {
    const m = this.facts.memory;
    if (!(m?.shareBytes > 0) || !(m.totalBytes > 0)) return null;
    return { id: "unified", node: "ram", edge: "cpu~ram", title: t("hardwareHintUnifiedTitle"),
             text: t("hardwareHintUnifiedText", { total: HardwareFacts.size(m.totalBytes, true), share: HardwareFacts.size(m.shareBytes, true, 1) }) };
  }

  /** A disk of an array behind a switch: it shares the switch's link to the processor with everything behind it. */
  shared() {
    const members = this.facts.edges.filter((edge) => edge.kind === "array").map((edge) => this.facts.node(edge.to)).filter((node) => node?.role === "behind");
    return members.map((node) => {
      const uplink = this.facts.uplinkToProcessor(node.id);
      return { id: `shared:${node.id}`, node: node.id, edge: uplink?.id || "",
               title: t("hardwareHintSharedTitle", { disk: node.title }),
               text: t("hardwareHintSharedText", { gbs: HardwareSpeeds.said(uplink?.gbs) || "?" }) };
    });
  }
}
