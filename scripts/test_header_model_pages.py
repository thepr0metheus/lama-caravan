#!/usr/bin/env python3
"""Value snapshot: the caravan's pages are in the bar of every page, and nowhere else.

/models (the models on the disks and in the libraries) and /hf (Hugging Face, to download more) had four homes: two
wide buttons in the head of Machines on the main board (1.3.540), the same two on each machine's caravan strip, a
"🤗 HF" link in the bar of /models and a "📦 on disk" one in the bar of /hf. The owner, 2026-10-24: "move them into the
row where the language switches". They are now one part of the bar's template (scripts/gen_header.py, BAR_PAGES), so
a page cannot be left without them. Routing and the list of machines joined them on 2026-10-29. This snapshot names

  - a page whose bar lacks a link, or whose link opens a tab of its own (the caravan's screens open in THIS tab: the
    owner, 2026-10-17), carries no hook for the tests or no hover;
  - a link that says it is the page it stands on anywhere but on that page — or does not say it there;
  - a page that links /models or /hf a second time, from anywhere but the bar, and a script that still draws them;
  - /hf, which does not load the shared dictionary, calling the Models page by another word than every other page;
  - a bar without the list of machines, and a page whose script does not start it: a button that does nothing.

Run: python3 scripts/test_header_model_pages.py
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_header import AppHeader  # noqa: E402
from _css_rules import CssRules  # noqa: E402

STATIC = ROOT / "static"

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class ModelPagesInBar:
    """What a page's bar says of the two model pages, and what the rest of the page says of them."""

    LINKS = {"/models": "header-models", "/hf": "header-hf", "/routing": "header-routing"}
    #: Which page each link is: on it, the link says so.
    OWN = {"/models": "models", "/hf": "hf", "/routing": "routing"}
    BAR = re.compile(r'<header class="topbar"[^>]*>(?P<body>.*?)</header>', re.S)
    NAV = re.compile(r'<nav id="headerPages" class="topbar-pages" data-t="header-pages"[^>]*>(?P<body>.*?)</nav>', re.S)
    ACTIONS = re.compile(r'<div class="actions">\s*<nav id="headerPages"')
    ANCHOR = re.compile(r"<a [^>]*>", re.S)
    #: The list of machines: a button that says something in its hover, and its menu closed.
    MACHINES = re.compile(r'<button id="headerMachinesBtn"[^>]* data-t="header-machines-open" data-title-i18n="[^"]+"[^>]*>.*?</button>\s*'
                          r'<div id="headerMachinesMenu"[^>]* hidden ', re.S)
    #: The script a page starts from, the one that must start the list.
    ENTRY = re.compile(r'<script type="module" src="/js/([^"]+)"></script>')
    #: What drew the pair before: the board's row and the caravan strip's links.
    OLD = re.compile(r"board-pages|boardModelsLink|boardHfLink|board-models-open|board-hf-open|caravanLinksHtml|caravan-links"
                     r"|node-caravan-models|node-caravan-hf|hfOnDiskBtn|mdl-hf-link")

    @classmethod
    def problems(cls, html, page):
        """What is wrong with the pair on page `page` (a name of AppHeader.PAGES)."""
        bar = cls.BAR.search(html)
        nav = cls.NAV.search(bar.group("body")) if bar else None
        if not nav:
            return ["no pair of page links (nav.topbar-pages) in the bar"]
        bad = []
        if not cls.ACTIONS.search(bar.group("body")):
            bad.append("the pair is not the first thing of the bar's row (div.actions)")
        links = cls.ANCHOR.findall(nav.group("body"))
        for href, hook in cls.LINKS.items():
            link = next((a for a in links if f'href="{href}"' in a), None)
            if link is None:
                bad.append(f"no link to {href} in the bar")
                continue
            if "target=" in link:
                bad.append(f"the link to {href} opens in a tab of its own (it carries a target): the caravan's screens open in this tab")
            if f'data-t="{hook}"' not in link:
                bad.append(f"the link to {href} has no hook {hook}")
            if "data-title-i18n=" not in link:
                bad.append(f"the link to {href} says nothing in its hover")
            here = 'aria-current="page"' in link
            if here and cls.OWN[href] != page:
                bad.append(f"the link to {href} says it is the page it stands on, on {page}")
            if not here and cls.OWN[href] == page:
                bad.append(f"the link to {href} does not say it is this page, on {page}")
        if not cls.MACHINES.search(nav.group("body")):
            bad.append("no list of machines in the bar")
        for href in cls.LINKS:
            if html.count(f'href="{href}"') != 1:
                bad.append(f"{href} is linked {html.count(f'href={chr(34)}{href}{chr(34)}')} times on the page: the bar is its one home")
        return bad

    @classmethod
    def drawn_elsewhere(cls, files):
        """Files that still draw the pair, or a link to one of the pages, outside the bar."""
        return sorted(name for name, text in files.items() if cls.OLD.search(text))

    @classmethod
    def not_started(cls, html, scripts):
        """The script a page starts from when it does not start the list of machines; "" when it does."""
        entry = cls.ENTRY.search(html)
        name = entry.group(1) if entry else "no script"
        return "" if "new HeaderMachines(" in scripts.get(name, "") else name

    #: The keys /hf's own table holds with the words of the shared dictionary: the bar says them on every page.
    SAME_WORDS = ("headerPagesLabel", "topologyRouterTitle", "headerRoutingTitle", "topologyMachinesSection", "headerMachinesTitle",
                  "headerMachinesReading", "headerMachinesNone", "headerMachinesFailed", "headerMachineOff")

    @classmethod
    def differing(cls, shared_files, hf_text):
        """Each (language, key) whose word /hf's table lacks or says otherwise than the shared dictionary."""
        table = hf_text.split("const HFS = {", 1)[-1].split("\n};", 1)[0]
        marks = list(cls.HF_BLOCK.finditer(table))
        blocks = {m.group(1): table[m.end(): marks[i + 1].start() if i + 1 < len(marks) else len(table)] for i, m in enumerate(marks)}
        bad = []
        for lang, text in sorted(shared_files.items()):
            for key in cls.SAME_WORDS:
                shared = re.search(rf'^  {key}: ("(?:[^"\\]|\\.)*"),$', text, re.M)
                hf = re.search(rf'^    {key}: ("(?:[^"\\]|\\.)*"),$', blocks.get(lang, ""), re.M)
                if not shared or not hf or json.loads(shared.group(1)) != json.loads(hf.group(1)):
                    bad.append((lang, key))
        return bad

    #: The word the shared dictionary says for the Models page, and the one /hf's own table says.
    SHARED = re.compile(r'^  topologyModelsLabel: ("(?:[^"\\]|\\.)*"),$', re.M)
    HF_BLOCK = re.compile(r"^  ([a-z]{2}): \{$", re.M)
    HF_WORD = re.compile(r'^    topologyModelsLabel: ("(?:[^"\\]|\\.)*"),$', re.M)

    @classmethod
    def words(cls, shared_files, hf_text):
        """{lang: (the shared word, /hf's word)} — None for a word a table does not say."""
        shared = {lang: (json.loads(m.group(1)) if (m := cls.SHARED.search(text)) else None) for lang, text in shared_files.items()}
        table = hf_text.split("const HFS = {", 1)[-1].split("\n};", 1)[0]
        marks = list(cls.HF_BLOCK.finditer(table))
        hf = {}
        for i, mark in enumerate(marks):
            block = table[mark.end(): marks[i + 1].start() if i + 1 < len(marks) else len(table)]
            word = cls.HF_WORD.search(block)
            hf[mark.group(1)] = json.loads(word.group(1)) if word else None
        return {lang: (shared.get(lang), hf.get(lang)) for lang in sorted(set(shared) | set(hf))}


