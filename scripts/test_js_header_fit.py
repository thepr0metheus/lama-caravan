#!/usr/bin/env python3
"""The bar keeps its pages' words only while it holds them on one line (issue #76, the owner's variant В of 2026-11-14).

From 1900 to ~2181 px the bar stood one line wider than the window: its pages' words went below a width fixed once (1900 px, issue #10,
measured when the bar had five pages), four pages joined it since, and the page scrolled sideways — «Tour» and the language off the screen,
a press on «Machines» landing on the brook. Now static/js/header-fit.js reads the bar laid out with the words and gives it the icons when
they do not fit; each icon names its page in its hover. Pinned, by value:
  * the rule (`HeaderFit.fits`): a grid whose tracks and gaps sum to its room fits, give or take a rounding; one more and it does not; a bar
    that is no grid (folded on a narrow window) keeps the icons, told by its display and not by its columns — Chrome answers the columns of
    an element that is no grid container as they were given, "1fr auto 1fr", and until 2026-11-15 those read as two tracks of 1 px that fit
    any room: the folded bar kept its words, and a machine's page 1101 px wide stood 1447 px wide (measured on the stand, issue #117); a
    track or a gap that is no length laid out (a grid not drawn), no tracks, no room fit nothing — never a guess;
  * the reading (`fit`): the bar is laid out with the words before it is read, and left with them or given the icons; the room is the bar's
    width less its padding and borders. If even the icons overflow the grid, the actions get a row of their own (#693);
  * the binding (`start`): it reads at once, and again — at once, not at an animation frame a background tab never draws — on a resize, a
    language changed, the fonts come and anything in the bar changing; but not on its own state, or each reading would ask for the next;
    it binds once, and a page with no bar binds nothing;
  * the stylesheet: no width fixed for the words any more; the icons and the compact stage are what the bar has until it is told the words
    fit, so a page with no script still fits; the words keep the full-size pills;
  * the page's own name in the middle (issue #120): with the icons it gives way last, cut by an ellipsis, so the bar is no wider than the
    window whatever the name's length — a machine's page is named after its machine, and one of 31 letters stood 52 px wider than a
    1280-px window (measured on the stand); with the words it stays whole and no other rule lets it give way, or the reading would keep
    the words over a cut name; its hover and its name for a reader say its whole words, written together as an icon's are (a hover
    alone is a description too, and a reader heard the name twice), and the script never cuts its text;
  * every page's own script starts it (index, Routing and the seven pages of the bar's table);
  * the hover of a page's icon says its label first, then what the page is for (`TitleWords`), in the shared dictionary and on /hf alike;
    the guard of the dictionary reads every key of such a hover.

The modules are loaded FOR REAL; the page is stand-ins.

Run: python3 scripts/test_js_header_fit.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _css_rules import CssRules  # noqa: E402
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from gen_header import AppHeader  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { HeaderFit } = await import(pathToFileURL(process.env.JS_ROOT + "/header-fit.js").href);
const { TitleWords } = await import(pathToFileURL(process.env.JS_ROOT + "/title-words.js").href);
const out = {};
const grid = (columns, gap = "24px") => ({ display: "grid", gridTemplateColumns: columns, columnGap: gap });
// The folded bar as Chrome 157 reads it (a machine's page 1101 px wide): no grid, its columns as base.css gave them — read from base.css.
const flex = (columns) => ({ display: "flex", gridTemplateColumns: columns, columnGap: "24px" });
const BAR_COLUMNS = process.env.BAR_COLUMNS;
// The rule, by value: 819 + 270 + 819 + 2 gaps of 24 = 1956.
out.fits = {
  exact: HeaderFit.fits(grid("819px 270px 819px"), 1956),
  rounded: HeaderFit.fits(grid("819.2px 270px 819.2px"), 1956),
  inline: HeaderFit.fits({ ...grid("819px 270px 819px"), display: "inline-grid" }, 1956),
  normalGap: HeaderFit.fits(grid("100px 100px", "normal"), 200),
  pixelOver: HeaderFit.fits(grid("820px 270px 819px"), 1956),
  wordsOver: HeaderFit.fits(grid("1100px 270px 1100px"), 1956),
  folded: HeaderFit.fits(flex(BAR_COLUMNS), 1956),
  foldedPx: HeaderFit.fits(flex("819px 270px 819px"), 1956),
  noDisplay: HeaderFit.fits({ gridTemplateColumns: "819px 270px 819px", columnGap: "24px" }, 1956),
  notDrawn: HeaderFit.fits(grid("1fr auto 1fr"), 1956),
  fractions: HeaderFit.fits(grid("1fr 1fr 1fr"), 1956),
  none: HeaderFit.fits(grid("none"), 1956),
  // Each would fit if its gap were read as a number, or as none: 200 + 5 in 205, 200 + 0 in 200.
  oddGap: HeaderFit.fits(grid("100px 100px", "5%"), 205),
  noGap: HeaderFit.fits({ display: "grid", gridTemplateColumns: "100px 100px" }, 200),
  noRoom: HeaderFit.fits(grid("819px 270px 819px"), 0),
  noStyle: HeaderFit.fits(null, 1956),
};
out.room = HeaderFit.room({ getBoundingClientRect: () => ({ width: 1956 }) },
  { paddingLeft: "24px", paddingRight: "24px", borderLeftWidth: "0px", borderRightWidth: "1px" });
// A bar of stand-ins: its tracks are the words' or the icons' as its attribute says, the way the stylesheet lays it out (a grid, unless
// `layout` says otherwise).
const barOf = (wordsTracks, iconsTracks, width = 1956, layout = grid) => {
  const bar = { attrs: {}, writes: [], getBoundingClientRect: () => ({ width }),
    setAttribute(k, v) { this.attrs[k] = v; this.writes.push(v); }, getAttribute(k) { return this.attrs[k] ?? null; } };
  const win = { getComputedStyle: (el) => ({ ...layout(el.attrs["data-pages"] === "words" ? wordsTracks : iconsTracks), paddingLeft: "24px", paddingRight: "24px",
    borderLeftWidth: "0px", borderRightWidth: "0px" }) };
  return { bar, win };
};
{
  const tight = barOf("1100px 270px 1100px", "700px 270px 700px");
  const fit = new HeaderFit({ doc: {}, win: tight.win });
  fit.bar = tight.bar;
  out.tight = [fit.fit(), tight.bar.writes];
  const roomy = barOf("830px 194px 830px", "830px 194px 830px", 1950);
  const fit2 = new HeaderFit({ doc: {}, win: roomy.win });
  fit2.bar = roomy.bar;
  out.roomy = [fit2.fit(), roomy.bar.writes];
  const folded = barOf(BAR_COLUMNS, BAR_COLUMNS, 1101, flex);
  const fit3 = new HeaderFit({ doc: {}, win: folded.win });
  fit3.bar = folded.bar;
  out.folded = [fit3.fit(), folded.bar.writes];
  out.none = new HeaderFit({ doc: {}, win: tight.win }).fit();
}
// Chrome tracks with Spanish, viewer and the brook running (#693). At 1280 the ES code on /routing
// started at 1283.5 px. Replay growth and shrinkage on the same bar, including a repeat while folded.
out.viewer = [];
for (const [width, tracks] of [[1280, "351.281px 24px 874.031px"], [1430, "521.953px 24px 853.484px"],
                               [1280, "365.094px 24px 839.484px"]]) {
  const s = barOf("900px 200px 1300px", tracks);
  const fit = new HeaderFit({ doc: {}, win: s.win });
  fit.bar = s.bar;
  out.viewer.push([width, width, 1600, 2700, width].map((w) => {
    s.bar.getBoundingClientRect = () => ({ width: w });
    return fit.fit();
  }));
}
{
  // Same /routing window, same viewer. The brook's settings join the actions after the first paint.
  const off = "351.281px 35.6875px 847.031px";
  const on = "351.281px 24px 874.031px";
  let compact = off;
  const s = barOf("900px 200px 1300px", "compact", 1330, tracks => grid(tracks === "compact" ? compact : tracks));
  const fit = new HeaderFit({ doc: {}, win: s.win });
  fit.bar = s.bar;
  out.brook = [off, on, on, off].map(tracks => { compact = tracks; return fit.fit(); });
}
// The page's own name in the middle of the bar (issue #120): its hover and its name for a reader are its whole words, whatever the bar
// leaves of them; its text is never cut by the script — the ellipsis is the stylesheet's.
{
  const titleOf = (text) => ({ textContent: text, attrs: {}, setAttribute(k, v) { this.attrs[k] = String(v); }, removeAttribute(k) { delete this.attrs[k]; } });
  const said = (title) => [title.attrs.title ?? null, title.attrs["aria-label"] ?? null];
  const named = (text) => {
    const s = barOf("1100px 270px 1100px", "700px 270px 700px");
    const title = text === null ? null : titleOf(text);
    s.bar.querySelector = (sel) => (sel === ".page-title" ? title : null);
    const fit = new HeaderFit({ doc: {}, win: s.win });
    fit.bar = s.bar;
    return { fit, title };
  };
  const long = named("\n   proton-workstation-rtx5090-lab2 \n ");
  out.title = { state: long.fit.fit(), said: said(long.title), text: long.title.textContent };
  long.title.textContent = "sierra";
  long.fit.fit();
  out.title.renamed = said(long.title);
  const empty = named("  \n ");
  empty.title.attrs.title = "stale";
  empty.title.attrs["aria-label"] = "stale";
  empty.fit.fit();
  out.title.empty = said(empty.title);
  out.title.none = named(null).fit.fit();
}
// Binding: once; a page with no bar binds nothing; what it listens to; what its observer watches.
{
  const listeners = {};
  const observed = [];
  let fontsThen = null;
  const s = barOf("1100px 270px 1100px", "700px 270px 700px");
  class Observer { constructor(fn) { this.fn = fn; } observe(target, options) { observed.push([target === s.bar, options, this.fn]); } }
  const win = { ...s.win, addEventListener: (type, fn) => { (listeners[type] ||= []).push(fn); }, MutationObserver: Observer };
  const doc = { querySelector: (sel) => (sel === "header.topbar" ? s.bar : null), fonts: { ready: { then: (fn) => { fontsThen = fn; } } } };
  const fit = new HeaderFit({ doc, win });
  const first = fit.start();
  const writesAtStart = [...s.bar.writes];
  const second = fit.start();
  const reads = () => s.bar.writes.length / 2;
  const before = reads();
  observed[0][2]();
  const afterMutation = reads();
  listeners.resize.forEach((fn) => fn());
  const afterResize = reads();
  listeners["caravan:langchange"].forEach((fn) => fn());
  const afterLanguage = reads();
  fontsThen();
  out.start = { first, second, writesAtStart, listeners: Object.keys(listeners), counts: Object.values(listeners).map((fns) => fns.length),
                observed: observed.map(([own, options]) => [own, options]), reads: [before, afterMutation, afterResize, afterLanguage, reads()] };
  out.bare = new HeaderFit({ doc: { querySelector: () => null }, win }).start();
}
out.titles = [
  TitleWords.join(["Models", "Everything the controller can serve"]),
  TitleWords.join(["Engine launch parameters", "Engine launch parameters"]),
  TitleWords.join(["", "  Routing ", null, undefined]),
  TitleWords.join([]),
  TitleWords.keys("topologyModelsLabel modelsPageSub"),
  TitleWords.keys(" one  "),
  TitleWords.keys(""),
];
// The one rule that writes a hover and a reader's name from an element's keys, in the words of a table (issue #106).
{
  const el = { dataset: { titleI18n: "a b" }, title: "", attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
  const said = TitleWords.apply(el, (key) => ({ a: "Models", b: "What for" }[key]));
  const none = { dataset: {}, title: "x", attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
  out.apply = [said, el.title, el.attrs["aria-label"], TitleWords.apply(none, () => "never"), none.title];
}
""" + emit("out")


