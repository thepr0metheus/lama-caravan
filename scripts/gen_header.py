#!/usr/bin/env python3
"""The header of every page, from ONE template.

The owner, 2026-10-15: "on pages like /machine?host=… there is no button to the main page. The app's
header must always follow one template." It did not: the bar was written by hand into five pages
(index, Routing, models, system, hf), and five copies drift — the machine window (index.html in its
other view) had no way back, /hf carried a class nothing styled, the version chip stood inside the
brand on two pages and beside it on three, the account menu named its entries on two pages and not on
three. A rule written on the page where it was noticed is a rule the other four never got.

So the bar is written HERE, once. This script puts it into each page between two marker comments;
`check_header.py` (CI) fails when a page's bar is not what this template renders. What may differ
from page to page is the table PAGES, and nothing else: its title, whether it has a tour to start,
whether its script wires the account menu's «Security» entry, and whether it carries the product's
long name. Everything the bar must have everywhere — above all the way back to the main board, and the
caravan's two model pages — is in the template and so cannot be left off one page. The page's tab
(`<title>`) is made from the same row, its name and then the program's (issue #787).

A page adds nothing of its own to the bar. /hf did: its disk chip stood beside the account, and in a
1440-px window it pushed the bar past the right edge in five of the six languages, by 35 px in English
and 131 in Russian, while every other page fit (measured on the stand, 2026-11-03). The bar's width is
measured once for all pages; what a page says of itself stands on the page — /hf's chip is in its side
panel now, beside the HF token.

    python3 scripts/gen_header.py        # rewrite the bar of every page
    python3 scripts/check_header.py      # the guard: fails on a page whose bar is not the template's

The way back is on EVERY page, the board's own among them: index.html is two pages (/board, and
/machine?host=… — static/js/board-view.js tells them apart). On the board's row the link says it is for
the machine's view only (`data-view-only="machine"`), and one rule of static/css/base.css hides it
anywhere else: the main board is where back goes, and a machine's window is not the board. The rule keys
on the LINK's own word and not on `data-board-view="main"`: Routing loads the board's script too, which
marks it "main" — it is not the main board, and the first version of this rule took its way back away.
"""
import json
import re
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

ACRONYM = "Local And Multi-backend Adaptive Computation And Routing Across Various AI Nodes"


@dataclass(frozen=True)
class Page:
    """How one page's bar differs from the template's default. Anything not here does not differ."""

    #: the page's file under static/
    file: str
    #: the page's own name: the bar's <h1>
    title: str
    #: its key in the shared dictionary; "" for /hf, which says its words from a table of its own
    title_key: str = ""
    #: the product's long name under the brand (the board's, the product's front page)
    tagline: bool = False
    #: the page has a tour: /models and /system have none, and a button that starts nothing is worse than none
    tour: bool = True
    #: the page's script wires the account menu's «Security» entry (main.js: the board and Routing)
    security: bool = False
    #: the way back is shown in this view of the page only ("" = in every view). The board's page is two pages: its
    #: main view is where back goes, and a machine's window is not
    back_only_in: str = ""


class HeaderIcon:
    """Read the same path table as the browser. No script or extra request to see the first row."""

    SOURCE = ROOT / "static" / "js" / "caravan-icons.js"
    PATHS = json.loads(SOURCE.read_text(encoding="utf-8").split("static PATHS = ", 1)[1].split(";", 1)[0])

    @classmethod
    def html(cls, name):
        path = cls.PATHS[name]
        if not re.fullmatch(r"[Mm][0-9A-Za-z., -]+", path):
            raise ValueError(f"Invalid SVG path for {name} in {cls.SOURCE}")
        return (f'<svg class="caravan-icon" data-icon="{name}" viewBox="0 0 24 24" aria-hidden="true" focusable="false">'
                f'<path d="{path}"/></svg>')

    @classmethod
    def caret(cls):
        return f'<span class="lang-caret" aria-hidden="true">{cls.html("down")}</span>'