class HardwareInBar:
    """The way to a machine's hardware map in the bar (issue #117, the owner: «его надо было куда-то в этот ряд, а не второй строкой»): a link
    and a list of which the page's script shows one (static/js/header-machines.js). What the markup must hold so that neither can lead nowhere:
    the link has no address and is hidden until a machine's page gives it its machine's — /hardware with no machine named only says so — and
    the list is a button that opens a closed menu. Each says in its hover the page's name, then what it is for."""

    ENTRY = re.compile(r'<div class="topbar-machines" id="headerHardware" data-t="header-hardware">(?P<body>.*?)\n\s*</div>\n', re.S)
    LINK = re.compile(r'<a id="headerHardwareLink" class="topbar-page"(?P<attrs>[^>]*)>(?P<inner>.*?)</a>', re.S)
    BUTTON = re.compile(r'<button id="headerHardwareBtn" class="topbar-page"(?P<attrs>[^>]*)>(?P<inner>.*?)</button>\s*'
                        r'<div id="headerHardwareMenu"(?P<menu>[^>]*)>', re.S)
    HOVER = re.compile(r'data-title-i18n="([^"]*)"')
    #: Each one's hover: the page's name (its label's key), then what it is for.
    HOVERS = {"link": "hardwarePageTitle headerHardwareThisTitle", "button": "hardwarePageTitle headerHardwareTitle"}

    @classmethod
    def problems(cls, html):
        bar = ModelPagesInBar.BAR.search(html)
        nav = ModelPagesInBar.NAV.search(bar.group("body")) if bar else None
        entry = cls.ENTRY.search(nav.group("body")) if nav else None
        if not entry:
            return ["no way to the hardware map in the bar's row of pages"]
        bad = []
        body, row = entry.group("body"), nav.group("body")
        if not (row.index('id="headerMachines"') < row.index('id="headerHardware"') < row.index('id="headerModelsLink"')):
            bad.append("the machines' group is not first in the row: their list, then the way to a machine's map, then the pages (issue #277)")
        link, button = cls.LINK.search(body), cls.BUTTON.search(body)
        if not link:
            bad.append("no link to a machine's map (#headerHardwareLink) in the entry")
        else:
            if "href=" in link.group("attrs"):
                bad.append("the link to a machine's map has an address in the markup: before the page names its machine it leads to "
                           "/hardware with none, a dead end")
            if not re.search(r"\shidden(?=[\s>]|$)", link.group("attrs")):
                bad.append("the link to a machine's map is shown before the page gives it its machine")
            if 'data-t="header-hardware-link"' not in link.group("attrs"):
                bad.append("the link to a machine's map has no hook header-hardware-link")
        if not button:
            bad.append("no list of the machines to their maps (#headerHardwareBtn with its menu) in the entry")
        else:
            if 'aria-haspopup="menu"' not in button.group("attrs") or 'data-t="header-hardware-open"' not in button.group("attrs"):
                bad.append("the list of the machines to their maps is not a button that opens a menu (aria-haspopup, header-hardware-open)")
            if not re.search(r"\shidden(?=[\s>]|$)", button.group("menu")) or 'data-t="header-hardware-menu"' not in button.group("menu"):
                bad.append("the menu of the machines to their maps is not closed until its button is pressed")
        for name, found in (("link", link), ("button", button)):
            if found and 'data-icon="hardware"' not in found.group("inner"):
                bad.append(f"the {name} to the hardware map has no hardware icon")
            hover = cls.HOVER.search(found.group("attrs")) if found else None
            if found and (not hover or hover.group(1) != cls.HOVERS[name]):
                bad.append(f"the {name} to the hardware map does not say the page's name, then what it is for, in its hover ({cls.HOVERS[name]})")
            if found and 'class="topbar-page-label" data-i18n="hardwarePageTitle"' not in found.group("inner"):
                bad.append(f"the {name} to the hardware map has no label of the page's name (it goes when the bar is tight, header-fit.js)")
        if 'href="/hardware' in row:
            bad.append("the bar's row links /hardware itself: a map with no machine named only says so")
        return bad


