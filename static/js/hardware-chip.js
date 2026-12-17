// What a Mac built on one Apple chip is made of, as the hardware page draws it (issue #109; the Mac of the owner's mockup «А + пути из Б»): the
// chip with its processor, graphics and neural engine, the one memory all three read, the SSD whose controller sits inside the chip, the
// Thunderbolt ports, and the PCIe lines that leave the chip for the network cards and the USB controller. The scout reads a Mac in the Linux
// reading's shape wherever the two have the same thing (rust/crates/scout/src/machine/hardware/mac.rs): what is a Mac's own is drawn here.
import { t } from "./i18n.js";
import { DecodeSpeed } from "./decode-speed.js";
import { HardwareFacts } from "./hardware-facts.js";
import { HardwarePassports, HardwareSpeeds } from "./hardware-speeds.js";

export class HardwareChipFacts extends HardwareFacts {
  /** What macOS lets the graphics take of the memory by default (Metal's recommended working set): two thirds on a Mac of up to 32 GB, three
   *  quarters on one of 64 GB and more. Between the two it is not known here, and the page says so. */
  static GPU_SHARES = [{ mostGiB: 32, share: 2 / 3 }, { leastGiB: 64, share: 3 / 4 }];
  /** A port's kind as the scout names it: its words and its tag on the board. */
  static PORTS = { thunderbolt: { name: "Thunderbolt", tag: "TB" } };

  /** The facts of a machine: one built on one chip with one memory as a chip, any other as parts on a board. */
  static of(answer) { return answer?.hardware?.memory?.unified === true ? new HardwareChipFacts(answer) : new HardwareFacts(answer); }

  /** The bytes of the memory the graphics may take by default; null where that is not known. */
  static gpuShare(totalBytes) {
    const gib = Number(totalBytes) / 2 ** 30;
    if (!(gib > 0)) return null;
    const rule = HardwareChipFacts.GPU_SHARES.find((each) => (each.mostGiB ? gib <= each.mostGiB : gib >= each.leastGiB));
    return rule ? Number(totalBytes) * rule.share : null;
  }

  isChip() { return true; }

  build() {
    this.addChip();
    this.addUnifiedMemory();
    for (const device of this.devices.values()) this.addLine(device);
    this.addDisks();
    this.addPorts();
  }

  /** The chip: its kinds of cores, its graphics cores, the machine it is in. Drawn as one box with its processor, graphics and neural engine. */
  addChip() {
    const cpu = this.hardware.processor || {};
    const board = this.hardware.board || {};
    const split = cpu.performanceCores > 0 && cpu.efficiencyCores > 0;
    const facts = [];
    if (split) facts.push(HardwareFacts.fact(t("hardwareChipCpuFact", { p: cpu.performanceCores, e: cpu.efficiencyCores })));
    else if (cpu.cores) facts.push(HardwareFacts.fact(t("hardwareChipCpuFactAll", { n: cpu.cores })));
    if (cpu.gpuCores) facts.push(HardwareFacts.fact(t("hardwareChipGpuFact", { n: cpu.gpuCores })));
    const machine = [board.name, board.version && `(${board.version})`].filter(Boolean).join(" ");
    if (machine) facts.push(HardwareFacts.fact(t("hardwareMachine", { name: machine, firmware: board.firmware?.version || "?" })));
    const cores = split ? t("hardwareChipCoresSplit", { p: cpu.performanceCores, e: cpu.efficiencyCores })
      : cpu.cores ? t("hardwareChipCores", { n: cpu.cores }) : "";
    const blocks = [[t("hardwareChipBlockCpu"), cores], [t("hardwareChipBlockGpu"), cpu.gpuCores ? t("hardwareChipCores", { n: cpu.gpuCores }) : ""],
                    [t("hardwareChipBlockNeural"), ""]];
    this.nodes.push({ id: "cpu", role: "cpu", tag: "SoC", title: cpu.model || t("hardwareChip"), sub: facts[0]?.words || "", facts, blocks, editable: [] });
  }

  /** The one memory: its kind, its size, what the graphics may take of it, and its speed by the chip (Apple's figure, DecodeSpeed's table). */
  addUnifiedMemory() {
    const memory = this.hardware.memory || {};
    const chip = String(this.hardware.processor?.model || "");
    const gbs = DecodeSpeed.memoryOf({ name: chip });
    const total = Number(memory.totalBytes) > 0 ? Number(memory.totalBytes) : null;
    const share = HardwareChipFacts.gpuShare(total);
    const kind = [memory.kind, memory.maker].filter(Boolean).join(", ");
    const facts = [];
    if (kind) facts.push(HardwareFacts.fact(t("hardwareUnifiedKind", { kind })));
    if (total) {
      facts.push(share ? HardwareFacts.fact(t("hardwareUnifiedGpuShare", { size: HardwareFacts.size(share, true, 1) }), "table")
        : HardwareFacts.fact(t("hardwareUnifiedGpuShareUnknown"), "unknown"));
    }
    this.memory = { gbs, rated: null, ratedGbs: null, mts: null, ratedSource: "unknown", parts: [], name: t("hardwarePathUnified"),
                    source: gbs ? "table" : "unknown", totalBytes: total, shareBytes: share };
    const title = total ? t("hardwareUnifiedTitle", { size: HardwareFacts.size(total, true) }) : t("hardwareUnifiedUnknown");
    this.nodes.push({ id: "ram", role: "ram", tag: "RAM", title, sub: kind, facts, editable: [] });
    this.edges.push({ id: "cpu~ram", from: "cpu", to: "ram", kind: "memory", words: t("hardwareUnifiedLink"), gbs, source: gbs ? "table" : "unknown",
                      rows: [[t("hardwareLinkWorks"), gbs ? t("hardwareUnifiedSpeed", { gbs: HardwareSpeeds.said(gbs), chip }) : t("hardwareNotKnown")],
                             [t("hardwareUnifiedWho"), t("hardwareUnifiedWhoAll")]] });
  }