def bar_columns():
    """The columns base.css gives the bar: what Chrome answers for them once the bar folds and is no grid, so the pin's folded bar
    answers them too — read here, not copied."""
    rest, _ = CssRules.split((ROOT / "static/css/base.css").read_text(encoding="utf-8"), "media")
    found = [declarations["grid-template-columns"] for selector, declarations in CssRules.rules(rest)
             if selector == ".topbar" and "grid-template-columns" in declarations]
    return found[-1] if found else ""


def check_probe(got, columns):
    print("правило (HeaderFit.fits):")
    check(columns != "", f"сложенная полоса пина отвечает колонками, которые полосе дал base.css (получено {columns!r})")
    fits = got["fits"]
    check([fits["exact"], fits["rounded"], fits["inline"], fits["normalGap"]] == [True, True, True, True],
          "сетка, чьи колонки с промежутками равны месту, помещается, и с округлением в полпикселя тоже; inline-grid — тоже сетка; "
          "промежуток «normal» — ноль")
    check([fits["pixelOver"], fits["wordsOver"]] == [False, False],
          "negative: на пиксель больше — не помещается; слова, что вылезли на 225 px (issue #76), — нет")
    check(fits["folded"] is False,
          f"negative: сложенная полоса так, как её читает Chrome 157 — не сетка, а колонки такие, как их задал base.css, «{columns}», — "
          "не помещается и остаётся со значками; раньше это читалось как две колонки по 1 px, слова оставались, и страница машины в 1101 px "
          "была шириной 1447 px (замер на стенде, issue #117)")
    check([fits["foldedPx"], fits["noDisplay"]] == [False, False],
          "negative: решает display, а не колонки: полоса-flex не помещается и с колонками в px; без display — тоже, догадки нет")
    check([fits["notDrawn"], fits["fractions"], fits["none"]] == [False, False, False],
          "negative: колонка — не длина в px, и сетка не помещается: сетка без рамки (страница не нарисована) отвечает колонками как "
          "написано, «1fr auto 1fr»; «1fr» — не 1 px; колонок нет — тоже, догадки нет")
    check([fits["oddGap"], fits["noGap"], fits["noRoom"], fits["noStyle"]] == [False, False, False, False],
          "negative: промежуток в процентах — не 5 px, промежутка нет — не ноль, места нет, стиля нет — не помещается, догадки нет")
    check(got["room"] == 1907, f"место — ширина полосы без полей и рамок (получено {got['room']})")
    print("замер (fit):")
    check(got["tight"] == ["icons", ["words", "icons"]],
          "полосу сперва раскладывают со словами и только потом читают: слова не влезли — значки")
    check(got["roomy"] == ["words", ["words"]], "слова влезли — остаются, ничего больше не пишется")
    check(got["viewer"] == [["folded", "folded", "icons", "words", "folded"]] * 3,
          f"испанский, наблюдатель и ручей на /routing, /board и /machine: перенос устойчив и обратим, получено {got['viewer']}")
    check(got["brook"] == ["icons", "folded", "folded", "icons"],
          "на 1330 px кнопка настроек ручья переносит действия без изменения ширины окна, после выключения они возвращаются")
    check(got["folded"] == ["icons", ["words", "icons"]],
          "negative: сложенную полосу тоже раскладывают со словами и читают — и оставляют со значками, что бы ни ответили её колонки")
    check(got["none"] == "", "negative: без полосы — ни состояния, ни записи")
    print("имя страницы в середине полосы (issue #120):")
    title = got["title"]
    whole = "proton-workstation-rtx5090-lab2"
    check(title["state"] == "icons" and title["said"] == [whole, whole],
          "в подсказке имени и в его имени для чтеца — всё имя, пробелы схлопнуты, что бы ни оставила от него полоса: машина в 31 букву "
          "стояла шире места на 1280 px, теперь имя ужимается многоточием (cards.css), а целое — в подсказке; оба пишутся вместе, как у "
          "значков (TitleWords.apply): одна подсказка — ещё и описание, и чтец слышал имя дважды, заглавными и как написано")
    check(title["text"] == "\n   proton-workstation-rtx5090-lab2 \n ",
          "negative: текст имени скрипт не режет — многоточие дело стилей")
    check(title["renamed"] == ["sierra", "sierra"], "имя сменилось (страница машины получила свою машину) — подсказка и имя для чтеца за "
          "ним, а не прежние")
    check(title["empty"] == [None, None], "negative: у имени нет слов — ни подсказки, ни имени для чтеца: ни пустых, ни прежних")
    check(title["none"] == "icons", "negative: полоса без имени страницы читается как прежде, без ошибки")
    print("привязка (start):")
    st = got["start"]
    check(st["first"] is True and st["writesAtStart"] == ["words", "icons"] and st["second"] is True and st["listeners"] == ["resize", "caravan:langchange"]
          and st["counts"] == [1, 1],
          "читает сразу; заново — на изменение окна и смену языка; второй старт ничего не привязывает второй раз")
    check(st["observed"] == [[True, {"subtree": True, "childList": True, "characterData": True, "attributes": True, "attributeFilter": ["hidden"]}]],
          "следит за самой полосой: что в ней появилось, ушло, сменило слова или показалось; negative: своё состояние (data-pages) и "
          "что пишет об имени страницы (title, aria-label) не отслеживает — иначе каждое чтение просило бы следующее")
    check(st["reads"] == [1, 2, 3, 4, 5],
          "изменение в полосе, изменение окна, смена языка, пришедшие шрифты — каждое читает полосу сразу, а не в кадре анимации: вкладка в "
          "фоне кадров не рисует, и её полоса оставалась со словами, которые переросла (замерено на стенде: /hf, 2025 px документа на 1956)")
    check(got["bare"] is False, "negative: страница без полосы — ничего не привязано")
    print("подсказка значка (TitleWords):")
    check(got["titles"][:4] == ["Models — Everything the controller can serve", "Engine launch parameters", "Routing", ""],
          "подпись, потом зачем страница; одно и то же — один раз; пустое не говорится; нечего сказать — пусто")
    check(got["titles"][4:] == [["topologyModelsLabel", "modelsPageSub"], ["one"], []], "ключи подсказки — через пробел")
    check(got["apply"] == ["Models — What for", "Models — What for", "Models — What for", "", ""],
          "одно правило пишет подсказку и имя для чтеца из ключей элемента словами своей таблицы (issue #106); negative: ключей нет — пусто, "
          "а не прежняя подсказка и не слово наугад")


