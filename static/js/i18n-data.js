import { CaravanIcon } from "./caravan-icons.js";
import { HtmlText } from "./escape-html.js";
// UI translation data. Six languages since 2026-11-01 (the owner: keep these, widen later if needed; the fourteen
// cut then are in the git history, in the commit that cut them); strings missing from a language fall back to English
// (see t() in i18n helpers).
// `emoji` is the language's picture in the list the header opens, and nowhere else: the one exception to «SVG icons in place of emoji» (#693),
// the owner's word of 2026-12-22, «Картинки вместо значка» (#700) — one icon stood on all six rows and told none of them apart.
export const LANGS = [
  { code: "en", label: "English", emoji: "☕" },
  { code: "zh", label: "中文", emoji: "🐼" },
  { code: "es", label: "Español", emoji: "🥘" },
  { code: "de", label: "Deutsch", emoji: "🥨" },
  { code: "ru", label: "Русский", emoji: "🪆" },
  { code: "ar", label: "العربية", emoji: "🕌" },
];

// ── the tables themselves ────────────────────────────────────────────────────
// One file per language under ./i18n/, loaded when that language is selected.
// They used to live here, all of them (twenty then), in a single 1.95 MB module that
// every page downloaded in full to render ONE of them — 62% of the JS on the
// board, and the largest thing on a cold load by a wide margin.
//
// `en` is the exception and is imported statically: t() falls back to English
// for any key a translation is missing, and that fallback is synchronous, so
// English has to be there before the first render regardless of the language.
// An English UI therefore still loads exactly one table.
import en from "./i18n/en.js";

export const messages = { en };

/** Where the chosen language is kept in the browser. /hf keeps it under the same name
 *  (LANG_KEY in hf-text.js), so a language chosen on one page holds on every page. */
export const LANG_KEY = "llamacppAdminLang";

/** The chosen language, or English when none was chosen or the browser refuses storage. */
export function storedLanguage() {
  try { return localStorage.getItem(LANG_KEY) || "en"; } catch (_) { return "en"; }
}

/** Counting in a language: a number in that language's figures and the plural form the language gives it, both by the language's own
 *  rules (CLDR, through Intl) — none is written here. A string that counts says so in the ICU MessageFormat form
 *  `{n, plural, one {# token} few {# токена} many {# токенов} other {# tokens}}`: a branch for each plural category of its language, `#`
 *  the number in that language's figures, `other` the form for what no other branch names. translate() writes such a block from the var
 *  of the same name, by the rules of the language the string is written in. A var that is no number leaves the block as it is written:
 *  a count nobody gave shows unfilled, it is never guessed. The digits are Latin in every language, Arabic too: its table writes every
 *  figure in them, and a browser's ICU may give «ar» either. A branch holds no braces: another placeholder stands outside the block.
 *  Until this rule (2026-11-16) no page had one: the trained window read «131,072 токенов» on a Russian page — the browser's own locale
 *  for the figure, and the form of no number (issue #135). check_messages_i18n.py holds every block to the forms of its language. */
export class Counting {
  /** A block, `{name, plural, …}`, and a branch of it, `category {words}`. `=1` is one thing exactly, where a language's «one» is 21 and 31 too: a word that stands
   *  beside names and not beside the figure asks «one or several», `=1 {…} other {…}`. */
  static BLOCK = /\{(\w+), plural,((?:\s*(?:=1|zero|one|two|few|many|other)\s*\{[^{}]*\})+)\s*\}/g;
  static BRANCH = /(=1|zero|one|two|few|many|other)\s*\{([^{}]*)\}/g;
  /** The rules of a language, made once: a language's rules do not change while a page lives. */
  static #made = new Map();

