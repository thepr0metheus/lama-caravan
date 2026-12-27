#!/usr/bin/env python3
"""Value snapshot: the bar of every page — one template, and the way back to the main board on each.

The owner, 2026-10-15: "on pages like /machine?host=… there is no button to the main page. The app's header must always follow
one template — with this button, so as not to lose it". The machine's window is index.html in its second view, and the bar was a
copy written by hand into five pages; this one was not given the link. Now scripts/gen_header.py renders the bar for every page
from one template, and what a page may do differently is the one table AppHeader.PAGES (check_header.py holds the pages to it).

Pinned by value: the way back is the first thing in the bar of every page, to /board, with the same words and hook; the pages
differ in exactly the table's five things (the title, the tagline, the tour, the «Security» entry, the view the way back is
for) and in which of the caravan's two model pages the page itself is, and in nothing else; every id a
script finds the bar's parts by is on every page; a page that shows who is signed in hears «Log out» (#778); the words the bar carries before a language
is loaded are the English ones of the shared dictionary (a page must not flash other words); the generator puts a bar in once and
leaves a second run alone; and the rule that hides the way back keys on the link's own word (`data-view-only="machine"`, on the
board's page alone), not on `data-board-view="main"`: Routing loads the board's script and is marked "main" too, and its
way back was taken away by the first version of the rule (found in a browser, 2026-10-15).

Run: python3 scripts/test_header.py
"""
import html
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from gen_header import ACRONYM, AppHeader, Page, ROOT  # noqa: E402
import check_header  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class Bar:
    """One rendered bar, read by the hooks a test (or a script) finds its parts by."""

    def __init__(self, name):
        self.name = name
        self.text = AppHeader.render(name)

    def hooks(self, hook):
        return re.findall(r'data-t="' + re.escape(hook) + r'"', self.text)

    def ids(self):
        return sorted(re.findall(r'\bid="([^"]+)"', self.text))

    def has(self, snippet):
        return snippet in self.text

    def tag(self, hook):
        """The opening tag that carries `hook`."""
        found = re.search(r'<[a-z0-9]+ [^>]*data-t="' + re.escape(hook) + r'"[^>]*>', self.text)
        return found.group(0) if found else ""

    def first_in_brand(self):
        """The first element inside .topbar-brand: where the way back stands."""
        found = re.search(r'<div class="topbar-brand">\s*(<[a-z0-9]+ [^>]*>)', self.text)
        return found.group(1) if found else ""


class PageRow:
    """The page icons of the bar, read left to right as groups (issue #244, the owner: «тут слева на права их по более
    логичному надо разместить», «родственные страницы рядом»; issue #277, the owner's «Вариант 3 — Машины у имени машины»:
    the machines' group first, then the model trio, the launch chain — an engine, how it is launched and where the work goes —
    and the work's measurement). The row had stood in the order its links arrived, and that read as nothing: one model and the
    quant it is sold in stood three icons apart, the counters stood apart from the benchmarks they measure, and the launch
    parameters of an engine stood before the engines. The groups are the row's rule, in the issue's words; a row that is not the
    groups is named by the place where it stopped reading. The set of links is not this rule's business — COMMON_IDS and
    test_header_model_pages.py hold it — only their order."""

    #: (the group, in the issue's words; its pages, in the order the group reads)
    GROUPS = (
        ("a model, where it comes from, what it is sold as", ("/models", "/hf", "/quants")),
        ("an engine, how it is launched, where the work goes", ("/engines", "/params", "/routing")),
        ("the work's measurement", ("/benchmarks", "/tokens")),
    )
    #: The row of `main` before #244 — kept so that putting the icons back where they arrived is named, not accepted.
    ARRIVAL = ("/params", "/engines", "/models", "/hf", "/routing", "/benchmarks", "/quants", "/tokens")

    def __init__(self, hrefs):
        self.hrefs = list(hrefs)

    @classmethod
    def of(cls, name):
        """The row of links `name`'s bar shows, in the order they stand."""
        return cls(re.findall(r'class="topbar-page" href="(/[a-z]*)"', AppHeader.render(name)))

    def problems(self):
        """What the row does not read as: a link of a group missing, or the row stopping at some place."""
        wanted = [href for _, group in self.GROUPS for href in group]
        bad = []
        if sorted(self.hrefs) != sorted(wanted):
            lost, extra = sorted(set(wanted) - set(self.hrefs)), sorted(set(self.hrefs) - set(wanted))
            bad.append(f"the row is missing {lost} and links {extra} besides the groups: {'; '.join(title for title, _ in self.GROUPS)}")
        stop = next((i for i, (got, want) in enumerate(zip(self.hrefs, wanted)) if got != want), None)
        if stop is not None:
            group = next(title for title, page in self.GROUPS if wanted[stop] in page)
            bad.append(f"the row stops reading at icon {stop + 1}: {self.hrefs[stop]} where {group} wants {wanted[stop]} — {self.hrefs}")
        return bad


