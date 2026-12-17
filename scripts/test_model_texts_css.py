#!/usr/bin/env python3
"""Value snapshot: the picked model's three texts are a list of rows in the Model node of the launch block (issue #276, the owner's
variant 1 «Список вместо трёх колонок»; issue #12, issue #104 before it).

The owner, 2026-11-12 (issue #12): "когда выбрал модель - у нас же 3 вида коментов к модели вроде - их надо все тут в этом состоянии
выводить". The note 💬, the recommended parameters 🧪 and the owner's comment ✍️ (models-page.js NOTE_FIELDS) were three tabs over one
prose panel; issue #104 made them three columns; issue #276 (the owner's variant 1 of 2026-11-27) made them a list of rows
(launch-workspace.js LaunchWorkspace.rows): two empty cards of 191 px had said nothing over two thirds of the block. What the stylesheet
must say (static/css/launch-path.css):

  - the three texts stand one under another, a row each the width of the stage — never three columns again;
  - a row is its head, its text and its press in three tracks; an empty one is a single line, never a card of a height of its own;
  - a row with nothing to say is drawn as nothing said — a dashed frame, its name muted — never as a text;
  - a long text scrolls inside its row instead of stretching the stage, and the prose keeps the line breaks it was written with and
    wraps a long word (launch-settings.css);
  - every text is written where it is looked at (issue #186 for the comment, issue #276 for all three): the press stands at the row's end,
    the box spans the text's width and the press's track together, the field fills the box and cannot be dragged sideways out of it, and a
    row being written keeps a solid frame;
  - every colour and the radius come from the ui tokens (check_ui_tokens.py holds the same);
  - negative: no rule of the old tab strip is left.

The markup side (each row's state — said, empty, reading, unread — and its own empty words) is pinned in test_js_machine_models.py.
Each claim here has a positive and a negative pin.

Run: python3 scripts/test_model_texts_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css"
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(css, selector):
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class ModelTexts:
    @classmethod
    def problems(cls, path_css, settings_css):
        bad = []
        grid = declared(path_css, ".launch-texts")
        if grid.get("display") != "grid" or grid.get("grid-template-columns") != "minmax(0, 1fr)":
            bad.append("the three texts are not a list of rows: .launch-texts needs a grid of minmax(0, 1fr) — one row the width of the stage")
        row = declared(path_css, ".launch-text")
        if row.get("display") != "grid" or row.get("grid-template-columns") != "168px minmax(0, 1fr) auto":
            bad.append("a row is not its head, its text and its press in three tracks: .launch-text needs grid-template-columns: 168px minmax(0, 1fr) auto")
        if row.get("min-height"):
            bad.append("an empty row is a card of a height of its own again: .launch-text must keep no min-height (issue #276: an empty text is one line)")
        if "var(--ui-line)" not in row.get("border", "") or row.get("border-radius") != "var(--ui-r2)":
            bad.append("a row is not framed on the tokens: .launch-text needs a border of --ui-line and the radius --ui-r2")
        if declared(path_css, ".launch-text.is-empty").get("border-style") != "dashed":
            bad.append("a row with nothing is drawn as a text: .launch-text.is-empty needs a dashed frame")
        if declared(path_css, ".launch-text.is-empty .launch-text-name").get("color") != "var(--ui-muted)":
            bad.append("the name of an empty row is not muted: .launch-text.is-empty .launch-text-name needs var(--ui-muted)")
        prose = declared(path_css, ".launch-text .launch-text-prose")
        if prose.get("overflow") != "auto" or not prose.get("max-height"):
            bad.append("a long text does not scroll inside its row: .launch-text .launch-text-prose needs a max-height and overflow: auto")
        lines = declared(settings_css, ".launch-text-prose p")
        if lines.get("white-space") != "pre-wrap" or lines.get("overflow-wrap") != "anywhere":
            bad.append("the prose loses its line breaks or cannot wrap a long word: .launch-text-prose p")
        if declared(path_css, ".launch-text:has(.launch-text-box)").get("border-style") != "solid":
            bad.append("a row being written keeps the dashed frame of nothing said: .launch-text:has(.launch-text-box) needs border-style: solid")
        if declared(path_css, ".launch-text-btn").get("justify-self") != "end":
            bad.append("the press of a text does not stand at the row's end: .launch-text-btn needs justify-self: end")
        box = declared(path_css, ".launch-text-box")
        if box.get("display") != "grid":
            bad.append("the box of a text being written is not a grid of its own: .launch-text-box needs display: grid")
        if box.get("grid-column") != "2 / -1":
            bad.append("the box does not take the text's width and the press's track together: .launch-text-box needs grid-column: 2 / -1")
        field = declared(path_css, ".launch-text-input")
        if field.get("box-sizing") != "border-box" or field.get("width") != "100%":
            bad.append("the field of a text does not fill its box: .launch-text-input needs width: 100% and box-sizing: border-box")
        if not field.get("min-height"):
            bad.append("the field of a text is one line high: .launch-text-input needs a min-height (a comment is not a word)")
        if field.get("resize") != "vertical":
            bad.append("the field of a text can be dragged sideways out of its row: .launch-text-input needs resize: vertical")
        if "var(--ui-act-strong)" not in declared(path_css, ".launch-text-input:focus-visible").get("outline", ""):
            bad.append("the field of a text has no keyboard ring of the page's token: .launch-text-input:focus-visible")
        if "var(--ui-act-strong)" not in declared(path_css, ".launch-text-btn:focus-visible").get("outline", ""):
            bad.append("the press of a text has no keyboard ring of the page's token: .launch-text-btn:focus-visible")
        if not declared(path_css, ".launch-text-btn:disabled").get("opacity"):
            bad.append("a save already on its way is not told apart from a press: .launch-text-btn:disabled needs its opacity")
        for sel in (".launch-texts", ".launch-text", ".launch-text.is-empty", ".launch-text .launch-text-prose",
                    ".launch-text-box", ".launch-text-input", ".launch-text-btn"):
            for name, value in declared(path_css, sel).items():
                if re.search(r"rgba?\(|#[0-9a-fA-F]{3,8}\b", value) and "color-mix" not in value:
                    bad.append(f"{sel} takes a raw colour ({name}: {value}): use a ui token")
        for gone in (".launch-text-tabs", ".launch-text-tab", ".launch-text-panel", ".launch-model-texts"):
            if any(gone in sel for sel, _ in CssRules.rules(path_css + settings_css)):
                bad.append(f"a rule of the old tab strip is left: {gone} (issue #104: the texts are the Model node's own)")
        return bad


def real_files():
    return (CSS / "launch-path.css").read_text(encoding="utf-8"), (CSS / "launch-settings.css").read_text(encoding="utf-8")


def main():
    path_css, settings_css = real_files()
    real = ModelTexts.problems(path_css, settings_css)
    check(real == [], "the three texts are a list of rows in the Model node, as issue #276's variant 1 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase, where="path"):
        source = path_css if where == "path" else settings_css
        if find not in source:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        found = ModelTexts.problems(source.replace(find, replace, 1) if where == "path" else path_css,
                                    settings_css if where == "path" else source.replace(find, replace, 1))
        return any(phrase in line for line in found)

    check(named(".launch-texts { display: grid; grid-template-columns: minmax(0, 1fr);",
                ".launch-texts { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr));", "list of rows"),
          "negative: the texts back in three columns — named (issue #276: two empty cards said nothing over two thirds of the block)")
    check(named("grid-template-columns: 168px minmax(0, 1fr) auto;", "grid-template-columns: minmax(0, 1fr);", "three tracks"),
          "negative: a row loses its head, text and press tracks — named (the press would fall under the text)")
    check(named(".launch-text { display: grid;", ".launch-text { display: grid; min-height: 150px;", "height of its own"),
          "negative: an empty row is a card of 150 px again — named (issue #276: an empty text is one line with its press)")
    check(named(".launch-text.is-empty { border-style: dashed; }", ".launch-text.is-empty { border-style: solid; }", "drawn as a text"),
          "negative: an empty row framed like a text — named (the owner would not see which texts exist)")
    check(named("overflow: auto; overscroll-behavior: contain; scrollbar-width: thin; }", "overflow: visible; overscroll-behavior: contain; scrollbar-width: thin; }",
                "does not scroll"),
          "negative: a long text stretching the stage — named (the stage is one height)")
    check(named(".launch-text-prose p { margin: 0 0 var(--ui-s3); overflow-wrap: anywhere; white-space: pre-wrap; }",
                ".launch-text-prose p { margin: 0 0 var(--ui-s3); overflow-wrap: anywhere; white-space: normal; }", "loses its line breaks", where="settings"),
          "negative: the prose collapses its line breaks — named (the text was written with them)")
    check(named(".launch-text:has(.launch-text-box) { border-style: solid; }", ".launch-text:has(.launch-text-box) { border-style: dashed; }",
                "nothing said"),
          "negative (issue #186): a row the operator is writing keeps the dashed frame of nothing said — named (it would say twice what the field says)")
    check(named(".launch-text-btn { justify-self: end;", ".launch-text-btn { justify-self: start;", "row's end"),
          "negative: the press stands at the row's start — named (the mockup puts it at the end, over the text's width)")
    check(named(".launch-text-box { display: grid; gap: var(--ui-s1); grid-column: 2 / -1; }",
                ".launch-text-box { display: grid; gap: var(--ui-s1); }", "press's track"),
          "negative: the box no longer spans the text's width and the press's track — named (the field would lose the press's width)")
    check(named(".launch-text-input { box-sizing: border-box; width: 100%;", ".launch-text-input { box-sizing: border-box; width: auto;",
                "fill its box"),
          "negative: the field of a text no longer fills its box — named (it would float in the row)")
    check(named("min-height: 76px; resize: vertical;", "min-height: 76px; resize: both;", "sideways"),
          "negative: the field can be dragged sideways — named (it would break the row the owner asked for)")
    check(named("min-height: 76px; resize: vertical;", "resize: vertical;", "min-height"),
          "negative: the field of a comment is one line high — named (a comment is not a word)")
    check(named(".launch-text-btn:disabled { opacity: 0.5; cursor: default; }", ".launch-text-btn:disabled { cursor: default; }", "told apart"),
          "negative: a save already on its way is not told apart from a press — named (the operator would press it again)")
    check(named(".launch-text-box { display: grid;", ".launch-text-box { display: grid; color: #1024;", "raw colour"),
          "negative: the box of a text takes a colour of its own — named (the page's colours are the ui tokens)")
    check(named(".launch-texts {", ".launch-text-tabs { display: flex; }\n.launch-texts {", "old tab strip"),
          "negative: a rule of the old tab strip back — named")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("model texts css OK: the Model node's list of rows, their box of words — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