  static of(code) {
    if (!Counting.#made.has(code)) Counting.#made.set(code, new Counting(code));
    return Counting.#made.get(code);
  }

  /** `text`, written in language `code`, with its counts written; a text that counts nothing is returned as it is, and so is what is no
   *  text at all — a key nobody named (`t(undefined)`) has answered undefined, not thrown, and pages lean on that. */
  static written(code, text, vars) {
    return typeof text === "string" && text.includes(", plural,") ? Counting.of(code).fill(text, vars) : text;
  }

  constructor(code) {
    this.code = code;
    this.spans = new Map();
    this.figures = new Intl.NumberFormat(code, { numberingSystem: "latn" });
    this.tenths = new Intl.NumberFormat(code, { minimumFractionDigits: 1, maximumFractionDigits: 1, numberingSystem: "latn" });
    this.hundredths = new Intl.NumberFormat(code, { minimumFractionDigits: 2, maximumFractionDigits: 2, numberingSystem: "latn" });
    this.forms = new Intl.PluralRules(code);
    this.compact = new Intl.NumberFormat(code, { notation: "compact", maximumFractionDigits: 1, numberingSystem: "latn" });
    this.shares = new Intl.NumberFormat(code, { style: "percent", maximumFractionDigits: 1, numberingSystem: "latn" });
  }

  /** `n` in the language's figures: «131 072» in Russian, «131.072» in German and Spanish, «131,072» in English. */
  figure(n) {
    return this.figures.format(n);
  }

  /** A measured size rounded to tenths, including a trailing zero in the page language. */
  tenth(n) {
    return this.tenths.format(n);
  }

  /** The same rounded to hundredths, for small sizes that stand one under another. */
  hundredth(n) {
    return this.hundredths.format(n);
  }

  /** A large count as the eye reads it at a glance: 11 601 101 → «11,6 млн» in Russian, "11.6 M" in English (issue #273: «Длинное
   *  число читается глазом сразу, точная цифра остаётся доступной»). Below ten thousand the exact figure is already short, and stays:
   *  «28 997» is a token counters line, not a rounding to show. */
  short(n) {
    return Math.abs(n) < 10_000 ? this.figure(n) : this.compact.format(n);
  }

  /** A share of a whole, written by the language: 0.437 → «43,7 %» in Russian, "43.7%" in English. */
  percent(part) {
    return this.shares.format(part);
  }

  /** A length of time in the language's shortest words: «5 ч», «7 д.», "5h", "7d", «5小时». `unit` is Intl's own word: "minute", "hour", "day". */
  span(n, unit) {
    if (!this.spans.has(unit)) {
      this.spans.set(unit, new Intl.NumberFormat(this.code, { style: "unit", unit, unitDisplay: "narrow", numberingSystem: "latn" }));
    }
    return this.spans.get(unit).format(n);
  }

  /** The plural category the language gives `n`: "one", "two", "few", "many", "other"… */
  form(n) {
    return this.forms.select(n);
  }

  /** Each block of `text` whose var in `vars` is a count, written in that number's form. A count is a number or its bare figures, "160": so a refusal
   *  of the controller brings it. "?" is a count the page does not know, and stands by the word of many (issue #787). */
  fill(text, vars) {
    return text.replace(Counting.BLOCK, (block, name, branches) => {
      const n = /^\d+$/.test(vars[name]) ? Number(vars[name]) : vars[name], unknown = n === "?";
      if (!unknown && (typeof n !== "number" || !Number.isFinite(n))) return block;
      const said = Object.fromEntries([...branches.matchAll(Counting.BRANCH)].map(([, form, words]) => [form, words]));
      const words = unknown ? said.other : said[`=${n}`] ?? said[this.form(n)] ?? said.other;
      return words === undefined ? block : words.replaceAll("#", unknown ? n : this.figure(n));
    });
  }
}

/** A list of words in a sentence, joined as the language joins them (CLDR, through Intl): «22.12 и t0002», "22.12 and t0002", «22.12和t0002». */
export class Listing {
  static #made = new Map();

  static of(code) {
    if (!Listing.#made.has(code)) Listing.#made.set(code, new Listing(code));
    return Listing.#made.get(code);
  }

  constructor(code) {
    this.lists = new Intl.ListFormat(code, { style: "long", type: "conjunction" });
  }

  /** `words` as one text: each as `mark` writes it — a page sets it apart (IsolatedWords) —, and between them what the language puts there. */
  written(words, mark = String) {
    const left = [...words];
    return this.lists.formatToParts(words.map(String)).map(({ type, value }) => (type === "element" ? mark(left.shift()) : value)).join("");
  }
}

/** A moment in a language: the page's own way of writing a date and a time (CLDR, through Intl), its digits Latin in every language as the
 *  page's figures are (Counting). Until this rule (issue #159) every page asked the BROWSER's locale — `new Date(…).toLocaleString()` — or
 *  hard-coded "en-US", so a Russian page in an English browser wrote its dates English, and an English page in a Russian browser Russian.
 *  Now one rule writes them all, here, by the language the page is in; the guard check_page_lang_formats.py reds any `toLocaleString(` /
 *  `toLocaleDateString(` / `toLocaleTimeString(` / `Intl.*Format` outside this file, so a page cannot ask the browser again.
 *  A moment is epoch SECONDS as the controller keeps them, or a Date already made; a moment nobody gave (not a finite number, not a Date)
 *  reads as "" — absence named, never a made-up date (patterns: absence is its own state). The named formats are the fleet's own, each the
 *  option set a page already used, so the look stays and only the language changes. `now` (ms) tells this year's date from another year's;
 *  `timeZone` says the moment in a zone other than the browser's. */
export class Dating {
  static #made = new Map();

