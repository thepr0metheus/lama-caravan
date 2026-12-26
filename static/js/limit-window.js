import { lang, t } from "./i18n.js";
import { Counting, Dating } from "./i18n-data.js";

/** One window of a subscription's limit in the words of the page's language (#772). The controller gives its length, `windowSeconds`, the provider's own
 *  name of an allowance apart from the plan's, `name`, and the two once more as one English line, `label`. The page drew that line and wrote «resets» after
 *  it by itself, so a Russian page read «Weekly limit осталось 40% resets 29 дек.»: the words are made here now, from the facts. */
export class LimitWindow {
  static HOUR = 3600;
  static DAY = 24 * LimitWindow.HOUR;
  static WEEK = 7 * LimitWindow.DAY;

  /** The window's name said in full: «Недельный лимит», «Лимит на 5 ч». One whose length nobody gave is a limit and no more. */
  static name(lim) {
    const seconds = Number(lim?.windowSeconds) || 0;
    if (seconds <= 0) return LimitWindow.#called(lim, t("usLimitPlain"));
    return LimitWindow.#called(lim, seconds === LimitWindow.WEEK ? t("usLimitWeek") : t("usLimitSpan", { span: LimitWindow.span(seconds) }));
  }

  /** The same window where there is room for a few letters only, on a small meter: «5 ч», «7 д.». The meter's hover says it in full. */
  static short(lim) {
    const seconds = Number(lim?.windowSeconds) || 0;
    return LimitWindow.#called(lim, seconds > 0 ? LimitWindow.span(seconds) : t("usLimitPlain"));
  }

  static #called(lim, said) {
    return lim?.name ? `${lim.name} · ${said}` : said;
  }

  /** A length in the language's shortest words, "5h" and «5 ч»: hours up to two days, then days. */
  static span(seconds) {
    if (seconds < LimitWindow.HOUR) return Counting.of(lang).span(Math.round(seconds / 60), "minute");
    return seconds < 2 * LimitWindow.DAY ? Counting.of(lang).span(Math.round(seconds / LimitWindow.HOUR), "hour")
      : Counting.of(lang).span(Math.round(seconds / LimitWindow.DAY), "day");
  }

  /** When the window opens again: the time alone today, with its day otherwise; what is no moment stands as it came. `now` is a parameter: "today" read
   *  off the wall clock made the snapshot's "time only" pin fail whenever it ran a minute before midnight. */
  static moment(resetsAt, now = new Date()) {
    const at = new Date(resetsAt);
    if (isNaN(at)) return resetsAt;
    const time = Dating.of(lang).time(at);
    return at.toDateString() === now.toDateString() ? time : `${Dating.of(lang).day(at)} ${time}`;
  }

  /** The same moment as a line of its own, «обновится 29 дек. 10:00». */
  static resets(resetsAt, now = new Date()) {
    return isNaN(new Date(resetsAt)) ? resetsAt : t("usLimitResets", { moment: LimitWindow.moment(resetsAt, now) });
  }
}

/** A window of the QwenCloud cabinet's reading: the plan's credits, for the five hours the provider counts, or for the month — the one it gives no length of,
 *  since a month has none (cabinet/credits.rs). Its meter is wide enough for the whole name. */
export class CreditWindow {
  static name(lim) {
    const seconds = Number(lim?.windowSeconds) || 0;
    return seconds > 0 ? t("cabinetSpanCredits", { span: LimitWindow.span(seconds) }) : t("cabinetMonthCredits");
  }

  static short(lim) {
    return CreditWindow.name(lim);
  }
}
