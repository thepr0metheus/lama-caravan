#!/usr/bin/env python3
"""Snapshot of static/js/quants-page.js — the /quants page (issue #17, redrawn by issue #274).

The owner, first: «надо где то сделать отдельную страницу где будут хот расшифроввать какие кванты,
форматы моделей бывают и почему так, чем отличаются к примеру IQ4_XS от Q4_K_S что значат каждая буква».
The owner, on 2026-11-28, about what that page had become: «44 кванта напечатаны дважды, квант нельзя
найти, а выбор нечем посчитать» — six sections, four screens of scrolling, no field to type in, and the
same 3.8 average bits called «the usual balance» on one line and «loses too much» on another.

Pinned by value. The reading of a name: broken into its tokens (and a name the rule cannot read is null,
not a guess); the notes composed from the tokens' words; the anatomy chips; the legend covering every
token and standing in the 5 groups a token's question puts it in, each token in exactly one, its size
grades walking from the smallest to the largest (issue #312).
The list, once and only once (issue #274): every quant the one table of bits weighs, in the family its
name falls into, every number and verdict read from HfQuant — a family's header says what its names share
and a row keeps only what sets it apart; a name's own words are the tokens that answer a question, so a
whole-format name adds nothing beside itself; the quality band and its colour come from the AVERAGE bits,
so equal bits earn one verdict (Q3_K_XL and IQ4_XS both weigh 3.8 and now both stand in one band), no
band is empty and no two bands' ranges overlap; a search finds by name, letter or number and says so when
nothing matches; a family chip narrows the list and keeps what was typed.
The page's shape: what a quant is, the owner's example, the list, then the key to the names and the
formats. The example stands before the list, not 4000 px below it.
And the surroundings: the boot rendering the page ready, a language change repainting it, the account chip
shown only when the controller says who is signed in.

Run: python3 scripts/test_js_quants_page.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const docListeners = {};
document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); };
document.body = { dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
const Q = await import(pathToFileURL(process.env.JS_ROOT + "/quants-page.js").href);
const H = await import(pathToFileURL(process.env.JS_ROOT + "/hf-repo-view.js").href);
const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const mkEl = (props = {}) => ({ innerHTML: "", textContent: "", hidden: true, dataset: {}, attrs: {}, listeners: {},
  addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, setAttribute(k, v) { this.attrs[k] = v; }, ...props });
const F = () => globalThis.__fields;
const settle = async () => { for (let i = 0; i < 6; i++) await new Promise((r) => setImmediate(r)); };
const boot = async () => { for (const fn of docListeners.DOMContentLoaded) await fn(); await settle(); };
const reset = () => {
  localStorage.clear();
  globalThis.__fields = { quantsRoot: mkEl(), userChip: mkEl(), userChipName: mkEl(), userMenu: mkEl(), projectGitBranch: mkEl() };
  globalThis.__fetchCalls.length = 0;
  globalThis.__fetchReply = { "/api/auth/me": { enabled: true, authenticated: true, user: "owner", role: "admin" }, "/health": { version: "1.3.0", commit: "abc" } };
};
reset();
"""

