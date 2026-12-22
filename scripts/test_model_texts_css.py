#!/usr/bin/env python3
"""Value snapshot: the picked model's three texts are the parts of one card in the Model node of the launch block (issue #747, the owner's
choice of 2026-12-22, «2 · Одна карточка»; a list of three framed rows until then, issue #276; three columns before it, issue #104).

The owner, 2026-11-12 (issue #12): "когда выбрал модель - у нас же 3 вида коментов к модели вроде - их надо все тут в этом состоянии
выводить"; and 2026-12-22: «мне нравится как оно друг над другом было. не надо вариантов где с боку есть новые колонки». What the
stylesheets must say (static/css/stage-parts.css, the box of words in launch-path.css, the engine's note in launch-settings.css):

  - the three texts stand one under another in one framed card, a thin line between them — never a column beside another;
  - a part with nothing said is one line, its name and its mark muted — never a card of a height of its own;
  - no text scrolls by itself: the block scrolls, whole;
  - the prose keeps the line breaks it was written with and wraps a long word, and so does a line of the parameters;
  - a command stands on the page's dark plate for commands, a number with its name is not broken, and in a shortened text a command takes one
    line cut by «…» (issue #747, step 3);
  - every text is written where it is looked at (issue #186 for the comment, issue #276 for all three): the field fills the place of the
    text and cannot be dragged sideways out of it;
  - the engine's note, which is written by the same box, keeps the look it had: its press a pill at the end of its line, its box the whole
    width under it;
  - every colour and the radius come from the ui tokens (check_ui_tokens.py holds the same);
  - negative: no rule of the old rows and of the old tab strip is left.

The markup side (each part's state — said, empty, reading, unread — and its own empty words) is pinned in test_js_machine_models.py, the look
in a real Chrome in test_js_model_card_chrome.py. Each claim here has a positive and a negative pin.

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
    #: What a text of the card is drawn by, from the card to its prose.
    CARD = (".stage-card", ".stage-part", ".stage-part-body", ".stage-part-body > p", ".model-text-line", ".model-text-command")

    @classmethod
    def problems(cls, parts_css, path_css, settings_css):
        bad = []
        card = declared(parts_css, ".stage-card")
        if "var(--ui-line)" not in card.get("border", "") or card.get("border-radius") != "var(--ui-r3)":
            bad.append("the texts are not in one card: .stage-card needs a border of --ui-line and the radius --ui-r3")
        if any(declared(parts_css, sel).get("display") in ("grid", "flex") for sel in (".stage-card", ".stage-part")):
            bad.append("a text can stand beside another: .stage-card and .stage-part are plain blocks, one under another")
        if declared(parts_css, ".stage-part + .stage-part").get("border-top") != "1px solid var(--ui-line)":
            bad.append("the parts have no thin line between them: .stage-part + .stage-part needs border-top: 1px solid var(--ui-line)")
        line = declared(parts_css, ".stage-part.is-line")
        if not line or any(name in line for name in ("min-height", "height")):
            bad.append("a part with nothing said is a card of a height of its own again: .stage-part.is-line is one line")
        if any(declared(parts_css, f".stage-part.is-quiet {what}").get("color") != "var(--ui-muted)" for what in ("b", ".stage-part-mark")):
            bad.append("the name of a part with nothing said is not muted: it reads as one that is written")
        for sel in cls.CARD:
            said = declared(parts_css, sel)
            if {"max-height", "height"} & set(said) or said.get("overflow", "visible") != "visible" or said.get("overflow-y", "visible") != "visible":
                bad.append(f"a text scrolls by itself: {sel} must keep no height and no overflow of its own (the owner: the block scrolls, whole)")
        for sel in (".stage-part-body > p", ".model-text-line"):
            prose = declared(parts_css, sel)
            if prose.get("white-space") != "pre-wrap" or prose.get("overflow-wrap") != "anywhere":
                bad.append(f"the prose loses its line breaks or cannot wrap a long word: {sel}")
        bad += cls.line(parts_css)
        for sel in (".launch-text-input:focus-visible", ".launch-text-btn:focus-visible"):
            if "var(--ui-act-strong)" not in declared(path_css, sel).get("outline", ""):
                bad.append(f"no keyboard ring of the page's token: {sel}")
        if "var(--ui-act-strong)" not in declared(parts_css, ".stage-press:focus-visible").get("outline", ""):
            bad.append("the presses of the card have no keyboard ring of the page's token: .stage-press:focus-visible")
        bad += cls.box(path_css) + cls.note(parts_css, path_css, settings_css)
        for css, sels in ((parts_css, (*cls.CARD, ".stage-part-head", ".stage-part-mark", ".stage-press", ".stage-press.is-mark")),
                          (path_css, (".launch-text-box", ".launch-text-input", ".launch-text-btn"))):
            for sel in sels:
                for name, value in declared(css, sel).items():
                    if re.search(r"rgba?\(|#[0-9a-fA-F]{3,8}\b", value) and "color-mix" not in value:
                        bad.append(f"{sel} takes a raw colour ({name}: {value}): use a ui token")
        old = re.compile(r"\.launch-(?:texts?|text-(?:name|tabs?|panel)|model-texts)(?![\w-])")
        for sel, _ in CssRules.rules(parts_css + path_css + settings_css):
            if old.search(sel):
                bad.append(f"a rule of the old rows or of the old tab strip is left: {sel}")
        return bad

    @staticmethod
    def line(parts_css):
        """A line of the parameters: its command, its numbers."""
        bad = []
        plate, code = declared(parts_css, ".model-text-command"), declared(parts_css, ".model-text-command > code")
        if plate.get("background") != "var(--code-bg)" or code.get("color") != "var(--code-text)":
            bad.append("a command is not on the page's plate for commands: .model-text-command needs --code-bg, its words --code-text")
        one = declared(parts_css, ".model-text-command.is-one > code")
        if (one.get("white-space"), one.get("overflow"), one.get("text-overflow")) != ("nowrap", "hidden", "ellipsis"):
            bad.append("a command of a shortened text takes more than one line, or is cut with no sign: .model-text-command.is-one > code")
        if any(declared(parts_css, sel).get("white-space") != "nowrap" for sel in (".model-text-number", ".model-text-line > code.is-whole")):
            bad.append("a number is parted from its name at the end of a line: .model-text-number needs white-space: nowrap")
        if "var(--ui-act-strong)" not in declared(parts_css, ".stage-text-link:focus-visible").get("outline", ""):
            bad.append("an address in a text has no keyboard ring of the page's token: .stage-text-link:focus-visible")
        return bad

    @staticmethod
    def box(path_css):
        """The box a text is written in, in the text's place."""
        bad = []
        if declared(path_css, ".launch-text-box").get("display") != "grid":
            bad.append("the box of a text being written is not a grid of its own: .launch-text-box needs display: grid")
        field = declared(path_css, ".launch-text-input")
        if field.get("box-sizing") != "border-box" or field.get("width") != "100%":
            bad.append("the field of a text does not fill its box: .launch-text-input needs width: 100% and box-sizing: border-box")
        if not field.get("min-height"):
            bad.append("the field of a text is one line high: .launch-text-input needs a min-height (a comment is not a word)")
        if field.get("resize") != "vertical":
            bad.append("the field of a text can be dragged sideways out of its part: .launch-text-input needs resize: vertical")
        if not declared(path_css, ".launch-text-btn:disabled").get("opacity"):
            bad.append("a save already on its way is not told apart from a press: .launch-text-btn:disabled needs its opacity")
        return bad

    @staticmethod
    def note(parts_css, *others):
        """The engine's note (issues #143, #279): since #748 a part of the card of its step, so its prose is the texts' own (`.stage-part-body > p`) and
        its press the card's. Over the tiles of the engines it keeps to one line, cut by «…»: no tile moves when an ID is picked."""
        bad = [f"the engine's note has a look of its own again: {sel} (its prose is .stage-part-body > p)"
               for sel, _ in CssRules.rules(parts_css + "".join(others)) if ".launch-text-prose" in sel or ".launch-engine-note" in sel]
        cut = declared(parts_css, ".stage-part-cut")
        if (cut.get("white-space"), cut.get("overflow"), cut.get("text-overflow"), cut.get("min-width")) != ("nowrap", "hidden", "ellipsis", "0"):
            bad.append("the note over the tiles takes more than one line, or is cut with no sign: .stage-part-cut")
        if declared(parts_css, ".stage-part-head:has(> .stage-part-cut)").get("flex-wrap") != "nowrap":
            bad.append("the presses of the note over the tiles may fall under it, and the tiles would move: .stage-part-head:has(> .stage-part-cut) needs flex-wrap: nowrap")
        return bad