class PageScripts:
    """Every module a page loads, from its own <script> on through the imports, and what is written in them."""

    def __init__(self, file):
        page = (ROOT / "static" / file).read_text(encoding="utf-8")
        waiting = [ROOT / "static" / src.lstrip("/") for src in re.findall(r'<script[^>]*\bsrc="([^"?]+)', page)]
        self.words = {}
        while waiting:
            module = waiting.pop().resolve()
            if module in self.words or not module.is_file():
                continue
            self.words[module] = module.read_text(encoding="utf-8")
            waiting += [module.parent / src for src in re.findall(r'(?:from|import)\s*\(?"(\.[^"?]+)', self.words[module])]

    def say(self, word):
        return any(word in words for words in self.words.values())

    @property
    def shows_who(self):
        return self.say('"userChip"')

    @property
    def lets_out(self):
        return not self.shows_who or self.say("userMenuLogout")


BARS = {name: Bar(name) for name in AppHeader.PAGES}
#: What the table says, by page — typed out here so that a change of the table is a change of this test too.
EXPECT = {
    #            title                    its key                tagline tour  security
    "board":  ("Main board",            "boardPageName",        True,  True,  True),
    "routing": ("Routing",               "topologyRouterTitle",  False, True,  True),
    "models": ("Models on disk",        "modelsPage",           False, False, False),
    "system": ("System &amp; settings", "systemSubtitleBrand",  False, False, False),
    "params": ("Engine launch parameters", "launchParamsPage", False, False, False),
    "engines": ("Engines", "engineCatalogTitle", False, False, False),
    "quants": ("Quants &amp; formats", "quantsPageTitle", False, False, False),
    "tokens": ("Token counters", "tokensPageTitle", False, False, False),
    "benchmarks": ("Benchmarks", "benchmarksPageTitle", False, False, False),
    "hardware": ("Hardware map", "hardwarePageTitle", False, False, False),
    "hf":     ("Hugging Face",          "",                     False, True,  False),
}
#: What every bar has: the ids the pages' scripts find the account, the language picker and the version chip by — and the way to a machine's
#: hardware map, a link and a list of which the page's script shows one (issue #117, header-machines.js).
COMMON_IDS = sorted(["projectGitBranch", "userChip", "userChipBtn", "userChipName", "userMenu", "userMenuLogout",
                     "langSelect", "langTrigger", "langTriggerEmoji", "langTriggerCode", "langMenu",
                     "headerPages", "headerParamsLink", "headerEnginesLink", "headerModelsLink", "headerHfLink", "headerRoutingLink",
                     "headerBenchmarksLink", "headerQuantsLink", "headerTokensLink",
                     "headerHardware", "headerHardwareLink", "headerHardwareBtn", "headerHardwareMenu",
                     "headerMachines", "headerMachinesBtn", "headerMachinesMenu"])


