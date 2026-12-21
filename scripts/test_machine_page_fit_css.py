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

Each claim has a positive and a negative pin. A browser is not in CI, so the stylesheets are read from their text
(scripts/_css_rules.py); the fit itself was measured in headless Chrome at 1600×900, 2000×1125, 1280×800 and 1600×768,
with nothing picked and with a model picked (changelog.d/2026-11-12-machine-inner-scroll.md), and again on 2026-12-05 at
1440×900, 1440×1200 and 1440×600 (viewports 813, 1113 and 513 px) with nothing picked, with a model picked and with a saved
assembly open: the top block's bottom is the window's bottom (a dead field of 355 px at 1440×900 became 0), and the low window
keeps the stack's own height and scrolls, as before the change.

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

#: launch-settings.css as it is: the parameters' slot of the stage and the how-to's boxes share the old room's prefix, and are no room of it.
GOOD_SETTINGS = """.launch-workspace-params { height: 100%; min-width: 0; }
.launch-workspace-how { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); height: 100%; }"""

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
    check(named(".launch-workspace-params { height: 100%; min-width: 0; }", ".launch-workspace-params { height: 100%; min-width: 0; }\n.launch-workspace { flex: none; height: 250px; }", "window under the launch block"),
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
test_on_demand_drop()
print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("machine page fit css snapshot holds")
