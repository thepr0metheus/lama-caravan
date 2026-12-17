#!/usr/bin/env python3
"""Snapshot of static/js/token-counters-page.js — the /tokens page (issue #184, redrawn by issue #273).

The owner of #184: «подсчитывать, хранить и показывать кол-во сгенерированных токенов и выводить на отдельной
странице новой. и чтобы можно смотреть было по 1 7 30 дней и за все время». The owner of #273 chose the
«Одна таблица» mockup, and this page is pinned to what that chose: the first screen answers «кто израсходовал
токены» and «как менялась нагрузка» — every model of every owner stands in ONE sorted table, its share of the
window drawn in the row, and the totals carry a line of the window's days; the same window one period back is
said beside the window's span. The owner's small share, not the order the rows came in, decides what folds into
the one tail row, and the fold opens on a press. The order of the rows is named in words and changed by a press
on a column head — by generated, by requests, by share. A long figure is read at a glance («11K») with its exact
count kept under it. One figure, about one thing, is said once: an owner's sums no longer repeat its one model's
row, and the words «токены не измеряются» a row says once, not once per cell.

The three states of a figure stay the whole care of this page: a measured nought is "0", a row that was asked
and never measured its tokens says so in words, a row nobody asked is a dash — pinned as values, not booleans.

Run: python3 scripts/test_js_token_counters_page.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

# What the counters answer for the month, once for all pins (issue #273's answer shape: `days` are the sums
# of the window's days, `previous` the same span one period back). Four rows: a machine the board has a word
# for, with its big model, a model that measured no tokens, and a model the period saw nothing of; and a
# provider whose two models are small — one named, one with no name at all. The small three fold into the
# tail; the big one stands. Figures are chosen so the eye's reading rounds and the exact count stays under it.
COUNTERS = {
    "period": "month", "from": "2026-10-21", "to": "2026-11-19", "dayCount": 3,
    "totals": {"requests": 13, "generated": 16100, "prompt": 8000, "cached": 1200},
    "lifetime": {"requests": 43, "generated": 456789, "prompt": 90000, "cached": 5000},
    "previous": {"requests": 5, "generated": 12880},
    "days": [
        {"day": "2026-11-02", "requests": 1, "generated": 2000},
        {"day": "2026-11-03", "requests": 2, "prompt": 300},
        {"day": "2026-11-19", "requests": 10, "generated": 10345, "prompt": 7700, "cached": 1200},
    ],
    "providers": [
        {"kind": "machine", "id": "10.0.0.20", "name": "gpu-box",
         "period": {"requests": 10, "generated": 11000, "prompt": 6800},
         "models": [
             {"repository": "unsloth/M-GGUF", "period": {"requests": 9, "generated": 11000, "prompt": 6800, "cached": 1000},
              "lifetime": {"requests": 30, "generated": 400000, "prompt": 80000, "cached": 4000}},
             {"repository": "whisper", "period": {"requests": 1}, "lifetime": {"requests": 4}},
         ]},
        {"kind": "cloud", "id": "openai", "name": "openai",
         "period": {"requests": 3, "generated": 1045},
         "models": [
             {"repository": "gpt-4o-mini", "period": {"requests": 0}, "lifetime": {"requests": 6, "generated": 56789}},
             {"repository": "gpt-small", "period": {"requests": 2, "generated": 5000}, "lifetime": {"requests": 2, "generated": 50000}},
         ]},
        {"kind": "none", "id": "", "name": "",
         "period": {"requests": 1},
         "models": [{"repository": "", "period": {"requests": 1, "generated": 100}, "lifetime": {"requests": 1, "generated": 300}}]},
    ],
}

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const COUNTERS = """ + json.dumps(COUNTERS, ensure_ascii=False) + r""";
const docListeners = {};
document.addEventListener = (t, fn) => { (docListeners[t] ||= []).push(fn); };
document.body = { dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
const Q = await import(pathToFileURL(process.env.JS_ROOT + "/token-counters-page.js").href);
const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const mkEl = (props = {}) => ({ innerHTML: "", textContent: "", hidden: true, dataset: {}, attrs: {}, listeners: {},
  addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, setAttribute(k, v) { this.attrs[k] = v; }, ...props });
const F = () => globalThis.__fields;
const settle = async () => { for (let i = 0; i < 6; i++) await new Promise((r) => setImmediate(r)); };
const boot = async () => { for (const fn of docListeners.DOMContentLoaded) await fn(); await settle(); };
const page = () => new Q.TokenCountersPage(document);
// A page that has its answer: `load` through the stubbed fetch, which is also what pins the path on the wire.
const ready = async (period = "month", reply) => {
  if (reply) globalThis.__fetchReply[`/api/token-counters?period=${period}`] = reply;
  const p = page(); p.period = period; await p.load(); return p;
};
// One row of the drawn page, from its own hook to its `</tr>`: a pin of a row pins that row, not the page.
const row = (html, id) => { const at = html.indexOf(`data-t="tokens-model" data-t-id="${id}"`); return at < 0 ? "" : html.slice(at, html.indexOf("</tr>", at) + 5); };
const tail = (html) => { const at = html.indexOf('data-t="tokens-tail"'); return at < 0 ? "" : html.slice(at, html.indexOf("</tr>", at) + 5); };
const reset = () => {
  localStorage.clear();
  // A click fired at `click[0]` must reach the page THIS pin bound, not one a previous pin's boot bound:
  // the boot's DOMContentLoaded stays (the module registered it once, at import), the clicks are per pin.
  docListeners.click = [];
  globalThis.__fields = { tokensRoot: mkEl(), userChip: mkEl(), userChipName: mkEl(), userMenu: mkEl(), projectGitBranch: mkEl() };
  globalThis.__fetchCalls.length = 0;
  globalThis.__fetchReply = {
    "/api/auth/me": { enabled: true, authenticated: true, user: "owner", role: "admin" },
    "/health": { version: "1.3.0", commit: "abc" },
    "/api/token-counters?period=day": { ok: true, counters: COUNTERS },
    "/api/token-counters?period=week": { ok: true, counters: COUNTERS },
    "/api/token-counters?period=month": { ok: true, counters: COUNTERS },
    // «За всё время»: no window and no window back — the answer says so by not naming them.
    "/api/token-counters?period=all": { ok: true, counters: { ...COUNTERS, period: "all", from: "", previous: null, dayCount: 12,
        totals: COUNTERS.lifetime } },
  };
};
reset();
"""