def english(key):
    """The English words of a key: the shared dictionary's, or the tour's (onboarding-strings.js) for the tour's own."""
    for path in (ROOT / "static" / "js" / "i18n" / "en.js", ROOT / "static" / "js" / "onboarding-strings.js"):
        found = re.search(rf'^  {key}: "([^"]*)",$', path.read_text(encoding="utf-8"), re.M)
        if found:
            return found.group(1)
    return None


def test_the_table():
    print("the table of pages:")
    check(sorted(AppHeader.PAGES) == sorted(EXPECT), f"the pages in the table: {sorted(AppHeader.PAGES)}")
    for name, (title, key, tagline, tour, security) in EXPECT.items():
        row = AppHeader.PAGES[name]
        got = (row.title, row.title_key, row.tagline, row.tour, row.security)
        check(got == (title, key, tagline, tour, security), f"{name}: the row says {got}")
    check(sorted(row.file for row in AppHeader.PAGES.values()) ==
          sorted(p.name for p in (ROOT / "static").glob("*.html")),
          "every page under static/ is in the table, and every row has its file")


def test_the_way_back():
    print("the way back to the main board:")
    for name, bar in BARS.items():
        check(len(bar.hooks("header-back")) == 1, f"{name}: one way back (data-t=\"header-back\")")
        tag = bar.tag("header-back")
        check('href="/board"' in tag and tag.startswith("<a "), f"{name}: a link to /board — {tag[:80]}")
        check('class="sys-back topbar-back"' in tag, f"{name}: it has the class the board's own view hides")
        check(bar.first_in_brand() == tag, f"{name}: it is the first thing in the brand group, as before the brand")
        check(bar.has('<span data-i18n="boardPageName">Main board</span></a>'), f"{name}: it says «Main board», in the dictionary's words")
        # Only the board's page may call its link «for the machine's view»: any other page that did would hide it from itself.
        check(('data-view-only="machine"' in tag) == (name == "board"), f"{name}: its link is {'for the machine' + chr(39) + 's view only' if name == 'board' else 'shown in every view'}")
    # The machine's window is the board's page: its bar has the link in the markup (the CSS hides it on the main board only).
    check(BARS["board"].has('data-t="header-back"'), "the machine's window (index.html) carries the way back in its markup")
    check(AppHeader.PAGES["board"].file == "index.html", "the board's row is index.html: the page of both /board and /machine")
    for name in ("routing-back-link",):
        check(all(not bar.has(name) for bar in BARS.values()), f"the old per-page hook {name} is gone from every bar")


