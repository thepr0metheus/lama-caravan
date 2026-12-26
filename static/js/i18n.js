import { CaravanIcon } from "./caravan-icons.js";
// Language + theme: t(), applyLanguage/applyTheme, the language dropdown.
import { AliasRoles } from "./alias-roles.js";
import { CopyReasons } from "./copy-reasons.js";
import { option } from "./form.js";
import { HiddenFields } from "./hidden-fields.js";
import { HiddenWords } from "./hidden-words.js";
import { LANG_KEY, LANGS, hasKey, loadLanguage, messages, storedLanguage, translate } from "./i18n-data.js";
import { $, escapeHtml, sayRefusals } from "./utils.js";
import { HeaderLanguage, PageTheme } from "./header-preferences.js";
import { TitleWords } from "./title-words.js";
import { fieldWords } from "./engine-words.js";

export let lang = storedLanguage();
export let theme = PageTheme.stored(localStorage);
/** A sentence of the page's dictionary. It also goes past the markup, into a hover, a question or a toast, so a value of it that is hidden from its
 *  reader is said here (issue #772). */
export function t(key, vars = {}, rich = false) {
  const said = translate(lang, key, vars, rich);
  return typeof said === "string" ? HiddenWords.said(said) : said;
}

/**
 * The words to show the operator for a refusal the controller answered with (issue #167: a start the controller refused arrived as a
 * toast of its English sentence). The controller names a refusal it expects a page to translate by a `key` and its `params` beside the
 * English `error` (rules::AppError::answer); a page that has those words says them in the reader's language, and one that does not, or a
 * failure that came from a gateway and has no answer at all, shows the sentence it was given — which is what every page did before.
 * @param error an Error thrown by api() (its `data` is the controller's whole answer), or that answer itself
 */
export function errorWords(error) {
  const said = error?.data ?? error;
  // No words for the key, or no key at all: the sentence the controller said in English, which is all any page showed before an answer
  // carried a key. An Error first (api() puts the answer's `error` there), then a bare answer read from the wire.
  // A role the refusal names by its ID (#650) is said by its name in the reader's language.
  const asItCame = () => String(error?.message ?? said?.error ?? error);
  if (!said || !hasKey(lang, said.key)) return asItCame();
  const params = { ...AliasRoles.namedIn(said.params, t) };
  // The controller sends refusal parameters as strings. A plural needs a number.
  if (said.key === "bvTextLength" && /^[0-9]+$/.test(params.n)) params.n = Number(params.n);
  if (said.key === CopyReasons.FOLDER_KEEPS) {
    params.why = CopyReasons.said(said.params, t);
    // The machine names its models for a reason this page has no sentence for: they stand in the machine's own.
    if (!params.why) return asItCame();
  }
  if (said.key.startsWith("train")) {
    if (params.kind === "projector") params.kind = t("partProjector");
    if (params.kind === "draft") params.kind = t("partDraft");
    if (params.place === "card") params.place = "GPU";
    if (params.place === "ram") params.place = t("partPlaceRam");
    if (params.place === "ssd") params.place = "SSD";
  }
  const words = t(said.key, params);
  if (params.inputAlias) return `${params.inputAlias} · ${words}`;
  return params.keepGroup ? `${words} ${t("trainKeep", { group: params.keepGroup })}` : words;
}

// A page printing err.message and a page reading the answer directly use the same dictionary.
sayRefusals(errorWords);
// What a page may not show its reader is said in the language the page has at the moment it draws, and no field that says it is typed into.
HiddenWords.word = () => t("hiddenValue");
HiddenFields.watch(globalThis.document);

// What a page wants repainted after its language changes, beyond the
// attribute pass that applyLanguage() does everywhere.
//
// This module used to decide that itself: it imported the BOARD's renderAll()
// and called it on every page except the one global it knew to check. On
// /models and /system that guess was wrong — renderAll() reads the board's
// `state`, which those pages never populate, so a language switch threw
// partway through and whatever the page itself needed repainting never
// happened. It also meant a module every page shares imported the board's
// renderer, which imports this one straight back.
//
// A shared module should not have to know what any page contains. Each page
// says what to repaint; the default is nothing, which is correct for a page
// whose translated text is all in [data-i18n*] attributes.
let repaintAfterLangChange = null;
export function onLangChange(fn) { repaintAfterLangChange = fn; }

// Programmatic language switch (also used by the onboarding tour's picker).
// Async since the split: a language's table is its own module now, so it has to
// arrive before anything re-renders in it. Callers may ignore the promise —
// nothing renders until the await resolves, and if the file cannot be had
// loadLanguage falls back to English rather than leaving the page stringless.
export async function setLang(code) {
  if (!code || code === lang || !LANGS.some((l) => l.code === code)) return;
  lang = await loadLanguage(code);
  localStorage.setItem(LANG_KEY, lang);
  applyLanguage();
  repaintAfterLangChange?.();
}

