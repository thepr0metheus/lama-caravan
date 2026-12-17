// The speeds of a machine's links, worked out from what its scout read (issue #109), and the references: what parts are sold to do, and which
// slots a board has (issue #118). One place for every figure the hardware page draws: a PCIe lane is DecodeSpeed's own table (the board's speed
// estimate reads the same lanes), and the rest are the standards' own arithmetic. A figure that cannot be worked out is null: the page says "not
// known", never 0.
import { DecodeSpeed } from "./decode-speed.js";

export class HardwareSpeeds {
  /** PCIe's ladder: a link's transfer rate, GT/s, to its generation. */
  static GEN_OF_GTS = { 2.5: 1, 5: 2, 8: 3, 16: 4, 32: 5 };
  /** A memory channel carries 64 bits: 8 bytes a transfer, DDR4 and DDR5 alike (DDR5 splits it in two halves). */
  static CHANNEL_BYTES = 8;
  /** What is left of a network line for the data: framing and TCP take about 6 %. */
  static NETWORK_PAYLOAD = 0.94;

  /** The generation of a rate: 16 is 4; null for a rate that is no PCIe one. */
  static genOf(gts) { return HardwareSpeeds.GEN_OF_GTS[Number(gts)] || null; }

  /** The rate of a generation: 4 is 16. */
  static gtsOf(gen) {
    const found = Object.entries(HardwareSpeeds.GEN_OF_GTS).find(([, each]) => each === Number(gen));
    return found ? Number(found[0]) : null;
  }

  /** GB/s one way over `width` lanes at `gts`; null for a rate or a width not known. */
  static pcie(gts, width) {
    const lane = DecodeSpeed.LANE_GBPS[HardwareSpeeds.genOf(gts)];
    const lanes = Number(width);
    return lane && lanes > 0 ? lane * lanes : null;
  }

  /** "PCIe 4.0 ×8"; "" for a rate that is no PCIe one. */
  static pcieWords(gts, width) {
    const gen = HardwareSpeeds.genOf(gts);
    return gen && Number(width) > 0 ? `PCIe ${gen}.0 ×${Number(width)}` : "";
  }

  /** Memory, GB/s: the channels populated × 8 bytes × MT/s. */
  static memory(channels, mts) {
    return Number(channels) > 0 && Number(mts) > 0 ? (Number(channels) * HardwareSpeeds.CHANNEL_BYTES * Number(mts)) / 1000 : null;
  }

  /** A SATA link, GB/s: 6 Gbit/s carries 0.6 (eight bits of ten are data). */
  static sata(gbps) { return Number(gbps) > 0 ? Number(gbps) / 10 : null; }

  /** A network link, GB/s of data: 1000 Mbit/s carries about 0.12. */
  static network(mbps) { return Number(mbps) > 0 ? (Number(mbps) * HardwareSpeeds.NETWORK_PAYLOAD) / 8000 : null; }

  /** A port's line, GB/s: Thunderbolt's 40 Gbit/s is 5. What a disk behind it gets is less, and a measurement says how much. */
  static port(gbps) { return Number(gbps) > 0 ? Number(gbps) / 8 : null; }

  /** A speed in words, GB/s: two places under 1, one under 100, whole above; "" for none. */
  static said(gbs) {
    if (!(Number(gbs) > 0)) return "";
    const value = Number(gbs);
    if (value >= 100) return String(Math.round(value));
    const digits = value < 1 ? 2 : 1;
    return String(Number(value.toFixed(digits)));
  }

  /** How long `gigabytes` take at `gbs`, in seconds; null when the speed is not known. */
  static seconds(gigabytes, gbs) { return Number(gbs) > 0 ? Number(gigabytes) / Number(gbs) : null; }
}

/**
 * What parts are sold to do, where the machine cannot tell it: a disk's rated reading and writing, the speed a memory module is sold at. The makers'
 * own figures, for the models in the caravan's machines and their close kin; a part not here is "not known" until the operator writes it beside it
 * (a note, POST /api/fleet/hardware/note), and the note wins.
 */
