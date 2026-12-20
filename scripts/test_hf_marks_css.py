#!/usr/bin/env python3
"""The engine IDs' marks keep base.css's look on /hf (issue #720): a chip's ×, «+ Engine ID ▾», the picker's search and its rows.

hf-page.css quiets the app-wide element rules inside the page (cards.css sizes every input and every button) with rules of one class
and one element, `.hfp input` and `.hfp button`. base.css draws the marks with one class (`.fit-pop-row`), the lighter weight: on the
stand of 2026-12-20 the picker on /hf drew its rows with no frame and no padding and its search 168 px wide, so each row's star stood
against the next engine ID and read as that one's, while on /models the same picker was whole.

A browser is not in CI, so the cascade is read from the text, as the other `*_css.py` snapshots read it (_css_rules.py): each part of
the marks is given as the stand drew it, its ancestors from the root down, and no rule of hf-page.css that reaches the part may take a
property that base.css's own rule of the marks gives it. hf-page.css is linked after base.css, so it takes it at an equal weight too.
The reading is plain and errs on the safe side: shorthands are compared by name (`border` against `border`), the @media blocks are
left out (the page at 1440 px), a state a rule waits for (`:hover`, `:focus`) is taken as come, and a pseudo-class this reading does
not know is taken as matched.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
FAILURES = []


def check(ok, message):
    if not ok:
        FAILURES.append(message)


class Element:
    """One element as the page holds it, read from its start tag: the tag, the attributes, the classes."""

    ATTR = re.compile(r'([\w:-]+)(?:="([^"]*)")?')

    def __init__(self, start):
        name, _, rest = start.strip("<>").partition(" ")
        self.tag = name.lower()
        self.attrs = {key.lower(): value for key, value in self.ATTR.findall(rest)}
        self.classes = set(self.attrs.get("class", "").split())


class Maybe:
    """Three answers to «does it match»: yes, no, and «may be» (None) — a state to come, or a pseudo-class this reading does not know."""

    @staticmethod
    def all(answers):
        answers = list(answers)
        return False if False in answers else (None if None in answers else True)

    @staticmethod
    def any(answers):
        answers = list(answers)
        return True if True in answers else (None if None in answers else False)

    @staticmethod
    def negate(answer):
        return None if answer is None else not answer


class Selector:
    """One selector of a rule, read for two questions: does it reach an element, given its ancestors, and what does it weigh."""

    #: A state the element may come to: a rule that waits for it is taken as reaching the element.
    STATES = {"hover", "focus", "focus-visible", "focus-within", "active", "disabled", "enabled", "checked", "placeholder-shown"}
    #: The pseudo-classes that hold a list of selectors and weigh as the heaviest of it; `:where` holds one and weighs nothing.
    LISTS = {"is", "not", "matches", "where", "has"}
    TOKEN = re.compile(r"\*|[a-zA-Z][\w-]*|#[\w-]+|\.[\w-]+|\[[^\]]*\]|::?[\w-]+")
    ATTR = re.compile(r'\[\s*([\w:-]+)\s*(?:([~|^$*]?=)\s*"?([^"\]]*)"?)?\s*\]')

    def __init__(self, text):
        self.text = " ".join(text.split())
        self.compounds, self.combinators = self.steps(self.text)

    @staticmethod
    def top(text, at):
        """The pieces of `text` cut at each of the characters in `at` that stand outside (), [] and quotes."""
        out, depth, quote, start = [], 0, "", 0
        for i, ch in enumerate(text):
            if quote:
                quote = "" if ch == quote else quote
            elif ch in "\"'":
                quote = ch
            elif ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif depth == 0 and ch in at:
                out.append(text[start:i])
                start = i + 1
        out.append(text[start:])
        return out

    @classmethod
    def list(cls, head):
        """The selectors of a rule's head, cut at the commas outside parentheses (`:is(a, b)` stays one selector's part)."""
        return [cls(one) for one in cls.top(head, ",") if one.strip()]

    @staticmethod
    def steps(text):
        """(the compounds from the left, the combinators between them): `.a > .b .c` is ([.a, .b, .c], [>, ' ']). A combinator is read
        outside (), [] only: `[class~="x"]` and `:nth-child(2n+1)` stay whole."""
        compounds, combinators, piece, joint, depth = [], [], "", " ", 0
        for ch in text:
            if depth == 0 and ch in " >+~":
                if piece:
                    compounds.append(piece)
                    piece, joint = "", " "
                if ch != " ":
                    joint = ch
                continue
            depth += (ch in "([") - (ch in ")]")
            if not piece and compounds:
                combinators.append(joint)
            piece += ch
        if piece:
            compounds.append(piece)
        return compounds, combinators

    @classmethod
    def parts(cls, compound):
        """The simple selectors of one compound, a pseudo-class with its argument whole: `button:not(:where(.x *))` is two parts."""
        out, i = [], 0
        while i < len(compound):
            match = cls.TOKEN.match(compound, i)
            if not match:
                raise ValueError(f"cannot read {compound!r} at {i}")
            end = match.end()
            if match.group(0).startswith(":") and end < len(compound) and compound[end] == "(":
                depth = 0
                for j in range(end, len(compound)):
                    depth += (compound[j] == "(") - (compound[j] == ")")
                    if depth == 0:
                        end = j + 1
                        break
            out.append(compound[i:end])
            i = end
        return out

    def reaches(self, chain, at=None):
        """Whether the selector matches chain[at] (the last element by default), chain[:at] being its ancestors from the root down."""
        at = len(chain) - 1 if at is None else at
        return self.walk(len(self.compounds) - 1, chain, at, sibling=False)

    def walk(self, step, chain, at, sibling):
        # A sibling (`+`, `~`) is not in the chain: its compound is taken as matched, and its parent is the element's parent.
        here = None if sibling else self.fits(self.compounds[step], chain, at)
        if here is False or step == 0:
            return here
        combinator = self.combinators[step - 1]
        if combinator in "+~":
            return Maybe.all([here, self.walk(step - 1, chain, at, sibling=True)])
        if combinator == ">":
            return Maybe.all([here, at > 0 and self.walk(step - 1, chain, at - 1, sibling=False)])
        return Maybe.all([here, Maybe.any(self.walk(step - 1, chain, up, sibling=False) for up in range(at - 1, -1, -1))])

    def fits(self, compound, chain, at):
        element, answers = chain[at], []
        for part in self.parts(compound):
            if part == "*":
                continue
            if part.startswith("::"):
                return False  # the rule is about a pseudo-element, not the element itself
            if part.startswith("#"):
                answers.append(element.attrs.get("id") == part[1:])
            elif part.startswith("."):
                answers.append(part[1:] in element.classes)
            elif part.startswith("["):
                answers.append(self.attr(part, element))
            elif part.startswith(":"):
                answers.append(self.pseudo(part, chain, at))
            else:
                answers.append(part.lower() == element.tag)
        return Maybe.all(answers)

    @classmethod
    def attr(cls, part, element):
        name, op, value = cls.ATTR.fullmatch(part).groups()
        have = element.attrs.get(name.lower())
        if have is None or not op:
            return have is not None
        tests = {"=": have == value, "~=": value in have.split(), "|=": have == value or have.startswith(value + "-"),
                 "^=": have.startswith(value), "$=": have.endswith(value), "*=": value in have}
        return tests[op]

    def pseudo(self, part, chain, at):
        name, _, argument = part[1:].partition("(")
        if name in self.LISTS and name != "has":
            answer = Maybe.any(one.reaches(chain, at) for one in self.list(argument[:-1]))
            return Maybe.negate(answer) if name == "not" else answer
        if name == "root":
            return at == 0
        # A state the element may come to (STATES), or a pseudo-class this reading does not know (`:has`, `:first-child`): may be.
        return None

    def weight(self):
        """(ids, classes, types) as the cascade weighs the selector: a list pseudo-class as its heaviest argument, `:where` as nothing."""
        total = [0, 0, 0]
        for compound in self.compounds:
            for part in self.parts(compound):
                name = part[1:].partition("(")[0] if part.startswith(":") and not part.startswith("::") else ""
                if name in self.LISTS:
                    if name != "where":
                        inner = max((one.weight() for one in self.list(part[len(name) + 2:-1])), default=(0, 0, 0))
                        total = [a + b for a, b in zip(total, inner)]
                elif part.startswith("#"):
                    total[0] += 1
                elif part.startswith((".", "[")) or name:
                    total[1] += 1
                elif part != "*":
                    total[2] += 1
        return tuple(total)

    def subject(self):
        return self.compounds[-1]


class Sheet:
    """A stylesheet at rest — its @media and @container blocks left out — as its rules in order: (selector, {property: value})."""

    def __init__(self, path):
        text = path.read_text(encoding="utf-8")
        for at in ("media", "container", "supports"):
            text, _blocks = CssRules.split(text, at)
        self.name = path.name
        self.rules = []
        for head, body in CssRules.RULE.findall(re.sub(r"/\*.*?\*/", "", text, flags=re.S)):
            if head.strip().startswith("@") or all(re.fullmatch(r"\s*(from|to|[\d.]+%)\s*", one) for one in head.split(",")):
                continue  # an at-rule's own block, or a step of @keyframes
            said = {}
            for part in body.split(";"):
                if ":" in part:
                    name, _, value = part.partition(":")
                    said[name.strip().lower()] = value.strip().lower()
            for selector in Selector.list(head):
                self.rules.append((selector, said))

    def reaching(self, chain, states):
        """The rules whose selector reaches the chain's last element: at rest those that surely do, and with `states` those too that
        may — in a state the element comes to (`:hover`, `:focus`), or by a pseudo-class this reading does not know."""
        return [(selector, said) for selector, said in self.rules if selector.reaches(chain) in ((True, None) if states else (True,))]


# The marks in the repository's head on /hf, as the stand drew them on 2026-12-20 (the picker open; long attributes left out).
ABOVE = tuple(Element(tag) for tag in (
    '<html lang="ru" data-theme="dark">',
    '<body data-t-page="hf" data-t-state="ready" aria-busy="false">',
    '<main class="hfp" id="hfPage">',
    '<section class="hfp-repo" id="hfRepo" data-t="hf-repo" aria-live="polite">',
    '<header class="hfp-repo-head">',
    '<div class="hfp-engine-row">',
))
BOX = Element('<div class="fit-chips" data-t="hf-fits" data-t-id="Qwen3-8B-GGUF">')
CHIP = Element('<span class="fit-chip is-auto" data-t="model-fit" data-t-id="Qwen3-8B-GGUF:E1" data-t-state="auto">')
POP = Element('<div class="fit-pop" data-fit-pop="Qwen3-8B-GGUF" data-t="model-fit-pop" data-t-id="Qwen3-8B-GGUF">')
LIST = Element('<div class="fit-pop-list" role="group">')
PARTS = {
    "the marks' box": ABOVE + (BOX,),
    "a chip": ABOVE + (BOX, CHIP),
    "a chip's ×": ABOVE + (BOX, CHIP, Element(
        '<button type="button" class="fit-chip-x" data-fit-set="E1" data-fit-for="Qwen3-8B-GGUF" data-fit-to="off" data-t="model-fit-off">')),
    "«+ Engine ID ▾»": ABOVE + (BOX, Element(
        '<button type="button" class="fit-chip is-add" data-fit-add="Qwen3-8B-GGUF" data-t="model-fit-add" aria-expanded="true">')),
    "the picker": ABOVE + (BOX, POP),
    "the picker's search": ABOVE + (BOX, POP, Element(
        '<input type="search" class="fit-pop-search" data-fit-search="Qwen3-8B-GGUF" autocomplete="off">')),
    "the picker's list": ABOVE + (BOX, POP, LIST),
    "a row of the picker": ABOVE + (BOX, POP, LIST, Element(
        '<button type="button" class="fit-pop-row" data-fit-set="E2" data-fit-for="Qwen3-8B-GGUF" data-fit-to="on" data-t="model-fit-pick" aria-pressed="false">')),
    "a marked row of the picker": ABOVE + (BOX, POP, LIST, Element(
        '<button type="button" class="fit-pop-row is-on" data-fit-set="E1" data-fit-for="Qwen3-8B-GGUF" data-fit-to="off" data-t="model-fit-pick" aria-pressed="true">')),
}


def own(selector):
    """A rule of the marks themselves: its subject names a class of model-fits.js (`.fit-…`), not an element of a page."""
    return re.search(r"\.fit-[\w-]", selector.subject()) is not None


def main():
    row, search = PARTS["a row of the picker"], PARTS["the picker's search"]
    # The reading itself first: a guard that cannot go red is decoration.
    check(Selector(".hfp button").reaches(row) is True, "the reading: `.hfp button` must reach a row of the picker")
    check(Selector(".hfp-tabs button").reaches(row) is False, "the reading: `.hfp-tabs button` must not reach a row of the picker")
    check(Selector(".hfp button:not(:where(.fit-chips *))").reaches(row) is False,
          "the reading: `:not(:where(.fit-chips *))` must leave out a row inside the marks' box")
    check(Selector('.hfp input[type="checkbox"]').reaches(search) is False, "the reading: a checkbox's rule must not reach the search")
    check(Selector(".hfp > section > header button").reaches(row) is True, "the reading: `>` must step to the parent")
    check(Selector(".hfp > header button").reaches(row) is False, "the reading: `>` must hold to the parent alone")
    check(Selector(".hfp button:focus-visible").reaches(row) is None, "the reading: a state must be taken as may come")
    check(Selector(".hfp button:not(:where(.fit-chips *))").weight() == (0, 1, 1), "the reading: `:where` must weigh nothing")
    check(Selector(":is(.fit-chip, .fit-pop-row):focus-visible").weight() == (0, 2, 0), "the reading: `:is` weighs its heaviest")

    base, page = Sheet(ROOT / "static/css/base.css"), Sheet(ROOT / "static/css/hf-page.css")
    taken = {}  # (part, where, the page's rule, base.css's rule) -> the properties the page's rule takes, each told once
    for name, chain in PARTS.items():
        for states in (False, True):
            where = "in a state (:hover, :focus…)" if states else "at rest"
            looks = [(selector, said) for selector, said in base.reaching(chain, states) if own(selector)]
            check(bool(looks), f"{name}: base.css has no rule of the marks for it — the parts above are out of date with model-fits.js")
            given = {}
            for selector, said in looks:
                for prop, value in said.items():
                    if prop not in given or selector.weight() >= given[prop][0].weight():
                        given[prop] = (selector, value)
            for selector, said in page.reaching(chain, states):
                for prop, value in said.items():
                    if prop not in given:
                        continue
                    theirs, their_value = given[prop]
                    important = value.endswith("!important") and not their_value.endswith("!important")
                    if important or selector.weight() >= theirs.weight():
                        told = any(prop == one for (part, _w, mine, own_rule), props in taken.items()
                                   if (part, mine, own_rule) == (name, selector.text, theirs.text) for one, _value in props)
                        if not told:
                            taken.setdefault((name, where, selector.text, theirs.text), []).append((prop, value))
    for (name, where, mine, theirs), props in taken.items():
        check(False, f"{name}, {where}: hf-page.css `{mine}` {Selector(mine).weight()} takes [{'; '.join(f"{prop}: {value}" for prop, value in props)}] from base.css "
                     f"`{theirs}` {Selector(theirs).weight()} — the marks wear one look on every page: leave them out of the page's rule")

    if FAILURES:
        print("FAIL: the engine IDs' marks on /hf")
        for failure in FAILURES:
            print(" -", failure)
        return 1
    print(f"OK: the engine IDs' marks keep base.css's look on /hf ({len(PARTS)} parts, {len(page.rules)} rules of hf-page.css read)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