#: What lets a box give up its width with its words cut — a minimum below its content, a ceiling, a clip, an ellipsis — each with the
#: value that does not.
GIVE_WAY = {"min-width": "auto", "max-width": "none", "overflow": "visible", "overflow-x": "visible", "text-overflow": "clip"}


def title_gives_way_only_with_icons():
    """The page's name gives way in one rule only, the icons' (cards.css, at rest): on one line it is its whole width wherever the words
    stand (base.css), and no other rule of the bar's sheets, at rest or at any width, lets it give way — a name that could give way with
    the words would let header-fit.js read a bar whose name is cut as one that fits."""
    css = ROOT / "static/css"
    icons = '.topbar:not([data-pages="words"]) .page-title'
    base_rest, _ = CssRules.split((css / "base.css").read_text(encoding="utf-8"), "media")
    whole = {}
    for selector, declarations in CssRules.rules(base_rest):
        if selector == ".page-title":
            whole.update(declarations)
    others = []
    for name in ("base.css", "cards.css", "form.css", "topology-board.css"):
        rest, blocks = CssRules.split((css / name).read_text(encoding="utf-8"), "media")
        for query, text in [("", rest)] + blocks:
            for selector, declarations in CssRules.rules(text):
                said = {k: v for k, v in declarations.items() if k in GIVE_WAY and v != GIVE_WAY[k]}
                if re.search(r"\.page-title(?![\w-])", CssRules.subject(selector)) and said and not (query == "" and selector == icons):
                    others.append((name, query, selector, said))
    if others:
        print(f"       другие правила дают имени уступить: {others}")
    return whole.get("white-space") == "nowrap" and not any(k in whole for k in GIVE_WAY) and not others


