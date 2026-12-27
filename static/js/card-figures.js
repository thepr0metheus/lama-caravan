import { Units } from "./units.js";
// What a device's figures read as: the row of a card on a machine's rack (machine-head.js) when it is drawn, and the monitor's tick
// (charts.js) that keeps it current. One rule for both, or a row would change its look with its first tick. A figure nobody reported
// reads as a dash, never as a zero.
export class CardFigures {
  static load(pct) {
    return pct === null || pct === undefined ? "—" : `${Math.round(pct)}%`;
  }

  /** How much of a whole is used, as a share. The load's rounding; used is any unit, if total is in the same one. A share under one percent
   *  reads «<1%», for a block of 4 MiB on a card of 60 GB is not «0%». A whole or a used the machine did not say reads as a dash. */
  static share(used, total, present = null) {
    if (used === null || used === undefined || total === null || total === undefined) return "—";
    const part = Number(used);
    const whole = Number(total);
    if (!Number.isFinite(part) || !Number.isFinite(whole) || part < 0 || whole <= 0) return "—";
    const pct = part / whole * 100;
    if (present) return present(pct);
    return part > 0 && pct < 1 ? "<1%" : CardFigures.load(pct);
  }

  /** The memory column: the share of it that is used (the whole and the used are in the row's words, the lane's free room and the hovers). */
  static memory(used, total, present = null) {
    return CardFigures.share(used, total, present);
  }

  static power(watts) {
    return watts === null || watts === undefined ? "—" : Units.say(Number(watts).toFixed(1), "W");
  }
}