  static of(code) {
    const said = typeof code === "string" && code !== "" ? code : "en";
    if (!Dating.#made.has(said)) Dating.#made.set(said, new Dating(said));
    return Dating.#made.get(said);
  }

  constructor(code) {
    this.code = code;
    this.#fmt = new Map();
  }

  #fmt;

  /** The language's formatter for an option set, made once: a language's rules do not change while a page lives. Latin digits always. */
  #format(options) {
    const key = JSON.stringify(options);
    if (!this.#fmt.has(key)) this.#fmt.set(key, new Intl.DateTimeFormat(this.code, { numberingSystem: "latn", ...options }));
    return this.#fmt.get(key);
  }

  /** The moment as a Date: epoch seconds, or a Date already made; null for what is no moment. */
  #when(at) {
    if (at instanceof Date) return Number.isFinite(at.getTime()) ? at : null;
    const seconds = Number(at);
    return Number.isFinite(seconds) ? new Date(seconds * 1000) : null;
  }

  #zone(timeZone) { return timeZone ? { timeZone } : {}; }

  /** Whether the moment's year is not the year of `now` (ms): a date of another year says its year. */
  #otherYear(when, now, timeZone) {
    const year = (moment) => this.#format({ year: "numeric", ...this.#zone(timeZone) }).format(moment);
    return year(when) !== year(new Date(Number(now)));
  }