def test_hardware_in_bar():
    print("карта железа — значком в ряду страниц (issue #117):")
    board = AppHeader.render("board")
    check(HardwareInBar.problems(board) == [], "на образце шапки: ссылка без адреса и скрытая, список машин — кнопка с закрытым меню, у обоих подпись и подсказка")
    mach = re.search(r'        <div class="topbar-machines" id="headerMachines".*?\n        </div>\n', board, re.S).group(0)
    hw = re.search(r'        <div class="topbar-machines" id="headerHardware".*?\n        </div>\n', board, re.S).group(0)
    swapped = board.replace(mach, "§M§").replace(hw, mach).replace("§M§", hw)
    cases = (
        (board.replace('data-icon="hardware"', 'data-icon="machines"', 1), "link to the hardware map has no hardware icon",
         "negative: значок списка машин вместо карты в ссылке обнаружен"),
        (swapped, "the machines' group is not first",
         "negative: карта железа стоит перед списком машин — порядок варианта 3 назван местом, где он сломан"),
        (board.replace(' data-t="header-hardware-link"', ' data-t="header-hardware-link" href="/hardware"'), "dead end",
         "negative: у ссылки адрес /hardware без машины — тупик, названо"),
        (board.replace('headerHardwareThisTitle" hidden', 'headerHardwareThisTitle"'), "shown before",
         "negative: ссылка видна до того, как страница машины дала ей адрес, — названо"),
        (board.replace('data-title-i18n="hardwarePageTitle headerHardwareTitle"', 'data-title-i18n="headerHardwareTitle"'), "button to the hardware map does not say",
         "negative: подсказка списка без имени страницы — названо"),
        (board.replace('data-title-i18n="hardwarePageTitle headerHardwareThisTitle"', 'data-title-i18n="hardwarePageTitle"'), "link to the hardware map does not say",
         "negative: подсказка ссылки без того, зачем страница, — названо"),
        (board.replace('role="menu" hidden data-t="header-hardware-menu"', 'role="menu" data-t="header-hardware-menu"'), "not closed",
         "negative: меню машин к их картам открыто само — названо"),
        (re.sub(r'\s*<div class="topbar-machines" id="headerHardware".*?\n\s*</div>\n', "\n", board, flags=re.S), "no way to the hardware map",
         "negative: карты железа в ряду нет совсем — сказано, а не принято за «всё хорошо»"),
    )
    for html, words, said in cases:
        got = HardwareInBar.problems(html)
        check(bool(got) and any(words in line for line in got), said + (f" (получено {got})" if not any(words in line for line in got) else ""))
    for name, page in AppHeader.PAGES.items():
        bad = HardwareInBar.problems((STATIC / page.file).read_text(encoding="utf-8"))
        check(bad == [], f"{page.file}: путь к карте железа — в ряду страниц, ссылкой и списком" + (f" — {'; '.join(bad)}" if bad else ""))
    head = (STATIC / "js" / "machine-head.js").read_text(encoding="utf-8")
    check("/hardware?" not in head and "machine-hardware-link" not in head,
          "negative: в шапке страницы машины пути к карте железа нет — из-за него она уходила во вторую строку")


