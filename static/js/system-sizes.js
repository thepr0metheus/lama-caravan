// A size as the rows of /system say it (#768): whole gigabytes, a tenth under ten, and never a naught for a file that is there. The controller measures a disk and a file in
// the same gigabytes, bytes / 2^30, so what the page adds up and what it was told are one unit.
import { Counting } from "./i18n-data.js";
import { lang, t } from "./i18n.js";

export class SystemSizes {
  static BYTES = 2 ** 30;

  /** The figure alone, for a sentence that says the unit once. */
  static figure(gb) {
    const count = Counting.of(lang);
    if (gb > 0 && gb < 0.05) return `< ${count.tenth(0.1)}`;
    return count.figure(gb < 10 ? Math.round(gb * 10) / 10 : Math.round(gb));
  }

  static gb(gb) { return t("hardwareSizeGb", { n: SystemSizes.figure(gb) }); }

  static bytes(bytes) { return SystemSizes.gb(bytes / SystemSizes.BYTES); }
}