def check_css():
    print("таблица стилей:")
    cards = (ROOT / "static/css/cards.css").read_text(encoding="utf-8")
    rest, blocks = CssRules.split(cards, "media")
    flat = {}
    for selector, declarations in CssRules.rules(rest):
        flat.setdefault(selector, {}).update(declarations)
    icons = '.topbar:not([data-pages="words"])'
    actions = flat.get('.topbar[data-pages="folded"] .actions', {})
    check(actions.get("grid-column") == "1 / -1" and actions.get("grid-row") == "2"
          and actions.get("flex-wrap") == "wrap" and actions.get("max-width") == "100%",
          "когда значки не помещаются в сетку, действия занимают всю вторую строку и могут переноситься внутри неё")
    check(flat.get(f"{icons} .topbar-page-label", {}).get("display") == "none",
          "подписи страниц спрятаны, пока полосе не сказали, что слова влезают: без скрипта она тоже помещается")
    compact = flat.get(f"{icons} .topbar-page", {})
    check(compact.get("padding") == "5px 8px" and compact.get("font-size") == "12px"
          and all(f"{icons} {sel}" in flat for sel in (".river-toggle", ".ob-btn-head", ".user-chip button#userChipBtn", ".lang-trigger", ".actions", ".topbar-pages")),
          "компакт идёт вместе со значками и называет кнопки с .topbar: river.css, onboarding.css и form.css грузятся позже")
    check(flat.get(".topbar-page", {}).get("padding") == "6px 12px", "negative: со словами кнопки полного размера")
    give = flat.get(f"{icons} .page-title", {})
    check(give.get("min-width") == "0" and give.get("overflow") == "hidden" and give.get("text-overflow") == "ellipsis",
          "со значками имя страницы уступает место последним: ужимается многоточием (min-width: 0, overflow: hidden, text-overflow: "
          f"ellipsis), и шапка не шире окна при любой длине имени — машина в 31 букву стояла на 52 px шире окна в 1280 px (получено {give})")
    check(title_gives_way_only_with_icons(), "negative: со словами имя целое и не уступает: header-fit.js читает полосу со словами, и имя, "
          "которое могло бы ужаться, оставило бы слова над обрезанным именем; ни одно другое правило, ни на какой ширине, не даёт ему ужаться")
    stale = [query for query, _ in blocks if re.search(r"\(max-width: 1899px\)", query)]
    check(not stale and "1899px" not in cards and "1900 px" not in (ROOT / "static/css/base.css").read_text(encoding="utf-8"),
          f"negative: ширины, заданной для слов раз и навсегда, больше нет (получено {stale})")