/** Bring in the stored language before the first render. Every page calls this
 *  once at boot; until it resolves the only table present is English, and a
 *  render in that window would paint English and never repaint.
 *  /hf has words of its own and calls this when it first needs the shared ones
 *  (a deletion), with the language it speaks by then: its tour changes that
 *  language without a reload. */
export async function initLanguage(code = lang) {
  lang = await loadLanguage(code);
  return lang;
}

/** What a field means: the words of the package that names it (#447: in the page's language, else English), else the dictionary's. A field
 *  has one home — the package's or the dictionary's (scripts/check_engine_packages.py) — so the order loses no word. Empty when nobody says. */
export function fieldHelp(field) {
  return fieldWords.of(field, lang) || messages[lang]?.fieldHelp?.[field] || messages.en.fieldHelp[field] || "";
}

export function labelWithTip(field) {
  const help = fieldHelp(field);
  return `
    <div class="label-row">
      <label for="${field}">${field}</label>
      <button class="tip-trigger" type="button" data-fieldhelp="${field}" aria-label="${field}: ${help}">
        ?
        <span class="tooltip" role="tooltip">${help}</span>
      </button>
    </div>
  `;
}

export function applyTheme() {
  document.documentElement.dataset.theme = theme;
  document.querySelectorAll("[data-theme-choice]").forEach((button) => {
    button.classList.toggle("active", button.dataset.themeChoice === theme);
  });
}

export function applyLanguage() {
  document.documentElement.lang = lang;
  // A note of a panel that is about one field (`data-words-field`) says what the package of that field says of it (#447), and while no package
  // has said it, the word its `data-i18n` names — the sentence the panel had before the package took it over.
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    const word = fieldWords.of(el.dataset.wordsField, lang);
    const icon = { scoutAddTitle: "add", scoutFindButton: "search", topologyAddCloud: "add", tabFavorites: "favorite" }[key];
    if (word != null) el.textContent = word;
    else if (icon) CaravanIcon.paint(el, icon, t(key));
    else if (key === "pagePanelNote") el.innerHTML = t(key, {}, true);
    else el.textContent = t(key);
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    el.placeholder = t(el.dataset.i18nPlaceholder);
  });
  // A hover may be made of several keys, apart by a space (issue #76): the icon of a page in the bar names its page, then says what the
  // page is for — with the bar tight, the icon is all that stands of it. One rule for the join, the one /hf's own table uses too.
  document.querySelectorAll("[data-title-i18n]").forEach((el) => TitleWords.apply(el, t));
  // Name only, no hover tooltip — for a control that needs a name for assistive
  // technology but has no visible label to borrow one from. [data-title-i18n]
  // would also plant a title, which on a text field is just noise. Same
  // attribute name the sign-in page uses.
  document.querySelectorAll("[data-i18n-aria]").forEach((el) => {
    el.setAttribute("aria-label", t(el.dataset.i18nAria));
  });
  // Dynamic (?) tooltips are built with fieldHelp()/t() at render time, not via
  // [data-i18n] (which would overwrite the whole element, wiping the "?" glyph
  // and the tooltip). Refresh their text + aria IN PLACE so switching language
  // updates an OPEN cell editor without rebuilding its inputs (that would drop
  // unsaved edits). Field NAMES stay as the raw env-var keys, by design.
  document.querySelectorAll("[data-fieldhelp]").forEach((el) => {
    const key = el.dataset.fieldhelp;
    const help = fieldHelp(key);
    const tip = el.querySelector(".tooltip");
    if (tip) tip.textContent = help;
    el.setAttribute("aria-label", `${key}: ${help}`);
  });
  document.querySelectorAll("[data-fieldhelp-text]").forEach((el) => {
    el.textContent = fieldHelp(el.dataset.fieldhelpText);
  });
  document.querySelectorAll("[data-i18n-tip]").forEach((el) => {
    const text = t(el.dataset.i18nTip);
    const tip = el.querySelector(".tooltip");
    if (tip) tip.textContent = text;
    el.setAttribute("aria-label", text);
  });
  // Composed texts (a key + runtime params, e.g. the cell-editor title with the
  // server name, or the state-dependent Apply/Restart button) cannot be
  // re-rendered from a data attribute — modules listen for this event and
  // refresh their own pieces if visible.
  window.dispatchEvent(new CustomEvent("caravan:langchange"));
  renderLangSelect();
}

// Build/refresh the language dropdown to reflect the current `lang`.
export function renderLangSelect() {
  new HeaderLanguage(document).render(LANGS, lang);
}

export function setupLangSelect() {
  const picker = new HeaderLanguage(document);
  picker.bind(setLang);
  picker.render(LANGS, lang);
}

export function helpTip(key) {
  const text = t(key);
  return `
    <span class="inline-tip help-tip" tabindex="0" data-i18n-tip="${key}" aria-label="${escapeHtml(text)}">
      ?
      <span class="tooltip" role="tooltip">${escapeHtml(text)}</span>
    </span>
  `;
}

