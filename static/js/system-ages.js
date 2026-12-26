// How long ago, in whole words of the page's language (#768): «12 минут», «3 часа», «8 дней». The board's own short ages («12m») stand in chips; the rows of /system are
// sentences, and a letter in a sentence reads as a unit of something else.
import { t } from "./i18n.js";

export class SystemAges {
  static MINUTE = 60;
  static HOUR = 3600;
  static DAY = 86400;

  /** `seconds` as one figure and its word; "" where nobody knows how many. Two days begin at 48 hours: «26 hours» still says when. */
  static span(seconds) {
    if (seconds === null || seconds === undefined || !Number.isFinite(Number(seconds))) return "";
    const whole = Math.max(0, Number(seconds)), of = (unit) => Math.floor(whole / unit);
    if (whole < SystemAges.MINUTE) return t("sysUnderMinute");
    if (whole < SystemAges.HOUR) return t("sysMinutes", { n: of(SystemAges.MINUTE) });
    if (whole < 2 * SystemAges.DAY) return t("sysHours", { n: of(SystemAges.HOUR) });
    return t("sysDays", { n: of(SystemAges.DAY) });
  }
}