def check_pages():
    print("страницы:")
    entry = re.compile(r'<script type="module" src="/js/([\w-]+\.js)')
    for name, page in AppHeader.PAGES.items():
        html = (ROOT / "static" / page.file).read_text(encoding="utf-8")
        found = entry.search(html)
        script = (ROOT / "static/js" / found.group(1)).read_text(encoding="utf-8") if found else ""
        check(bool(found) and 'from "./header-fit.js"' in script and "new HeaderFit(" in script and ".start()" in script,
              f"{page.file}: его скрипт ({found.group(1) if found else 'нет'}) запускает HeaderFit")
    print("подсказки значков в шаблоне шапки:")
    for page, href, ident, hook, label, title in AppHeader.BAR_PAGES:
        word = re.search(r'data-i18n="([A-Za-z]\w*)"', label)
        keys = AppHeader.title_keys(word.group(1) if word else "", title)
        check(keys.split(" ")[0] == (word.group(1) if word else title) and keys.split(" ")[-1] == title,
              f"{hook}: подсказка — подпись ({word.group(1) if word else 'своего ключа нет'}), потом {title}")
    board = (ROOT / "static/index.html").read_text(encoding="utf-8")
    check('data-title-i18n="topologyModelsLabel modelsPageSub"' in board and 'data-title-i18n="launchParamsPage"' in board
          and 'data-title-i18n="hfBrowserTitle"' in board and 'data-title-i18n="topologyMachinesSection headerMachinesTitle"' in board,
          "в шапке доски: «Models — …», у параметров запуска подпись и подсказка — одно слово, один раз; у /hf своего ключа подписи нет — "
          "подсказка своя; у машин — подпись, потом зачем список")
    i18n = (ROOT / "static/js/i18n.js").read_text(encoding="utf-8")
    hf = (ROOT / "static/js/hf-page.js").read_text(encoding="utf-8")
    check('document.querySelectorAll("[data-title-i18n]").forEach((el) => TitleWords.apply(el, t));' in i18n,
          "общий словарь складывает подсказку из всех её ключей одним правилом (TitleWords.apply)")
    check("TitleWords.apply(icon, hfT);" in hf and 'e.pages.querySelectorAll(".topbar-page")' in hf,
          "/hf складывает подсказки всех значков своей шапки тем же правилом, по ключам самой шапки (issue #106)")
    guard = (ROOT / "scripts/check_i18n_calls.py").read_text(encoding="utf-8")
    self_test = (ROOT / "scripts/test_guards_fail.py").read_text(encoding="utf-8")
    check('for key in m.group(2).split(" "):' in guard and 'modelsPageSubNeverDefined' in self_test,
          "сторож словаря читает каждый ключ подсказки (а не пропускает подсказку из двух ключей), и его самопроверка краснеет на "
          "несуществующем втором ключе")


def main():
    check_css()
    check_pages()
    node = find_node()
    if node is None:
        print("js header fit: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 1
    probe = ROOT / "scripts" / ".probe_header_fit.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    columns = bar_columns()
    try:
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT,
                              env={"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin", "BAR_COLUMNS": columns}, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js header fit: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    check_probe(json.loads(proc.stdout.strip().splitlines()[-1]), columns)
    print()
    if _fail:
        print(f"header fit FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("header fit OK: слова страниц — пока помещаются в строку, иначе значки с подписью в подсказке; без порога ширины")
    return 0


if __name__ == "__main__":
    sys.exit(main())