  /** A device on the lines that leave the chip: a network card, the USB controller. The chip's own bridges are not parts, and a Thunderbolt
   *  bridge is drawn as its port. A network controller no interface hangs inside is the Wi-Fi chip's Bluetooth half: on a Mac every network
   *  card has its interface, even one switched off. */
  addLine(device) {
    const kind = this.kind(device);
    if ((kind === "lan" || kind === "wifi") && this.nicOf(device)) return this.addNic(device, kind);
    if (kind === "usb") return this.addUsb(device);
    return null;
  }

  /** A chip's network cards stand under it. */
  nicRole() { return "net"; }

  addUsb(device) {
    const id = `pci:${device.address}`;
    const edge = this.pcieEdge(this.holder(device), id, device, {});
    this.nodes.push({ id, role: "top", tag: "USB", title: t("hardwareChipUsb"), sub: edge.words, facts: [], editable: [], address: device.address });
    this.edges.push(edge);
  }

  /** The disks. The SSD whose controller is inside the chip (Apple Fabric) shows no line: what it reads is what its maker says, written by hand. */
  addDisks() {
    for (const disk of this.hardware.storage?.disks || []) {
      const model = disk.model || disk.name || t("hardwareDisk");
      const id = `disk:${disk.name}`;
      const inside = disk.bus === "fabric";
      const mounts = this.mountsOf(disk);
      const facts = [...(inside ? [HardwareFacts.fact(t("hardwareFabricWhere"))] : []), ...this.diskFacts(disk, model)];
      this.nodes.push({ id, role: "side", tag: "SSD", title: model, disk: disk.name, inside, facts, mounted: mounts.length > 0,
                        sub: [HardwareFacts.size(disk.sizeBytes), mounts.join(", ")].filter(Boolean).join(" · "),
                        passport: HardwarePassports.disk(model, this.note(`disk:${model}`)), editable: this.diskNotes(model, id).slice(1) });
      this.edges.push({ id: `cpu~${id}`, from: "cpu", to: id, kind: "disk", gbs: null, source: "unknown",
                        words: inside ? "Apple Fabric" : String(disk.bus || "").toUpperCase() || t("hardwareNotKnown"),
                        rows: [[t("hardwareLinkWorks"), inside ? t("hardwareFabricLine") : t("hardwareNotKnown")]] });
    }
  }

  /** The ports, one part for each kind (Thunderbolt × 2): the speed of its fastest line, and which have something in them. */
  addPorts() {
    const kinds = new Map();
    for (const port of this.hardware.ports || []) kinds.set(port.kind, [...(kinds.get(port.kind) || []), port]);
    for (const [kind, ports] of kinds) {
      const look = HardwareChipFacts.PORTS[kind] || { name: String(kind || ""), tag: String(kind || "").slice(0, 4).toUpperCase() };
      const gbps = Math.max(0, ...ports.map((port) => Number(port.gbps) || 0)) || null;
      const used = ports.filter((port) => port.connected === true).length;
      const empty = ports.every((port) => port.connected === false);
      const facts = ports.map((port) => {
        const words = { port: port.port || "?", gbps: port.gbps || "?" };
        return HardwareFacts.fact(t(port.connected === true ? "hardwarePortUsed" : port.connected === false ? "hardwarePortFree" : "hardwarePortSaid", words));
      });
      const sub = [gbps ? t("hardwarePortsEach", { gbps }) : "", used ? t("hardwarePortsUsed", { used, n: ports.length }) : empty ? t("hardwarePortsEmpty") : ""]
        .filter(Boolean).join(" · ");
      const id = `ports:${kind}`;
      this.nodes.push({ id, role: "top", tag: look.tag, title: t("hardwarePortsTitle", { kind: look.name, n: ports.length }), sub, facts, editable: [],
                        ports, portName: look.name, used });
      const gbs = HardwareSpeeds.port(gbps);
      const line = gbps ? t("hardwarePortLink", { gbps }) : t("hardwareNotKnown");
      this.edges.push({ id: `cpu~${id}`, from: "cpu", to: id, kind: "port", gbs, source: gbs ? "seen" : "unknown", words: line,
                        rows: [[t("hardwarePortLine"), gbs ? `${line} · ${t("hardwareGbs", { n: HardwareSpeeds.said(gbs) })}` : line]] });
    }
  }
}