def test_the_rule():
    print("правило — на своих образцах:")
    board = AppHeader.render("board")
    models = AppHeader.render("models")
    check(ModelPagesInBar.problems(board, "board") == [], "на доске: обе ссылки в строке шапки, первыми, ни одна не «эта страница»")
    check(ModelPagesInBar.problems(models, "models") == [], "на /models: ссылка на /models говорит «эта страница» (aria-current)")
    check(ModelPagesInBar.problems(models, "board") == ["the link to /models says it is the page it stands on, on board"],
          "negative: «эта страница» не на своей странице — названо")
    check(ModelPagesInBar.problems(board, "models") == ["the link to /models does not say it is this page, on models"],
          "negative: на своей странице ссылка не говорит, что это она — названо")
    check(ModelPagesInBar.problems(board.replace('href="/hf"', 'href="/x"'), "board")
          == ["no link to /hf in the bar", "/hf is linked 0 times on the page: the bar is its one home"],
          "negative: ссылки на /hf в шапке нет — названо")
    check(ModelPagesInBar.problems(board.replace('href="/models"', 'href="/models" target="_blank"'), "board")
          == ["the link to /models opens in a tab of its own (it carries a target): the caravan's screens open in this tab"],
          "negative: /models в новой вкладке — названо (экраны каравана открываются в этой же)")
    check(ModelPagesInBar.problems(board.replace('data-t="header-hf"', 'data-t="x"'), "board") == ["the link to /hf has no hook header-hf"],
          "negative: без хука для тестов — названо")
    check(ModelPagesInBar.problems(board.replace(' data-title-i18n="hfBrowserTitle"', ""), "board") == ["the link to /hf says nothing in its hover"],
          "negative: без подсказки — названо")
    check(ModelPagesInBar.problems(board + '\n<a href="/models">again</a>', "board")
          == ["/models is linked 2 times on the page: the bar is its one home"],
          "negative: вторая ссылка на /models где-то на странице — названо (у пары один дом)")
    moved = board.replace('<div class="actions">\n', '<div class="actions">\n      <span>first</span>\n', 1)
    check(ModelPagesInBar.problems(moved, "board") == ["the pair is not the first thing of the bar's row (div.actions)"],
          "negative: пара не первой в строке шапки — названо")
    check(ModelPagesInBar.problems("<header class=\"topbar\"></header>", "board") == ["no pair of page links (nav.topbar-pages) in the bar"],
          "negative: в шапке пары нет совсем — сказано, а не принято за «всё хорошо»")
    check(ModelPagesInBar.problems(board.replace('href="/routing"', 'href="/x"'), "board")
          == ["no link to /routing in the bar", "/routing is linked 0 times on the page: the bar is its one home"],
          "negative: ссылки на /routing в шапке нет — названо")
    routing = AppHeader.render("routing")
    check(ModelPagesInBar.problems(routing, "routing") == [] and ModelPagesInBar.problems(routing, "board") == ["the link to /routing says it is the page it stands on, on board"],
          "на /routing её ссылка горит; negative: «эта страница» не на своей странице — названо")
    check(ModelPagesInBar.problems(board.replace(' data-title-i18n="topologyMachinesSection headerMachinesTitle"', ""), "board") == ["no list of machines in the bar"],
          "negative: кнопка машин без подсказки — списка как нет")
    check(ModelPagesInBar.problems(board.replace('role="menu" hidden ', 'role="menu" '), "board") == ["no list of machines in the bar"],
          "negative: меню машин открыто само — списка как нет")
    check(ModelPagesInBar.not_started('<script type="module" src="/js/a.js"></script>', {"a.js": "new HeaderMachines({}).bind();"}) == "",
          "страница, чей скрипт запускает список, чиста")
    check(ModelPagesInBar.not_started('<script type="module" src="/js/a.js"></script>', {"a.js": "x", "b.js": "new HeaderMachines({})"}) == "a.js",
          "negative: скрипт страницы его не запускает — назван")
    words = {key: "w" for key in ModelPagesInBar.SAME_WORDS}
    hf_table = "const HFS = {\n  en: {\n" + "".join(f'    {k}: "{v}",\n' for k, v in words.items()) + "  },\n};"
    shared_one = {"en": "".join(f'  {k}: "{v}",\n' for k, v in words.items())}
    check(ModelPagesInBar.differing(shared_one, hf_table) == [], "одинаковые слова /hf и общего словаря — чисто")
    check(ModelPagesInBar.differing(shared_one, hf_table.replace('headerMachineOff: "w"', 'headerMachineOff: "x"')) == [("en", "headerMachineOff")],
          "negative: другое слово у /hf — названо")
    check(ModelPagesInBar.differing(shared_one, hf_table.replace('    headerMachineOff: "w",\n', "")) == [("en", "headerMachineOff")],
          "negative: слова у /hf нет — названо")

    check(ModelPagesInBar.drawn_elsewhere({"a.js": "export const x = 1;"}) == [], "скрипт без старых мест пары — чист")
    check(ModelPagesInBar.drawn_elsewhere({"a.js": 'data-t="node-caravan-models"', "b.css": ".board-pages {}"}) == ["a.js", "b.css"],
          "negative: ссылка на полосе каравана или ряд «Machines» — названы")

    good = ModelPagesInBar.words({"en": '  topologyModelsLabel: "Models",\n', "ru": '  topologyModelsLabel: "Модели",\n'},
                                 'const HFS = {\n  en: {\n    topologyModelsLabel: "Models",\n  },\n  ru: {\n    topologyModelsLabel: "Модели",\n  },\n};')
    check(good == {"en": ("Models", "Models"), "ru": ("Модели", "Модели")}, "слово /hf и общего словаря читаются по языкам")
    bad = ModelPagesInBar.words({"en": '  topologyModelsLabel: "Models",\n', "ru": '  topologyModelsLabel: "Модели",\n'},
                                'const HFS = {\n  en: {\n    topologyModelsLabel: "Models",\n  },\n  ru: {\n    onDisk: "на диске",\n  },\n};')
    check(bad["ru"] == ("Модели", None), "negative: у языка /hf слова нет — None, а не чужое слово")


