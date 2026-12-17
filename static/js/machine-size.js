// Machine readings are bytes / 2^30. Shared board components keep the other pages' notation.
import { BOARD_VIEW } from "./board-view.js";
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";
import { fmtGb, fmtSpace, formatMemoryMiB, formatSizeGb } from "./utils.js";

export class MachineSize {
  static get unit() { return t("trainGib", { n: "" }).trim(); }
  static get pageUnit() { return BOARD_VIEW.isMachine ? MachineSize.unit : "GB"; }
  static bytes(bytes) { return fmtGb(bytes, MachineSize.unit); }
  static get smallUnit() { return BOARD_VIEW.isMachine ? t("ramSizeMiB", { value: "" }).trim() : "MB"; }
  static get suffix() { return BOARD_VIEW.isMachine ? ` ${MachineSize.unit}` : "G"; }
  static pageSpace(bytes) { return BOARD_VIEW.isMachine ? MachineSize.bytes(bytes) : fmtSpace(bytes); }
  static pageBytes(bytes) { return fmtGb(bytes, MachineSize.pageUnit); }
  static pageGb(gb) { return formatSizeGb(gb, MachineSize.pageUnit); }
  static pageMiB(mib) { return formatMemoryMiB(mib, MachineSize.pageUnit); }

  static tenth(gb) { return Counting.of(lang).tenth(gb); }
  static compact(gb) {
    return t("trainGib", { n: gb >= 100 ? Math.round(gb) : MachineSize.tenth(gb) });
  }
}
