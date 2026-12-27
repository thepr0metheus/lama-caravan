#!/usr/bin/env python3
"""Value snapshot: every page fits a phone's width (2026-11-07).

Measured on the stand with a 390×844 phone: the layout viewport of /board was 1196 px, of a machine's page 962 and 970, of
/models 893 and 882, of /hf 993 and 994, in English and in Arabic. A phone lays a page out as wide as its widest box and shows
it shrunk, and the end of the bar was cut off. What forced the width was the bar on every page: a grid of three groups whose
actions never wrap (base.css, cards.css). On the main board the board itself did too: it kept three columns of 340 px at any
window and gave the bar its width, and from 721 to 1195 px it did so until #787. A browser is not in CI, so what the stylesheets
say is read from their text (scripts/_css_rules.py), the rules at rest apart from the rules of each @media block. The claims,
each with a positive and a negative pin:

  the bar (static/css/base.css, cards.css, form.css; the own style of models.html and the sheet of /system)
  - at rest it is the desktop's bar: a grid of `1fr auto 1fr`, its actions on one line;
  - the bar folds before the compact SVG row runs out of room, with the actions at the end by a logical margin;
    below the fold even the actions alone may need a second line (#693);
  - on a phone (720 px and down) the actions wrap among themselves at the end of their lines, the brand may wrap, the long name
    under it goes, and the bar does not stick; no page's own style makes it stick again, and no rule of form.css (loaded after
    cards.css) names the bar: its old rule there was dead on the grid and turned the folded bar into a column;
  - the lists of the bar hang over the page at every width: while one is open the bar has a place its z-index works at (on a
    phone it is `static`, and five of the six languages lay under the page's buttons, #772) and stands over the tabs at the
    window's edge too: at 1440 px the «nvidia-smi» tab took the end of three languages. Closed, a phone's bar stays under the
    page: 235 px high, it would hide the upper tab of a machine's page and the heads of the panels its tabs open;
  - every menu of the bar — whatever a button of the template with `aria-haspopup` opens — hangs from the end of its button,
    toward the page's middle, at every width, and from a logical side: in Arabic the language's opened 45 px off the screen, and
    the two lists of machines hung from their start until issue #120 — at the end of the bar they ran off the window, on the
    hardware map at 1280 px by 33 and 80 px, by 67 and 114 with a machine of 31 letters (measured on the stand);
  - no rule of the fold says left or right: a page written right to left folds the same way.

  the main board (static/css/topology-board.css)
  - neither the board nor its bar keeps a width of its own at any window (#787: it kept 1148 px, and at 930 px the machines stood
    past the edge): its three columns share what there is. At rest it is a window whose page does not scroll; its bar is a grid
    from 1430 px up — the brand's one line (issue #10) fits beside the actions only from there — and folds like a narrower page's
    from 721 to 1429 px, the actions at the end of their own row;
  - at 900 px and less the board is one column, the page scrolls and no column scrolls by itself, and the monitor's drawer goes.
    That every name has its room down to there is read in a real Chrome (test_js_board_widths_chrome.py);
  - the board folds before the phone begins, so a phone has the fold and its own bar: the bar's phone block is 720, the board
    bar's own fold starts at 720 + 1 and its grid at 1430, where the one-line brand fits.

  a machine's page (static/css/machine.css, ui.css)
  - the 250 px its head keeps for the board's tools stand only where the page has two panes (`min-width: 1101px`): at rest
    they would make a phone's page 250 px wider;
  - on a narrow rack (its container 780 px and less: a phone) a device's words keep clear of its free room: the row's two
    columns stand apart, where "45 °C" ran into "31.8 free" on the live page; at rest the lanes have no gap, their columns
    stand under the heads' (live check of 2026-11-07);
  - the models list folds on a phone (its container 479 px and less, issue #280): the fixed tracks of a row leave the name
    100 px at least in a 320 px window (the container 260), where the narrow fold of 719 still summed past it — the page
    scrolled sideways by 14 px at a 390 px window (374 px of tracks in a 330 px box). The fold's structure — the engines and
    the marks under the name, the head in two rows — is pinned in test_js_machine_models.py;
  - an offline machine's scout band folds with the head (1100 px and less, issue #282): its title wraps and its text may
    shrink, where at rest the title is one line and only the wide head (1101 px up) cuts it with an ellipsis — a phone has
    no hover to read an ellipsized message, and the one line stood 354 px in a 390 px window, the page 434 px wide.

Run: python3 scripts/test_pages_fit_phone_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402
from gen_header import AppHeader  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class Sheet:
    """One stylesheet by value: its rules at rest, and the rules of each of its @media blocks (or @container) apart from them."""

    #: The sides a rule names when it means the screen's left or right, not the start or the end of the line.
    PHYSICAL = ("left", "right", "margin-left", "margin-right", "padding-left", "padding-right", "border-left", "border-right")

    def __init__(self, text, at="media"):
        rest, blocks = CssRules.split(text, at)
        self.rest = CssRules.rules(rest)
        self.blocks = [(query, CssRules.rules(inner)) for query, inner in blocks]

    @classmethod
    def of(cls, path, at="media"):
        return cls(path.read_text(encoding="utf-8"), at)

    @classmethod
    def inline(cls, page):
        """The page's own <style>, the first one in its head."""
        found = re.search(r"<style>(.*?)</style>", page.read_text(encoding="utf-8"), re.S)
        return cls(found.group(1) if found else "")

    @staticmethod
    def merged(rules, selector):
        found = {}
        for sel, declarations in rules:
            if sel == selector:
                found.update(declarations)
        return found

    def at_rest(self, selector):
        return self.merged(self.rest, selector)

    def under(self, query, selector):
        return self.merged([rule for q, rules in self.blocks if q == query for rule in rules], selector)

    def query_where(self, selector, name, value):
        """The queries of the blocks in which `selector` sets `name` to `value`."""
        return [q for q, rules in self.blocks if self.merged(rules, selector).get(name) == value]

    def selectors(self):
        """Every selector of the sheet, at rest and in its blocks."""
        return [sel for sel, _ in self.rest] + [sel for _, rules in self.blocks for sel, _ in rules]

    def sides(self, query):
        """(selector, property) of every physical side the blocks of this query set."""
        return [(sel, name) for q, rules in self.blocks if q == query for sel, declarations in rules
                for name in declarations if name in self.PHYSICAL]

    @staticmethod
    def width(query):
        """The px of `(max-width: Npx)` or `(min-width: Npx)`; None for any other query."""
        found = re.fullmatch(r"\((?:max|min)-width: (\d+)px\)", query or "")
        return int(found.group(1)) if found else None


