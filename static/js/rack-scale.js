// How long the bars of a machine's lanes are (machine-head.js MachineRack). Cut out of the head, which may only shrink (#677).

/**
 * The machine's cards share one scale (#701): the largest takes the whole row, and another card the share of it its size says, so the eye
 * sees which one holds more. The RAM and the disks take the whole row, each on a scale of its own: beside 125 GB of RAM or a disk of
 * 900 GB the cards would be slivers. A card whose size nobody reported takes no part: its lane draws no bar.
 */
export class RackScale {
  /** Less room than this on a device, GB, is no room to offer a handle for. */
  static ROOM_GB = 0.5;

  /** @param lanes the lanes on the page: `device` says which are cards, `total` how large each is, in one unit for them all */
  constructor(lanes) {
    this.largest = Math.max(0, ...lanes.map(RackScale.cardSize));
  }

  /** 0 for a card whose size nobody reported, and for a lane that is no card. */
  static cardSize(lane) {
    return lane.device === "card" && Number(lane.total) > 0 ? Number(lane.total) : 0;
  }

  static two(value) {
    return Math.round(value * 100) / 100;
  }

  /** The share of the row a lane's bar takes, in percent. */
  bar(lane) {
    const size = RackScale.cardSize(lane);
    return size ? RackScale.two((size * 100) / this.largest) : 100;
  }
}