def test_the_row_reads():
    print("ряд значков-страниц читается слева направо группами (issue #244):")
    row = PageRow.of("board")
    check(row.problems() == [], f"как рисует шаблон: {row.hrefs}")
    for name in AppHeader.PAGES:
        said = PageRow.of(name)
        check(said.hrefs == row.hrefs and said.problems() == [], f"{name}: тот же порядок — {said.hrefs}")
    disk = PageRow(re.findall(r'class="topbar-page" href="(/[a-z]*)"', (ROOT / "static" / "index.html").read_text(encoding="utf-8")))
    check(disk.problems() == [], f"на странице на диске (static/index.html): {disk.hrefs}")
    bar = BARS["board"].text
    check(bar.index('id="headerMachines"') < bar.index('id="headerHardware"') < bar.index('href="/models"'),
          "машины первыми, у имени машины: их список, потом карта железа, потом страницы (issue #277, вариант 3)")
    seps = [m.start() for m in re.finditer(r'class="topbar-sep"', bar)]
    check(len(seps) == 3, f"между четырьмя семьями три тонкие линии: {len(seps)}")
    check(seps[0] < bar.index('href="/models"') and bar.index('href="/quants"') < seps[1] < bar.index('href="/engines"')
          and bar.index('href="/routing"') < seps[2] < bar.index('href="/benchmarks"'),
          "линии стоят на границах семей: машины | модели | запуск | замеры")
    block = re.search(r'        <div class="topbar-machines" id="headerMachines".*?        <span class="topbar-sep" aria-hidden="true"></span>\n', bar, re.S).group(0)
    moved = bar.replace(block, "").replace("      </nav>", block.replace('        <span class="topbar-sep" aria-hidden="true"></span>\n', "") + "      </nav>")
    check(not (moved.index('id="headerMachines"') < moved.index('id="headerHardware"') < moved.index('href="/models"')),
          "negative: машины в конце ряда, как до #277, — условие варианта 3 их не принимает")
    arrived = PageRow(PageRow.ARRIVAL)
    check(arrived.problems() == ["the row stops reading at icon 1: /params where a model, where it comes from, what it is sold "
                                 f"as wants /models — {list(PageRow.ARRIVAL)}"],
          "negative: порядок, в котором значки приезжали в шапку (main до #244), назван, а не принят за «всё хорошо»")
    swapped = PageRow(["/models", "/hf", "/engines", "/quants", "/params", "/routing", "/benchmarks", "/tokens"])
    check(any("at icon 3" in line and "/quants" in line for line in swapped.problems()),
          f"negative: кванты снова за движком — названо место, где ряд перестаёт читаться: {swapped.problems()}")
    split = PageRow(["/models", "/hf", "/quants", "/engines", "/routing", "/params", "/benchmarks", "/tokens"])
    check(any("at icon 5" in line and "/params" in line for line in split.problems()),
          f"negative: параметры запуска снова за маршрутизацией — названо место: {split.problems()}")
    lost = PageRow(["/models", "/quants", "/engines", "/params", "/routing", "/benchmarks", "/tokens"])
    check(any("is missing ['/hf']" in line for line in lost.problems()) and any("at icon 2" in line for line in lost.problems()),
          f"negative: значка /hf в ряду нет — названо и как пропуск, и как место: {lost.problems()}")


def test_what_differs():
    print("what the pages differ in — the table's five things and nothing else:")
    for name, (title, key, tagline, tour, security) in EXPECT.items():
        bar = BARS[name]
        h1 = re.search(r'<h1 class="page-title" data-t="header-page-title"( data-i18n="([^"]+)")?>([^<]*)</h1>', bar.text)
        check(bool(h1) and h1.group(3) == title and (h1.group(2) or "") == key, f"{name}: its one <h1> is {title!r} ({key or 'no key: /hf has its own table'})")
        check(len(re.findall(r"<h1[ >]", bar.text)) == 1, f"{name}: one <h1>")
        check(len(bar.hooks("header-page-subtitle")) == int(tagline), f"{name}: the product's long name is {'there' if tagline else 'not there'}")
        check(len(re.findall(r"data-ob-tour", bar.text)) == int(tour), f"{name}: the tour button is {'there' if tour else 'not there'}")
        check(len(bar.hooks("header-user-security")) == int(security), f"{name}: the account menu's «Security» is {'there' if security else 'not there'}")
    # The skeleton: take each bar's own five things out and what is left must be the same text on every page.
    def skeleton(name):
        text = BARS[name].text
        text = re.sub(r'\n\s*<span class="brand-acronym"[^\n]*</span>', "", text)
        text = re.sub(r'\n\s*<button id="userMenuSecurity"[^\n]*</button>', "", text)
        text = re.sub(r'\n\s*<button type="button" class="ob-btn-head".*?</button>', "", text, flags=re.S)
        text = re.sub(r'(<h1 class="page-title" data-t="header-page-title")[^>]*>[^<]*</h1>', r"\1></h1>", text)
        text = text.replace(' data-view-only="machine"', "")
        # The caravan's two model pages are in every bar; on its own page a link says so (test_header_model_pages.py).
        text = text.replace(' aria-current="page"', "")
        return text
    base = skeleton("board")
    for name in AppHeader.PAGES:
        check(skeleton(name) == base, f"{name}: with its five things taken out, its bar is the board's, character for character")
    # A page adds nothing of its own to the bar (2026-11-03): /hf's disk chip stood beside the account and pushed the bar past a
    # 1440-px window in five of the six languages, by 35 px in English and 131 in Russian, while every other page fit.
    check("actions" not in Page.__dataclass_fields__, "the table has no place for markup a page adds to the bar: no page adds any")
    check(all('hfDiskCard' not in bar.text and 'hf-disk-card' not in bar.text for bar in BARS.values()),
          "the disk's free space is in no bar")
    side = re.search(r'<section class="hfp-side">.*?</section>', (ROOT / "static" / "hf.html").read_text(encoding="utf-8"), re.S)
    chip, token = (side.group(0).find(x) if side else -1 for x in ('id="hfDiskCard"', 'id="hfToken"'))
    check(-1 < chip < token, "/hf shows its disk as the same card as /models in its side panel, just before the HF token: the two things a download needs")