export class HardwarePassports {
  /** Disks by model: reading and writing, GB/s. */
  static DISKS = [
    { model: /^Samsung SSD 980 500GB$/i, read: 3.1, write: 2.6 },
    { model: /^Samsung SSD 980 1TB$/i, read: 3.5, write: 3.0 },
    { model: /^Samsung SSD 970 EVO Plus 1TB$/i, read: 3.5, write: 3.3 },
    { model: /^Samsung SSD 990 PRO (1|2|4)TB$/i, read: 7.45, write: 6.9 },
    { model: /^Samsung SSD 870 EVO/i, read: 0.56, write: 0.53 },
    { model: /^Samsung SSD 860 EVO/i, read: 0.55, write: 0.52 },
  ];
  /** Memory modules by part number: the speed is written in it. KF560C36 is a Kingston FURY DDR5-6000. */
  static MODULES = [
    { part: /^KF[45](\d\d)C/i, mts: (found) => Number(found[1]) * 100 },
    { part: /^CM[A-Z]\d+GX[45]M\d[A-Z](\d{4})C/i, mts: (found) => Number(found[1]) },
    { part: /^F[45]-(\d{4})/i, mts: (found) => Number(found[1]) },
  ];

  /** `{read, write, source}` of a disk model: the operator's note first, then the reference; null when neither says. */
  static disk(model, note = {}) {
    const read = Number(note?.readGBs) > 0 ? Number(note.readGBs) : null;
    const write = Number(note?.writeGBs) > 0 ? Number(note.writeGBs) : null;
    if (read || write) return { read, write, source: "hand" };
    const row = HardwarePassports.DISKS.find((each) => each.model.test(String(model || "").trim()));
    return row ? { read: row.read, write: row.write, source: "table" } : null;
  }

  /** `{mts, source}` a module is sold at: the note first, then its part number; null when neither says. */
  static module(part, note = {}) {
    if (Number(note?.ratedMts) > 0) return { mts: Number(note.ratedMts), source: "hand" };
    const text = String(part || "").trim();
    for (const row of HardwarePassports.MODULES) {
      const found = text.match(row.part);
      if (found) return { mts: row.mts(found), source: "table" };
    }
    return null;
  }
}

/**
 * The boards whose slots the caravan knows (issue #118), by the maker and the name their firmware gives (DMI, as the scout reads them into
 * `hardware.board`). A slot: its socket (`x16` takes a card, `m2` a disk), whose lanes it is on (`cpu`, the processor's; `chipset`, behind
 * the chipset, sharing the chipset's link to the processor), its PCIe generation and width, and the lanes it takes when it is in use —
 * `takes: {from, leaves}`, the slot it takes them from and how many that slot keeps (0: it goes off). The makers' own manuals. A row is a
 * board: the hardware page draws a board's slots from its row and works out from it which slot a part can sit in (hardware-slots.js);
 * a board not here has its slot written by hand.
 */
export class HardwareBoards {
  static BOARDS = [
    // ASUS's spec footnotes for the board, checked 2026-11-03.
    { maker: "ASUSTeK COMPUTER INC.", name: "ROG CROSSHAIR X870E HERO", slots: [
      { id: "PCIEX16_1", socket: "x16", root: "cpu", gen: 5, lanes: 16 },
      { id: "PCIEX16_2", socket: "x16", root: "cpu", gen: 5, lanes: 8, takes: { from: "PCIEX16_1", leaves: 8 } },
      { id: "M.2_1", socket: "m2", root: "cpu", gen: 5, lanes: 4 },
      { id: "M.2_2", socket: "m2", root: "cpu", gen: 5, lanes: 4, takes: { from: "PCIEX16_2", leaves: 0 } },
      { id: "M.2_3", socket: "m2", root: "cpu", gen: 5, lanes: 4, takes: { from: "PCIEX16_2", leaves: 4 } },
      { id: "M.2_4", socket: "m2", root: "chipset", gen: 4, lanes: 4 },
      { id: "M.2_5", socket: "m2", root: "chipset", gen: 4, lanes: 4 },
    ] },
  ];

  /** The row of the board a machine's firmware names; null for a board not here, and for a machine that named none. */
  static of(board) {
    const said = (words) => String(words || "").trim().toLowerCase();
    if (!said(board?.maker) || !said(board?.name)) return null;
    return HardwareBoards.BOARDS.find((row) => said(row.maker) === said(board.maker) && said(row.name) === said(board.name)) || null;
  }
}