def test_the_pages():
    print("страницы (static/*.html, static/js, static/css):")
    for name, page in AppHeader.PAGES.items():
        html = (STATIC / page.file).read_text(encoding="utf-8")
        bad = ModelPagesInBar.problems(html, name)
        check(bad == [], f"{page.file}: Models, Hugging Face, Routing и список машин — в строке шапки и только там" + (f" — {'; '.join(bad)}" if bad else ""))
    files = {path.name: path.read_text(encoding="utf-8")
             for pattern in ("js/*.js", "css/*.css", "*.html") for path in sorted(STATIC.glob(pattern))}
    drawn = ModelPagesInBar.drawn_elsewhere(files)
    check(drawn == [], f"ни ряд «Machines», ни полоса каравана, ни свои ссылки /models и /hf их больше не рисуют {drawn if drawn else ''}".rstrip())
    scripts = {path.name: path.read_text(encoding="utf-8") for path in sorted((STATIC / "js").glob("*.js"))}
    for name, page in AppHeader.PAGES.items():
        missing = ModelPagesInBar.not_started((STATIC / page.file).read_text(encoding="utf-8"), scripts)
        check(missing == "", f"{page.file}: его скрипт запускает список машин" + (f" — {missing} нет" if missing else ""))
    shared = {path.stem: path.read_text(encoding="utf-8") for path in sorted((STATIC / "js" / "i18n").glob("*.js"))}
    differ = ModelPagesInBar.differing(shared, (STATIC / "js" / "hf-text.js").read_text(encoding="utf-8"))
    check(differ == [], f"слова шапки у /hf и в общем словаре одни на всех языках {differ[:6]}")
    words = ModelPagesInBar.words(shared, (STATIC / "js" / "hf-text.js").read_text(encoding="utf-8"))
    check(len(words) == 6 and all(s is not None and s == h for s, h in words.values()),
          "/hf зовёт страницу моделей тем же словом, что и общий словарь, на всех языках (свой словарь /hf — копия, и она сверяется здесь)"
          + "".join(f" — {lang}: {s!r} ≠ {h!r}" for lang, (s, h) in words.items() if s != h))