def test_the_parts_scripts_find():
    print("the ids the pages' scripts find the bar's parts by:")
    for name, bar in BARS.items():
        extra = []
        if EXPECT[name][4]:
            extra.append("userMenuSecurity")
        if EXPECT[name][3]:
            extra.append("obBtnLabel")
        check(bar.ids() == sorted(COMMON_IDS + extra), f"{name}: ids {sorted(set(bar.ids()) - set(COMMON_IDS))} besides the common {len(COMMON_IDS)}")
    check(all(len(set(bar.ids())) == len(bar.ids()) for bar in BARS.values()), "no id twice in a bar")
    for name, bar in BARS.items():
        check(bar.has('<div class="topbar-brand">') and bar.has('<div class="actions">'), f"{name}: .topbar-brand and .actions, where the brook's switch and the account find them")
        check(len(re.findall(r'<header class="topbar"', bar.text)) == 1 and bar.text.count("</header>") == 1, f"{name}: one <header class=\"topbar\">")
    check(not any("hf-header" in bar.text for bar in BARS.values()), "the class nothing styled (hf-header) is gone")


def test_who_is_shown_can_leave():
    """Issue #778: /benchmarks was written anew, went on showing the name in its bar, and nobody heard a press on it."""
    print("a page that shows who is signed in hears «Log out»:")
    scripts = {name: PageScripts(row.file) for name, row in AppHeader.PAGES.items()}
    shown = [name for name, one in scripts.items() if one.shows_who]
    check(len(shown) >= 10, f"the pages that show it: {shown}")
    for name in shown:
        check(scripts[name].lets_out, f"{name}: one of its {len(scripts[name].words)} modules hears userMenuLogout")
    deaf = PageScripts(AppHeader.PAGES["benchmarks"].file)
    deaf.words = {module: words.replace("userMenuLogout", "") for module, words in deaf.words.items()}
    check(deaf.shows_who and not deaf.lets_out, "negative: a page with the name and no way out is seen")


def test_the_words():
    print("the words a page shows before its language is loaded are the English ones:")
    wanted = [("boardPageName", '<span data-i18n="boardPageName">{}</span>'),
              ("appTitle", '<span data-i18n="appTitle" data-t="header-app-title">{}</span>'),
              ("appAcronym", '<span class="brand-acronym" data-i18n="appAcronym" data-t="header-page-subtitle">{}</span>'),
              ("projectGitBranchTitle", 'data-title-i18n="projectGitBranchTitle" title="{}"'),
              ("authLogout", 'data-i18n="authLogout" data-t="header-user-logout">{}</button>'),
              ("securitySection", 'data-i18n="securitySection" data-t="header-user-security">{}</button>'),
              ("tourBtnLabel", 'id="obBtnLabel" data-i18n="tourBtnLabel">{}</span>'),
              ("a11yInterfaceLanguage", 'data-i18n-aria="a11yInterfaceLanguage" aria-label="{}"')]
    for key, shape in wanted:
        words = english(key)
        check(words is not None, f"{key}: English words found in the dictionary")
        if words is None:
            continue
        used = [name for name, bar in BARS.items() if shape.format(words) in bar.text]
        carries = [name for name, bar in BARS.items() if f'"{key}"' in bar.text or f'-i18n="{key}"' in bar.text]
        check(used == carries and used, f"{key}: «{words[:40]}» on every bar that carries it ({len(used)} of {len(carries)})")
    for name, (title, key, *_) in EXPECT.items():
        if key:
            check(html.unescape(title) == english(key), f"{name}: the title «{html.unescape(title)}» is the dictionary's English for {key}")
    check(ACRONYM == english("appAcronym"), "the tagline is the dictionary's appAcronym")


