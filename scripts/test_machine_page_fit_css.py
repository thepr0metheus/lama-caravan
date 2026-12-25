#!/usr/bin/env python3
"""Value snapshot: a machine's page fits the window — the rack and launch builder fit the window (issues #1, #26, #491).

The owner, 2026-11-12 (issue #1, a screenshot of a machine's page at 2000×1125 — a 1600×900 window at 125%): the page scrolled as
one, the GPU/RAM map cut off the top and the launch panel with it, and reaching the model list scrolled the head away. The
page was already locked to the window on a wide screen, but the fixed stack inside it stood taller than a laptop window:
the head, the rack, the launch strip, the workspace's 250px — kept even with nothing picked, one hint line in 250px of
nothing — and the panes' 420px floor. The body pane (`ui-win-body`) scrolled as one and carried the rack off the screen.
The claims below hold the rack and builder's layout and the lock they stand in:

  the wide window (static/css/machine.css, static/css/topology-board.css, `@media (min-width: 1101px)`)
  - the document does not scroll (`overflow: hidden`), the body is a column of the window's height (`100dvh`);
  - every box between the body and the page gives its room down the chain (`flex: 1 1 auto`, `min-height: 0`): the view,
    the board, the server column, the lanes, the machines' lane and its body, the stack, the cards' grid — a link that
    cannot shrink breaks the lock as quietly as no lock at all;
  - the page's body is a column of flex that takes what the head leaves; it may scroll (`overflow-y: auto`) — that is the
    documented fallback for a window too low to hold the stack, not the everyday way;
  - the map and builder share one column (#671), which does not shrink (`flex: none`);
    a window too low for the lanes keeps the lanes' own height and the body scrolls as one;
  - the left is two rows (issue #55, then issue #104): the map `auto`, the launch block `1fr` — the room the window leaves, since the owner
    looked at a live machine on 2026-12-05 and said «верхние блоки до низа то надо было продолжить»: with the model list moved to its edge
    panel (#491) the window's room stood empty under the blocks. The block reaches the bottom. The third row of issue #55, the window of a cell under the
    block, is gone with the window (issue #104): a saved assembly is drawn in the block itself;
  - the outer grid gives one full-width column to the top (#491) and the room the body leaves: `flex: 1 1 auto` and `grid-template-rows: 1fr`,
    with no `min-height: 0` — the grid's automatic minimum is what makes a window lower than the stack scroll instead of cut.
    The list lives in a drawer and reserves no space on wide or narrow screens;

  the launch block (static/css/launch-path.css, static/js/machine-build.js; issue #104, the owner's form 2 «Путь сбоку»)
  - the block's height is `--stage-height` as a floor and the window's room above it (`grid-template-rows: minmax(var(--stage-height), 1fr)`):
    the same floor in every state (issue #27, the owner: «это расстояние… должно быть постоянное по высоте…»), so no state of the block answers
    with a height of its own and choosing a model moves nothing under it; the stage and the path carry `contain: size`, so neither one's text
    sizes the block — what does not fit scrolls inside; nothing raises the floor: the ⤢ that raised it to 600 px (`.is-wide`) is gone
    (issue #497, the owner, 2026-12-05) — since #492 the block stands at the window's bottom and the press changed nothing there, while
    in a low window it pushed the block past the window's bottom and the page scrolled as one;
  - with nothing picked the how-to stands in the same stage (machine-build.js draws the stage in every state, the how-to
    as the node of no model), not in a room of its own that could have a height of its own;
  - no window stands under the block (issue #104, stage 2): a saved assembly's panels are drawn in the block's own stage, and
    no rule of the old room (`.launch-workspace`) is left in machine.css or launch-settings.css to give a height back to
    something the page no longer writes.

  the settings of an assembly (static/css/launch-path.css, static/css/settings-step.css; issues #652 and #752, `SettingsBar`)
  - their table alone scrolls: the row of facts stands over it, the launch command under it, and under both, outside what scrolls, the bar of
    what is not applied: «Discard», «Apply» and the command are on the screen wherever the table stands; the bar with nothing to say takes no room;
  - in a room of two rows — a low window, a phone — the step scrolls whole over the bar, by itself, and its command with it;
  - in a window lower than the stack, where the page's body scrolls with the block, the bar is held at the lower edge of what is seen
    (`position: sticky`), over the table and whatever the table raises; what scrolls there keeps the bar's room when it brings a field into
    sight, so Tab leaves none under it — and that room is no less than the bar can be, by the sizes the rules themselves give it;
  - the bar's words are two lines at most, three where the bar is narrow, and scroll inside them, so long names push no button away.

  what opens at the window's edge (static/css/machine.css; issue #772, `EdgePanels`)
  - the list of assemblies, the disk and the words of a refused drop stand inside the window whatever room its scrollbar takes: none of them is
    measured by `100vw`, which is the window with its scrollbar, and the drawer they hang in is as wide as the window without it;
  - a tab of that drawer is as wide as its label: one as wide as the drawer would take the presses meant for the page.

Each claim has a positive and a negative pin. A browser is not in CI, so the stylesheets are read from their text
(scripts/_css_rules.py); the fit itself was measured in headless Chrome at 1600×900, 2000×1125, 1280×800 and 1600×768,
with nothing picked and with a model picked (changelog.d/2026-11-12-machine-inner-scroll.md), and again on 2026-12-05 at
1440×900, 1440×1200 and 1440×600 (viewports 813, 1113 and 513 px) with nothing picked, with a model picked and with a saved
assembly open: the top block's bottom is the window's bottom (a dead field of 355 px at 1440×900 became 0), and the low window
keeps the stack's own height and scrolls, as before the change. On 2026-12-22 (issue #652) at 1680×1000, 1432×900, 1440×300 and
393×852 with a saved assembly's settings open and a value changed: the bar's bottom is the bottom of what is seen of the block
(999 of 1000 px at 1680×1000; before, the bar began at 1108). scripts/test_js_settings_bar_chrome.py measures those four again where
Chrome stands.

Run: python3 scripts/test_machine_page_fit_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(css, selector):
    """Every declaration of every rule whose selector is exactly this one, the later one over the earlier."""
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class MachinePageFit:
    WIDE = "(min-width: 1101px)"
    G = 'html[data-board-view="machine"]'
    #: Every box between the body and the page that must give its room down, or the lock is broken at that link.
    CHAIN = (
        'html[data-board-view="machine"] body:has(.machine-page) > .topology-view',
        'html[data-board-view="machine"] .topology-view > .topology-board',
        'html[data-board-view="machine"] .topology-server-column',
        'html[data-board-view="machine"] .topology-lanes',
        'html[data-board-view="machine"] .lane-servers',
        'html[data-board-view="machine"] .lane-servers > .board-col-body',
        'html[data-board-view="machine"] #topologyLlamaServers',
        'html[data-board-view="machine"] .lane-servers .machine-cards',
    )

    @classmethod
    def wide(cls, css):
        """The rules of the wide block alone, merged over the files that share it; the rest of the sheet kept apart."""
        rest, blocks = CssRules.split(css)
        return rest, "\n".join(text for query, text in blocks if query == cls.WIDE)

    @classmethod
    def problems(cls, machine_css, board_css, settings_css, path_css, build_js):
        machine_rest, machine_wide = cls.wide(machine_css)
        _, board_wide = cls.wide(board_css)
        wide = machine_wide + "\n" + board_wide
        g = cls.G
        doc = declared(wide, f"{g}:has(.machine-page)")
        body = declared(wide, f"{g} body:has(.machine-page)")
        page = declared(wide, ".machine-page.node-card")
        win = declared(wide, ".machine-page > .ui-win--page")
        win_body = declared(wide, ".machine-page > .ui-win--page > .ui-win-body")
        top = declared(wide, ".machine-top")
        grid = declared(machine_rest + "\n" + wide, ".machine-grid")
        path_rest, _ = cls.wide(path_css)
        block = declared(path_rest, ".machine-build.is-path")
        bad = []
        # the window is locked, the body is its height
        if doc.get("overflow") != "hidden":
            bad.append("the page scrolls as a whole again: the document has no overflow: hidden in the wide block")
        if body.get("height") != "100dvh" or body.get("display") != "flex" or body.get("flex-direction") != "column":
            bad.append("the body is not a column of the window's height: height: 100dvh, display: flex, flex-direction: column")
        # every link of the chain gives its room down
        for sel in cls.CHAIN:
            link = declared(wide, sel)
            if link.get("flex") != "1 1 auto" or link.get("min-height") != "0":
                bad.append(f"the chain is broken at `{sel}`: it does not give its room down (flex: 1 1 auto, min-height: 0), and the lock fails at that link")
        if page.get("display") != "flex" or page.get("height") != "100%" or page.get("min-height") != "0":
            bad.append("the page is not a column of the stack's height: .machine-page.node-card needs display: flex, height: 100%, min-height: 0")
        if win.get("flex") != "1 1 auto" or win.get("min-height") != "0":
            bad.append("the page's window does not take what the cards' grid leaves: .ui-win--page needs flex: 1 1 auto and min-height: 0")
        # the body pane: a column that takes what the head leaves; its scroll is the low-window fallback
        if win_body.get("display") != "flex" or win_body.get("flex-direction") != "column" or win_body.get("flex") != "1 1 auto" or win_body.get("min-height") != "0":
            bad.append("the body is not a column of flex that takes what the head leaves: .ui-win-body needs display: flex, flex-direction: column, flex: 1 1 auto, min-height: 0")
        if win_body.get("overflow-y") != "auto":
            bad.append("a window too low for the stack cuts its content instead of scrolling: .ui-win-body has no overflow-y: auto (the documented fallback)")
        if top.get("flex") != "none":
            bad.append("the top block can shrink away when the window is low: .machine-top needs flex: none — it is what must stay in sight")
        if top.get("grid-template-columns") != "minmax(0, 1fr)":
            bad.append("the top block changed its column widths: the map and builder need the full width (#671)")
        if top.get("grid-template-rows") != "auto 1fr":
            bad.append("the top block's second row is not what the window leaves: .machine-top needs grid-template-rows: auto 1fr — the map keeps its "
                       "height, the launch block reaches the window's bottom (#491)")
        rack = declared(machine_rest, ".machine-rack-list")
        if rack.get("contain") != "size" or rack.get("flex") != "1 1 auto" or any(
                sel == ".machine-rack-list" and any(key in rule for key in ("height", "grid-column", "grid-row"))
                for sel, rule in CssRules.rules(machine_css)):
            bad.append("the list must fill its drawer without a fixed height or a grid track (#671)")
        builder = declared(wide, ".machine-build")
        if builder.get("grid-column") != "1" or builder.get("grid-row") != "2":
            bad.append("the builder left the first column under the map: it needs grid-column: 1 and grid-row: 2 (#491)")
        if grid.get("display") != "grid" or grid.get("grid-template-columns") != "minmax(0, 1fr)":
            bad.append("the page grid needs a single full-width column for the rack (#491)")
        if grid.get("flex") != "1 1 auto" or grid.get("grid-template-rows") != "1fr":
            bad.append("the page grid does not give the body's room down to the top block: .machine-grid needs flex: 1 1 auto and grid-template-rows: 1fr "
                       "in the wide block — without them the blocks end where their content ends and the window's room stands empty under them (#491)")
        if grid.get("min-height") == "0":
            bad.append("the page grid can shrink below the stack's own height: .machine-grid must keep its automatic minimum (no min-height: 0) — "
                       "a window lower than the stack scrolls as the body's documented fallback instead of cutting the block")
        # the launch block: a floor in every state, the window's room above it, the how-to in the same stage
        stage_height = CssRules.px(block.get("--stage-height", ""))
        if stage_height is None or stage_height <= 0 or block.get("grid-template-rows") != "minmax(var(--stage-height), 1fr)":
            bad.append("the block's height follows its content: .machine-build.is-path needs --stage-height in px and grid-template-rows: "
                       "minmax(var(--stage-height), 1fr) — the height is a floor a state never changes, and above it the block stands at the "
                       "window's bottom (issue #27, issue #104; the owner, 2026-12-05)")
        for sel in (".launch-stage", ".launch-path"):
            if "size" not in declared(path_rest, sel).get("contain", ""):
                bad.append(f"`{sel}` sizes the block with its own text: it needs contain: size — the block's height is its floor and the window's "
                           "room, never what a state happens to hold (issue #27); what does not fit scrolls inside")
        for sel, decl in CssRules.rules(path_css):
            if "data-t-state" in sel and any(key in decl for key in ("--stage-height", "height", "grid-template-rows")):
                bad.append(f"a state of the block has a height of its own (`{sel}`): choosing a model, locking or placing moves the list below (issue #27)")
            if re.search(r"\.is-wide(?![\w-])", sel):
                bad.append(f"a press raises the block's floor again (`{sel}`): the ⤢ and its 600 px are gone (issue #497) — the block reaches the "
                           "window's bottom by itself (#492), and a higher floor only pushes it past a low window's bottom")
        if re.search(r"is-wide|data-build-wide|\bwiden\(", build_js):
            bad.append("machine-build.js draws or answers ⤢ again (`is-wide`, `data-build-wide`, `widen()`): the press is gone (issue #497)")
        if 'shown: line ? this.step : "howto"' not in build_js:
            bad.append('the stage is not drawn in every state: machine-build.js must draw the how-to as the stage of no model (shown: line ? this.step : "howto"), not a room of its own')
        # no window under the block (issue #104, stage 2): a saved assembly is drawn in the block itself, and no rule of the old room is left
        if any(re.search(r"(^|[\s>,])\.launch-workspace(?![\w-])", sel) for sel, _ in CssRules.rules(machine_css + "\n" + settings_css)):
            bad.append("a rule of the window under the launch block is left (.launch-workspace): a saved assembly is drawn in the block (issue #104)")
        return bad


class SettingsBar:
    """What stays on the screen of an assembly's settings wherever their table is scrolled (issues #652, #752): the bar of what is not applied, and
    the launch command over it."""

    STAGE = ".launch-stage:has(.settings-room)"
    ROOM = ".settings-room"
    CARD = ".setting-card"
    PARTS = ".setting-card > *"
    LIST = ".setting-card > .setting-list"
    BAR = ".launch-stage > .cw-foot"
    #: The room where a table of two rows between its parts is no table: the step scrolls whole there. Which one is such is measured (settings-fit.js).
    LOW = f"{ROOM}.is-whole"
    #: What scrolls around the block, and in which windows: the page's body in a wide window, the document in a narrower one.
    HOLDERS = ((None, ".machine-page > .ui-win--page > .ui-win-body:has([data-setting-foot] > *)", False),
               ("(max-width: 1100px)", "html:has([data-setting-foot] > *)", True))
    #: The sizes of the bar that are tokens of the page (static/css/ui.css).
    TOKENS = {"var(--ui-s2)": "8px", "var(--ui-s4)": "16px"}

    @classmethod
    def parted(cls, step_css):
        """The step's rules at rest, without a block of any width; the bar's own narrow block (`@container settings-bar`); and what the step asks of its own
        room (`@container settings-step`): the conditions alone."""
        text = step_css
        for token, size in cls.TOKENS.items():
            text = text.replace(token, size)
        rest, blocks = CssRules.split(CssRules.split(text)[0], "container")
        return rest, "\n".join(body for query, body in blocks if query.startswith("settings-bar ")), [query for query, _body in blocks if query.startswith("settings-step ")]

    @classmethod
    def height(cls, step_css, folded):
        """How tall the bar can be by its own rules, in px: its words at their most, its paddings and its lines; `folded`: a narrow bar, as on
        a phone — its own most for the words, its buttons in a row of their own under them. None where a size cannot be read."""
        rest, narrow, _asked = cls.parted(step_css)
        foot, dirty, words, button = (declared(rest, sel) for sel in (".cw-foot", ".cw-dirty", ".cw-dirty-text", ".cw-dirty > .cw-btn"))
        if folded:
            words = {**words, **declared(narrow, ".cw-dirty-text")}
        sides = CssRules.sides(foot.get("padding"))
        line = CssRules.px((foot.get("border") or "").split(" ")[0])
        most, gap, press = CssRules.px(words.get("max-height")), CssRules.px(dirty.get("gap")), CssRules.px(button.get("height"))
        if None in (sides, line, most, gap, press):
            return None
        return sides[0] + sides[2] + 2 * line + (most + gap + press if folded else max(most, press))

    @classmethod
    def problems(cls, path_css, step_css):
        path, blocks = CssRules.split(path_css)
        rest, _narrow, asked = cls.parted(step_css)
        stage, room, card, parts, table = (declared(rest, sel) for sel in (cls.STAGE, cls.ROOM, cls.CARD, cls.PARTS, cls.LIST))
        bar, empty, words = declared(path, cls.BAR), declared(rest, ".cw-foot:empty"), declared(rest, ".cw-dirty-text")
        bad = []
        if stage.get("overflow") != "visible" or stage.get("padding") != "0" or stage.get("gap") != "0":
            bad.append(f"the stage scrolls the settings and their bar as one: `{cls.STAGE}` needs overflow: visible, padding: 0, gap: 0")
        if stage.get("container") != "settings-step / size":
            bad.append(f"the step cannot tell its own room from the window's: `{cls.STAGE}` needs container: settings-step / size")
        for name, said in ((cls.ROOM, room), (cls.CARD, card)):
            if (said.get("display"), said.get("flex-direction"), said.get("flex"), said.get("min-height")) != ("flex", "column", "0 1 auto", "0"):
                bad.append(f"the table is not given what its neighbours leave: `{name}` needs display: flex, flex-direction: column, flex: 0 1 auto, min-height: 0")
        if parts.get("flex") != "none":
            bad.append(f"the command gives up its height to the table: `{cls.PARTS}` needs flex: none")
        if table.get("flex") != "0 1 auto" or table.get("min-height") != "0" or table.get("overflow") != "auto":
            bad.append(f"the table does not scroll by itself over the command and the bar: `{cls.LIST}` needs flex: 0 1 auto, min-height: 0, overflow: auto")
        low = [declared(rest, name) for name in (cls.LOW, f"{cls.LOW} > {cls.CARD}", f"{cls.LOW} > {cls.LIST}")]
        if low[0].get("overflow") != "auto" or low[1].get("display") != "block" or low[2].get("overflow") != "visible":
            bad.append(f"a low room or a phone's does not scroll whole over the bar: `{cls.LOW}` needs overflow: auto, its `{cls.CARD}` display: block, its `{cls.LIST}` overflow: visible")
        # The page weighs its block by its floor (`--stage-height`, 274 px) before it gives the block its height. A rule for a low block would hold for that moment of
        # every layout of a high one: its boxes were made anew each time, and a slider lost the hand that drew it after one step.
        if any("height" in query for query in asked):
            bad.append(f"the step asks for the height of its block, which the page first weighs by its floor: {[query for query in asked if 'height' in query]} — measure it (settings-fit.js)")
        if bar.get("position") != "sticky" or bar.get("bottom") != "0":
            bad.append(f"a window lower than the stack scrolls the bar out of sight: `{cls.BAR}` needs position: sticky, bottom: 0")
        if not (CssRules.px(bar.get("z-index")) or 0) > 0 or room.get("isolation") != "isolate":
            bad.append(f"what the table raises lies over the bar: `{cls.BAR}` needs a z-index and `{cls.ROOM}` isolation: isolate")
        if any(empty.get(name) != "0" for name in ("height", "margin", "padding", "border")):
            bad.append("nothing changed, and the bar's room is kept: `.cw-foot:empty` needs height, margin, padding and border: 0")
        if empty.get("display") == "none":
            bad.append("the bar's place cannot keep the keyboard of a button that is gone (#750): `.cw-foot:empty` may not be display: none")
        if words.get("overflow-y") != "auto" or CssRules.px(words.get("max-height")) is None:
            bad.append("long names push the buttons away or are cut: `.cw-dirty-text` needs a max-height in px and overflow-y: auto")
        for query, holder, folded in cls.HOLDERS:
            text = path if query is None else "\n".join(body for said, body in blocks if said == query)
            kept, needed = CssRules.px(declared(text, holder).get("scroll-padding-block-end")), cls.height(step_css, folded)
            if kept is None or needed is None or kept < needed:
                bad.append(f"a field reached by Tab can stand under the bar: `{holder}` keeps {kept} px of room, the bar can be {needed} px tall")
        return bad


class EdgePanels:
    """What opens at the window's edge on a machine's page stands inside the window (issue #772).

    `100vw` is the window with its scrollbar. Where the scrollbar takes place, as on Linux or on a Mac told to show it always, a list 42 px narrower than
    that stood 2 px past the left edge of a window 390 px wide, and the words of a refused drop had their frame cut there."""

    DRAWER = ".machine-drawer"
    PANELS = (".machine-drawer .machine-builds", ".machine-drawer .edge-panel:has(.disk-shelf)")
    WINDOW = re.compile(r"\b100[dls]?vw\b")

    @classmethod
    def problems(cls, css):
        rest = CssRules.split(css)[0]
        drawer = declared(rest, cls.DRAWER)
        bad = [f"`{sel}` is measured by the window with its scrollbar ({name}: {value}): where the scrollbar takes place, it stands past the edge — count from `100%`"
               for sel, decl in CssRules.rules(css) for name, value in decl.items() if cls.WINDOW.search(value)]
        if drawer.get("left") != "0":
            bad.append(f"the drawer is as wide as its tabs, and a panel has nothing to measure its room by: `{cls.DRAWER}` needs left: 0")
        if drawer.get("justify-items") != "end":
            bad.append(f"a tab is as wide as the window and takes the presses meant for the page: `{cls.DRAWER}` needs justify-items: end")
        for sel in cls.PANELS:
            if "100%" not in declared(rest, sel).get("width", ""):
                bad.append(f"`{sel}` does not know how much room the window has: its width needs a share of the drawer's (`100%`)")
        return bad


class PowerList:
    """What scrolls in the Power step of a saved assembly (issue #676): the list under its facts alone, so the facts stay in sight over the conversation and the log."""

    STAGE = ".launch-stage:has(> .launch-stage-list)"
    LIST = ".launch-stage > .launch-stage-list"
    PARTS = ".launch-stage-list > *"

    @classmethod
    def problems(cls, path_css):
        path = CssRules.split(path_css)[0]
        stage, room, parts = (declared(path, sel) for sel in (cls.STAGE, cls.LIST, cls.PARTS))
        bad = []
        if stage.get("overflow") != "visible" or stage.get("padding") != "0" or stage.get("gap") != "0":
            bad.append(f"the stage scrolls the facts away with the list: `{cls.STAGE}` needs overflow: visible, padding: 0, gap: 0")
        if room.get("flex") != "1 1 0" or room.get("min-height") != "0" or room.get("overflow") != "auto":
            bad.append(f"the list does not scroll by itself under the facts: `{cls.LIST}` needs flex: 1 1 0, min-height: 0, overflow: auto")
        if (room.get("display"), room.get("flex-direction"), parts.get("flex")) != ("flex", "column", "none"):
            bad.append(f"the parts of the list are squeezed or stand beside one another: `{cls.LIST}` needs display: flex, flex-direction: column, `{cls.PARTS}` flex: none")
        if room.get("isolation") != "isolate":
            bad.append(f"what the list raises — its tabs, a message that waits — lies over the menus of the page: `{cls.LIST}` needs isolation: isolate")
        return bad


GOOD_LIST = """.launch-stage:has(> .launch-stage-list) { gap: 0; padding: 0; overflow: visible; }
.launch-stage > .launch-stage-list { flex: 1 1 0; display: flex; flex-direction: column; min-height: 0; overflow: auto; isolation: isolate; }
.launch-stage-list > * { flex: none; }"""

GOOD_EDGE = """html[data-board-view="machine"] { scrollbar-width: thin; --machine-builds-width: 465px; }
.machine-drawer { top: 104px; left: 0; justify-items: end; }
.machine-drawer .edge-panel:has(.disk-shelf) { width: min(760px, calc(100% - 34px - 9px)); }
.machine-drawer .machine-builds { width: min(var(--machine-builds-width), calc(100% - 34px - 9px)); }
.on-demand-drop-notice { position: fixed; right: 480px; width: min(400px, calc(100% - 496px)); }
@media (max-width: 800px) { .on-demand-drop-notice { right: 42px; width: calc(100% - 52px); } }"""

GOOD_BAR = """.launch-stage > .cw-foot { position: sticky; bottom: 0; z-index: 1; }
.machine-page > .ui-win--page > .ui-win-body:has([data-setting-foot] > *) { scroll-padding-block-end: 60px; }
@media (max-width: 1100px) { html:has([data-setting-foot] > *) { scroll-padding-block-end: 122px; } }"""

GOOD_STEP = """.launch-stage:has(.settings-room) { container: settings-step / size; gap: 0; padding: 0; overflow: visible; }
.settings-room { display: flex; flex-direction: column; flex: 0 1 auto; min-height: 0; isolation: isolate; }
.setting-card { display: flex; flex-direction: column; flex: 0 1 auto; min-height: 0; overflow: hidden; }
.setting-card > * { flex: none; }
.setting-card > .setting-list { flex: 0 1 auto; min-height: 0; overflow: auto; }
.cw-foot { padding: 7px 12px 7px var(--ui-s4); border: 1px solid var(--ui-line); }
.cw-foot:empty { height: 0; margin: 0; padding: 0; border: 0; }
.cw-dirty { display: flex; gap: var(--ui-s2); flex-wrap: wrap; }
.cw-dirty-text { max-height: 36.25px; overflow-y: auto; }
.cw-dirty > .cw-btn { height: 28px; }
@container settings-bar (max-width: 520px) { .cw-dirty-text { max-height: 54.375px; } }
@container settings-step (max-width: 1300px) { .setting-act > span { display: none; } }
.settings-room.is-whole { display: block; overflow: auto; }
.settings-room.is-whole > .setting-card { display: block; overflow: clip; }
.settings-room.is-whole > .setting-card > .setting-list { overflow: visible; }"""

GOOD_MACHINE = """.machine-grid { display: grid; grid-template-columns: minmax(0, 1fr); }
.machine-rack-list { contain: size; flex: 1 1 auto; }
@media (min-width: 1101px) {
  html[data-board-view="machine"]:has(.machine-page) { overflow: hidden; }
  html[data-board-view="machine"] body:has(.machine-page) { height: 100dvh; display: flex; flex-direction: column; }
  html[data-board-view="machine"] body:has(.machine-page) > .topology-view { flex: 1 1 auto; min-height: 0; width: 100%; display: flex; flex-direction: column; }
  html[data-board-view="machine"] .topology-view > .topology-board,
  html[data-board-view="machine"] .topology-server-column,
  html[data-board-view="machine"] .topology-lanes { flex: 1 1 auto; min-height: 0; height: 100%; grid-template-rows: minmax(0, 1fr); }
  html[data-board-view="machine"] .lane-servers,
  html[data-board-view="machine"] .lane-servers > .board-col-body { position: relative; display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; height: 100%; }
  html[data-board-view="machine"] #topologyLlamaServers { flex: 1 1 auto; min-height: 0; height: 100%; }
  .machine-page.node-card { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .machine-page > .ui-win--page { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; }
  .machine-page > .ui-win--page > .ui-win-body { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow-y: auto; }
  .machine-grid { flex: 1 1 auto; grid-template-rows: 1fr; }
  .machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: none; border-bottom: 1px solid var(--ui-line); }
  .machine-build { grid-column: 1; grid-row: 2; }
}"""

GOOD_BOARD = """@media (min-width: 1101px) {
  html[data-board-view="machine"] .lane-servers .machine-cards { flex: 1 1 auto; min-height: 0; height: 100%; }
}"""

#: launch-settings.css as it is: the how-to's boxes share the old room's prefix, and are no room of it.
GOOD_SETTINGS = """.launch-workspace-how { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); height: 100%; }"""

GOOD_PATH = """.machine-build.is-path { --stage-height: 440px; display: grid; grid-template-columns: 272px minmax(0, 1fr); grid-template-rows: minmax(var(--stage-height), 1fr); }
.launch-path { overflow: hidden; contain: size; }
.launch-stage { min-height: 0; overflow: auto; contain: size; }"""

GOOD_JS = 'return { builder: this, line, key: MachineBuild.KEY, open: !!line, shown: line ? this.step : "howto" };'


def test_fit():
    print("a machine's page fit — on samples of its own:")
    check(MachinePageFit.problems(GOOD_MACHINE, GOOD_BOARD, GOOD_SETTINGS, GOOD_PATH, GOOD_JS) == [],
          "the window locked, the rack in the full page column, the launch block one height in every state — no remarks")

    def named(old, new, *parts, machine=GOOD_MACHINE, board=GOOD_BOARD, settings=GOOD_SETTINGS, path=GOOD_PATH, js=GOOD_JS):
        got = MachinePageFit.problems(machine.replace(old, new), board.replace(old, new), settings.replace(old, new), path.replace(old, new), js.replace(old, new))
        return len(got) >= 1 and all(any(part in line for line in got) for part in parts)

    check(named("{ overflow: hidden; }", "{ overflow: auto; }", "scrolls as a whole again"),
          "negative: the document scrolls again — named")
    check(named("height: 100dvh;", "height: auto;", "not a column of the window's height"),
          "negative: the body is not the window's height — named")
    check(named("html[data-board-view=\"machine\"] #topologyLlamaServers { flex: 1 1 auto; min-height: 0;", "html[data-board-view=\"machine\"] #topologyLlamaServers { flex: 1 1 auto;", "the chain is broken at", "#topologyLlamaServers"),
          "negative: a link of the chain cannot shrink (the stack) — the lock fails at that link — named")
    check(named("html[data-board-view=\"machine\"] .lane-servers .machine-cards { flex: 1 1 auto; min-height: 0;", "html[data-board-view=\"machine\"] .lane-servers .machine-cards { flex: 1 1 auto;", "the chain is broken at", ".machine-cards"),
          "negative: the cards' grid keeps its content's height (topology-board.css's link) — named")
    check(named(".machine-page > .ui-win--page > .ui-win-body { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow-y: auto; }",
                ".machine-page > .ui-win--page > .ui-win-body { flex: 1 1 auto; min-height: 0; display: flex; flex-direction: column; overflow-y: hidden; }", "cuts its content"),
          "negative: a too-low window cuts the stack instead of the documented scroll — named")
    check(named(".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: none;", ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: 1 1 auto;", "top block can shrink away"),
          "negative: the top block shrinks away when the window is low — named")
    check(named("minmax(0, 1fr); grid-template-rows: auto 1fr;", "minmax(0, 1fr) 430px; grid-template-rows: auto 1fr;", "changed its column widths"),
          "negative: the old assembly column returns (#671)")
    check(named(".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: none;", ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto auto; flex: none;", "second row is not what the window leaves"),
          "negative: the launch block ends where its content ends — the room the window leaves stands empty under it (the owner, 2026-12-05: "
          "«верхние блоки до низа то надо было продолжить») — named")
    check(named(".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: none;", ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); flex: none;", "second row is not what the window leaves"),
          "negative: a row that can shrink to nothing cuts the block instead of letting the low window scroll — named")
    check(named(".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; flex: none;", ".machine-top { display: grid; grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr auto; flex: none;", "second row is not what the window leaves"),
          "negative: the third row of the gone window back — named (issue #104)")
    check(named("contain: size;", "", "must fill its drawer"),
          "negative: the assemblies size their own row (#491)")
    check(named("contain: size;", "contain: size; height: 340px;", "must fill its drawer"),
          "negative: a fixed-height assembly list returns (#671)")
    check(named(".machine-build { grid-column: 1; grid-row: 2; }", ".machine-build { grid-column: 1 / -1; grid-row: 2; }", "builder left"),
          "negative: the builder spans both tracks (#491)")
    check(named("grid-template-columns: minmax(0, 1fr); }", "grid-template-columns: minmax(0, 1fr) 360px; }", "single full-width column"),
          "negative: the page reserves a second track after moving the panels (#491)")
    check(named(".machine-grid { flex: 1 1 auto; grid-template-rows: 1fr; }", ".machine-grid { flex: none; grid-template-rows: 1fr; }", "does not give the body's room down"),
          "negative: the page grid keeps its content's height — the blocks end above the window's bottom — named (#491)")
    check(named(".machine-grid { flex: 1 1 auto; grid-template-rows: 1fr; }", ".machine-grid { flex: 1 1 auto; min-height: 0; grid-template-rows: 1fr; }", "shrink below the stack's own height"),
          "negative: the grid may shrink past the stack — a window too low cuts the block instead of scrolling — named")
    check(named("grid-template-rows: minmax(var(--stage-height), 1fr); }", "grid-template-rows: auto; }", "follows its content"),
          "negative: the block's row follows its content — a node that holds more moves the list below — named (issue #104)")
    check(named(".launch-stage { min-height: 0; overflow: auto; contain: size; }", ".launch-stage { min-height: 0; overflow: auto; }", "sizes the block with its own text"),
          "negative: the stage's text sizes the block, and the floor stops being a floor — named (issue #27)")
    check(named(".launch-path { overflow: hidden; contain: size; }", ".launch-path { overflow: hidden; }", "sizes the block with its own text"),
          "negative: the path's nodes size the block — named (issue #27)")
    check(named(".launch-path { overflow: hidden;", '.machine-build.is-path[data-t-state="none"] { --stage-height: 120px; }\n.launch-path { overflow: hidden;', "a height of its own"),
          "negative: the block with no model picked is lower — choosing a model jumps the list below — named (the issue #27 bug, in the new block)")
    check(named(".launch-path { overflow: hidden;", ".machine-build.is-path.is-wide { --stage-height: 600px; }\n.launch-path { overflow: hidden;", "raises the block's floor again"),
          "negative: ⤢'s 600 px floor back in launch-path.css — named (issue #497)")
    check(named(".machine-build.is-path { --stage-height: 440px;", ".machine-build.is-path.is-cell:not(.is-wide) { --stage-height: 202px; }\n.machine-build.is-path { --stage-height: 440px;", "raises the block's floor again"),
          "negative: a rule that waits for ⤢ (`:not(.is-wide)`) back — named (issue #497)")
    check(named('shown: line ? this.step : "howto" };', 'shown: line ? this.step : "howto" }; widen() { this.wide = !this.wide; }', "draws or answers ⤢ again"),
          "negative: the builder answers ⤢ again — named (issue #497)")
    check(named('shown: line ? this.step : "howto"', 'shown: this.step', "not drawn in every state"),
          "negative: the how-to leaves the stage for a room of its own — named")
    check(named(".launch-workspace-how { display: grid;", ".launch-workspace { flex: none; height: 250px; }\n.launch-workspace-how { display: grid;", "window under the launch block"),
          "negative: the old room's rule back in launch-settings.css — named (issue #104)")
    check(named(".machine-build { grid-column: 1;", ".machine-top > .launch-workspace { grid-column: 1; grid-row: 3; }\n  .machine-build { grid-column: 1;", "window under the launch block"),
          "negative: the old room's row back in machine.css — named (issue #104)")
    print("a machine's page (static/css/machine.css, static/css/topology-board.css, static/css/launch-settings.css, static/css/launch-path.css, static/js/machine-build.js):")
    real = MachinePageFit.problems((ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8"),
                                   (ROOT / "static" / "css" / "topology-board.css").read_text(encoding="utf-8"),
                                   (ROOT / "static" / "css" / "launch-settings.css").read_text(encoding="utf-8"),
                                   (ROOT / "static" / "css" / "launch-path.css").read_text(encoding="utf-8"),
                                   (ROOT / "static" / "js" / "machine-build.js").read_text(encoding="utf-8"))
    check(real == [], "the page fits the window: the map and builder share one full-width column" + (f" — {'; '.join(real)}" if real else ""))


def test_settings_bar():
    print("the settings of an assembly, their command and their bar — on samples of its own:")
    check(SettingsBar.problems(GOOD_BAR, GOOD_STEP) == [], "the table scrolls over the command and the bar, the bar is held in sight, its room is kept — no remarks")

    def named(old, new, part):
        assert old in GOOD_BAR + GOOD_STEP, old
        got = SettingsBar.problems(GOOD_BAR.replace(old, new, 1), GOOD_STEP.replace(old, new, 1))
        return any(part in line for line in got)

    for what, old, new, part in (
            ("the stage scrolls whole, the bar with it", "overflow: visible; }\n.settings-room", "overflow: auto; }\n.settings-room", "as one"),
            ("the step goes by the window and not by its room", "container: settings-step / size;", "container: settings-step / inline-size;", "own room from the window's"),
            ("the room keeps its content's height", ".settings-room { display: flex; flex-direction: column; flex: 0 1 auto;", ".settings-room { display: flex; flex-direction: column; flex: none;",
             "`.settings-room` needs display"),
            ("the card does not lend its height to the table", ".setting-card { display: flex; flex-direction: column; flex: 0 1 auto; min-height: 0;", ".setting-card { display: flex; flex-direction: column; flex: 0 1 auto;",
             "`.setting-card` needs display"),
            ("the command is squeezed by a long table", ".setting-card > * { flex: none; }", "", "gives up its height"),
            ("the table has no scroll of its own", "flex: 0 1 auto; min-height: 0; overflow: auto; }", "flex: 0 1 auto; min-height: 0; }", "by itself"),
            ("the table keeps its content's height", ".setting-list { flex: 0 1 auto;", ".setting-list { flex: none;", "by itself"),
            ("a low room keeps a table of two rows", ".settings-room.is-whole { display: block; overflow: auto; }", "", "scroll whole"),
            ("a low room is asked for by its height", "@container settings-step (max-width: 1300px)", "@container settings-step (max-height: 360px)", "first weighs by its floor"),
            ("a low room has two scrolls, one in the other", ".settings-room.is-whole > .setting-card > .setting-list { overflow: visible; }", "", "scroll whole"),
            ("the bar is not held in a low window", "position: sticky; bottom: 0;", "position: static;", "out of sight"),
            ("the bar lies under what the table raises", " z-index: 1;", "", "lies over the bar"),
            ("the table raises its own over the bar", " isolation: isolate;", "", "lies over the bar"),
            ("the empty bar keeps its room", ".cw-foot:empty { height: 0; margin: 0; padding: 0; border: 0; }", "", "room is kept"),
            ("the empty bar keeps its margin", ".cw-foot:empty { height: 0; margin: 0;", ".cw-foot:empty { height: 0;", "room is kept"),
            ("the empty bar is not on the page", ".cw-foot:empty { height: 0;", ".cw-foot:empty { display: none; height: 0;", "cannot keep the keyboard"),
            ("long names have no end", " max-height: 36.25px;", "", "push the buttons away"),
            ("long names are cut", "overflow-y: auto;", "overflow-y: hidden;", "push the buttons away"),
            ("a wide window keeps less room than the bar takes", "scroll-padding-block-end: 60px;", "scroll-padding-block-end: 52px;", "under the bar"),
            ("a phone keeps less room than the bar takes", "scroll-padding-block-end: 122px;", "scroll-padding-block-end: 106px;", "under the bar"),
            ("the narrow bar says more lines and its room did not grow", "max-height: 54.375px;", "max-height: 72.5px;", "under the bar"),
            ("the bar grew and its room did not", "padding: 7px 12px 7px var(--ui-s4);", "padding: 15px 12px 15px var(--ui-s4);", "under the bar")):
        check(named(old, new, part), f"negative: {what} — named")
    print("the settings of an assembly, their command and their bar (static/css/launch-path.css, static/css/settings-step.css):")
    real = SettingsBar.problems((ROOT / "static" / "css" / "launch-path.css").read_text(encoding="utf-8"),
                                (ROOT / "static" / "css" / "settings-step.css").read_text(encoding="utf-8"))
    check(real == [], "«Discard», «Apply» and the command are on the screen wherever the table stands, and cover no field Tab reaches" + (f" — {'; '.join(real)}" if real else ""))


def test_power_list():
    print("the list of the Power step — on samples of its own:")
    check(PowerList.problems(GOOD_LIST) == [], "the list alone scrolls under the facts — no remarks")
    for what, old, new, part in (
            ("the stage scrolls whole, the facts with it", "overflow: visible;", "overflow: auto;", "scrolls the facts away"),
            ("the list has no scroll of its own", " overflow: auto;", "", "by itself"),
            ("the list keeps its content's height", "flex: 1 1 0;", "flex: none;", "by itself"),
            ("the list cannot shrink", " min-height: 0;", "", "by itself"),
            ("its parts stand beside one another", " flex-direction: column;", "", "beside one another"),
            ("a long log squeezes the card", ".launch-stage-list > * { flex: none; }", "", "squeezed"),
            ("the tabs lie over the menu of the path", " isolation: isolate;", "", "over the menus")):
        assert old in GOOD_LIST, old
        check(any(part in line for line in PowerList.problems(GOOD_LIST.replace(old, new, 1))), f"negative: {what} — named")
    print("the list of the Power step (static/css/launch-path.css):")
    real = PowerList.problems((ROOT / "static" / "css" / "launch-path.css").read_text(encoding="utf-8"))
    check(real == [], "the facts of a saved assembly stay over its conversation and its log" + (f" — {'; '.join(real)}" if real else ""))


def test_edge_panels():
    print("what opens at the window's edge — on samples of its own:")
    check(EdgePanels.problems(GOOD_EDGE) == [], "every panel is measured by the window without its scrollbar — no remarks")
    for what, old, new, part in (
            ("the list of assemblies counts the scrollbar", "calc(100% - 34px - 9px)); }\n.on-demand", "calc(100vw - 42px)); }\n.on-demand", "`.machine-drawer .machine-builds` is measured by the window"),
            ("its width does, in the page's own word for it", "--machine-builds-width: 465px;", "--machine-builds-width: min(465px, calc(100vw - 42px));", "(--machine-builds-width:"),
            ("the disk does, by another name of the same", "min(760px, calc(100% - 34px - 9px))", "min(760px, 100dvw - 42px)", ":has(.disk-shelf)` is measured by the window"),
            ("the words of a refused drop do, on a phone alone", "width: calc(100% - 52px)", "width: calc(100vw - 52px)", "`.on-demand-drop-notice` is measured by the window"),
            ("a panel knows no end of the window", "min(760px, calc(100% - 34px - 9px))", "760px", "does not know how much room"),
            ("the drawer is as wide as its tabs", " left: 0;", "", "nothing to measure its room by"),
            ("a tab lies over the page", " justify-items: end;", "", "takes the presses")):
        assert old in GOOD_EDGE, old
        check(any(part in line for line in EdgePanels.problems(GOOD_EDGE.replace(old, new, 1))), f"negative: {what} — named")
    print("what opens at the window's edge (static/css/machine.css):")
    real = EdgePanels.problems((ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8"))
    check(real == [], "the panels and the words of a refused drop stand inside the window" + (f" — {'; '.join(real)}" if real else ""))


def test_on_demand_drop():
    """A drag replaces the assembly rows without changing the group's height (#465)."""
    css = (ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8")
    rules = dict(CssRules.rules(css))
    _, blocks = CssRules.split(css)
    narrow = "\n".join(body for query, body in blocks if query == "(max-width: 1100px)")
    check(declared(narrow, ".machine-dragging .machine-top").get("min-height") == "100dvh"
          and "min-height" not in declared(narrow, ".machine-top"),
          "a narrow page can scroll the map to the top even with an empty builder, only while dragging")
    # #733. Both frames cover existing rows without inserting a slot or intercepting pointer events.
    for selector in (".on-demand-list-drop", ".on-demand-list-out"):
        overlay = rules.get(selector, {})
        check(overlay.get("position") == "absolute" and overlay.get("inset") == "0"
              and overlay.get("pointer-events") == "none" and overlay.get("overflow") == "visible",
              f"{selector} is out of flow, leaves the section hittable and shows the full notice")
    check("data-od-list-replaced" not in css, "dragging keeps members and the empty state visible at full height")
    row = rules.get(".machine-rack-list .ui-legend-row", {})
    estimate = rules.get(".machine-rack-list .ui-legend-row.ui-lane-c--estimate", {})
    check(row.get("height") == estimate.get("height") == "18px",
          "the assembly row has the same height while running, coming or stopped")
    name = rules.get(".on-demand-list-name", {})
    face = rules.get(".on-demand-list-name > span", {})
    check(name.get("display") == "grid" and face.get("grid-area") == "1 / 1"
          and [face.get(prop) for prop in ("white-space", "overflow", "text-overflow")] == ["nowrap", "hidden", "ellipsis"],
          "the assembly name and status occupy the same single line with ellipsis")
    no_room = rules.get(".on-demand-list-why--noroom", {})
    waiting = rules.get(".on-demand-list-why--wait", {})
    check(bool(no_room.get("color")) and no_room.get("color") == waiting.get("color"),
          "no room uses the waiting colour within the same assembly row")


test_fit()
test_settings_bar()
test_power_list()
test_edge_panels()
test_on_demand_drop()
print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("machine page fit css snapshot holds")
