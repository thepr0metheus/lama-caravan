// Models with no outside score because nobody knows them yet (#783): their pages on Hugging Face are being read, did not come, or are not there for the
// caravan to see (#787). The caravan says which ones and when it asks again. Here is what a person reads of that, and when the page has to look anew: for
// their sake, and for that of an outside site that did not answer.
import { lang, t } from "./i18n.js";
import { Dating } from "./i18n-data.js";
import { escapeHtml as esc } from "./utils.js";

export class NominationUnidentified {
  /** How long the caravan leaves alone what did not answer (`Attempt::PAUSE`), in milliseconds. */
  static PAUSE = 600000;

  constructor(page) {
    this.page = page;
    this.shown = false;
    this.sitesAt = {};
  }

  /** A new answer. The caravan names no time for a site that did not answer: the page counts the pause from the first answer that says so, and an answer
   *  read for another reason does not put that time off. A site that is being read gets no new time before it has failed again. */
  read({ sources }) {
    const now = Date.now(), before = this.sitesAt;
    const failed = Object.keys(sources).filter(key => sources[key].error === "read_failed");
    const at = key => sources[key].loading || before[key] > now ? before[key] : now + NominationUnidentified.PAUSE;
    this.sitesAt = Object.fromEntries(failed.map(key => [key, at(key)]));
  }

  /** What the caravan said of them; one of a release before says nothing. */
  get said() { return this.page.data.unidentified || { participants: {}, again: null }; }

  /** The participants of the chosen list among them. */
  people() {
    const { participants } = this.said;
    return this.page.rows.list.people.filter(p => Object.hasOwn(participants, p.id));
  }

  /** What an outside site's block says of them under the site's name. Two builds of one model are one name. */
  html() {
    const people = this.people();
    if (!people.length) return "";
    const { participants, again } = this.said;
    const named = those => [...new Set(those.map(p => p.name))];
    const [closed, silent] = [true, false].map(none => named(people.filter(p => (participants[p.id] === "no_page") === none)));
    const reading = people.some(p => participants[p.id] === "reading");
    // Each kind has its sentence and, in the same order, its names.
    const kinds = reading ? [[t("nomIdentifying"), named(people)]] : [
      [t("nomUnidentified", { n: silent.length, time: Dating.of(lang).time(again) }), silent],
      [t("nomNoPage", { n: closed.length }), closed],
    ].filter(([, names]) => names.length);
    const more = this.page.rows.button("whichModels", t("nomWhichModels"), "", `class="nm-link" aria-expanded="${this.shown}"`);
    return `<div data-t="nom-unidentified"><p class="nm-muted">${esc(kinds.map(([text]) => text).join(" "))} ${more}</p>
      ${this.shown ? kinds.map(([, names]) => `<p>${esc(names.join(", "))}</p>`).join("") : ""}</div>`;
  }

  /** Whether a row may yet have a number on their account: its site's table came and has the measure, so that a model somebody knows would have one. A model
   *  with no page to know it by has none to wait for. */
  explains({ site }) {
    const { participants } = this.said;
    return site?.at != null && (!site.error || site.error === "read_failed") && this.people().some(p => participants[p.id] !== "no_page");
  }

  /** The names are opened, or put away. */
  toggle() {
    this.shown = !this.shown;
    this.page.paint();
  }

  /** In how many milliseconds the page reads itself: a second after the caravan is to ask again for one of them, or for a site that did not answer,
   *  whichever comes first; 0 when it is to ask for neither. The browser's clock may be another: no wait is longer than the caravan's own, and a time
   *  that is over here is looked for twice a minute. */
  wait() {
    const { again } = this.said;
    const times = [again == null ? 0 : again * 1000, ...Object.values(this.sitesAt)].filter(Boolean);
    if (!times.length) return 0;
    const left = Math.min(...times) - Date.now();
    return left > 0 ? Math.min(left, NominationUnidentified.PAUSE) + 1000 : 30000;
  }
}
