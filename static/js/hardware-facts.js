// What a machine is made of, as the hardware page draws it (issue #109): the scout's reading (GET /api/fleet/hardware) turned into parts and the
// links between them, each figure with where it came from. The PCI tree decides where a part stands: on a root port it is on the processor; behind
// a switch (a chipset) it shares the switch's link to the processor with all behind it. A part the scout did not tell is not drawn, and a figure
// it did not tell is "not known": an absence never stands as a zero. What the machine measured («Замерить», machine_measure.rs) stands beside
// what is worked out, by part, with when.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { HardwarePassports, HardwareSpeeds } from "./hardware-speeds.js";
import { DecodeSpeed } from "./decode-speed.js";
import { refusalSaid } from "./utils.js";

export class HardwareFacts {
  /** A device's kind by the first two bytes of its class code: the kinds the page draws. */
  static KINDS = { "0x0300": "card", "0x0302": "card", "0x0380": "card", "0x0108": "nvme", "0x0106": "sata", "0x0c03": "usb",
                   "0x0200": "lan", "0x0280": "wifi", "0x0604": "bridge", "0x0403": "sound" };
  /** The words lspci adds to a chipset's upstream port, and the makers' suffixes, that a short name does without. */
  static NAME_TAILS = [/ PCIe Switch Upstream Port$/i, / Upstream Port$/i, /\s+\d+-Core Processor$/i, /\s+Processor$/i];
  static MAKER_TAILS = /,?\s+(Corporation|Corp\.?|Inc\.?|Co\.?,? Ltd\.?|Ltd\.?|Technology|Semiconductor|Electronics|Computer)(\s.*)?$/i;

  constructor(answer = {}) {
    this.hostId = String(answer?.hostId || "");
    this.hardware = answer?.hardware && typeof answer.hardware === "object" ? answer.hardware : {};
    this.notes = answer?.notes && typeof answer.notes === "object" ? answer.notes : {};
    this.measures = answer?.measures && typeof answer.measures === "object" ? answer.measures : {};
    const pci = Array.isArray(this.hardware.pci) ? this.hardware.pci : [];
    this.devices = new Map(pci.map((device) => [device.address, device]));
    this.below = new Map();
    for (const device of pci) if (device.parent) this.below.set(device.parent, [...(this.below.get(device.parent) || []), device]);
    const cards = Array.isArray(this.hardware.cards?.cards) ? this.hardware.cards.cards : [];
    this.cardInfo = new Map(cards.map((card) => [card.address, card]));
    this.nodes = [];
    this.edges = [];
    if (this.isRead()) {
      this.build();
      this.addMeasured();
    }
  }

  /** Whether the scout told its hardware; when not, `error()` says why. */
  isRead() { return this.hardware.ok === true; }
  /** Whether the machine is one chip with one memory (a Mac on Apple's own chip): HardwareChipFacts says yes. */
  isChip() { return false; }
  error() { return String(refusalSaid(this.hardware) || ""); }

  kind(device) { return HardwareFacts.KINDS[String(device?.classCode || "").slice(0, 6)] || "other"; }
  note(key) { const kept = this.notes[key]; return kept && typeof kept === "object" ? kept : {}; }
  node(id) { return this.nodes.find((node) => node.id === id) || null; }
  edgesOf(id) { return this.edges.filter((edge) => edge.from === id || edge.to === id); }
  ofRole(role) { return this.nodes.filter((node) => node.role === role); }