class AppHeader:
    """The bar at the top of every page, `render(name)` is the whole of it, and the browser's tab, `tab(name)`: both name the page by one row."""

    BEGIN = ("<!-- header:begin — made by scripts/gen_header.py from its template; "
             "change the template, never one page -->")
    END = "<!-- header:end -->"

    #: The one table of how pages differ. A new page is a new row, and the guard names the page that has none.
    PAGES = {
        "board": Page(file="index.html", title="Main board", title_key="boardPageName",
                      tagline=True, security=True, back_only_in="machine"),
        "routing": Page(file="routing.html", title="Routing", title_key="topologyRouterTitle",
                       security=True),
        "models": Page(file="models.html", title="Models on disk", title_key="modelsPage", tour=False),
        "system": Page(file="system.html", title="System &amp; settings", title_key="systemSubtitleBrand",
                       tour=False),
        # A name, as its icon in the row has it: no key, and nothing to translate (issue #772).
        "hf": Page(file="hf.html", title="Hugging Face"),
        "params": Page(file="params.html", title="Engine launch parameters", title_key="launchParamsPage", tour=False),
        "engines": Page(file="engines.html", title="Engines", title_key="engineCatalogTitle", tour=False),
        "quants": Page(file="quants.html", title="Quants &amp; formats", title_key="quantsPageTitle", tour=False),
        "tokens": Page(file="tokens.html", title="Token counters", title_key="tokensPageTitle", tour=False),
        "benchmarks": Page(file="benchmarks.html", title="Benchmarks", title_key="benchmarksPageTitle", tour=False),
        "hardware": Page(file="hardware.html", title="Hardware map", title_key="hardwarePageTitle", tour=False),
    }

    #: The program's name in a tab, from the script that writes the tab when a language comes.
    PROGRAM = re.search(r'static PROGRAM = "([^"]+)";', (ROOT / "static" / "js" / "title-words.js").read_text(encoding="utf-8")).group(1)
    _TAB = re.compile(r"<title>.*?</title>")

    #: <header class="topbar" …> … </header>, as a page has it before and after the markers go in
    _BAR = re.compile(r'(?:[ \t]*<!-- header:begin[^>]*-->\n)?[ \t]*<header class="topbar[^"]*"[^>]*>.*?</header>\n'
                      r'(?:[ \t]*<!-- header:end -->\n)?', re.S)

    # ---- the template, part by part -------------------------------------------------------------

    @staticmethod
    def _back(page):
        # The way back to the main board, on every page. `data-view-only` is what base.css's one rule reads.
        only = f' data-view-only="{page.back_only_in}"' if page.back_only_in else ""
        return (f'<a class="sys-back topbar-back" data-t="header-back"{only} href="/board">'
                f'{HeaderIcon.html("back")} <span data-i18n="boardPageName">Main board</span></a>')

    @classmethod
    def _brand(cls, page):
        tagline = (f'\n          <span class="brand-acronym" data-i18n="appAcronym" '
                   f'data-t="header-page-subtitle">{ACRONYM}</span>') if page.tagline else ""
        return (
            '<div class="topbar-brand">\n'
            f'      {cls._back(page)}\n'
            '      <div class="brand-title">\n'
            '        <img src="/favicon.svg?v=4" alt="" aria-hidden="true">\n'
            '        <span class="brand-name-wrap">\n'
            f'          <span data-i18n="appTitle" data-t="header-app-title">LAMA CARAVAN</span>{tagline}\n'
            '        </span>\n'
            '        <span id="projectGitBranch" class="project-git-branch" data-title-i18n="projectGitBranchTitle" '
            'title="Project git branch" data-t="header-version-branch">branch n/a</span>\n'
            '      </div>\n'
            '    </div>')

    @staticmethod
    def _title(page):
        key = f' data-i18n="{page.title_key}"' if page.title_key else ""
        return f'<h1 class="page-title" data-t="header-page-title"{key}>{page.title}</h1>'

    @staticmethod
    def _account(page):
        security = ('          <button id="userMenuSecurity" type="button" data-i18n="securitySection" '
                    'data-t="header-user-security">Security</button>\n') if page.security else ""
        return (
            '<div class="user-chip" id="userChip" hidden data-t="header-user-chip">\n'
            '        <button id="userChipBtn" type="button" aria-haspopup="menu" aria-expanded="false" '
            'data-t="header-user-menu-open">\n'
            f'          {HeaderIcon.html("profile")}<span id="userChipName" data-t="header-user-name">'
            f'</span>{HeaderIcon.caret()}\n'
            '        </button>\n'
            '        <div id="userMenu" class="user-menu" hidden data-t="header-user-menu">\n'
            f'{security}'
            '          <button id="userMenuLogout" type="button" data-i18n="authLogout" '
            'data-t="header-user-logout">Log out</button>\n'
            '        </div>\n'
            '      </div>')

    #: The caravan's pages in the bar: (the page's name in PAGES, its address, the link's id and data-t, its label,
    #: the key of its title). LEFT TO RIGHT, IN THE ORDER THE ROW READS (issue #277, the owner's chosen «Вариант 3 — Машины у
    #: имени машины», 27.11.2026): the machines first — their list and the way to a machine's hardware map, the group the
    #: operator looks for beside the machine's name — then a model, the one on the disks, the one to take from Hugging Face,
    #: the quant and format it is sold in; an engine, how it is launched and where the work goes; and the work's measurement.
    #: A thin line stands between the four families (`SEP`), so the groups read by eye and not only in a hover. Issue #244
    #: (the owner, 2026-11-22: «тут слева на права их по более логичному надо разместить») put the eight links in this order;
    #: #277 moved the machines from the end of the row to its head and drew the families' borders. Before #244 the row arrived
    #: in the order its links were added, and did not read: /models stood third and /quants seventh, the counters stood apart
    #: from the benchmarks they measure, and the launch parameters of an engine stood before the engines.
    #: The two model pages joined on 2026-10-24 (the owner: "move them into the row where the language switches"). They
    #: stood as two wide buttons in the head of Machines and on each machine's caravan strip, and /models and /hf each
    #: kept a link to the other besides: four places, and a page could lack the one it needed. A model belongs to the
    #: caravan, not to a machine or a page. On its own page a link says so (aria-current) and still leads there. Routing
    #: joined on 2026-10-29 ("there should also be a button to /routing"), quants on 2026-11-14 (issue #71, the owner:
    #: «еще переход на /quants надо добавить и в этот ряд»), and the token counters after it (issue #184).
    BAR_PAGES = (
        ("models", "/models", "headerModelsLink", "header-models",
         '<span class="topbar-page-label" data-i18n="topologyModelsLabel">Models</span>', "modelsPageSub"),
        ("hf", "/hf", "headerHfLink", "header-hf", '<span class="topbar-page-label">Hugging Face</span>', "hfBrowserTitle"),
        ("quants", "/quants", "headerQuantsLink", "header-quants",
         '<span class="topbar-page-label" data-i18n="quantsPageTitle">Quants &amp; formats</span>', "quantsPageSub"),
        ("engines", "/engines", "headerEnginesLink", "header-engines",
         '<span class="topbar-page-label" data-i18n="engineCatalogTitle">Engines</span>', "enginesPageSub"),
        ("params", "/params", "headerParamsLink", "header-params",
         '<span class="topbar-page-label" data-i18n="launchParamsPage">Engine launch parameters</span>', "launchParamsPage"),
        ("routing", "/routing", "headerRoutingLink", "header-routing",
         '<span class="topbar-page-label" data-i18n="topologyRouterTitle">Routing</span>', "headerRoutingTitle"),
        ("benchmarks", "/benchmarks", "headerBenchmarksLink", "header-benchmarks",
         '<span class="topbar-page-label" data-i18n="benchmarksPageTitle">Benchmarks</span>', "benchmarksPageSub"),
        ("tokens", "/tokens", "headerTokensLink", "header-tokens",
         '<span class="topbar-page-label" data-i18n="tokensPageTitle">Token counters</span>', "tokensPageSub"),
    )

    #: The thin line between two families of the row (issue #277, the mock's «Разделители — тонкая линия между группами»):
    #: decoration, so it says nothing to a reader — the families' order is the nav's own.
    SEP = '        <span class="topbar-sep" aria-hidden="true"></span>\n'

    #: Where one family ends and the next begins: after the quants (the model trio) and after the routing (the launch chain).
    #: The machines' group is separated by the line `_pages` puts after it, before the model trio.
    SEP_AFTER = {"quants", "routing"}

    @staticmethod
    def title_keys(label_key, title_key):
        """The keys of a page's hover in the bar, apart by a space (issue #76, the owner's variant В: with the bar tight only the icons
        stand, the label in the hover): its label first, then what the page is for; static/js/title-words.js joins their words. A label
        with no key of its own (/hf's name) or the same key twice is said once."""
        return " ".join(dict.fromkeys(key for key in (label_key, title_key) if key))

    @staticmethod
    def label_key(label):
        """The dictionary key of a page's label in the bar, or "" for a label with none."""
        found = re.search(r'data-i18n="([A-Za-z]\w*)"', label)
        return found.group(1) if found else ""

    #: "And to every connected machine, by a drop-down list" (the owner, 2026-10-29). The list is not in the bar: it is the
    #: controller's, and static/js/header-machines.js reads it when the button is pressed. Since issue #277 (the owner's
    #: «Вариант 3 — Машины у имени машины») the two machine entries stand FIRST in the row, the group nearest the machine's
    #: name in the bar's middle: the list of the machines, then the way to a machine's hardware map (`_hardware`, issue #117).
    MACHINES_LABEL = '<span class="topbar-page-label" data-i18n="topologyMachinesSection">Machines</span>'

    @staticmethod
    def initial_name(label):
        """The compact row hides its words. Give it a name until TitleWords applies the translated hover."""
        return re.sub(r"<[^>]*>", "", label)

    @classmethod
    def _machines(cls):
        return ('        <div class="topbar-machines" id="headerMachines" data-t="header-machines">\n'
                '          <button id="headerMachinesBtn" class="topbar-page" type="button" aria-haspopup="menu" aria-expanded="false" '
                f'aria-label="{cls.initial_name(cls.MACHINES_LABEL)}" data-t="header-machines-open" data-title-i18n="{cls.title_keys(cls.label_key(cls.MACHINES_LABEL), "headerMachinesTitle")}">'
                f'{HeaderIcon.html("machines")} {cls.MACHINES_LABEL}{HeaderIcon.caret()}</button>\n'
                '          <div id="headerMachinesMenu" class="topbar-machines-menu" role="menu" hidden data-t="header-machines-menu"></div>\n'
                '        </div>\n')

    #: The way to a machine's hardware map (issue #117, the owner: «его надо было куда-то в этот ряд, а не второй строкой»): a link in the head of
    #: a machine's page until then, and it pushed that head onto a second line. A map is one machine's, and /hardware with no machine named can only
    #: say so, so the entry is two things and the page's script shows one (static/js/header-machines.js, HeaderMachines): on a machine's page a
    #: link to that machine's map — it has no address here, so it can lead nowhere until the script gives it its machine's — and anywhere else the
    #: list of the machines, each to its own map, as the list beside it leads to their pages.
    HARDWARE_LABEL = '<span class="topbar-page-label" data-i18n="hardwarePageTitle">Hardware map</span>'

    @classmethod
    def _hardware(cls):
        label = cls.label_key(cls.HARDWARE_LABEL)
        return ('        <div class="topbar-machines" id="headerHardware" data-t="header-hardware">\n'
                f'          <a id="headerHardwareLink" class="topbar-page" data-t="header-hardware-link" '
                f'aria-label="{cls.initial_name(cls.HARDWARE_LABEL)}" data-title-i18n="{cls.title_keys(label, "headerHardwareThisTitle")}" hidden>'
                f'{HeaderIcon.html("hardware")} {cls.HARDWARE_LABEL}</a>\n'
                '          <button id="headerHardwareBtn" class="topbar-page" type="button" aria-haspopup="menu" aria-expanded="false" '
                f'aria-label="{cls.initial_name(cls.HARDWARE_LABEL)}" data-t="header-hardware-open" data-title-i18n="{cls.title_keys(label, "headerHardwareTitle")}">'
                f'{HeaderIcon.html("hardware")} {cls.HARDWARE_LABEL}{HeaderIcon.caret()}</button>\n'
                '          <div id="headerHardwareMenu" class="topbar-machines-menu" role="menu" hidden data-t="header-hardware-menu"></div>\n'
                '        </div>\n')

    @classmethod
    def _pages(cls, name):
        links = []
        for page, href, ident, hook, label, title in cls.BAR_PAGES:
            here = ' aria-current="page"' if page == name else ""
            links.append(f'        <a id="{ident}" class="topbar-page" href="{href}" data-t="{hook}" data-title-i18n="{cls.title_keys(cls.label_key(label), title)}" aria-label="{cls.initial_name(label)}"{here}>'
                         f'{HeaderIcon.html(page)} {label}</a>\n')
            if page in cls.SEP_AFTER:
                links.append(cls.SEP)
        # The machines first (issue #277), their own group apart from the pages by a thin line; then the model trio,
        # the launch chain and the measurement, each family after its own line.
        return ('<nav id="headerPages" class="topbar-pages" data-t="header-pages" data-i18n-aria="headerPagesLabel" aria-label="Pages">\n'
                f'{cls._machines()}{cls._hardware()}{cls.SEP}{"".join(links)}      </nav>')

    @staticmethod
    def _tour():
        return ('<button type="button" class="ob-btn-head" data-ob-tour aria-label="Tour">\n'
                f'        {HeaderIcon.html("help")}<span id="obBtnLabel" data-i18n="tourBtnLabel">Tour</span>\n'
                '      </button>')

    @staticmethod
    def _language():
        return (
            '<div class="lang-select" id="langSelect">\n'
            '        <button id="langTrigger" class="lang-trigger" type="button" aria-haspopup="listbox" '
            'aria-expanded="false" data-i18n-aria="a11yInterfaceLanguage" aria-label="Interface language" '
            'data-t="header-lang-open">\n'
            f'          <span id="langTriggerEmoji">{HeaderIcon.html("language")}</span>'
            '<span class="lang-code" id="langTriggerCode" data-t="header-lang-current">EN</span>'
            f'{HeaderIcon.caret()}\n'
            '        </button>\n'
            '        <ul class="lang-menu" id="langMenu" role="listbox" tabindex="-1" hidden '
            'data-t="header-lang-menu" data-i18n-aria="a11yInterfaceLanguage" aria-label="Interface language"></ul>\n'
            '      </div>')

    # ---- the whole bar ----------------------------------------------------------------------------

    @classmethod
    def render(cls, name):
        """The marked block of page `name`: both comments and the <header> between them, as the page holds it."""
        page = cls.PAGES[name]
        tour = f"      {cls._tour()}\n" if page.tour else ""
        return (
            f'  {cls.BEGIN}\n'
            '  <header class="topbar" data-t="header">\n'
            f'    {cls._brand(page)}\n'
            f'    {cls._title(page)}\n'
            '    <div class="actions">\n'
            f'      {cls._pages(name)}\n'
            f'      {cls._account(page)}\n'
            f'{tour}'
            f'      {cls._language()}\n'
            '    </div>\n'
            '  </header>\n'
            f'  {cls.END}\n')

    @classmethod
    def tab(cls, name):
        """The page's <title>: the name its bar has, then the program's."""
        return f"<title>{cls.PAGES[name].title} — {cls.PROGRAM}</title>"

    @classmethod
    def put_into(cls, html, name):
        """`html` with the page's bar and its tab replaced by the template's, or None when the page has no one bar, or no one tab, to replace."""
        if len(cls._BAR.findall(html)) != 1 or len(cls._TAB.findall(html)) != 1:
            return None
        return cls._TAB.sub(lambda _: cls.tab(name), cls._BAR.sub(lambda _: cls.render(name), html, count=1), count=1)

    @classmethod
    def path(cls, name):
        return ROOT / "static" / cls.PAGES[name].file

    @classmethod
    def write_all(cls, out=sys.stdout):
        status = 0
        for name in cls.PAGES:
            path = cls.path(name)
            html = path.read_text(encoding="utf-8")
            made = cls.put_into(html, name)
            if made is None:
                out.write(f"{path.relative_to(ROOT)}: not exactly one <header class=\"topbar\">, or one <title> — left alone\n")
                status = 1
            elif made == html:
                out.write(f"{path.relative_to(ROOT)}: bar already the template's\n")
            else:
                path.write_text(made, encoding="utf-8")
                out.write(f"{path.relative_to(ROOT)}: bar rewritten from the template\n")
        return status


if __name__ == "__main__":
    sys.exit(AppHeader.write_all())