def main():
    sheets = {name: (CSS / f"{name}.css").read_text(encoding="utf-8") for name in ("stage-parts", "launch-path", "launch-settings")}
    real = ModelTexts.problems(*sheets.values())
    check(real == [], "the three texts are the parts of one card in the Model node, as issue #747 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase, where="stage-parts"):
        if find not in sheets[where]:
            check(False, f"the anchor {find!r} is still in {where}.css — update the snapshot")
            return False
        return any(phrase in line for line in ModelTexts.problems(*{**sheets, where: sheets[where].replace(find, replace, 1)}.values()))

    check(named(".stage-card { container:", ".stage-card { display: grid; grid-template-columns: repeat(3, 1fr); container:", "beside another"),
          "negative: the texts in three columns — named (the owner: «не надо вариантов где с боку есть новые колонки»)")
    check(named(".stage-card { container: stage-card / inline-size; border: 1px solid var(--ui-line);", ".stage-card { container: stage-card / inline-size;", "not in one card"),
          "negative: the card without its frame — named")
    check(named(".stage-part + .stage-part { border-top: 1px solid var(--ui-line); }", "", "no thin line"),
          "negative: no line between two texts — named")
    check(named(".stage-part.is-line { padding-block: 9px; }", ".stage-part.is-line { padding-block: 9px; min-height: 60px; }", "height of its own"),
          "negative: an empty part of a height of its own — named (issue #276: an empty text is one line with its press)")
    check(named(".stage-part.is-quiet b, .stage-part.is-quiet .stage-part-mark { color: var(--ui-muted); }", ".stage-part.is-quiet .stage-part-mark { color: var(--ui-muted); }", "not muted"),
          "negative: an empty part named like a written one — named (the owner would not see which texts exist)")
    check(named(".stage-part-body { padding: 2px 0 0 24px; }", ".stage-part-body { padding: 2px 0 0 24px; max-height: 260px; overflow: auto; }", "scrolls by itself"),
          "negative: a text with a scroll of its own — named (issue #747: the block scrolls, whole)")
    check(named("white-space: pre-wrap; overflow-wrap: anywhere;", "white-space: normal; overflow-wrap: anywhere;", "the prose loses"),
          "negative: the prose collapses its line breaks — named (the text was written with them)")
    check(named(".stage-press:focus-visible, .stage-link:focus-visible, ", ".stage-link:focus-visible, ", "presses of the card"),
          "negative: a press of the card with no ring — named (the keyboard would be lost on it)")
    check(named("  color: var(--ui-act-strong); font: 600 var(--ui-fs-fact)/1.5", "  color: #1024ff; font: 600 var(--ui-fs-fact)/1.5", "raw colour"),
          "negative: a press takes a colour of its own — named (the page's colours are the ui tokens)")
    check(named(".stage-link:focus-visible, .stage-text-link:focus-visible {", ".stage-link:focus-visible {", "address in a text has no keyboard ring"),
          "negative: an address with no ring — named")
    check(named("border-radius: var(--ui-r1); background: var(--code-bg); }", "border-radius: var(--ui-r1); }", "plate for commands"),
          "negative: a command with no plate — named (issue #747: a command of three hundred characters inside a sentence cannot be read)")
    check(named(".model-text-command.is-one > code { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }", ".model-text-command.is-one > code { overflow: hidden; white-space: nowrap; }", "cut with no sign"),
          "negative: a command cut with no «…» — named (it would be read as the whole of it)")
    check(named(".model-text-number, .model-text-line > code.is-whole { white-space: nowrap; }", "", "parted from its name"),
          "negative: a number on another line than its name — named")
    check(named(".launch-text-input { box-sizing: border-box; width: 100%;", ".launch-text-input { box-sizing: border-box; width: auto;", "fill its box", "launch-path"),
          "negative: the field of a text no longer fills its box — named")
    check(named("min-height: 76px; resize: vertical;", "min-height: 76px; resize: both;", "sideways", "launch-path"),
          "negative: the field can be dragged sideways — named (it would break the card the owner asked for)")
    check(named("min-height: 76px; resize: vertical;", "resize: vertical;", "min-height", "launch-path"),
          "negative: the field of a comment is one line high — named (a comment is not a word)")
    check(named(".launch-text-btn:disabled { opacity: 0.5; cursor: default; }", ".launch-text-btn:disabled { cursor: default; }", "told apart", "launch-path"),
          "negative: a save already on its way is not told apart from a press — named (the operator would press it again)")
    check(named(".launch-text-actions {", ".launch-text-prose p { white-space: pre-wrap; }\n.launch-text-actions {", "look of its own", "launch-path"),
          "negative: the engine's note takes prose of its own back — named (issue #748: it is a part of the card, as the texts are)")
    check(named(".stage-part-cut { flex: 1 1 0; min-width: 0; overflow: hidden;", ".stage-part-cut { flex: 1 1 0; min-width: 0;", "more than one line"),
          "negative: the note over the tiles is not cut — named (it would push its presses off the row)")
    check(named(".stage-part-head:has(> .stage-part-cut) { flex-wrap: nowrap; }", "", "the tiles would move"),
          "negative: the presses of the note over the tiles fall under it — named (issue #748: no tile moves when an ID is picked)")
    for rule in (".launch-text { display: grid; }", ".launch-text.is-empty { border-style: dashed; }", ".launch-text-tabs { display: flex; }", ".launch-texts { display: grid; }"):
        check(named(".launch-text-actions {", rule + "\n.launch-text-actions {", "old rows", "launch-path"), f"negative: a rule of the old look back — named: {rule}")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("model texts css OK: the Model node's one card, its box of words, the engine's note — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
