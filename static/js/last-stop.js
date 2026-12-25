// When a stopped assembly was last stopped (issue #158, the owner: «а ещё у остановленных — хотел бы видеть дату "когда их последний раз
// останавливали"»), as the controller heard it and keeps it with the assembly (rust/crates/admin/src/fleet/server_cells/runs.rs AssemblyRuns,
// a parked row's `lastStop`): the moment its last run ended, that it never ran since the controller made it, or that nobody knows. Three
// answers, each in its own words — never a made-up date, never a blank that reads as one.
//
// The moment is said in the page's language and its way of writing a date and a time (Intl), its digits Latin in every language, as the
// page's figures are (i18n-data.js Counting): short in a row of the list — the year only when it is not this one — and whole in its hover and
// in the path of the assembly chosen.
import { t } from "./i18n.js";
import { Dating } from "./i18n-data.js";

export class LastStop {
  /** @param said the controller's word, a parked row's `lastStop`: {state, at, from, heard}. None, a word it does not say, or a known stop with no
   *  moment is not known.
   *  @param lang the page's language; one nobody named reads as English, as every word of the page does
   *  @param now the page's moment, ms: what tells this year's date from another year's
   *  @param timeZone the zone the moment is said in; the browser's own when none is given */
  constructor(said, { lang = "en", now = Date.now(), timeZone = undefined } = {}) {
    const at = Number(said?.at);
    const state = String(said?.state ?? "");
    this.state = state === "known" && Number.isFinite(at) && at > 0 ? "known" : state === "never" ? "never" : "unknown";
    this.at = this.state === "known" ? at : null;
    // When the run that ended there began (#737); null — nobody heard, or an answer of before it was said.
    const from = Number(said?.from);
    this.from = this.at !== null && Number.isFinite(from) && from > 0 ? Math.min(from, at) : null;
    // The last report that said it ran, where the run ended in a silence of its machine: no moment to show, a place among the others to stand at.
    this.heard = Number(said?.heard) > 0 ? Number(said.heard) : null;
    this.lang = typeof lang === "string" && lang !== "" ? lang : "en";
    this.now = Number(now);
    this.timeZone = timeZone;
  }

  /** Where it stands among the ones that stopped (#737): the later the higher, below them one that stopped nobody knows when, and one that never ran last. */
  get place() { return this.at ?? this.heard ?? (this.state === "never" ? -1 : 0); }

  /** The moment in the page's way of writing it (the one rule, i18n-data.js Dating): short — day, month and time, the year only when it is not
   *  this one — or whole. */
  written(short) {
    return short
      ? Dating.of(this.lang).short(this.at, { now: this.now, timeZone: this.timeZone })
      : Dating.of(this.lang).whole(this.at, this.timeZone);
  }

  /** The words in a row of the list of a machine's assemblies: the moment, short — «16.11, 11:42» — or what stands for it. */
  short() {
    return this.state === "known" ? this.written(true) : t(this.state === "never" ? "lastStopNever" : "lastStopUnknown");
  }

  /** What follows the word «Stopped» in the path of the assembly chosen: since when, whole, or what stands for it. */
  since() {
    return this.state === "known" ? t("lastStopSince", { when: this.written(false) })
      : t(this.state === "never" ? "lastStopNever" : "lastStopUnknown");
  }

  /** The whole sentence, for a hover. */
  whole() {
    if (this.state === "known") return t("lastStopAt", { when: this.written(false) });
    return t(this.state === "never" ? "lastStopNever" : "lastStopUnknownWhole");
  }
}
