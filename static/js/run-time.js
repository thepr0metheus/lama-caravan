// How long an assembly works and when it last did, in the words of the page (issue #737): one rule for its row in the drawer of assemblies
// (machine-builds-row.js) and for the strip of its card (run-strip.js), so that the two never say one run in two ways.
import { t } from "./i18n.js";
import { Dating } from "./i18n-data.js";

export class RunTime {
  static DAY = 86_400;

  /** `lang` — the page's language; `now` — the moment, ms, by the controller's clock, for the runs are timed by it; `timeZone` — the browser's own when
   *  none is given. */
  constructor({ lang = "en", now = Date.now(), timeZone = undefined } = {}) {
    Object.assign(this, { dates: Dating.of(lang), now: Number(now) / 1000, zone: { now: Number(now), timeZone } });
  }

  /** How much time that is: its two largest units, «4 ч 3 мин», «3 дн. 16 ч»; less than a minute in words. */
  static lasted(seconds) {
    const m = Math.floor(Math.max(0, seconds) / 60), h = Math.floor(m / 60), d = Math.floor(h / 24);
    if (m < 1) return t("runUnderMinute");
    if (h < 1) return t("pbQueueMin", { n: String(m) });
    if (d < 1) return m % 60 ? t("runHoursMinutes", { h, m: m % 60 }) : t("runHours", { h });
    return h % 24 ? t("runDaysHours", { d, h: h % 24 }) : t("runDays", { d });
  }

  /** The day of a moment, its year only when it is not this one. */
  day(at) {
    const { dates, zone } = this;
    return dates.dayNum(at, zone) === dates.dayFigures(at, zone.timeZone) ? dates.day(at, zone.timeZone) : dates.dayYear(at, zone.timeZone);
  }

  time(at) { return this.dates.time(at, this.zone.timeZone); }
  hours(from, to) { return this.dates.hours(from, to, this.zone.timeZone); }

  /** When what still goes on began: its hour, and after a day its day. */
  began(from) { return this.now - from < RunTime.DAY ? this.time(from) : this.day(from); }

  /** One that works: since when and for how long, «с 18:10 · 4 ч 3 мин». */
  running(from) { return `${t("runSince", { when: this.began(from) })} · ${RunTime.lasted(this.now - from)}`; }

  /** From one moment to another: its hours, and its days where it took a day. */
  stretch(from, to) { return to - from < RunTime.DAY ? this.hours(from, to) : this.dates.days(from, to, this.zone); }

  /** The last run of one that stands: its day and its hours, «24 дек. · 18:09–18:10», or its days where it took a day. Where nobody knows its beginning
   *  (`from` null), the day and the hour of its end. */
  last(from, to) {
    if (from !== null && to - from >= RunTime.DAY) return this.stretch(from, to);
    return `${this.day(to)} · ${from === null ? this.time(to) : this.stretch(from, to)}`;
  }

  /** The whole moments, for a hover. */
  runningWhole(from) { return t("runRunning", { when: this.dates.whole(from, this.zone.timeZone) }); }
  lastWhole(from, to) { return t("runLast", { when: this.dates.wholeDays(from, to, this.zone.timeZone), time: RunTime.lasted(to - from) }); }
}