def test_the_generator():
    print("the generator:")
    page = '<title>x - y</title>\n<body>\n  <header class="topbar hf-header" data-t="header">\n    <h1>x</h1>\n  </header>\n  <main>m</main>\n</body>\n'
    made = AppHeader.put_into(page, "models")
    check(made is not None and made.count(AppHeader.BEGIN) == 1 and made.count(AppHeader.END) == 1, "a page with a bar of its own gets the template's, between the two comments")
    check(made is not None and made.startswith("<title>Models on disk — Lama Caravan</title>\n<body>\n") and made.endswith("  <main>m</main>\n</body>\n"),
          "the tab says the page's name in the bar and then the program's (issue #787); what stands around the two is untouched")
    check(AppHeader.put_into(made, "models") == made, "a second run changes nothing")
    check(AppHeader.put_into(made, "hf") != made, "the same page put through another page's row changes (the row is what decides)")
    check(AppHeader.put_into("<body></body>\n", "models") is None, "a page with no bar is not given one in silence")
    check(AppHeader.put_into(page + page, "models") is None, "a page with two bars is not guessed at")
    check(AppHeader.put_into(page.replace("<title>x - y</title>\n", ""), "models") is None, "a page with no tab is not left without one in silence")
    # The other half of "the same text every time" is not another call of the same expression: two calls of it cannot
    # answer differently. It is a call made after the generator drew another page — a generator that keeps a state of
    # its own between the draws answers differently there, and its pages drift apart while the check says nothing.
    board = AppHeader.render("board")
    AppHeader.render("hf")
    check(AppHeader.render("board") == board,
          "the render is the same text every time: the page drawn between the two renders of the board's is not in its bar")


def test_the_rule():
    print("the rule that hides the way back:")
    base = (ROOT / "static" / "css" / "base.css").read_text(encoding="utf-8")
    code = check_header.code_of(base)
    rule = check_header.MAIN_RULE.search(code)
    check(bool(rule) and rule.group(1).strip() == "display: none;",
          "base.css hides html:not([data-board-view=\"machine\"]) .topbar-back[data-view-only=\"machine\"] — one declaration, display: none")
    check(len(check_header.MAIN_RULE.findall(code)) == 1, "once")
    others = [m.group(0) for m in re.finditer(r"[^{}]*topbar-back[^{}]*\{[^}]*\}", code) if not check_header.MAIN_RULE.search(m.group(0))]
    check(others == [], f"no other rule of base.css names it: {others}")
    every = {p.name: check_header.code_of(p.read_text(encoding="utf-8")) for p in (ROOT / "static" / "css").glob("*.css")}
    check(all('data-board-view="main"' not in text for text in every.values()),
          "no stylesheet selects data-board-view=\"main\" at all: the word Routing shares with the board decides nothing")
    check(all("topbar-back" not in text for name, text in every.items() if name != "base.css"), "no stylesheet but base.css names the way back")
    machine = [line for text in every.values() for line in text.split("\n")
               if line.lstrip().startswith('html[data-board-view="machine"]') and "display" in line]
    check(machine != [] and all("topbar-back" not in line for line in machine), f"no rule of the machine's window ({len(machine)} of them) takes it away")
    board = every["topology-board.css"]
    check(board.count('html[data-board-view="machine"] .topbar .brand-acronym { display: none; }') == 1,
          "a machine's window drops the long name under the brand, once (with it the bar was 28 px wider than the window's 1180)")
    view = (ROOT / "static" / "js" / "board-view.js").read_text(encoding="utf-8")
    check('this.isMachine ? "machine" : "main"' in view, "board-view.js names the views «machine» and «main»")
    check('BoardView.PATH = "/machine"' in view.replace("static PATH", "BoardView.PATH").replace(' = "/machine";', ' = "/machine";'),
          "a machine's window is /machine — the path the board's script reads")
    check(check_header.page_problems() == [] and check_header.way_back_problems() == [], "the pages on disk hold the template's bars (check_header.py is green)")