PINS = [
    ("boot_renders_the_page", "",
     r"""await (async () => { await boot(); const h = F().quantsRoot.innerHTML; return [h.includes('data-t="quants-intro"'), h.includes('data-t="quants-table"'), h.includes('data-t="quants-compare"'), h.includes('data-t="quants-name"'), h.includes('data-t="quants-formats"'), document.body.dataset.tState]; })()""",
     '[true,true,true,true,true,"ready"]',
     "загрузка: все пять разделов нарисованы, страница ready"),

    # The page's shape (issue #274, items 1 and 7): what a quant is, the owner's example of a choice, the
    # list, and only then the key to the names. The example used to stand fifth of six, 4000 px down.
    ("order_of_the_page", "",
     r"""(() => { const h = new Q.QuantsPage(document).html(); const at = (id) => h.indexOf('data-t="' + id + '"'); const a = ["quants-intro", "quants-compare", "quants-table", "quants-name", "quants-formats"].map(at); return [a.every((x) => x >= 0), a.every((x, i) => !i || a[i - 1] < x)]; })()""",
     '[true,true]',
     "порядок страницы: правило, пример выбора, список — и только потом ключ к именам и форматам (issue #274)"),

    ("name_parts", "",
     r"""[Q.QuantName.parts("IQ4_XS").map((p) => p.text), Q.QuantName.parts("Q4_K_S").map((p) => p.text), Q.QuantName.parts("Q4_0").map((p) => p.text), Q.QuantName.parts("IQ2_XXS").map((p) => p.text), Q.QuantName.parts("Q6_K").map((p) => p.text), Q.QuantName.parts("F16").map((p) => p.text), Q.QuantName.parts("BF16").map((p) => p.text)]""",
     '[["IQ","4","XS"],["Q","4","K","S"],["Q","4","0"],["IQ","2","XXS"],["Q","6","K"],["F16"],["BF16"]]',
     "имя разобрано на токены: IQ4_XS → IQ·4·XS, Q4_K_S → Q·4·K·S, легаси Q4_0, IQ2_XXS, Q6_K без ступени; F16/BF16 — целые имена"),

    ("name_parts_negative", "",
     r"""[Q.QuantName.parts("NOT_A_QUANT"), Q.QuantName.parts(""), Q.QuantName.parts("Q4_K_ZZZ"), Q.QuantName.note("NOT_A_QUANT")]""",
     '[null,null,null,""]',
     "negative: нечитаемое имя — null (отсутствие, не догадка), заметка пустая; неизвестная ступень ZZZ не разбирается"),

    ("name_parts_vendor_prefix", "",
     r"""[Q.QuantName.parts("UD-Q4_K_XL").map((p) => p.text), Q.QuantName.parts("UD-IQ4_XS").map((p) => p.text), Q.QuantName.parts("ud-q4_k_m").map((p) => p.text)]""",
     '[["UD","Q","4","K","XL"],["UD","IQ","4","XS"],["UD","Q","4","K","M"]]',
     "вендорный префикс UD- (Unsloth Dynamic) — отдельный токен перед базовой схемой; регистр не важен (issue #72)"),

    ("name_base_strips_vendor", "",
     r"""[Q.QuantName.base("UD-IQ4_XS"), Q.QuantName.base("UD-Q4_K_XL"), Q.QuantName.base("Q4_K_S"), Q.QuantName.base("F16"), Q.QuantName.base("XX-Q4_K_S")]""",
     '["IQ4_XS","Q4_K_XL","Q4_K_S","F16","XX-Q4_K_S"]',
     "base снимает известный вендорный префикс (UD-) до базовой схемы; неизвестный префикс и имя без префикса — как есть (issue #73)"),

    ("name_parts_vendor_negative", "",
     r"""[Q.QuantName.parts("XX-Q4_K_XL"), Q.QuantName.parts("UD-NOT_A_QUANT"), Q.QuantName.parts("UD-"), Q.QuantName.note("XX-Q4_K_XL")]""",
     '[null,null,null,""]',
     "negative: неизвестный префикс XX- не разобран (отсутствие, не догадка); префикс без читаемой базы — null; заметка пустая (issue #72)"),

    ("note_vendor_prefix", "",
     r"""[Q.QuantName.note("UD-Q4_K_XL"), Q.QuantName.note("UD-IQ4_XS")]""",
     '["Unsloth Dynamic · classic · K-quant · extra-large","Unsloth Dynamic · importance-aware · extra-small"]',
     "заметка (слова карточки кванта) учитывает префикс: слово UD стоит первым, дальше слова базовой схемы (issue #72)"),

    ("anatomy_chip_vendor_prefix", "",
     r"""(() => { const h = Q.QuantsPage.chipsHtml("UD-Q4_K_XL"); return [h.includes('class="quants-chip" data-t="quants-chip" data-t-id="UD"'), h.includes('data-t-id="XL"'), h.includes("Unsloth Dynamic"), h.includes('data-t-id="4"')]; })()""",
     '[true,true,true,true]',
     "анатомия UD-имени: префикс — чип со своим словом (без is-digit), цифра и базовая схема следом (issue #72)"),

    ("legend_explains_ud", "",
     r"""(() => { const h = new Q.QuantsPage(document).nameHtml(); return [h.includes('data-t="quants-legend-row" data-t-id="UD"'), h.includes("Unsloth Dynamic")]; })()""",
     '[true,true]',
     "легенда объясняет UD = Unsloth Dynamic (issue #72): строка префикса с пояснением на месте"),

    ("notes_from_tokens", "",
     r"""[Q.QuantName.note("Q4_K_S"), Q.QuantName.note("IQ4_XS"), Q.QuantName.note("Q4_0"), Q.QuantName.note("Q4_1"), Q.QuantName.note("IQ4_NL"), Q.QuantName.note("F16")]""",
     '["classic · K-quant · small","importance-aware · extra-small","classic · legacy","classic · legacy + offset","importance-aware · non-linear","float16"]',
     "заметка собрана из слов токенов (цифра — в колонке битности): одна легенда на все заметки"),

    ("anatomy_chips", "",
     r"""(() => { const h = Q.QuantsPage.chipsHtml("IQ4_XS"); return [h.includes('data-t="quants-chip" data-t-id="IQ"'), h.includes('data-t-id="4"'), h.includes('data-t-id="XS"'), h.includes("is-digit"), h.includes("importance-aware")]; })()""",
     '[true,true,true,true,true]',
     "анатомия: каждый токен — чип со своим коротким словом, цифра помечена is-digit"),

    # The one list (issue #274, item 2: «список из 44 квантов напечатан дважды»).
    ("list_reads_hfquant", "",
     r"""(() => { const rows = Q.QuantsPage.rows(); const known = H.HfQuant.known(); const fams = Q.QuantName.families(); return [rows.length === known.length, new Set(rows.map((r) => r.quant)).size === known.length, rows.every((r) => r.avg === H.HfQuant.avgBits(r.quant) && r.band === H.HfQuant.band(r.quant)), fams.map((g) => [g.key, g.rows.length]), fams.map((g) => g.top)]; })()""",
     '[true,true,true,[["float",3],["k",24],["legacy",5],["iq",12]],[32,8.5,8,4]]',
     "один список: каждый известный квант ровно один раз, биты и полоса — из HfQuant (одна таблица с /hf); семейства от эталона к теряющим больше всех"),

    ("the_list_is_printed_once", "",
     r"""(() => { const h = new Q.QuantsPage(document).html(); const count = (t) => (h.match(new RegExp('data-t="' + t + '"', "g")) || []).length; return [count("quants-row"), count("quants-band"), count("quants-family"), h.includes('data-t="quants-scale-quant"'), h.includes('data-t="quants-step"')]; })()""",
     '[44,44,4,false,false]',
     "разметка: 44 строки и 44 слова о полосе — один раз; ни чипов шкалы, ни её ступеней на странице больше нет (issue #274)"),

    ("band_by_average_not_by_the_digit", "",
     r"""["Q3_K_XL", "IQ4_XS", "Q3_K_XXL", "IQ4_NL", "Q8_K_XL", "Q8_0", "F16", "Q4"].map((q) => [H.HfQuant.avgBits(q), H.HfQuant.band(q), H.HfQuant.isLow(q)])""",
     '[[3.8,"quantsQualityMid",false],[3.8,"quantsQualityMid",false],[3.9,"quantsQualityMid",false],'
     '[4,"quantsQualityMid",false],[8.5,"quantsQualityTop",false],[8,"quantsQualityTop",false],'
     '[16,"quantsQualityRef",false],[null,"",false]]',
     "полоса считается по СРЕДНИМ битам: 3,8 у Q3_K_XL и IQ4_XS — одна оценка и ни одного «loses too much»; 8,5 — почти без потерь, а не эталон; невзвешенному — никакого вердикта (issue #274, item 5)"),

    ("bands_neither_gap_nor_overlap", "",
     r"""(() => { const bands = Q.QuantName.bands(); const ranges = bands.map((b) => [b.from, b.to]); return [bands.map((b) => [b.band, b.count]), bands.every((b) => b.count > 0), ranges.every((r, i) => !i || ranges[i - 1][1] < r[0]), bands.every((b) => Q.QuantName.tone(b.band) === b.tone)]; })()""",
     '[[["quantsQualityLow",17],["quantsQualityMid",12],["quantsQualityHigh",10],["quantsQualityTop",2],["quantsQualityRef",3]],true,true,true]',
     "полосы: ни одна не пуста, диапазоны средних бит не пересекаются (было: 0.5–3.9 против 3.8–4.95) и цвет полосы — тот же, что у её слова"),

    ("families_say_their_shared_words_once", "",
     r"""(() => { const h = new Q.QuantsPage(document).rowsHtml(); const once = (w) => (h.match(new RegExp("<span class=\"quants-family-name\">" + w + "</span>", "g")) || []).length; return ["Float", "K-quant", "Legacy", "IQ"].map(once), [once("K-quant"), once("IQ"), h.includes('data-t="quants-family" data-t-id="k"'), h.includes("Q…_K_* blocks")]; })()""",
     '[1,1,true,true]',
     "заголовок семейства — один на полку: слово семьи звучит раз, а не шесть раз в строках (issue #274, item 4)"),

    ("row_keeps_what_sets_it_apart", "",
     r"""(() => { const word = (q) => Q.QuantsPage.rows().find((r) => r.quant === q).variant; return [word("Q4_K_S"), word("Q6_K"), word("Q4_1"), word("Q4_0"), word("IQ4_NL"), word("F32"), Q.QuantName.variant("UD-Q4_K_XL", Q.QuantName.sharedTokens(["Q4_K_S", "Q4_K_XL", "UD-Q4_K_XL"]))]; })()""",
     '["small","","+ offset","","non-linear","","Unsloth Dynamic · extra-large"]',
     "в строке остаётся то, чем она отличается: Q6_K не добавляет ничего, Q4_1 — только смещение (заголовок семейства уже сказал, что оно legacy), формат — ничего сверх своего имени, вендорное имя называет свой префикс"),

    ("nothing_to_add_is_a_dash", "",
     r"""(() => { const h = new Q.QuantsPage(document).rowsHtml(); const row = (q) => { const at = h.indexOf('data-t="quants-row" data-t-id="' + q + '"'); return h.slice(at, h.indexOf("</tr>", at)); }; return [["Q6_K", "F32", "Q4_0"].map((q) => row(q).includes("<td>—</td>")), row("Q4_1").includes("<td>+ offset</td>"), row("Q4_K_S").includes("<td>small</td>")]; })()""",
     '[[true,true,true],true,true]',
     "строке нечего добавить — нарисован тире: это названное «ничего», а не пустота, неотличимая от «не знаю» (issue #274); у legacy-строки своё — лишь смещение, потому что «legacy» уже сказал заголовок"),

    ("low_rows_marked_by_the_band", "",
     r"""(() => { const h = new Q.QuantsPage(document).rowsHtml(); const low = H.HfQuant.known().filter((q) => H.HfQuant.isLow(q)); const notLow = H.HfQuant.known().filter((q) => !H.HfQuant.isLow(q)); return [low.length, low.every((q) => h.includes('class="quants-row is-low" data-t="quants-row" data-t-id="' + q + '"')), notLow.every((q) => h.includes('class="quants-row" data-t="quants-row" data-t-id="' + q + '"')), H.HfQuant.known().every((q) => { const at = h.indexOf('data-t-id="' + q + '"'); const tone = Q.QuantName.tone(H.HfQuant.band(q)); return tone ? h.slice(at, at + 400).includes('class="quants-band is-' + tone + '"') : true; })]; })()""",
     '[17,true,true,true]',
     "приглушены ровно те 17, чью полосу таблица называет теряющей много; слово полосы в её собственном цвете"),

    # Finding a name (issue #274, item 3: «поиска нет: на странице ни одного поля ввода»).
    ("search_finds_a_name_a_letter_a_number", "",
     r"""(() => { const at = (q) => { const p = new Q.QuantsPage(document); p.query = q; return [p.matches(), p.shown().map((g) => [g.key, g.rows.length])]; }; const p = new Q.QuantsPage(document); p.query = "IQ4"; return [at("IQ4"), p.shown().flatMap((g) => g.rows.map((r) => r.quant)), at("iq4"), at("k 4"), new Q.QuantsPage(document).matches()]; })()""",
     '[[2,[["iq",2]]],["IQ4_NL","IQ4_XS"],[2,[["iq",2]]],[5,[["k",5]]],44]',
     "поиск находит по имени, букве и числу, без учёта регистра: IQ4 — два кванта (как на макете), «k 4» — пять K-квантов четвёрки; пустое поле — весь список"),

    ("search_says_nothing_matches", "",
     r"""(() => { const p = new Q.QuantsPage(document); p.query = "zzz"; const h = p.rowsHtml(); return [p.matches(), (h.match(/data-t="quants-row"/g) || []).length, h.includes('data-t="quants-nothing"'), h.includes("zzz"), p.countText()]; })()""",
     '[0,0,true,true,"0 matches"]',
     "negative: по «zzz» ничего — пустой список назван словами с набранным, а не нарисован как целый (issue #274)"),

    ("family_chip_narrows_and_keeps_the_words", 'globalThis.__page = new Q.QuantsPage(document);',
     r"""(() => { const p = globalThis.__page; const idle = p.findHtml(); p.family = "k"; p.query = "IQ4"; const narrowed = p.findHtml(); const narrow = [p.matches(), p.shown().length]; p.query = ""; const shelf = p.findHtml(); return [(idle.match(/data-t="quants-family-chip"/g) || []).length, idle.includes('aria-pressed="true" data-t="quants-family-chip" data-t-id="all">All <span class="ui-count">44</span>'), idle.includes('data-t-id="k">K-quant <span class="ui-count">24</span>'), narrow[0], narrow[1], (p.rowsHtml().match(/data-t="quants-row"/g) || []).length, narrowed.includes('value="IQ4"'), narrowed.includes('aria-pressed="true" data-t="quants-family-chip" data-t-id="k"'), shelf.includes('aria-pressed="true" data-t="quants-family-chip" data-t-id="k"')]; })()""",
     '[5,true,true,0,0,24,true,true,true]',
     "чипов пять (все + четыре семейства) с числами всего списка; семейство и набранные слова сужают список вместе (IQ4 среди K-квантов — ничего), слова остаются в поле, выбранный чип нажат и им остаётся"),

    ("typing_repaints_the_rows_and_not_the_field", "",
     r"""(() => { const rows = { innerHTML: "old" }; const count = { textContent: "" }; const field = { value: "", innerHTML: "the field" }; const root = { querySelector: (s) => (s === '[data-t="quants-rows"]' ? rows : s === '[data-t="quants-count"]' ? count : null) }; const p = new Q.QuantsPage({ getElementById: () => root, addEventListener: () => {} }); p.query = "IQ4"; p.repaintRows(); return [rows.innerHTML.includes('data-t="quants-row" data-t-id="IQ4_XS"'), !rows.innerHTML.includes('data-t="quants-row" data-t-id="Q4_K_M"'), count.textContent, field.innerHTML]; })()""",
     '[true,true,"2 matches","the field"]',
     "набор буквы перерисовывает строки и счётчик — и не трогает поле ввода: каретка остаётся там, где её оставили"),

    ("bands_line_names_every_band", "",
     r"""(() => { const h = new Q.QuantsPage(document).bandsHtml(); const bands = H.HfQuant.known().map((q) => H.HfQuant.band(q)); return [["quantsQualityLow", "quantsQualityMid", "quantsQualityHigh", "quantsQualityTop", "quantsQualityRef"].every((b) => h.includes('data-t="quants-band-note" data-t-id="' + b + '"')), ["0.5–3.3", "3.6–4.95", "5–6.5", "8–8.5", "16–32"].every((r) => h.includes(r + " bits per weight")), H.HfQuant.known().every((q) => bands.includes(H.HfQuant.band(q)))]; })()""",
     '[true,true,true]',
     "под таблицей — одна строка о пяти полосах с их средними битами: это знание осталось, вторая таблица из 44 чипов — нет (issue #274, item 2)"),

    ("comparison_from_the_table", "",
     r"""(() => { const h = new Q.QuantsPage(document).compareHtml(); return [h.includes('data-t-id="IQ4_XS"'), h.includes('data-t-id="Q4_K_S"'), h.includes("<strong>" + H.HfQuant.avgBits("IQ4_XS") + "</strong>"), h.includes("<strong>" + H.HfQuant.avgBits("Q4_K_S") + "</strong>"), h.includes("3.8"), h.includes("4.2"), h.includes("24%"), h.includes("26%")]; })()""",
     '[true,true,true,true,true,true,true,true]',
     "сравнение IQ4_XS и Q4_K_S: обе карточки, биты 3.8 и 4.2 — из таблицы, размеры ≈24% и ≈26% от F16"),

    ("size_pct", "",
     r"""[Q.QuantName.sizePct(3.8), Q.QuantName.sizePct(4.2), Q.QuantName.sizePct(8), Q.QuantName.sizePct(16), Q.QuantName.sizePct(32)]""",
     '[24,26,50,100,200]',
     "доля от F16: 3.8 → 24%, 4.2 → 26%, 8 → 50%, 16 → 100%, 32 → 200%"),

    ("avg_bits_one_fact", "",
     r"""[H.HfQuant.avgBits("IQ4_XS"), H.HfQuant.avgBits("Q4_K_S"), H.HfQuant.avgBits("F16"), H.HfQuant.avgBits("BF16"), H.HfQuant.avgBits("F32"), H.HfQuant.avgBits("NOPE"), H.HfQuant.avgBits("")]""",
     '[3.8,4.2,16,16,32,null,null]',
     "средние биты: IQ4_XS 3.8, Q4_K_S 4.2; F16 — 16, а не ранговый номер 15; неизвестный — null, не ноль"),

    ("legend_covers_tokens", "",
     r"""(() => { const h = new Q.QuantsPage(document).nameHtml(); const legend = Q.QuantName.legend(); return [legend.every((tok) => h.includes('data-t="quants-legend-row" data-t-id="' + tok.text + '"')), h.includes('data-t="quants-anatomy"'), legend.length]; })()""",
     '[true,true,15]',
     "легенда объясняет все 13 буквенных токенов, цифру и вендорный префикс UD; анатомия на месте"),

    ("language_repaint", "",
     r"""await (async () => { await boot(); await I.setLang("ru"); const ru = F().quantsRoot.innerHTML.includes("Кванты — найти, прочитать, увидеть размер"); await I.setLang("en"); const en = F().quantsRoot.innerHTML.includes("The quants — find one, read it, see its size"); return [ru, en]; })()""",
     '[true,true]',
     "смена языка перерисовывает страницу: ru и en слова на месте (onLangChange привязан)"),

    ("account_chip_shown_when_signed_in", "",
     r"""await (async () => { await boot(); return [F().userChip.hidden, F().userChipName.textContent]; })()""",
     '[false,"owner"]',
     "чип аккаунта показан, когда контроллер сказал, кто вошёл"),

    ("account_chip_negative", 'globalThis.__fetchReply["/api/auth/me"] = { enabled: true, authenticated: false };',
     r"""await (async () => { await boot(); return [F().userChip.hidden, document.body.dataset.tState]; })()""",
     '[true,"ready"]',
     "negative: никто не вошёл — чип скрыт, страница всё равно ready"),

    ("account_refusal_page_still_ready", 'globalThis.__fetchReply["/api/auth/me"] = { __status: 500, error: "down" };',
     r"""await (async () => { await boot(); return [F().userChip.hidden, document.body.dataset.tState]; })()""",
     '[true,"ready"]',
     "negative: отказ /api/auth/me — чип скрыт (неизвестный аккаунт не нарисован), контент страницы не зависит от сети"),

    ("formats_section", "",
     r"""(() => { const h = new Q.QuantsPage(document).formatsHtml(); return ["gguf", "mmproj", "mtp", "f16", "bf16", "f32"].every((id) => h.includes('data-t="quants-format" data-t-id="' + id + '"')); })()""",
     'true',
     "форматы: GGUF, mmproj, MTP, F16, BF16, F32 — каждый своим хуком"),

    # What a cell's window says of its quant (issue #73, the owner's choice «чип + карточка»): the one reading, the one table.
    ("better_next_steps", "",
     r"""[Q.QuantName.better("IQ3_XXS"), Q.QuantName.better("UD-IQ4_XS").map((s) => s.quant), Q.QuantName.better("Q4_K_M", 2).map((s) => s.quant), Q.QuantName.better("Q3_K_L").map((s) => s.quant)]""",
     '[[{"quant":"IQ3_XS","avg":2.6},{"quant":"IQ3_S","avg":2.8},{"quant":"IQ3_M","avg":3}],["Q3_K_XXL","IQ4_NL","Q4_1"],["Q4_K_L","Q4_K_XL"],["Q3_K_XL","Q3_K_XXL","IQ4_NL"]]',
     "лучше — следующие ступени вверх по одной таблице: ближняя первой (по среднему, не по месту в таблице: IQ4_XS 3.8 стоит после Q3_K_XXL 3.9), одна на среднее, UD взвешен как основа"),

    ("better_negative", "",
     r"""[Q.QuantName.better("Q8_K_XL"), Q.QuantName.better("F16"), Q.QuantName.better("BF16"), Q.QuantName.better("NOT_A_QUANT"), Q.QuantName.better(""), Q.QuantName.better("Q4"), Q.QuantName.better("Q8_0").map((s) => s.quant)]""",
     '[[],[],[],[],[],[],["Q8_K_XL"]]',
     "negative: полная точность «лучше» не названа (у Q8_K_XL ступеней нет); F16 и BF16 — эталон; невзвешенный Q4 и нечитаемое имя — без ступеней"),

    ("reading_values", "",
     r"""(() => { const r = Q.QuantName.reading("IQ3_XXS"); return [r.name, r.parts.map((p) => p.text), r.avg, r.pct, r.band, r.graded, r.better.length]; })()""",
     '["IQ3_XXS",["IQ","3","XXS"],2.5,16,"quantsQualityLow",true,3]',
     "чтение кванта для окна: части имени, среднее, доля от F16, полоса качества, есть ли ступень, ступени вверх"),

    ("reading_ud_and_float", "",
     r"""(() => { const u = Q.QuantName.reading("UD-Q4_K_XL"), f = Q.QuantName.reading("F16"); return [u.parts.map((p) => p.text), u.avg, u.band, u.graded, f.parts.map((p) => p.text), f.avg, f.band, f.graded, f.better]; })()""",
     '[["UD","Q","4","K","XL"],4.9,"quantsQualityMid",true,["F16"],16,"quantsQualityRef",false,[]]',
     "UD-Q4_K_XL: префикс — своя часть, биты и полоса основы (4.9 — тот же баланс, что у Q4_K_M); F16: целое имя, эталон, без ступени и без «лучше»"),

    ("reading_absence", "",
     r"""(() => { const b = Q.QuantName.reading("Q4"); return [Q.QuantName.reading("NOT_A_QUANT"), Q.QuantName.reading(""), Q.QuantName.reading("MXFP4"), Q.QuantName.reading(null), b.parts.map((p) => p.text), b.avg, b.pct, b.band, b.graded, b.better]; })()""",
     '[null,null,null,null,["Q","4"],null,null,"",false,[]]',
     "negative: сказать нечего — null (отсутствие, не догадка); Q4 читается, но таблица его не взвешивает — части есть, среднего, полосы и ступеней нет"),

    # Группы пояснений (issue #210, the owner: «тут бы хотел группы для пояснений видеть»): те же строки легенды,
    # каждый токен ровно в одной группе.
    ("legend_groups_each_token_once", "",
     r"""(() => { const groups = Q.QuantName.legendGroups(); const texts = groups.flatMap((g) => g.tokens.map((tok) => tok.text)); const legend = Q.QuantName.legend().map((tok) => tok.text);
       return [...groups.map((g) => [g.key, g.tokens.length]), texts.length === legend.length, legend.every((text) => texts.filter((t) => t === text).length === 1)]; })()""",
     '[["family",3],["block",3],["grade",7],["bits",1],["extra",1],true,true]',
     "легенда собрана в группы по смыслу: семейства квантования, блочные форматы, ступени размера, биты, надстройки; каждый токен ровно в одной группе, потерянных нет"),

    # The size group of the legend walks its sizes (issue #312, the owner, on the live page: «S, M, L, XL,
    # XXL, затем XS и XXS … глаз ищет, где начало ряда»). The page prints a group's rows in the table's
    # order, so this order is a fact about the page, not about the dictionary: pinned in the group, in the
    # markup the reader sees, and in GRADES — the card's own list of the same sizes.
    ("legend_grade_group_grows", "",
      r"""(() => { const grown = ["XXS", "XS", "S", "M", "L", "XL", "XXL"]; const grade = Q.QuantName.legendGroups().find((g) => g.key === "grade");
        const h = new Q.QuantsPage(document).nameHtml(); const at = (id) => h.indexOf('data-t="quants-legend-row" data-t-id="' + id + '"');
        const pos = grown.map(at); return [grade.tokens.map((tok) => tok.text), Q.QuantName.GRADES, pos.every((p, i) => p >= 0 && (!i || pos[i - 1] < p))]; })()""",
      '[["XXS","XS","S","M","L","XL","XXL"],["XXS","XS","S","M","L","XL","XXL"],true]',
      "ступени размера идут по размеру, малой первой: и в группе легенды, и в разметке страницы, и в списке ступеней карточки (issue #312)"),

    ("legend_groups_markup", "",
     r"""(() => { const h = new Q.QuantsPage(document).nameHtml(); return [["family", "block", "grade", "bits", "extra"].every((key) => h.includes('data-t="quants-legend-group" data-t-id="' + key + '"')), ["How the values themselves are chosen", "How big a file of that family is"].every((words) => h.includes(words)), h.includes('data-t="quants-legend-row" data-t-id="IQ"')]; })()""",
     '[true,true,true]',
     "разметка легенды: у каждой группы свой хук и свой вопрос над своими строками (issue #210)"),

    ("legend_groups_negative", "",
     r"""(() => { const h = new Q.QuantsPage(document).nameHtml(); return [(h.match(/data-t="quants-legend-group"/g) || []).length, (h.match(/data-t="quants-legend-row"/g) || []).length]; })()""",
     '[5,15]',
     "negative: группы ничего не проглотили — пять голов и те же пятнадцать строк, что были и до групп"),

    ("reading_tone_and_step", "",
     r"""["IQ3_XXS", "Q4_K_M", "Q5_K_M", "Q8_0", "F16", "Q4"].map((q) => { const r = Q.QuantName.reading(q); return [r.band, r.tone, r.at]; })""",
     '[["quantsQualityLow","low",0],["quantsQualityMid","mid",1],["quantsQualityHigh","high",2],["quantsQualityTop","top",3],["quantsQualityRef","ref",4],["","",null]]',
     "чтение кванта несёт ещё цвет полосы и её место на шкале: чип, колонка страницы и полоса сборки называют одно и то же (issues #210, #274)"),

    ("tone_and_step_negative", "",
     r"""[Q.QuantName.tone(""), Q.QuantName.tone("quantsQualityNope"), Q.QuantName.tone(null), Q.QuantName.step("quantsQualityNope"), Q.QuantName.step(""), Q.QuantName.bandWord(""), Q.QuantName.bandWord("quantsQualityMid"), Q.QuantName.bandWord("nope"), Q.QuantName.band("NOPE"), Q.QuantName.family("NOT_A_QUANT"), Q.QuantName.variant("NOT_A_QUANT")]""",
     '["","","",null,null,"","quantCardBandMid","","",null,""]',
     "negative: неизвестной полосе — ни цвета, ни слова, и места на шкале нет (null, а не первый шаг или ноль); нечитаемому имени — ни семейства, ни слова в колонке"),
]


def main():
    if len(PINS) < 15:
        print(f"js quants-page FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    return run("js quants-page", ".probe_js_quants_page.tmp.mjs", PREAMBLE, PINS, stubs="form")


if __name__ == "__main__":
    sys.exit(main())
