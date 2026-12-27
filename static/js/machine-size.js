// Machine readings are bytes / 2^30. Shared board components keep the other pages' notation.
import { BOARD_VIEW } from "./board-view.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { Units } from "./units.js";
import { fmtGb, fmtSpace, formatMemoryMiB, formatSizeGb } from "./utils.js";

export class MachineSize {
  static get unit() { return t("trainGib", { n: "" }).trim(); }
  static get pageUnit() { return BOARD_VIEW.isMachine ? MachineSize.unit : Units.word("GB"); }
  static bytes(bytes) { return fmtGb(bytes, MachineSize.unit); }
  static get smallUnit() { return BOARD_VIEW.isMachine ? t("ramSizeMiB", { value: "" }).trim() : Units.word("MB"); }
  static get suffix() { return BOARD_VIEW.isMachine ? ` ${MachineSize.unit}` : "G"; }
  static pageSpace(bytes) { return BOARD_VIEW.isMachine ? MachineSize.bytes(bytes) : fmtSpace(bytes); }
  static pageBytes(bytes) { return fmtGb(bytes, MachineSize.pageUnit); }
  static pageGb(gb) { return formatSizeGb(gb, MachineSize.pageUnit); }
  static pageMiB(mib) { return formatMemoryMiB(mib, MachineSize.pageUnit); }

  static tenth(gb) { return Counting.of(lang).tenth(gb); }
  /** A size as a figure of one decimal, and of two under 0.1: a size that is known never reads as 0.0. The one rule of the models' sizes. */
  static figure(gb) { return gb < 0.1 ? Counting.of(lang).figure(Math.round(gb * 100) / 100) : MachineSize.tenth(gb); }
  static compact(gb) {
    return t("trainGib", { n: gb >= 100 ? Math.round(gb) : MachineSize.tenth(gb) });
  }
  /** The size of one file among a model's: two decimals under ten, for a small file stands beside a large one. */
  static file(bytes) {
    const gb = bytes / 2 ** 30;
    return t("trainGib", { n: gb < 10 ? Counting.of(lang).hundredth(gb) : MachineSize.figure(gb) });
  }
}