def test_the_brand_whole():
    """Issue #89: in a full bar a machine's page wrapped «LAMA CARAVAN» onto two lines and cut the version chip to «v2.1.7 · b460eaa…»:
    the grid gave the brand less than it needs and the two boxes that could give, gave. The name's box does not give way now, and the chip
    says the version alone (test_js_version_chip.py pins its words)."""
    print("the brand and the version, whole (issue #89):")
    from _css_rules import CssRules
    base = (ROOT / "static" / "css" / "base.css").read_text(encoding="utf-8")
    rules = {}
    for selector, declarations in CssRules.rules(CssRules.split(base)[0]):
        rules.setdefault(selector, {}).update(declarations)
    wrap = rules.get(".brand-name-wrap", {})
    check(wrap.get("white-space") == "nowrap" and wrap.get("flex") == "none",
          f"«LAMA CARAVAN» stands on one line and its box does not shrink: the grid gives the brand its whole width (got {wrap})")
    others = [selector for selector, said in CssRules.rules(base) if "brand-name-wrap" in selector and selector != ".brand-name-wrap"
              and (said.get("white-space") not in (None, "nowrap") or said.get("flex-shrink") not in (None, "0"))]
    check(others == [], f"negative: no other rule lets the name wrap or shrink again: {others}")


class HeaderPictures:
    """Read the checked-in page, including its state BEFORE any script loads (#693)."""

    ROW = ("machines", "hardware", "hardware", "models", "hf", "quants", "engines", "params", "routing", "benchmarks", "tokens")
    SVG = re.compile(r'<svg class="caravan-icon" data-icon="([a-z-]+)" viewBox="0 0 24 24" aria-hidden="true" focusable="false">'
                     r'<path d="([Mm][0-9A-Za-z., -]+)"/></svg>')

    @classmethod
    def test(cls):
        for name, page in AppHeader.PAGES.items():
            bar = AppHeader.path(name).read_text(encoding="utf-8").split(AppHeader.BEGIN)[1].split(AppHeader.END)[0]
            row = bar.split('<nav id="headerPages"')[1].split('</nav>')[0]
            marks = cls.SVG.findall(row)
            check(tuple(key for key, _ in marks if key != "down") == cls.ROW and len(set(d for _, d in marks)) == 11,
                  f"{name}: inline SVG per page, same map in link and list, ten different pages and the caret")
            other = [key for key, _ in cls.SVG.findall(bar.replace(row, ""))]
            check(other == ["back", "profile", "down"] + (["help"] if page.tour else []) + ["language", "down"],
                  f"{name}: back, account, tour where present, language and carets are decorative SVG")
            check(not re.search(r"[🖥🔌📦🤗🧊🚀🎚🔀🏁🧮👤☕🪆▾←]|>[?]</span>", bar) and bar.count('<svg ') == len(marks) + len(other),
                  f"{name}: no legacy marks, external drawings or hidden sprite in the header")


def main():
    HeaderPictures.test()
    test_the_table()
    test_the_way_back()
    test_the_row_reads()
    test_what_differs()
    test_the_parts_scripts_find()
    test_who_is_shown_can_leave()
    test_the_words()
    test_the_generator()
    test_the_rule()
    test_the_brand_whole()
    print()
    if _fail:
        print(f"header: {len(_fail)} FAILED")
        return 1
    print("header OK: the bar is one template; the way back is on every page, hidden on the main board alone")
    return 0


if __name__ == "__main__":
    sys.exit(main())