def test_the_row_fits():
    print("строка шапки влезает (issue #10: бренд всегда в одну строку, место освобождают ступени панели; замерено на стенде в 6 языках):")
    cards = (STATIC / "css" / "cards.css").read_text(encoding="utf-8")
    base = (STATIC / "css" / "base.css").read_text(encoding="utf-8")
    acronym = re.search(r"\.brand-acronym \{(.*?)\}", base, re.S)
    check(acronym is not None and "white-space: nowrap" in acronym.group(1),
          "расшифровка под названием всегда в одну строку (владелец: «всегда в одну»); место ей освобождают ступени панели, а не перенос")
    # Issue #76: the words stand only while the bar holds them on one line (static/js/header-fit.js says so: data-pages="words"); a width
    # fixed once for them (1900 px, issue #10) was out of date with the next page — the bar stood up to 186 px wider than the window.
    rest, blocks = CssRules.split(cards, "media")
    state = {}
    for sel, decl in CssRules.rules(rest):
        state.setdefault(sel, {}).update(decl)
    icons = '.topbar:not([data-pages="words"])'
    check(state.get(f"{icons} .topbar-page-label", {}).get("display") == "none" and not [q for q, _ in blocks if "1899px" in q],
          "подписи кнопок уходят, пока полосе не сказали, что слова в одну строку влезают (issue #76); negative: порога ширины для них больше нет")
    pill = state.get(f"{icons} .topbar-page", {})
    check(pill.get("padding") == "5px 8px" and pill.get("font-size") == "12px",
          f"вместе со значками кнопки компактнее: паддинг и 12 px (получено {pill})")
    check(all(f"{icons} {sel}" in state for sel in (".river-toggle", ".ob-btn-head", ".user-chip button#userChipBtn")),
          "компакт-ступень называет кнопки с .topbar: river.css, onboarding.css и form.css грузятся после cards.css и без него перебили бы её")
    check(state.get(".topbar-page", {}).get("padding") == "6px 12px",
          f"negative: со словами кнопки полного размера — компакт не течёт на полосу, где слова влезли (получено {state.get('.topbar-page', {}).get('padding')!r})")


for fn in (test_the_rule, test_the_pages, test_the_row_fits, test_hardware_in_bar):
    fn()

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("header model pages snapshot holds")