class PhoneFit:
    """The claims, read from the stylesheets of this tree."""

    #: The Spanish machine bar with SVG reached 1197 px at a width of 1181, plus 24 px of end padding (#693).
    WIDEST_BAR = 1197 + 24
    PHONE = "(max-width: 720px)"
    #: Where the three columns of the main board have no room beside each other (topology-board.css).
    FOLD = "(max-width: 900px)"
    #: Where a lane of the machine page's rack is too short for one row (ui.css): its words over its bar.
    NARROW_RACK = "rack (max-width: 780px)"
    BOARD = 'html:not([data-board-view="machine"])'

    def __init__(self, root):
        css = root / "static" / "css"
        self.base, self.cards, self.form = Sheet.of(css / "base.css"), Sheet.of(css / "cards.css"), Sheet.of(css / "form.css")
        self.board, self.machine = Sheet.of(css / "topology-board.css"), Sheet.of(css / "machine.css")
        self.machine_models = Sheet.of(css / "machine.css", at="container")
        self.ui = Sheet.of(css / "ui.css", at="container")
        self.pages = {"models.html": Sheet.inline(root / "static" / "models.html")}
        self.system = Sheet.of(css / "system-page.css")
        #: The block in which the bar folds, read from cards.css: the one where it is a row of flex. None for none, or for two.
        folds = self.cards.query_where(".topbar", "display", "flex")
        self.folds = folds
        self.fold = folds[0] if len(folds) == 1 and folds[0].startswith("(max-width") else None

    def bar(self):
        print("полоса:")
        rest = self.base.at_rest(".topbar")
        check(rest.get("display") == "grid" and rest.get("grid-template-columns") == "1fr auto 1fr",
              f"negative: в покое полоса — сетка 1fr auto 1fr, как на компьютере (получено {rest.get('display')!r}, {rest.get('grid-template-columns')!r})")
        check(self.cards.at_rest(".topbar .actions").get("flex-wrap") == "nowrap",
              "negative: в покое действия стоят одной строкой — на компьютере полоса не переносится")
        fold = self.fold
        check(fold is not None and Sheet.width(fold) >= self.WIDEST_BAR,
              f"полоса складывается в одном блоке, шире самой широкой замеренной ({self.WIDEST_BAR} px, испанский, /hf и страница машины; получено {self.folds})")
        folded = self.cards.under(fold, ".topbar")
        check(folded.get("flex-wrap") == "wrap" and folded.get("gap") == "8px 24px",
              f"сложенная полоса — строка, которая переносится (получено {folded})")
        check(self.cards.under(fold, ".topbar .actions").get("margin-inline-start") == "auto",
              "действия прижаты к концу строки логическим полем: справа, а на странице справа налево — слева")
        compact = self.cards.under(fold, '.topbar:not([data-pages="words"]) .actions')
        check(compact.get("flex-wrap") == "wrap" and compact.get("max-width") == "100%",
              "даже выше 720 пикселей действия могут перенестись, не выталкивая язык за край шапки")
        phone = self.cards.under(self.PHONE, ".topbar")
        check(phone.get("position") == "static" and phone.get("padding") == "14px",
              f"на телефоне полоса не липнет: в три-четыре строки она закрыла бы пятую часть экрана (получено {phone})")
        actions = self.cards.under(self.PHONE, ".topbar .actions")
        check(actions.get("flex-wrap") == "wrap" and actions.get("justify-content") == "flex-end",
              f"на телефоне действия переносятся между собой и стоят у конца строк (получено {actions})")
        check(all(self.cards.under(self.PHONE, sel).get("flex-wrap") == "wrap" for sel in (".topbar-brand", ".brand-title"))
              and self.cards.under(self.PHONE, ".topbar .brand-acronym").get("display") == "none",
              "на телефоне бренд переносится, а длинное имя под ним уходит, как в окне машины")
        pages_phone = self.cards.under(self.PHONE, ".topbar-pages")
        check(pages_phone.get("flex-wrap") == "wrap" and pages_phone.get("position") == "relative",
              f"на телефоне ряд страниц переносится и служит якорем спискам машин: десять значков с линиями семей шире окна 390 px "
              f"(issue #277; и без линий были шире — 381.8 px против 376 места, замер на живой доске) (получено {pages_phone})")
        row_line = self.cards.under(self.PHONE, ".topbar .actions > .topbar-pages")
        check(row_line.get("flex-basis") == "100%" and row_line.get("flex-shrink") == "1" and row_line.get("min-width") == "0",
              f"negative: на телефоне ряд страниц занимает свою строку и может сжиматься — иначе правило «действия не сжимаются» "
              f"держит его шире окна, а flex-end действий выталкивает его за левый край (замер: −36 px) (получено {row_line})")
        check(self.cards.under(self.PHONE, ".topbar-machines").get("position") == "static",
              "negative: на телефоне коробка списка не якорь — меню висит от начала ряда, а не от кнопки, справа от которой окна может не быть")
        check(self.cards.under(self.PHONE, ".topbar-machines-menu").get("max-width") == "calc(100vw - 28px)",
              "список машин на телефоне не шире окна без обеих полей полосы (14+14): от начала ряда он тогда всегда в окне")
        check(self.cards.under(self.PHONE, ".topbar-machine").get("overflow-wrap") == "anywhere",
              "negative: имя машины длиннее списка переносится, а не толкает список за окно")
        print("полосу не трогают те, кто грузится после:")
        check(".topbar" not in self.form.selectors(),
              "negative: form.css (после cards.css) не называет полосу — его старое правило ставило сложенную полосу столбцом")
        named = [selector for selector in self.system.selectors() if "topbar" in selector]
        check(self.system.selectors() and named == [] and "<style" not in (ROOT / "static" / "system.html").read_text(encoding="utf-8"),
              f"negative: у /system свой файл стиля, и полосу он не называет (#768; получено {named})")
        for name, page in self.pages.items():
            own = page.at_rest(".topbar")
            check(own.get("z-index") == "30" and "position" not in own and "top" not in own,
                  f"negative: {name} не держит полосу липкой своим стилем: на телефоне она ушла бы вверх со страницей только там (получено {own})")

    def layer(self):
        print("списки полосы поверх страницы:")
        sheets = {"base.css": self.base, "cards.css": self.cards, "topology-board.css": self.board, "machine.css": self.machine, **self.pages}
        places = [(name, declarations["position"]) for name, sheet in sheets.items() for rules in [sheet.rest] + [rules for _, rules in sheet.blocks]
                  for selector, declarations in rules if CssRules.subject(selector) == ".topbar" and "position" in declarations]
        check(places == [("base.css", "sticky"), ("cards.css", "static")],
              f"закрытая полоса на телефоне лежит под страницей: высотой 235 px она спрятала бы верхнюю вкладку страницы машины и заголовки её "
              f"панелей (получено {places})")
        lifted = self.cards.under(self.PHONE, '.topbar:has([aria-expanded="true"])')
        check(lifted.get("position") == "relative",
              f"negative: с открытым списком полоса и на телефоне не `static`: там z-index не работает, и список лёг бы под кнопки страницы — "
              f"нажимался один язык из шести (#772) (получено {lifted})")
        own = CssRules.px(self.base.at_rest(".topbar").get("z-index"))
        under = {"доска": self.board.at_rest(f"{self.BOARD} .topology-lanes > section"), "страница машины": self.machine.at_rest(".machine-map-lanes")}
        layers = {name: CssRules.px(block.get("z-index")) for name, block in under.items()}
        check(own is not None and all(z is not None and own > z for z in layers.values()),
              f"слой полосы выше слоёв, из которых сложены доска и страница машины (полоса {own}, под ней {layers})")
        opened = CssRules.px(self.base.at_rest('.topbar:has([aria-expanded="true"])').get("z-index"))
        tabs = CssRules.px(self.form.at_rest(".edge-drawer").get("z-index"))
        check(opened is not None and tabs is not None and opened > tabs,
              f"пока список открыт, полоса выше и вкладок у края окна: на 1440 px «nvidia-smi» закрывала конец трёх языков (полоса {opened}, вкладки {tabs})")

    #: Which side of its button each menu hangs from, and why (issue #277, the owner's «Вариант 3 — Машины у имени машины»):
    #: the two lists of machines stand at the HEAD of the row since #277, so their menus hang from the button's start, toward
    #: the page's middle — at the head there is room to the right at every width the bar stands one line. On a phone the row
    #: wraps and the lists hang from the ROW's start, capped to the window (the phone block of cards.css, pinned in bar()).
    #: The account and the language stand at the TAIL and hang from their end for the mirror reason (issue #120): hung from
    #: their start there they ran off the window — the machines' lists by 33 and 80 px at 1280, the language's right-to-left
    #: by 45. A menu that joins the bar is a change of this table too: its place in the row decides its side.
    MENU_ANCHOR = {".topbar-machines-menu": "inset-inline-start", ".user-menu": "inset-inline-end", ".lang-menu": "inset-inline-end"}
    #: What a menu's box may NOT say of its sides: the other anchor, and nothing physical that would hang it from anywhere else.
    OTHER = {"inset-inline-start": ("inset-inline-end", "left", "right", "inset", "inset-inline"),
             "inset-inline-end": ("inset-inline-start", "left", "right", "inset", "inset-inline")}

    #: The bar's buttons that open a menu, and the menu each opens — typed out here, so that a menu joining the bar or leaving it is a
    #: change of this test too.
    MENU_BUTTONS = {"headerHardwareBtn": ".topbar-machines-menu", "headerMachinesBtn": ".topbar-machines-menu", "userChipBtn": ".user-menu",
                    "langTrigger": ".lang-menu"}

    @staticmethod
    def bar_menus():
        """{a button's id: the class of what it opens} for each button of the bar with `aria-haspopup` — what it opens is the element after
        it — on the bar of every page of the template (scripts/gen_header.py)."""
        opens = re.compile(r'<button\b[^>]*\bid="([^"]+)"[^>]*\baria-haspopup="[^"]+"[^>]*>.*?</button>\s*<\w+\b[^>]*\bclass="([^"]+)"', re.S)
        return {button: "." + found.split()[0] for name in AppHeader.PAGES for button, found in opens.findall(AppHeader.render(name))}

    def menu_rules(self, menu):
        """(where, selector, its declarations) of every rule about `menu` in the bar's sheets, at rest and in each block: a rule whose
        subject is the menu, under whatever ancestors."""
        found = []
        for name, sheet in (("base.css", self.base), ("cards.css", self.cards), ("form.css", self.form), ("topology-board.css", self.board)):
            for query, rules in [("", sheet.rest)] + list(sheet.blocks):
                for selector, declarations in rules:
                    if re.search(re.escape(menu) + r"(?![\w-])", CssRules.subject(selector)):
                        found.append((f"{name} {query}".strip(), selector, declarations))
        return found

    def menus(self):
        print("меню полосы:")
        found = self.bar_menus()
        check(found == self.MENU_BUTTONS,
              f"меню полосы найдены по шаблону — всё, что открывает кнопка с aria-haspopup: два списка машин, учётки, языка; negative: "
              f"кнопка меню, что не говорит о нём, и меню, которого здесь нет, не прошли бы молча (получено {found})")
        for menu in sorted(set(found.values()) | set(self.MENU_BUTTONS.values())):
            rest = {}
            for sheet in (self.base, self.cards, self.form):
                rest.update(sheet.at_rest(menu))
            anchor = self.MENU_ANCHOR[menu]
            check(rest.get("position") == "absolute" and rest.get(anchor) == "0",
                  f"{menu} висит от {'начала' if anchor == 'inset-inline-start' else 'конца'} своей кнопки, к середине страницы "
                  f"({anchor}: 0; получено {rest.get(anchor)!r})")
            elsewhere = [(where, selector, {k: v for k, v in declarations.items() if k in self.OTHER[anchor] and v != "auto"})
                         for where, selector, declarations in self.menu_rules(menu)]
            elsewhere = [row for row in elsewhere if row[2]]
            check(elsewhere == [],
                  f"negative: {menu} ни в покое, ни на какой ширине не висит от другой стороны кнопки и не говорит left/right: "
                  f"списки машин у головы ряда висят от начала (#277), учётка и язык у хвоста — от конца (#120) (получено {elsewhere})")
        sides =self.cards.sides(self.fold) + self.cards.sides(self.PHONE) + self.board.sides(self.FOLD)
        check(sides == [], f"negative: ни одно правило складывания не говорит left/right (получено {sides})")

    def main_board(self):
        print("главная доска:")
        kept = [(selector, declarations["min-width"]) for rules in [self.board.rest, *(rules for _, rules in self.board.blocks)] for selector, declarations in rules
                if declarations.get("min-width", "0") != "0" and CssRules.subject(selector) in (".topology-board", ".topology-view", ".topbar")]
        check(kept == [], f"negative: ни доска, ни её полоса не держат своей ширины ни в каком окне: при 930 px машины стояли за краем (#787; получено {kept})")
        columns = self.board.at_rest(".topology-board").get("grid-template-columns")
        check(columns == "repeat(3, minmax(0, 1fr))", f"три столбца доски делят поровну то, что есть, и ни один не просит своих точек (получено {columns!r})")
        window = self.board.at_rest(f"{self.BOARD}:has(.topology-view)").get("overflow-y")
        check(window == "hidden", f"negative: в покое доска — окно: страница не листается, колонки листаются сами (получено {window!r})")
        grid = self.board.under("(min-width: 1430px)", f"{self.BOARD} body:has(.topology-view) .topbar")
        check(grid.get("display") == "grid",
              "полоса главной доски — сетка от 1430 px: с однострочным брендом (issue #10) три группы в одну строку помещаются только отсюда")
        board_fold = "(min-width: 721px) and (max-width: 1429px)"
        folded_bar = self.board.under(board_fold, f"{self.BOARD} body:has(.topology-view) .topbar")
        check(folded_bar.get("display") == "flex" and folded_bar.get("flex-wrap") == "wrap" and folded_bar.get("gap") == "8px 24px",
              f"ниже 1430 полоса доски складывается, как у узкой страницы: однострочный бренд не влезает рядом с действиями (получено {folded_bar})")
        check(self.board.under(board_fold, f"{self.BOARD} body:has(.topology-view) .topbar .actions").get("margin-inline-start") == "auto",
              "действия сложенной полосы доски прижаты к концу строки логическим полем")
        folded = self.board.under(self.FOLD, f"{self.BOARD} .topology-view > .topology-board")
        check(folded.get("grid-template-columns") == "minmax(0, 1fr)" and folded.get("grid-template-rows") == "none",
              f"сложенная доска — одна колонка: клиенты, Routing, машины (получено {folded})")
        page = self.board.under(self.FOLD, f"{self.BOARD}:has(.topology-view)").get("overflow-y")
        body = self.board.under(self.FOLD, f"{self.BOARD} body:has(.topology-view)")
        check(page == "visible" and body.get("display") == "block" and body.get("height") == "auto",
              f"сложенная доска — страница: листается вся (получено {page!r}, {body})")
        scroll = self.board.under(self.FOLD, f"{self.BOARD} .topology-board .board-scroll").get("overflow")
        check(scroll == "visible", f"сложенной ни одна колонка не листается сама: два листателя пальцем не различить (получено {scroll!r})")
        drawer = self.board.under(self.FOLD, f"{self.BOARD} .monitor-drawer").get("display")
        check(drawer == "none", f"у сложенной доски выдвижной монитор уходит: у края экрана он лёг поверх кнопок полосы (получено {drawer!r})")

    def one_phone(self):
        print("одна ширина телефона:")
        bar = self.cards.query_where(".topbar .actions", "flex-wrap", "wrap")
        board = self.board.query_where(f"{self.BOARD} .topology-view > .topology-board", "grid-template-columns", "minmax(0, 1fr)")
        grid = self.board.query_where(f"{self.BOARD} body:has(.topology-view) .topbar", "display", "grid")
        phone = Sheet.width(bar[0]) if len(bar) == 1 and bar[0].startswith("(max-width") else None
        check(phone is not None and board == [self.FOLD] and Sheet.width(self.FOLD) > phone,
              f"доска складывается в одном месте и раньше, чем начинается телефон: на телефоне она всегда сложена (получено {bar}, {board})")
        check(phone is not None and len(grid) == 1 and grid[0] == "(min-width: 1430px)"
              and self.board.query_where(f"{self.BOARD} body:has(.topology-view) .topbar", "display", "flex") == [f"(min-width: {phone + 1}px) and (max-width: 1429px)"],
              f"полоса доски: сетка от 1430 px, складывание от телефона+1 до 1429 — ниже однострочный бренд не влезает (получено {grid})")
        check(phone is not None and self.fold is not None and Sheet.width(self.fold) > phone, "полоса складывается раньше, чем начинается телефон")

    def machine_page(self):
        print("страница машины:")
        head = ".machine-page .ui-win-head"
        check(self.machine.under("(min-width: 1101px)", head).get("padding-right") == "250px",
              "250 px шапки под инструменты доски — там, где у страницы две панели (от 1101 px)")
        rest = self.machine.at_rest(head)
        check(rest.get("padding") == "8px 24px" and "padding-right" not in rest and "padding-inline-end" not in rest,
              f"negative: в покое шапка не держит 250 px: страница телефона стала бы на 250 px шире (получено {rest})")
        narrow = self.ui.under(self.NARROW_RACK, ".ui-lane--rack")
        free = self.ui.under(self.NARROW_RACK, ".ui-lane--rack > .ui-lane-free")
        check(narrow.get("grid-template-columns") == "minmax(0, 1fr) auto" and narrow.get("column-gap") == "var(--ui-s2)"
              and free.get("padding-right") == "0",
              f"на узкой стойке слова устройства не упираются в его свободное место: колонка свободного — по цифре, между колонками "
              f"зазор («45 °C31.8 free» на телефоне; получено {narrow}, {free})")
        lane, heads = self.ui.at_rest(".ui-lane--rack"), self.ui.at_rest(".ui-lane-heads")
        check(lane.get("gap") == "0" and "column-gap" not in lane and not {"gap", "column-gap"} & set(heads),
              f"negative: в покое у дорожек нет зазора: их колонки стоят под колонками заголовков, у которых его тоже нет (получено {lane.get('gap')!r})")
        self.models_list()

    #: The row's box in a 320 px window: 260 px. Measured on the live page at 390: the row 330 — the page's fields take 28
    #: (14+14) and the list's own 32 (16+16, .machine-models). The row's fixed cost: its padding 8 (0 var(--ui-s1), 4+4)
    #: and one 8 px gap (--ui-s2) between each pair of tracks.
    SMALLEST_ROW = 260

    def models_list(self):
        print("список моделей на телефоне:")
        phone = self.machine_models.under("models (max-width: 479px)", ".machine-models-heads")
        tracks = phone.get("--machine-models-cols", "")
        fixed = [int(v) for v in re.findall(r"(\d+)px", tracks)]
        room = self.SMALLEST_ROW - sum(fixed) - 8 * len(fixed) - 8 if fixed else 0
        check(tracks == "minmax(0, 1fr) 64px 68px" and room >= 100,
              f"телефонное сложение списка (issue #280): имя, окно и размер — движки и оценки под именем; постоянные дорожки "
              f"оставляют имени {room} px в окне 320 px (не меньше 100), страница не листается вбок "
              f"(листалась: 374 px дорожек в коробке 330, страница 404 px при окне 390; получено {tracks!r})")
        narrow = self.machine_models.under("models (max-width: 719px)", ".machine-models-heads")
        narrow_fixed = [int(v) for v in re.findall(r"(\d+)px", narrow.get("--machine-models-cols", ""))]
        narrow_room = self.SMALLEST_ROW - sum(narrow_fixed) - 8 * len(narrow_fixed) - 8 if narrow_fixed else 0
        check(narrow_room < 100,
              f"negative: узкое сложение 719 px телефону не годится — его дорожки оставляют имени {narrow_room} px в окне 320 "
              f"(получено {narrow.get('--machine-models-cols')!r}): потому у списка есть и телефонный блок 479")
        self.offline_band()

    #: The head's fold of the passport and the scout's band: one width, 1100 px — the same block folds the head-key onto its
    #: own line and lets the band's title wrap (issue #282).
    HEAD_FOLD = "(max-width: 1100px)"

    def offline_band(self):
        print("баннер скаута на телефоне:")
        title = self.machine.under(self.HEAD_FOLD, ".machine-tools .ui-band-title")
        text = self.machine.under(self.HEAD_FOLD, ".machine-tools .ui-band-text")
        band = self.machine.under(self.HEAD_FOLD, ".machine-tools .ui-band")
        check(title.get("white-space") == "normal" and text.get("flex") == "0 1 auto"
              and text.get("min-width") == "0" and band.get("min-width") == "0",
              f"на телефоне баннер скаута уступает вместе с шапкой (issue #282): заголовок переносится, текст баннера может "
              f"сжиматься — страница офлайн-машины не листается вбок (листалась: 434 px при окне 390, заголовок 354 px одной "
              f"строкой; получено {title}, {text}, {band})")
        rest = self.machine.at_rest(".machine-tools .ui-band-title")
        wide = self.machine.under("(min-width: 1101px)", ".machine-tools .ui-band-title")
        check(rest.get("white-space") == "nowrap" and wide.get("text-overflow") == "ellipsis" and wide.get("overflow") == "hidden",
              f"negative: в покое заголовок баннера — одна строка, а режет его многоточием только широкая шапка (от 1101 px): "
              f"телефонное перенесение не трогает десктоп (получено {rest}, {wide})")

    def run(self):
        for claim in (self.bar, self.layer, self.menus, self.main_board, self.one_phone, self.machine_page):
            claim()


def main():
    PhoneFit(ROOT).run()
    if _fail:
        print(f"\npages fit a phone FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  -", msg)
        return 1
    print("\npages fit a phone OK: полоса складывается, доска на телефоне — одна колонка, всё логическими сторонами")
    return 0


if __name__ == "__main__":
    sys.exit(main())