  /** Hour and minute, «11:42». */
  time(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ hour: "2-digit", minute: "2-digit", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Hour, minute and second, the page's own time-of-day — what `toLocaleTimeString()` writes. */
  clock(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ timeStyle: "medium", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Hour, minute and second, each two digits. */
  timeSec(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ hour: "2-digit", minute: "2-digit", second: "2-digit", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day and month by name, «16 ноя». */
  day(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ day: "numeric", month: "short", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day, month by name and year, «16 ноя 2026». */
  dayYear(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ day: "numeric", month: "short", year: "numeric", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** The page's own date, the way `toLocaleDateString(lang)` writes it. */
  date(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day and month in figures, «16.11», the year only when it is not this one. */
  dayNum(at, { now = Date.now(), timeZone } = {}) {
    const when = this.#when(at);
    if (!when) return "";
    const other = this.#otherYear(when, now, timeZone);
    return this.#format({ day: "numeric", month: "numeric", ...(other ? { year: "numeric" } : {}), ...this.#zone(timeZone) }).format(when);
  }

  /** Day and month in figures, «16.11», never a year — a verdict's short day. */
  dayFigures(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ day: "numeric", month: "numeric", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day, month by name and time, «16 ноя, 11:42». */
  moment(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day, month and time, each two digits, «16.11, 11:42». */
  numeric(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** Day, month and time in figures, the year only when it is not this one — a row's short moment. */
  short(at, { now = Date.now(), timeZone } = {}) {
    const when = this.#when(at);
    if (!when) return "";
    const other = this.#otherYear(when, now, timeZone);
    return this.#format({ day: "numeric", month: "numeric", hour: "2-digit", minute: "2-digit", ...(other ? { year: "numeric" } : {}),
                          ...this.#zone(timeZone) }).format(when);
  }

  /** The whole moment: the date written long and the time short — a hover, a path. */
  whole(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ dateStyle: "long", timeStyle: "short", ...this.#zone(timeZone) }).format(when) : "";
  }

  /** From one moment to another as the language writes a stretch, what both share said once: `options` are the format's own. */
  #stretch(from, to, options) {
    const [a, b] = [this.#when(from), this.#when(to)];
    return a && b ? this.#format(options).formatRange(a, b) : "";
  }

  /** From one day to another, «21–24 дек.», the year only when one of them is not of this one (issue #737). */
  days(from, to, { now = Date.now(), timeZone } = {}) {
    const other = [from, to].some((at) => this.#otherYear(this.#when(at), now, timeZone));
    return this.#stretch(from, to, { day: "numeric", month: "short", ...(other ? { year: "numeric" } : {}), ...this.#zone(timeZone) });
  }

  /** From one whole moment to another, «24 декабря 2026 г., 18:09–18:10» — a hover. */
  wholeDays(from, to, timeZone) {
    return this.#stretch(from, to, { dateStyle: "long", timeStyle: "short", ...this.#zone(timeZone) });
  }

  /** From one hour and minute to another, «18:09–18:10»: each as `time` writes it, so that the hours of a list look alike — `formatRange` puts words of its
   *  own beside them, «Uhr» in German. A half of the day both have is said once, at the end: «06:09–06:10 PM». Within one minute they are one time. */
  hours(from, to, timeZone) {
    const [first, last] = [this.time(from, timeZone), this.time(to, timeZone)];
    if (first === last && to - from < 60) return last;
    const [a, b] = [from, to].map((at) => this.#format({ hour: "2-digit", minute: "2-digit", ...this.#zone(timeZone) }).formatToParts(this.#when(at)));
    const half = (parts) => parts.find(({ type }) => type === "dayPeriod")?.value;
    const once = half(a) === half(b) && this.date(from, timeZone) === this.date(to, timeZone);
    const bare = a.filter(({ type }) => type !== "dayPeriod").map(({ value }) => value).join("").trim();
    return `${once ? bare : first}–${last}`;
  }

  /** Date and time together, the way `toLocaleString()` writes them but in the page's language. */
  dateTime(at, timeZone) {
    const when = this.#when(at);
    return when ? this.#format({ year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric",
                                 ...this.#zone(timeZone) }).format(when) : "";
  }
}

/** One string in language `code`: its own, else English, else the key itself. Its counts are
 *  written first, by the rules of the language the string is in (Counting); then its {name}
 *  placeholders are filled from `vars` — every one of them: a placeholder may legitimately
 *  appear twice in one string (scoutFindNone names {port} in both sentences).
 *  The one rule for every page: t() (i18n.js) and the brook's switch (river.js) both ask here. */
export function translate(code, key, vars = {}, rich = false) {
  const own = messages[code]?.[key];
  const source = own || messages.en[key];
  if (!source) return rich ? HtmlText.escape(key) : key;
  const text = Counting.written(own ? code : "en", source, vars);
  // Parse only the dictionary. A name containing [[add|+]], {n} or HTML is still a name.
  const template = rich ? HtmlText.escape(text) : text;
  return template.replace(/\[\[([a-z-]+)\|([^\]]*)\]\]|\{(\w+)\}/g, (token, icon, plain, name) => {
    if (icon) return rich ? CaravanIcon.html(icon) : plain;
    if (!Object.hasOwn(vars, name)) return token;
    return rich ? HtmlText.escape(vars[name]) : String(vars[name]);
  });
}

/** Whether the page has words for `key` — in language `code` or in English, the two tables `translate` reads by. A page that hands a key it
 *  does not hold to `translate` gets the key itself, which reads as a bug to the operator; a refusal named by a key the tables do not hold
 *  (issue #167: the controller names its refusals so the page can say them) is therefore shown as it was said. */
export function hasKey(code, key) {
  return !!messages[code]?.[key] || !!messages.en[key];
}

const KNOWN = new Set(LANGS.map((l) => l.code));

// Modules that add their own strings to a language table — the onboarding tours
// keep theirs in onboarding-strings.js and merge them in. That merge used to run
// once at import, when every language was already present. Now a table arrives
// later than the module does, so the merge has to run again for each one, or a
// tour in Japanese would silently be a tour in English.
const _augmenters = [];

export function onLanguageLoaded(fn) {
  _augmenters.push(fn);
  Object.keys(messages).forEach((code) => fn(code, messages[code]));
}

/** Load one language's table into `messages`. Idempotent; resolves to the code
 *  actually available, which is "en" when the requested file cannot be had —
 *  a missing translation must not leave the page with no strings at all. */
export async function loadLanguage(code) {
  const want = String(code || "").trim();
  if (!want || !KNOWN.has(want) || messages[want]) return messages[want] ? want : "en";
  try {
    messages[want] = (await import(`./i18n/${want}.js`)).default;
    _augmenters.forEach((fn) => fn(want, messages[want]));
    return want;
  } catch (err) {
    console.warn(`i18n: ${want} unavailable, staying on English`, err);
    return "en";
  }
}

/** Every language at once. For the CI guards that compare them all against
 *  English — never call this from the page; it is the megabytes this split exists
 *  to avoid. */
export async function allMessages() {
  await Promise.all(LANGS.map((l) => loadLanguage(l.code)));
  return messages;
}