  /** "Advanced Micro Devices, Inc. [AMD]" is "AMD"; "Samsung Electronics Co Ltd" is "Samsung". */
  static maker(vendor) {
    const text = String(vendor || "").trim();
    const bracket = text.match(/\[([^\]]+)\]/);
    if (bracket) return bracket[1];
    return text.replace(HardwareFacts.MAKER_TAILS, "").trim();
  }

  /** A part's name without what every name of its kind carries. */
  static short(name) { return HardwareFacts.NAME_TAILS.reduce((text, tail) => text.replace(tail, ""), String(name || "").trim()); }

  /** "64 GB" of memory (GiB, as memory is sold), "500 GB" or "1.0 TB" of a disk (decimal, as disks are); with `digits`, "10.7 GB". */
  static size(bytes, binary = false, digits = 0) {
    if (!(Number(bytes) > 0)) return "";
    const gb = Number(bytes) / (binary ? 2 ** 30 : 1e9);
    if (gb >= 999.5) return t("hardwareSizeTb", { n: (gb / 1000).toFixed(1) });
    return t("hardwareSizeGb", { n: String(digits ? Number(gb.toFixed(digits)) : Math.round(gb)) });
  }

  /** "15/11, 14:20": when a measurement was taken, short, in the page's language (the one rule, i18n-data.js Dating). */
  static when(epoch) {
    return Dating.of(lang).numeric(epoch);
  }

  /** What the machine measured of `part` (`disk:<name>`, `memory`, `network:<card>`), or null: a figure of nothing is no measurement. */
  measured(part) {
    const kept = this.measures[part];
    return kept && typeof kept === "object" && Number(kept.gbs) > 0 ? kept : null;
  }

  /** The measurements, each on its part: a disk or an array reads at what was measured, the memory's link and a network card carry theirs.
   *  A part measured shows it first under its name: the board cuts long words. */
  addMeasured() {
    for (const node of this.nodes) {
      const name = node.array?.name || node.disk || "";
      const kept = node.nic?.name ? this.measured(`network:${node.nic.name}`) : name ? this.measured(`disk:${name}`) : null;
      if (!kept) continue;
      node.measured = kept;
      const words = { gbs: HardwareSpeeds.said(kept.gbs), when: HardwareFacts.when(kept.at) };
      node.facts = [HardwareFacts.fact(t(node.nic ? "hardwareMeasuredPull" : "hardwareMeasuredRead", words), "measured"), ...(node.facts || [])];
      node.sub = [t("hardwareMeasuredShort", words), node.sub].filter(Boolean).join(" · ");
    }
    const memory = this.measured("memory");
    const link = this.edges.find((edge) => edge.id === "cpu~ram");
    if (memory && link) {
      link.measured = memory;
      link.rows = [...link.rows, [t("hardwareLinkMeasured"), `${t("hardwareGbs", { n: HardwareSpeeds.said(memory.gbs) })} · ${HardwareFacts.when(memory.at)}`]];
    }
    // A card's figure is its link's: the memory to the card on the label, both ways in the panel and in the card's own facts.
    for (const node of this.ofRole("card")) {
      const kept = node.address ? this.measured(`card:${node.address}`) : null;
      const edge = this.edges.find((each) => each.to === node.id && each.kind === "pcie");
      if (!kept || !edge) continue;
      const words = { gbs: HardwareSpeeds.said(kept.gbs), back: HardwareSpeeds.said(kept.fromCardGbs) || "?", when: HardwareFacts.when(kept.at) };
      node.measured = kept;
      edge.measured = kept;
      node.facts = [HardwareFacts.fact(t("hardwareMeasuredCard", words), "measured"), ...(node.facts || [])];
      edge.rows = [...edge.rows, [t("hardwareLinkMeasured"), t("hardwareMeasuredCardRow", words)]];
    }
  }

  /** A fact line: what it says, and where it came from (`seen`, `table`, `hand`, `measured`, `unknown`). */
  static fact(words, source = "seen") { return { words, source }; }

  build() {
    this.addProcessor();
    this.addMemory();
    for (const device of this.devices.values()) this.addDevice(device);
    this.addSataDisks();
    this.addArrays();
    this.addPeers();
  }

  addProcessor() {
    const cpu = this.hardware.processor || {};
    const board = this.hardware.board || {};
    const facts = [];
    if (cpu.cores && cpu.threads) facts.push(HardwareFacts.fact(t("hardwareCoresThreads", { cores: cpu.cores, threads: cpu.threads })));
    if (cpu.l3Groups) facts.push(HardwareFacts.fact(t("hardwareL3Groups", { n: cpu.l3Groups })));
    for (const device of this.devices.values()) {
      if (this.kind(device) === "card" && !this.isDiscrete(device)) {
        facts.push(HardwareFacts.fact(t("hardwareBuiltInGraphics", { name: HardwareFacts.maker(device.vendor) || device.address })));
      }
    }
    const boardWords = [board.maker && HardwareFacts.maker(board.maker), board.name].filter(Boolean).join(" ");
    if (boardWords) facts.push(HardwareFacts.fact(t("hardwareBoard", { name: boardWords, firmware: board.firmware?.version || "?" })));
    const title = HardwareFacts.short(cpu.model) || t("hardwareProcessor");
    this.nodes.push({ id: "cpu", role: "cpu", tag: "CPU", title, sub: facts[0]?.words || "", facts, editable: [] });
  }

  /** The memory: its channels (the banks that hold a module), the speed it runs at and the speed its modules are sold at. */
  addMemory() {
    const memory = this.hardware.memory;
    const modules = Array.isArray(memory?.modules) ? memory.modules : [];
    const facts = [];
    let gbs = null; let rated = null; let ratedSource = "unknown";
    if (modules.length) {
      const total = modules.reduce((sum, module) => sum + (Number(module.sizeBytes) || 0), 0);
      const banks = new Set(modules.map((module) => module.bank).filter(Boolean));
      const mts = Math.min(...modules.map((module) => Number(module.configuredMts) || Infinity));
      gbs = banks.size && Number.isFinite(mts) ? HardwareSpeeds.memory(banks.size, mts) : null;
      const passports = modules.map((module) => HardwarePassports.module(module.part, this.note(`memory:${module.part}`)));
      if (passports.every(Boolean)) {
        rated = Math.min(...passports.map((each) => each.mts));
        ratedSource = passports.some((each) => each.source === "hand") ? "hand" : "table";
      }
      facts.push(HardwareFacts.fact(t("hardwareMemoryRuns", { kind: modules[0].kind || "", channels: banks.size || "?",
        mts: Number.isFinite(mts) ? mts : "?" })));
      for (const module of modules) {
        facts.push(HardwareFacts.fact(t("hardwareModule", { slot: [module.bank, module.slot].filter(Boolean).join(" · "),
          size: HardwareFacts.size(module.sizeBytes, true), part: [module.maker, module.part].filter(Boolean).join(" ") })));
      }
      if (Array.isArray(memory.empty) && memory.empty.length) facts.push(HardwareFacts.fact(t("hardwareEmptySlots", { n: memory.empty.length })));
      facts.push(rated ? HardwareFacts.fact(t("hardwareModulesRated", { mts: rated }), ratedSource)
        : HardwareFacts.fact(t("hardwareModulesRatedUnknown"), "unknown"));
      this.memory = { gbs, rated, ratedGbs: rated && banks.size ? HardwareSpeeds.memory(banks.size, rated) : null, mts, ratedSource,
                      parts: [...new Set(modules.map((module) => module.part).filter(Boolean))], name: "RAM", source: gbs ? "seen" : "unknown" };
      const title = t("hardwareMemoryTitle", { size: HardwareFacts.size(total, true) });
      this.nodes.push({ id: "ram", role: "ram", tag: "RAM", title, sub: facts[0].words, facts,
                        editable: this.memory.parts.map((part) => ({ key: `memory:${part}`, field: "ratedMts", label: t("hardwareNoteRated", { part }) })) });
    } else {
      this.memory = { gbs: null, rated: null, ratedGbs: null, mts: null, ratedSource: "unknown", parts: [], name: "RAM", source: "unknown" };
      this.nodes.push({ id: "ram", role: "ram", tag: "RAM", title: t("hardwareMemoryUnknown"), sub: "", editable: [],
                        facts: [HardwareFacts.fact(t("hardwareMemoryUnread"), "unknown")] });
    }
    this.edges.push({ id: "cpu~ram", from: "cpu", to: "ram", kind: "memory", words: t("hardwareMemoryLink", { channels: this.channels() }),
                      gbs, source: gbs ? "seen" : "unknown", rows: this.memoryRows() });
  }

  channels() { return new Set((this.hardware.memory?.modules || []).map((module) => module.bank).filter(Boolean)).size || "?"; }

  memoryRows() {
    const m = this.memory;
    const rows = [[t("hardwareLinkWorks"), m.gbs ? t("hardwareMtsGbs", { mts: m.mts, gbs: HardwareSpeeds.said(m.gbs) }) : t("hardwareNotKnown")]];
    if (m.rated) rows.push([t("hardwareLinkRated"), t("hardwareMtsGbs", { mts: m.rated, gbs: HardwareSpeeds.said(m.ratedGbs) })]);
    return rows;
  }

  /** A display device of its own: one that does not share its bus with the processor's own functions (an integrated one shares it with the
   *  processor's sound, crypto and USB), and hangs from a port. */
  isDiscrete(device) {
    if (!device.parent) return false;
    const [bus] = device.address.split(".");
    return [...this.devices.values()].every((other) => !other.address.startsWith(`${bus}.`) || ["card", "sound"].includes(this.kind(other)));
  }

  /** The ports up from a device to the processor: [its port, …, the root port]. */
  ports(device) {
    const chain = [];
    let at = this.devices.get(device.parent);
    while (at) { chain.push(at); at = this.devices.get(at.parent); }
    return chain;
  }

  /** The tree's levels alternate: a root port (a bridge on no port), then a device or a switch's upstream port, then the switch's downstream
   *  ports, then a device or the next switch's upstream port. A downstream port with a switch behind it holds bridges too: only the level says
   *  which is which. */
  isUpstream(device) {
    if (this.kind(device) !== "bridge" || !device.parent) return false;
    const port = this.devices.get(device.parent);
    return !!port && this.kind(port) === "bridge" && (!port.parent || this.isDownstream(port));
  }

  isDownstream(device) {
    const up = this.devices.get(device.parent);
    return this.kind(device) === "bridge" && !!up && this.isUpstream(up);
  }

  /** A switch: an upstream port with ports of its own. */
  isSwitch(device) { return this.isUpstream(device) && (this.below.get(device.address) || []).length > 0; }

  /** The switch a device stands behind, nearest first: the node it hangs from on the board, or the processor when none. */
  holder(device) {
    const up = this.ports(device).find((port) => this.isSwitch(port));
    return up ? `pci:${up.address}` : "cpu";
  }

  /** Everything at the far ends of a switch's ports. */
  endpointsOf(address) {
    return (this.below.get(address) || []).flatMap((port) => (this.below.get(port.address) || []));
  }

  addDevice(device) {
    const kind = this.kind(device);
    if (this.isSwitch(device)) return this.addSwitch(device);
    if (kind === "card" && this.isDiscrete(device)) return this.addCard(device);
    if (kind === "nvme") return this.addNvme(device);
    if (kind === "lan" || kind === "wifi") return this.addNic(device, kind);
    return null;
  }

  /** A switch with only USB behind it is a USB controller of its own (USB4); any other is a chipset, and its link up is shared. */
  addSwitch(device) {
    const ends = this.endpointsOf(device.address);
    const usb = ends.length > 0 && ends.every((end) => this.kind(end) === "usb");
    const name = HardwareFacts.short(device.device) || t("hardwareSwitch");
    const maker = HardwareFacts.maker(device.vendor);
    const id = `pci:${device.address}`;
    const role = usb ? "side" : "switch";
    const title = usb ? t("hardwareUsbController", { maker }) : [maker, name].filter(Boolean).join(" ");
    this.nodes.push({ id, role, tag: usb ? "USB" : t("hardwareSwitchTag"), title, sub: device.address, facts: [], editable: [], address: device.address });
    this.edges.push(this.pcieEdge(this.holder(device), id, device, { shared: !usb }));
    return id;
  }

  addCard(device) {
    const info = this.cardInfo.get(device.address);
    const name = String(info?.name || device.device || "").replace(/^NVIDIA (GeForce )?/i, "") || t("hardwareCard");
    const memory = DecodeSpeed.memoryOf({ name: info?.name || "" });
    const facts = [memory ? HardwareFacts.fact(t("hardwareCardMemory", { gbs: HardwareSpeeds.said(memory) }), "table")
      : HardwareFacts.fact(t("hardwareCardMemoryUnknown"), "unknown")];
    const id = `pci:${device.address}`;
    this.nodes.push({ id, role: "card", tag: "GPU", title: name, sub: facts[0].words, facts, address: device.address, index: info?.index ?? null,
                      memoryGbs: memory, editable: [HardwareFacts.slotNote(id, "x16")] });
    this.edges.push(this.pcieEdge(this.holder(device), id, device, { card: info }));
  }

  addNvme(device) {
    const disk = (this.hardware.storage?.disks || []).find((each) => each.bus === "nvme" && each.controller === device.address) || {};
    const model = disk.model || [HardwareFacts.maker(device.vendor), device.device].filter(Boolean).join(" ") || t("hardwareDisk");
    const id = `pci:${device.address}`;
    this.nodes.push({ id, role: this.holder(device) === "cpu" ? "side" : "behind", tag: "NVMe", title: model, address: device.address,
                      sub: [HardwareFacts.size(disk.sizeBytes), this.mountsOf(disk).join(", ")].filter(Boolean).join(" · "),
                      facts: this.diskFacts(disk, model), disk: disk.name || "", passport: HardwarePassports.disk(model, this.note(`disk:${model}`)),
                      mounted: this.mountsOf(disk).length > 0, editable: this.diskNotes(model, id) });
    this.edges.push(this.pcieEdge(this.holder(device), id, device, {}));
  }

  /** The network interface a card's driver made, or null when none names it. */
  nicOf(device) { return (this.hardware.network || []).find((each) => each.controller === device.address) || null; }

  /** Where a network card stands: on the processor's own lanes on the right, behind a chipset along the bottom. */
  nicRole(holder) { return holder === "cpu" ? "side" : "net"; }

  addNic(device, kind) {
    const nic = this.nicOf(device) || {};
    const maker = HardwareFacts.maker(device.vendor);
    const name = HardwareFacts.short(String(device.device || "").replace(/^(Ethernet|Wireless|Network) (Controller|Adapter) /i, ""));
    // A card lspci's list does not know is named by its maker and its kind: "Realtek" alone says nothing of what the part is.
    const title = [maker, name || t(kind === "wifi" ? "hardwareWifi" : "hardwareLan")].filter(Boolean).join(" ");
    const link = HardwareFacts.nicLink(nic, kind);
    const id = `pci:${device.address}`;
    const holder = this.holder(device);
    this.nodes.push({ id, role: this.nicRole(holder), tag: kind === "wifi" ? "Wi-Fi" : "LAN", title, sub: link.words, address: device.address,
                      facts: [link], nic, editable: [] });
    this.edges.push(this.pcieEdge(holder, id, device, {}));
  }

  /** A network card's link as a fact: its speed now (and the most it takes), or that it is up with no speed told (Wi-Fi), or down, or not
   *  known: a card that says no speed is not for that a card with no cable. */
  static nicLink(nic, kind) {
    const now = Number(nic.speedMbps) || null; const most = Number(nic.mostMbps) || null;
    if (!nic.name) return HardwareFacts.fact(t("hardwareNicNoDriver"), "unknown");
    if (now) return HardwareFacts.fact(most && most > now ? t("hardwareNicOf", { now, most }) : t("hardwareNicAt", { now }));
    if (nic.state === "up") return HardwareFacts.fact(t("hardwareNicUp"));
    if (nic.state === "down") return HardwareFacts.fact(t(kind === "wifi" ? "hardwareNicNoNetwork" : "hardwareNicDown"));
    return HardwareFacts.fact(t("hardwareNicUnknown"), "unknown");
  }

  /** The PCIe link of `device` from the part it hangs from: what the device takes, what its slot gives, what they work at, what it runs at now. */
  pcieEdge(from, to, device, { card = null, shared = false }) {
    const port = this.devices.get(device.parent) || {};
    const own = device.link || {};
    const slot = port.link || {};
    const deviceGen = card?.genCardMax || HardwareSpeeds.genOf(own.maxGts);
    const slotGen = card?.genSlotMax || HardwareSpeeds.genOf(slot.maxGts);
    const worksGen = card?.genMax || (deviceGen && slotGen ? Math.min(deviceGen, slotGen) : null);
    const width = Number(card?.widthNow || own.width) || null;
    const gbs = HardwareSpeeds.pcie(HardwareSpeeds.gtsOf(worksGen), width);
    const nowGts = card?.genNow ? HardwareSpeeds.gtsOf(card.genNow) : own.gts;
    const nowGbs = HardwareSpeeds.pcie(nowGts, width);
    const rows = [];
    const said = (gen, lanes) => (gen && lanes ? `${HardwareSpeeds.pcieWords(HardwareSpeeds.gtsOf(gen), lanes)} · ${t("hardwareGbs", { n: HardwareSpeeds.said(HardwareSpeeds.pcie(HardwareSpeeds.gtsOf(gen), lanes)) })}` : "");
    if (deviceGen && (card?.widthMax || own.maxWidth)) rows.push([t("hardwareLinkDevice"), said(deviceGen, card?.widthMax || own.maxWidth)]);
    if (slotGen && slot.maxWidth) rows.push([t("hardwareLinkSlot"), said(slotGen, slot.maxWidth)]);
    rows.push([t("hardwareLinkWorks"), gbs ? said(worksGen, width) : t("hardwareNotKnown")]);
    const asleep = nowGbs && gbs && nowGbs < gbs;
    if (nowGbs) rows.push([t("hardwareLinkNow"), `${HardwareSpeeds.pcieWords(nowGts, width)} · ${t("hardwareGbs", { n: HardwareSpeeds.said(nowGbs) })}${asleep ? ` — ${t("hardwareLinkAsleep")}` : ""}`]);
    if (shared) rows.push([t("hardwareLinkShared"), ""]);
    return { id: `${from}~${to}`, from, to, kind: "pcie", words: gbs ? HardwareSpeeds.pcieWords(HardwareSpeeds.gtsOf(worksGen), width) : t("hardwareNotKnown"),
             gbs, source: gbs ? "seen" : "unknown", rows, shared, slotGbs: HardwareSpeeds.pcie(HardwareSpeeds.gtsOf(slotGen), slot.maxWidth),
             deviceGbs: HardwareSpeeds.pcie(HardwareSpeeds.gtsOf(deviceGen), card?.widthMax || own.maxWidth), widthMax: Number(card?.widthMax || own.maxWidth) || null,
             slotWidth: Number(slot.maxWidth) || null, width };
  }

  /** The links up from a part to the processor, edge by edge: [the one that ends at the part, …, the one that starts at the processor]. Empty
   *  when the way up does not reach the processor: a chain cut short is no chain. */
  chainUp(id) {
    const chain = [];
    let edge = this.edges.find((each) => each.to === id && each.kind !== "array" && each.kind !== "p2p");
    for (let step = 0; edge && step < 16; step += 1) {
      chain.push(edge);
      if (edge.from === "cpu") return chain;
      const from = edge.from;
      edge = this.edges.find((each) => each.to === from && each.kind !== "array" && each.kind !== "p2p");
    }
    return [];
  }

  /** The link a part reaches the processor by: the last of its chain up. */
  uplinkToProcessor(id) { return this.chainUp(id).at(-1) || null; }

  /** How many chipsets a part stands behind on its way up: 0 on the processor's own lanes; null when the way up is not known. */
  chipsetsAbove(id) {
    const chain = this.chainUp(id);
    return chain.length ? chain.filter((edge) => this.node(edge.from)?.role === "switch").length : null;
  }

  /** The paths a disk or an array is mounted at; its partitions' too. */
  mountsOf(disk) {
    const names = new Set([disk.name, ...(disk.partitions || [])].filter(Boolean));
    return (this.hardware.storage?.mounts || []).filter((mount) => names.has(mount.device)).map((mount) => mount.path);
  }

  diskFacts(disk, model) {
    const facts = [];
    const passport = HardwarePassports.disk(model, this.note(`disk:${model}`));
    facts.push(passport ? HardwareFacts.fact(t("hardwarePassport", { read: HardwareSpeeds.said(passport.read) || "?", write: HardwareSpeeds.said(passport.write) || "?" }), passport.source)
      : HardwareFacts.fact(t("hardwarePassportUnknown"), "unknown"));
    if (disk.rotational === true) facts.push(HardwareFacts.fact(t("hardwareSpinning")));
    const mounts = this.mountsOf(disk);
    if (mounts.length) facts.push(HardwareFacts.fact(t("hardwareMounted", { paths: mounts.join(", ") })));
    return facts;
  }

  diskNotes(model, id) {
    return [HardwareFacts.slotNote(id, "m2"), { key: `disk:${model}`, field: "readGBs", label: t("hardwareNoteRead") },
            { key: `disk:${model}`, field: "writeGBs", label: t("hardwareNoteWriteSpeed") }];
  }

  /** The note of the slot a part sits in, and the socket it takes there (HardwareBoards: `x16` a card's, `m2` an NVMe disk's). */
  static slotNote(id, socket) { return { key: id, field: "slot", label: t("hardwareNoteSlot"), socket }; }

  /** SATA and USB disks: each a part of its own on the switch that holds its controller. */
  addSataDisks() {
    for (const disk of this.hardware.storage?.disks || []) {
      if (disk.bus === "nvme") continue;
      const controller = this.devices.get(disk.controller);
      const holder = controller ? this.holder(controller) : "cpu";
      const model = disk.model || disk.name;
      const id = `disk:${disk.name}`;
      this.nodes.push({ id, role: "sata", tag: disk.rotational ? "HDD" : disk.bus === "usb" ? "USB" : "SATA", title: model, disk: disk.name,
                        sub: [HardwareFacts.size(disk.sizeBytes), this.mountsOf(disk).join(", ")].filter(Boolean).join(" · "),
                        facts: this.diskFacts(disk, model), passport: HardwarePassports.disk(model, this.note(`disk:${model}`)),
                        mounted: this.mountsOf(disk).length > 0, editable: this.diskNotes(model, id).slice(1) });
      const gbs = HardwareSpeeds.sata(disk.sataGbps);
      this.edges.push({ id: `${holder}~${id}`, from: holder, to: id, kind: "sata", gbs, source: gbs ? "seen" : "unknown",
                        words: gbs ? t("hardwareSataLink", { gbps: disk.sataGbps }) : disk.bus.toUpperCase(),
                        rows: [[t("hardwareLinkWorks"), gbs ? `${t("hardwareSataLink", { gbps: disk.sataGbps })} · ${t("hardwareGbs", { n: HardwareSpeeds.said(gbs) })}` : t("hardwareNotKnown")]] });
    }
  }

  /** The node a disk is drawn as: an NVMe disk is its controller's node. */
  diskNode(name) { return this.nodes.find((node) => node.disk === name) || null; }

  addArrays() {
    for (const array of this.hardware.storage?.arrays || []) {
      const id = `array:${array.name}`;
      const level = array.kind === "md" ? String(array.level || "").replace(/^raid/i, "RAID ") : array.label || array.kind;
      const mounts = this.mountsOf(array);
      const facts = [HardwareFacts.fact(t("hardwareArrayDisks", { disks: (array.disks || []).join(", ") }))];
      if (array.chunkBytes) facts.push(HardwareFacts.fact(t("hardwareArrayChunk", { kb: Math.round(array.chunkBytes / 1024) })));
      if (mounts.length) facts.push(HardwareFacts.fact(t("hardwareMounted", { paths: mounts.join(", ") })));
      this.nodes.push({ id, role: "array", tag: array.kind === "md" ? "RAID" : "LVM", title: `${level} · ${array.name}`, sub: [HardwareFacts.size(array.sizeBytes), mounts.join(", ")].filter(Boolean).join(" · "),
                        facts, array, mounted: mounts.length > 0, editable: [] });
      for (const disk of array.disks || []) {
        const member = this.diskNode(disk) || this.node(`array:${disk}`);
        if (member) this.edges.push({ id: `${id}~${member.id}`, from: id, to: member.id, kind: "array", gbs: null, source: "seen", words: "", rows: [] });
      }
    }
  }

  /** Two cards: the path between them, as `nvidia-smi topo` says, and whether one reads the other directly. */
  addPeers() {
    for (const peer of this.hardware.cards?.peers || []) {
      const [one, other] = (peer.cards || []).map((index) => this.ofRole("card").find((node) => String(node.index) === String(index)));
      if (!one || !other) continue;
      const direct = peer.p2pRead === "OK";
      this.edges.push({ id: `${one.id}~${other.id}`, from: one.id, to: other.id, kind: "p2p", gbs: null, source: "seen", direct,
                        words: direct ? t("hardwareP2pYes") : t("hardwareP2pNo"),
                        rows: [[t("hardwareP2pPath"), String(peer.path || "?")], [t("hardwareP2pRead"), String(peer.p2pRead || "?")]] });
    }
  }
}