PINS = [
    ("boot_renders_the_page", "",
     r"""await (async () => { await boot(); const h = F().tokensRoot.innerHTML;
       return [h.includes('data-t="tokens-periods"'), h.includes('data-t="tokens-totals"'), h.includes('data-t="tokens-providers"'),
               h.includes('data-t="tokens-about"'), h.includes('data-t="tokens-window"'), document.body.dataset.tState]; })()""",
     '[true,true,true,true,true,"ready"]',
     "загрузка: переключатель периода, суммы, таблица, окно и пояснение нарисованы, страница ready"),

    ("boot_asks_the_month", "",
     r"""await (async () => { await boot(); return globalThis.__fetchCalls.filter((c) => c.path.startsWith("/api/token-counters")).map((c) => c.path); })()""",
     '["/api/token-counters?period=month"]',
     "месяц — период по умолчанию: ровно один запрос на провод, и именно он"),

    ("period_buttons", "",
     r"""(() => { const h = page().periodHtml();
       return [h.split('data-t="tokens-period"').length - 1, (h.match(/aria-pressed="true"/g) || []).length,
               h.includes('data-t-id="month" data-tokens-period="month" aria-pressed="true"'), h.includes(">1 day<"), h.includes(">7 days<"),
               h.includes(">30 days<"), h.includes(">All time<"), h.includes('aria-label="Period"')]; })()""",
     '[4,1,true,true,true,true,true,true]',
     "четыре периода (1 день · 7 · 30 · за всё время), нажата ровно одна кнопка — месяц, группа названа для экрана"),

    ("a_press_asks_another_period", "",
     r"""await (async () => { const p = await ready(); p.bind(); F().tokensRoot.innerHTML = p.html();
        const btn = { dataset: { tokensPeriod: "week" } };
        docListeners.click[0]({ target: { closest: (sel) => (sel === "[data-tokens-period]" ? btn : null) } });
        await settle();
        return [p.period, globalThis.__fetchCalls.filter((c) => c.path.startsWith("/api/token-counters")).map((c) => c.path),
                F().tokensRoot.innerHTML.includes('data-t-id="week" data-tokens-period="week" aria-pressed="true"')]; })()""",
     '["week",["/api/token-counters?period=month","/api/token-counters?period=week"],true]',
     "нажатие на «7 дней» просит этот период у контроллера и оставляет нажатой эту кнопку"),

    ("figures_read_at_a_glance", "",
     r"""[Q.TokenCountersPage.number(12345), Q.TokenCountersPage.short(12345), Q.TokenCountersPage.short(9500),
        Q.TokenCountersPage.short(0), Q.TokenCountersPage.percent(0.25),
        Q.TokenCountersPage.reading({ requests: 2, generated: 12345 }, "generated").text]""",
     '["12,345","12.3K","9,500","0","25%","12,345"]',
     "«12.3K» — на глаз, точные «9,500» — как есть (компактность не трогает короткое), доля — «29.9%»; в tile и в ряду число одинаково"),

    ("three_states_of_a_figure", "",
     r"""[Q.TokenCountersPage.reading({ requests: 3, generated: 0 }, "generated").text,
        Q.TokenCountersPage.reading({ requests: 3, generated: 0 }, "generated").cls,
        Q.TokenCountersPage.reading({ requests: 3 }, "generated").text,
        Q.TokenCountersPage.reading({ requests: 3 }, "generated").cls,
        Q.TokenCountersPage.reading({ requests: 0 }, "generated").text,
        Q.TokenCountersPage.reading({ requests: 0 }, "generated").cls,
        Q.TokenCountersPage.reading(null, "generated").text]""",
     '["0","","tokens not measured","is-unmeasured","—","is-quiet","—"]',
     "три состояния, и каждое говорит себя само: измеренный ноль — «0»; просили, а токенов не назвали — словами; не просили — прочерк"),

    ("tiles_keep_the_exact_and_the_line_of_days", "",
     r"""await (async () => { const m = (await ready("month")).totalsHtml(); const all = (await ready("all")).totalsHtml();
        const spark = m.slice(m.indexOf('data-t="tokens-spark" data-t-id="generated"'));
        const bars = spark.slice(0, spark.indexOf("</span>"));
        return [(m.match(/data-t="tokens-total"/g) || []).length,
                m.includes('<strong class="">16.1K</strong><span>Generated tokens</span><small>16,100</small>'),
                m.includes("all time 456,789"), (m.match(/data-t="tokens-spark"/g) || []).length,
                (bars.match(/<i /g) || []).length, bars.includes('class="is-none"'), bars.includes("2026-11-02"),
                (all.match(/all time/g) || []).length, all.includes('<strong class="">456.8K</strong><span>Generated tokens</span>')]; })()""",
     '[4,true,true,4,3,true,true,0,true]',
     "tile: число на глаза, под ним точное, под ним «за всё время»; вдоль плитычки — линия дней окна, "
     "день без измеренной фигуры стоит зазором, а не нулём; у периода «за всё время» строки «all time» нет"),

    ("the_window_names_its_change", "",
     r"""await (async () => { const m = (await ready("month")).windowHtml(); const all = (await ready("all")).windowHtml();
        const zero = (await ready("month", { ok: true, counters: { ...COUNTERS, previous: { requests: 0 } } })).windowHtml();
        return [m.includes("2026-10-21 — 2026-11-19"), m.includes("3 days"),
                m.includes('data-t="tokens-delta" data-t-state="up"'), m.includes("⟦rise⟧25%"), m.includes("vs the previous window of the same length"),
                !all.includes('data-t="tokens-delta"'), !zero.includes('data-t="tokens-delta"')]; })()""",
     '[true,true,true,true,true,true,true]',
     "окно названо днями и их числом и изменением против такого же прошлого окна (▲25%); «за всё время» "
     "прошлого окна не имеет и молчит; окно, где прошлого не считали, — тоже (negative: нет делителя — нет стрелки)"),

    ("the_shape_of_days", "",
     r"""[(() => { const h = Q.TokenCountersPage.sparkHtml([{ day: "d1", requests: 1, generated: 0 }, { day: "d2", requests: 1, generated: 5 }], "generated");
          return [(h.match(/<i /g) || []).length, h.includes("height:1%"), h.includes("height:100%")]; })(),
        Q.TokenCountersPage.sparkHtml([{ day: "d1", requests: 1 }], "generated"),
        Q.TokenCountersPage.sparkHtml([], "generated")]""",
     '[[2,true,true],"",""]',
     "линия дней: измеренный ноль — полоска у пола, а не пустота; где никто не считал — ни полоски, ни слова; дней нет — линии нет"),

    ("one_table_not_cards", "",
     r"""await (async () => { const h = (await ready()).providersHtml();
        return [(h.match(/<table>/g) || []).length, h.includes('data-t="tokens-provider"') === false,
                (h.match(/data-t="tokens-model"/g) || []).length, h.includes('data-t="tokens-tail"')]; })()""",
     '[1,true,2,true]',
     "одна таблица вместо десяти карточек: таблица одна, карточек провайдеров нет, больших строк две — "
     "сколько выше порога доли, а мелкое легло в одну свёрнутую строку"),

    ("who_answered_said_once", "",
     r"""await (async () => { const h = (await ready()).providersHtml(); const r = row(h, "machine:10.0.0.20/unsloth/M-GGUF");
        return [r.includes('data-t="tokens-kind" data-t-id="machine">machine<'), r.includes("<code>unsloth/M-GGUF</code>"),
                r.includes("<small>gpu-box · <code>10.0.0.20</code></small>"), !r.includes("12,345"),
                h.includes('data-t="tokens-kind" data-t-id="none">') === false]; })()""",
     '[true,true,true,true,true]',
     "ряд назван kind, моделью и хозяином (имя борда и адрес — один раз под именем модели); хозяйские суммы "
     "больше не повторяют строку модели; свёрнутый «без имени» хозяин в свёрнутом хвосте (negative)"),

    ("share_drawn_in_the_row", "",
     r"""await (async () => { const h = (await ready()).providersHtml(); const r = row(h, "machine:10.0.0.20/unsloth/M-GGUF");
        return [r.includes("<strong>68.3%</strong>"), r.includes('<span class="tokens-share-bar"'), r.includes("width:68.3%"),
                r.includes("all time 87.6%"), row(h, "cloud:openai/gpt-small").includes("<strong>31.1%</strong>"),
                row(h, "machine:10.0.0.20/whisper") === ""]; })()""",
     '[true,true,true,true,true,true]',
     "доля окна нарисована в самой строке: процент, полоса от него, и доля за всё время под ней; у 31% место "
     "на той же шкале; у свёрнутого шёпота своей строки нет — он в хвосте (negative)"),

    ("a_trickle_is_not_a_nought", "",
     r"""[Q.TokenCountersPage.shareText(0.00007), Q.TokenCountersPage.shareText(0), Q.TokenCountersPage.shareText(0.001),
        (() => { const p = page(); p.loading = false;
          p.counters = { period: "month", totals: { requests: 2, generated: 9211449 }, lifetime: { requests: 2, generated: 9211449 },
            providers: [{ kind: "machine", id: "m", name: "", period: { requests: 2, generated: 9211449 }, models: [
              { repository: "big", period: { requests: 1, generated: 9210812 }, lifetime: { requests: 1, generated: 9210812 } },
              { repository: "tiny", period: { requests: 1, generated: 637 }, lifetime: { requests: 1, generated: 637 } }] }] };
          p.tailOpen = true; const r = row(p.providersHtml(), "machine:m/tiny");
          return [r.includes("<strong>&lt;0.1%</strong>"), r.includes(">0%<") === false]; })()]""",
     '["<0.1%","0%","0.1%",[true,true]]',
     "измеренная струйка доли не рисуется нулём: «<0.1%» вместо «0%» (negative: ноль процента в строке с "
     "живыми токенами — ложь об отсутствии); измеренный ноль доли остаётся «0%»"),

    ("figures_of_a_row_prompt_cached_generated_requests", "",
     r"""await (async () => { const h = (await ready()).providersHtml(); const r = row(h, "machine:10.0.0.20/unsloth/M-GGUF");
        return [r.includes("<strong>11K</strong><small>11,000</small>"), r.includes("<strong>6,800</strong>"),
                r.includes("<strong>1,000</strong>"), r.includes("<strong>9</strong>")]; })()""",
     '[true,true,true,true]',
     "в строке модели четыре фигуры из четырёх (issue #273): prompt и cached стоят рядом с generated — "
     "сегодня их не было ни у одной строки; компактное «11K» держит точное «11,000» под собой"),

    ("the_fold_is_by_share_not_by_order", "",
     r"""await (async () => { const h = (await ready()).providersHtml(); const t = tail(h);
        return [t.includes('data-t-state="folded"'), t.includes(">3 more models<"), t.includes("<strong>100</strong>"),
                t.includes("<strong>2</strong>"), t.includes("the least of them is 100 tokens"),
                t.includes("1 request names no model"),
                row(h, "machine:10.0.0.20/whisper") === "",
                Q.TokenCountersPage.fold([{ share: 0.5 }, { share: 0.009 }]).tail.length]; })()""",
     '[true,true,true,true,true,true,true,0]',
     "хвост — по доле, а не по порядку прихода: четыре строки ниже 1% (и две без доли вовсе) легли в одну, их "
     "суммы сложены по правилу счётчиков (100+40=140), там же «меньше всех — 40 токенов» и «1 запрос не называет "
     "модель», а свёрнутых строк рядом с таблицей нет; negative: двух мелких не складывают — складывать нечего"),

    ("the_fold_opens_on_a_press", "",
     r"""await (async () => { const p = await ready(); p.bind(); F().tokensRoot.innerHTML = p.html();
        const fire = () => docListeners.click[0]({ target: { closest: (sel) => (sel === "[data-tokens-tail-toggle]" ? {} : null) } });
        fire(); const open = F().tokensRoot.innerHTML;
        fire(); const shut = F().tokensRoot.innerHTML;
        return [open.includes('data-t-state="open"'), open.includes(">hide the rest<"),
                row(open, "machine:10.0.0.20/whisper") !== "", row(open, "cloud:openai/gpt-4o-mini").includes('<strong class="is-quiet">—</strong>'),
                shut.includes('data-t-state="folded"')]; })()""",
     '[true,true,true,true,true]',
     "нажатие на хвост разворачивает его и называет то же нажатие «свернуть»; внутри — и «не просили — прочерк», "
     "и слова «токены не измеряются» у whisper; то же нажатие сворачивает обратно"),

    ("unmeasured_words_said_once_in_a_row", "",
     r"""await (async () => { const p = await ready(); p.tailOpen = true; const h = p.providersHtml();
        const r = row(h, "machine:10.0.0.20/whisper");
        return [(r.match(/tokens not measured/g) || []).length, (r.match(/is-unmeasured/g) || []).length,
                r.includes('<strong class="is-unmeasured">—</strong>'), r.includes("<strong>1</strong>")]; })()""",
     '[1,4,true,true]',
     "«токены не измеряются» звучит в строке один раз (issue #273: одна цифра об одном — один раз); "
     "остальные неизмеренные клетки той же строки держат состояние классом и прочерком, запросы — как есть"),

    ("the_order_is_named_and_pressed", "",
     r"""await (async () => { const p = await ready(); p.bind(); F().tokensRoot.innerHTML = p.html();
        const named = F().tokensRoot.innerHTML.includes('data-t="tokens-order">Order: by generated ⟦descending⟧');
        const heads = (F().tokensRoot.innerHTML.match(/data-tokens-sort="/g) || []).length;
        const fire = (word) => docListeners.click[0]({ target: { closest: (sel) => (sel === "[data-tokens-sort]" ? { dataset: { tokensSort: word } } : null) } });
        fire("requests"); const byReq = F().tokensRoot.innerHTML;
        fire("requests"); const turned = F().tokensRoot.innerHTML;
        return [named, heads,
                (byReq.match(/aria-sort="descending"/g) || []).length === 1 && (byReq.match(/aria-sort="none"/g) || []).length === 2
                  && byReq.includes('data-tokens-sort="requests" aria-current="true"'),
                byReq.includes('data-t="tokens-order">Order: by requests ⟦descending⟧'),
                turned.includes('aria-sort="ascending"')]; })()""",
     '[true,3,true,true,true]',
     "порядок назван словами («Порядок: по сгенерированным ▼») и меняется нажатием на голову столбца: "
     "«по запросам» — и тот же столбец вторым нажатием разворачивается (aria-sort descending → ascending)"),

    ("the_order_puts_the_unknown_last", "",
     r"""(() => { const rows = [{ period: { requests: 5, generated: 50 }, share: 0.5 }, { period: { requests: 9, generated: 10 } }, { period: {} }];
        return [Q.TokenCountersPage.order(rows, "requests", -1).map((r) => r.period.requests),
                Q.TokenCountersPage.order(rows, "requests", 1).map((r) => r.period.requests),
                Q.TokenCountersPage.order(rows, "share", -1).map((r) => (r.share === undefined ? "x" : r.share))]; })()""",
     '[[9,5,null],[5,9,null],[0.5,"x","x"]]',
     "у ряда без фигуры порядка нет: он стоит последним в любую сторону — отсутствие ранга, а не самый маленький ранг"),

    ("sums_add_by_the_counters_rule", "",
     r"""Q.TokenCountersPage.mergeSums([{ requests: 1, generated: 0 }, { requests: 2, generated: 300 }, { requests: 1 }])""",
     '{"requests":4,"generated":300}',
     "сумма хвоста — по правилу счётчиков: измеренный ноль сложился, figure «prompt» не появилась из ниоткуда"),

    ("a_model_no_record_named", "",
     r"""(() => { const p = page(); p.loading = false;
        p.counters = { period: "month", totals: { requests: 1 }, lifetime: { requests: 1 },
                       providers: [{ kind: "none", id: "", name: "", period: { requests: 1 },
                                     models: [{ repository: "", period: { requests: 1 }, lifetime: { requests: 1 } }] }] };
        const h = p.providersHtml();
        return [h.includes('data-t="tokens-model" data-t-id="none:/'), h.includes('<span class="is-quiet">model not named</span>'),
                h.includes("<code></code>") === false, h.includes("<small><code></code></small>") === false]; })()""",
     '[true,true,true,true]',
     "запись, которая не назвала ни модели, ни хозяина, названа словами, а не пустыми клетками: отсутствие не рисуется ничем"),

    ("two_absences_apart", "",
     r"""(() => { const never = page(); never.loading = false;
        never.counters = { period: "month", totals: { requests: 0 }, lifetime: { requests: 0 }, providers: [] };
        const quiet = page(); quiet.loading = false;
        quiet.counters = { period: "month", totals: { requests: 0 }, lifetime: { requests: 40 }, providers: [] };
        return [never.providersHtml().includes('data-t-state="never"'), never.providersHtml().includes("Nothing has been counted yet"),
                quiet.providersHtml().includes('data-t-state="quiet"'), quiet.providersHtml().includes("Nothing was generated in this period")]; })()""",
     '[true,true,true,true]',
     "две пустоты названы по-разному: никогда ничего не считали — и пусто в этом окне при суммах других дней на месте"),

    ("a_refusal_is_named", "",
     r"""await (async () => { const p = await ready("month", { __status: 400, error: "unknown period x: the counters answer for day, week, month or all" });
        const h = p.html();
        return [h.includes('data-t="tokens-error"'), h.includes('role="alert"'), h.includes("unknown period x"), h.includes('data-t="tokens-totals"')]; })()""",
     '[true,true,true,false]',
     "отказ назван на странице и не проглочен: пустой борт вместо ответа неотличим от «ничего не было»"),

    ("account_chip_only_when_known", "",
     r"""await (async () => { const p = page(); await p.loadAccount(); const shown = [F().userChip.hidden, F().userChipName.textContent];
        reset(); globalThis.__fetchReply["/api/auth/me"] = { enabled: true, authenticated: false };
        await page().loadAccount();
        return [shown[0] === false, shown[1], F().userChip.hidden]; })()""",
     '[true,"owner",true]',
     "чип аккаунта виден, только когда контроллер сказал, кто вошёл; неизвестный аккаунт не рисуется как аккаунт"),

    ("language_repaint", "",
     r"""await (async () => { await boot(); await I.setLang("ru"); const ru = F().tokensRoot.innerHTML.includes("Сгенерировано токенов");
        await I.setLang("en"); const en = F().tokensRoot.innerHTML.includes("Generated tokens"); return [ru, en]; })()""",
     '[true,true]',
     "смена языка перерисовывает страницу: слова на месте и в ru, и в en (onLangChange привязан)"),
]


def main():
    if len(PINS) < 20:
        print(f"js token-counters-page FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    return run("js token-counters-page", ".probe_js_token_counters_page.tmp.mjs", PREAMBLE, PINS, stubs="form")


if __name__ == "__main__":
    sys.exit(main())
