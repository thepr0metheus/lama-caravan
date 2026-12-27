#!/usr/bin/env python3
"""CI guard: every i18n key the UI asks for must actually be defined.

check_messages_i18n.py compares the LANGUAGES against each other — it proves
they agree, not that they cover what the code asks for. So a new panel could
ship calling nine keys that exist nowhere, the guard stayed green, and the UI
rendered its own key names as labels. That happened; this closes it.

t() falls back to the key, so a miss is cosmetic rather than fatal — which is
exactly why nothing caught it. Cosmetic and invisible is still shipped-broken.

Three lookup routes, because the UI has three:

  1. t("key") in the static JS            → static/js/i18n/en.js (+ tours)
  2. [data-i18n*] in the static HTML       → the same dictionary, resolved by
     applyLanguage(); this route was UNCHECKED until a mistyped
     data-i18n-aria showed what that costs — an aria-label whose value is the
     key itself, which a screen reader then reads aloud, letter salad and all.
     A missed [data-i18n] is at least visible on screen; a missed name is only
     audible, and only to the people least able to work around it.
  3. hfT("key") and this.t("key") in static/js/hf-*.js → the /hf page's OWN
     HFS table in static/js/hf-text.js, a separate dictionary that
     predates the shared one. Inside those modules `t(` is HfText.t, so they
     are checked against HFS and never against the shared dictionary.

The HFS table is also checked whole: every app language carries exactly the
keys of `en` with the same {placeholders}, translated by the same rules
check_messages_i18n.py holds the shared dictionary to. Nothing else reads it,
and a language missing a key would quietly show English on that one line.

The words the rule of "time left" asks (static/js/pace-rule.js, `say("moveEtaMinutes", …)`)
are held to a fourth account: the board words them from the shared dictionary, /hf from its
own table, and the rule hands the word over by name, so no t("…") or hfT("…") call names
it. Each must exist in both tables, and /hf must say what the shared dictionary says, in
every language: one wait must not read two ways on two screens.

The models page's words that /hf says too are held to the same account. Their keys in the
/hf table carry the models page's own names (`mdl…`: the owner's comment on a model, which
/hf writes and /models shows, 2026-11-08): each must exist in the shared dictionary and read
the same there, language by language — one comment must not be called two things. Words the
shared pages say that /hf copies under the same key (COPIED_WORDS: the /quants link, issue
#17) are held to the same account.

The runner registry's names are held to it too (issue #23): the engine badges draw their
names from the registry's label keys, and /hf words them from its own table. The keys are
read off the registry itself, so a runner added tomorrow is held to the same account — its
name must be in the /hf table and read what the shared dictionary says, language by language.

So are the words of the bar on /hf (issue #106, #772): /hf words its bar by the keys the bar
itself names (hf-page.js). Five of the eight icons had no hover there while the table named
three, and the way back and the way out of the account stood in English in every language. The
keys are read off static/hf.html, the bar as scripts/gen_header.py made it: every page icon
must name a hover, and every key a text of the bar or a hover names must be in the /hf table
and read what the shared dictionary says, language by language.

An error is said by its `message`, which is made in the reader's language where it is made (static/js/utils.js,
`ApiRefusal`, `NoAnswer`). `String(error)` puts the English word «Error:» before those words: a dozen presses did so in
every language (issue #787), so the guard refuses it in the pages' modules.

The words a page holds in its own HTML for a key are the English dictionary's (`FirstWords`,
issue #787): they are what a person reads until the dictionary comes. Nobody held them, and
five notes and three hovers of the board told of things that had changed since: that the
scout installs on Linux only, that a command is given «the assembly's reserved port».

Dynamic keys (t(someVar), t(`x${y}`)) cannot be checked and are skipped: this
looks only at plain string literals.
"""
import html
import json
import re
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_messages_i18n import NON_LATIN, DroppedLetters, LoneForm, LooseUnits, untranslated  # noqa: E402
from _rust_source import RustSource  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
EN = ROOT / "static" / "js" / "i18n" / "en.js"
# Long-form tour texts deliberately live apart from the short UI strings, but
# they resolve through the same t() — so both files define the known set.
TOURS = ROOT / "static" / "js" / "onboarding-strings.js"
JS_DIRS = [ROOT / "static" / "js", ROOT / "static"]

HF = ROOT / "static" / "js" / "hf-text.js"
LANGS_SRC = ROOT / "static" / "js" / "i18n-data.js"
PACE_RULE = ROOT / "static" / "js" / "pace-rule.js"
HF_PAGE = ROOT / "static" / "hf.html"
#: The bar's list of pages on /hf, and a page icon in it: its id, its attributes and what it holds.
BAR = re.compile(r'<header class="topbar".*?</header>', re.S)
#: A text of the bar with a key of its own. The tour's button is worded with the tour, by the tour's own words (hf-tour.js).
BAR_TEXT = re.compile(r'<\w+((?:\s[^<>]*)?)\sdata-i18n="([A-Za-z]\w*)"')
TOUR_BUTTON = 'id="obBtnLabel"'
BAR_PAGES = re.compile(r'<nav id="headerPages".*?</nav>', re.S)
BAR_ICON = re.compile(r'<(a|button) id="([\w-]+)" class="topbar-page"([^>]*)>(.*?)</\1>', re.S)

# A literal key, and NOT the head of a built one: t("period_" + n) is dynamic
# and unknowable from here, so the trailing `+` disqualifies the match.
CALL = re.compile(r'\bt\(\s*"([A-Za-z][\w.]*)"(?!\s*\+)')
HF_CALL = re.compile(r'\bhfT\(\s*"([A-Za-z][\w.]*)"(?!\s*\+)')
#: A phrase the rule of "time left" asks for by name: say("moveEtaMinutes", …).
SAY_CALL = re.compile(r'\bsay\(\s*"([A-Za-z]\w*)"')
#: The prefix of the models page's words: a key of the /hf table that carries it is the models page's word, copied.
MODELS_WORD = "mdl"
#: The prefix of the words of the engine IDs' marks (issue #720): a key of the /hf table that carries it is the shared word, copied —
#: the chips and the picker stand on /models, the machine page and /hf, and one mark must not read two ways.
MARKS_WORD = "fit"
#: Other words of the shared pages that /hf copies under the same key: the link to /quants stands on
#: /models, the machine page and /hf (issue #17) — one question must not read three ways on three screens.
#: The engine badges' label (issue #23) stands on the same three screens.
COPIED_WORDS = {"quantsHelpLink", "modelEnginesTitle", "modelDiskWorkLabel",
                # a file some parts of which are missing, as the quant step of a machine's page says it (issue #772)
                "machineBuildParts",
                # the disk card /hf draws with the same rule as /models (issue #25)
                "storeLocalName", "storeStateOk", "storeStateLowSpace", "storeStateReadOnly",
                "storeStateForeign", "storeStateNotMounted", "storeStateMissing", "storeStateUnknown",
                "mdlFreeOf", "mdlPercentFull",
                # the units of a size, as every other page writes them (issue #794)
                "unitMB", "unitGB", "unitTB"}
#: The /hf page's strings whose number is never one: a word may stand after it in its one form.
HF_SEVERAL = {
    "hfFetchNewMore": "asked of a row that holds several files",
    "dlInterruptedFiles": "said where several files are left; for the only one there is dlInterrupted",
}
PLACEHOLDER = re.compile(r"\{\w+\}")
#: /hf words that are the same in every language by design: names, units.
HF_SAME_EVERYWHERE = {
    "sortOlb",                 # "Open LLM" — the leaderboard's name
    "benchDescOpenLlmAvg",     # the leaderboard's name and its benchmark list
    "runnerStrataDs",          # "Strata · DeepSeek" — two products' own names (issue #23)
}
# Keys defined in the en block — the canonical set; the other guard proves the
# rest match it.
DEF = re.compile(r'^\s{4}([A-Za-z][\w]*)\s*:', re.M)
# Every attribute applyLanguage() turns into text or a name. Keep this in step
# with static/js/i18n.js — an attribute added there and forgotten here is an
# unchecked lookup, which is the hole this half of the guard exists to close.
# [data-fieldhelp] is deliberately absent: its values are raw env-var names
# looked up in a different table, with the key itself as the intended fallback.
I18N_ATTRS = ("data-i18n", "data-i18n-placeholder", "data-title-i18n",
              "data-i18n-tip", "data-i18n-aria")
# A hover may name several keys, apart by a space (static/js/title-words.js, issue #76: a page's icon in the bar says its label,
# then what the page is for): every one of them is looked up. Read as one word, such a value matched nothing, and its keys went
# unchecked.
ATTR = re.compile(r'\b(' + "|".join(I18N_ATTRS) + r')="([A-Za-z][\w.]*(?: [A-Za-z][\w.]*)*)"')


ERROR_AS_TEXT = re.compile(r'\bString\(\s*(?:e|err|error|reason)\s*\)')


def check_error_words() -> list:
    """The places that print an error whole, with its English «Error:», instead of its `message`."""
    said = []
    for path in sorted((ROOT / "static" / "js").glob("*.js")):
        text = path.read_text(encoding="utf-8")
        said += [f"{path.relative_to(ROOT)}:{text.count(chr(10), 0, m.start()) + 1} says {m.group(0)}: an error is said by its `message`"
                 for m in ERROR_AS_TEXT.finditer(text)]
    return said


def check_lang_wiring() -> list:
    """Every page that offers a language picker must say what to repaint.

    i18n.js used to answer that itself, by importing the BOARD's renderAll()
    and calling it everywhere. On the two pages that have no board that threw
    — `state` is null there — so switching language left the page half
    translated and put an uncaught error in the console. Two rules keep it
    from coming back:

      1. i18n.js must not import a page's renderer. It is shared by all of
         them; the moment it knows about one, it is guessing about the rest.
      2. A page that calls setupLangSelect() must also call onLangChange().
         Forgetting it is silent: attribute text still updates, and anything
         the page builds with t() into innerHTML quietly keeps the old
         language until the next refresh.
    """
    problems = []
    src = (ROOT / "static" / "js" / "i18n.js").read_text(encoding="utf-8")
    for m in re.finditer(r'^import .*? from "\./([\w-]+)\.js";', src, re.M):
        if m.group(1) in ("topology-render", "polling", "models-page",
                          "system-page", "main"):
            problems.append(
                f"i18n.js imports ./{m.group(1)}.js — a shared module must not "
                f"reach into a page's renderer; register it with onLangChange()")
    for path in sorted((ROOT / "static" / "js").glob("*.js")):
        text = path.read_text(encoding="utf-8")
        if "setupLangSelect()" not in text or path.name == "i18n.js":
            continue
        if "onLangChange(" not in text:
            problems.append(
                f"{path.relative_to(ROOT)} offers the language picker but never "
                f"calls onLangChange() — anything it renders with t() will keep "
                f"the old language")
    return problems


def hf_blocks(hf_text):
    """The HFS table's language blocks: code → {key: text}."""
    table = re.search(r"^const HFS = \{\n(.*?)^\};", hf_text, re.S | re.M)
    if not table:
        return {}
    blocks = {}
    for m in re.finditer(r"^  (\w+): \{\n(.*?)^  \},", table.group(1), re.S | re.M):
        blocks[m.group(1)] = {k: json_text(v) for k, v in re.findall(r'^\s{4}([A-Za-z]\w*):\s*("(?:[^"\\]|\\.)*"),?$', m.group(2), re.M)}
    return blocks


def json_text(literal):
    try:
        return json.loads(literal)
    except ValueError:
        return literal


def check_hf_table(blocks) -> list:
    """Every app language in HFS, with en's keys and en's placeholders."""
    langs = re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8"))
    en = blocks.get("en", {})
    problems = []
    if len(en) < 50:
        return [f"HFS: the en block parsed to only {len(en)} keys"]
    for code in langs:
        block = blocks.get(code)
        if block is None:
            problems.append(f"HFS: language `{code}` is missing")
            continue
        for key in sorted(set(en) - set(block)):
            problems.append(f"HFS.{code}: missing key {key}")
        for key in sorted(set(block) - set(en)):
            problems.append(f"HFS.{code}: unknown key {key} (not in en)")
        for key in sorted(set(en) & set(block)):
            if sorted(PLACEHOLDER.findall(en[key])) != sorted(PLACEHOLDER.findall(block[key])):
                problems.append(f"HFS.{code}.{key}: placeholders {sorted(PLACEHOLDER.findall(block[key]))} != en {sorted(PLACEHOLDER.findall(en[key]))}")
            verdict = code != "en" and untranslated(code, key, block[key], en[key], HF_SAME_EVERYWHERE)
            if verdict:
                problems.append(f"HFS.{code}.{key}: {verdict}")
            for pair in LooseUnits(code).findings(block[key], en[key]):
                problems.append(f"HFS.{code}.{key}: «{pair}» — a line may part them, write \\u00a0 between (#787)")
            lone = LoneForm.twice(block[key]) if code != "zh" else []  # Chinese has one form, and its brackets are brackets
            if code == "en" and key not in HF_SEVERAL:
                lone += LoneForm({"n", "total"}).plurals(block[key])
            for words in lone:
                problems.append(f"HFS.{code}.{key}: «{words}» in one form for every number — this table counts nothing, write «files: {{n}}» (#787)")
        if code != "en" and code not in NON_LATIN:
            for key, why in DroppedLetters(code, block, HF_SAME_EVERYWHERE).findings():
                problems.append(f"HFS.{code}.{key}: {why}")
    for code in sorted(set(blocks) - set(langs)):
        problems.append(f"HFS: language `{code}` is not an app language")
    return problems


def shared_block(code) -> dict:
    """One language of the shared dictionary: key → text, for the lines that hold one string."""
    text = (ROOT / "static" / "js" / "i18n" / f"{code}.js").read_text(encoding="utf-8")
    out = {k: json_text(v) for k, v in re.findall(r'^\s{2}([A-Za-z]\w*):\s*("(?:[^"\\]|\\.)*"),?$', text, re.M)}
    out.update({k: json_text(v) for k, v in re.findall(r'^\s{2}"([A-Za-z][\w.-]*)":\s*("(?:[^"\\]|\\.)*"),?$', text, re.M)})
    return out


def check_pace_words(blocks) -> list:
    """The phrases of the one rule of "time left" read the same on every screen.

    The rule asks `say("moveEtaMinutes", …)`. The board words it from the shared dictionary (pace.js), /hf from the
    table of its own (HfFormat.eta). A phrase one of them lacks shows its key as the label, and a phrase that differs
    puts the same wait in two wordings: both are found here, language by language. The keys are read off the rule, so
    a phrase it learns tomorrow is held to the same account."""
    keys = sorted(set(SAY_CALL.findall(PACE_RULE.read_text(encoding="utf-8"))))
    if not keys:
        return ['pace-rule.js: no say("…") call found, so the guard would read nothing']
    problems = []
    for code in re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8")):
        shared, own = shared_block(code), blocks.get(code, {})
        for key in keys:
            if key not in shared:
                problems.append(f"i18n/{code}.js: no `{key}`, which pace-rule.js asks for")
            elif key not in own:
                problems.append(f"HFS.{code}: no `{key}`, which pace-rule.js asks for")
            elif shared[key] != own[key]:
                problems.append(f"HFS.{code}.{key}: says {own[key]!r}, the shared dictionary says {shared[key]!r}")
    return problems


def check_models_words(blocks) -> list:
    """The shared pages' words that /hf says too read the same on both screens.

    /hf writes the owner's comment that /models shows (static/js/hf-comments.js), and names it and its box with the models
    page's words, copied into its own table under the same keys (`mdl…`). A copy that drifts calls one comment two things
    on two screens; a key the shared dictionary does not have is no copy of anything. Both are found here, language by
    language; a language's own block missing the key is check_hf_table's to say. COPIED_WORDS holds the same account for
    words that are not the models page's own (the /quants link, issue #17), MARKS_WORD for the engine IDs' marks (#720)."""
    keys = sorted(key for key in blocks.get("en", {}) if key.startswith((MODELS_WORD, MARKS_WORD)) or key in COPIED_WORDS)
    problems = []
    for code in re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8")):
        shared, own = shared_block(code), blocks.get(code, {})
        for key in keys:
            if key not in shared:
                problems.append(f"i18n/{code}.js: no `{key}`, which the /hf table copies from the shared dictionary")
            elif key in own and shared[key] != own[key]:
                problems.append(f"HFS.{code}.{key}: says {own[key]!r}, the shared dictionary says {shared[key]!r}")
    return problems


def check_engine_names(blocks) -> list:
    """The runner registry's names read the same on /hf as on the shared pages (issue #23).

    The engine badges draw their names from the registry's label keys, and /hf words them from its own table. The keys are read off the
    registry itself, so a runner added tomorrow is held to the same account: its name must be in the /hf table, and read what the shared
    dictionary says, language by language. A name missing shows the key itself on /hf; a name that differs calls one engine two things on
    two screens. A registry the guard can no longer read is a failure, for then it has stopped looking at anything. A runner whose row
    is its package's (engines/<id>/engine.toml, docs/engine-packages.md) names its key there, and is read there."""
    keys = set()
    for _, lines in RustSource.files("admin/src/domain/runner"):
        keys.update(re.findall(r'label_key:\s*"([^"]+)"', "\n".join(lines)))
    for package in sorted((ROOT / "engines").glob("*/engine.toml")):
        label = tomllib.loads(package.read_text(encoding="utf-8")).get("words", {}).get("label_key")
        if label:
            keys.add(label)
    if not keys:
        return ["the runner registry no longer names a label key: this guard is looking at nothing"]
    problems = []
    for code in re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8")):
        shared, own = shared_block(code), blocks.get(code, {})
        for key in sorted(keys):
            if key not in shared:
                problems.append(f"i18n/{code}.js: no `{key}`, which the runner registry names")
            elif key not in own:
                problems.append(f"HFS.{code}: no `{key}`, which the engine badges word from the registry")
            elif shared[key] != own[key]:
                problems.append(f"HFS.{code}.{key}: says {own[key]!r}, the shared dictionary says {shared[key]!r}")
    return problems


def check_bar_words(blocks) -> list:
    """The bar on /hf speaks as the other pages' bar does: its texts (issue #772), and every icon names its page in its hover (issue #106).

    The bar is one template (scripts/gen_header.py); with the bar tight its icons are all that stands of it, the label in the hover
    (issue #76). /hf words the bar by the keys the bar names from its own table, not from the shared dictionary (hf-page.js):
    a key that table lacks shows the key itself, and an icon that names no hover shows none. The keys are read off static/hf.html, so a
    word the bar gains tomorrow is held to the same account. A bar the guard can no longer read is a failure, for then it looks at nothing."""
    page = HF_PAGE.read_text(encoding="utf-8")
    bar, pages = BAR.search(page), BAR_PAGES.search(page)
    icons = BAR_ICON.findall(pages.group(0)) if pages else []
    keys = [key for before, key in BAR_TEXT.findall(bar.group(0)) if TOUR_BUTTON not in before] if bar else []
    if not icons or not keys:
        return ["static/hf.html: no page icon found in its bar (#headerPages), or no text with a key: this guard is looking at nothing"]
    problems = []
    for _, ident, attrs, _ in icons:
        said = re.search(r'data-title-i18n="([^"]*)"', attrs)
        hover = said.group(1).split() if said else []
        if not hover:
            problems.append(f"static/hf.html: the page icon #{ident} says nothing in its hover")
        keys += hover
    for code in re.findall(r'code: "(\w+)"', LANGS_SRC.read_text(encoding="utf-8")):
        shared, own = shared_block(code), blocks.get(code, {})
        for key in dict.fromkeys(keys):
            if key not in own:
                problems.append(f"HFS.{code}: no `{key}`, which the bar of hf.html names: the bar there would show the key, or no hover")
            elif key in shared and shared[key] != own[key]:
                problems.append(f"HFS.{code}.{key}: says {own[key]!r}, the shared dictionary says {shared[key]!r}")
    return problems


class FirstWords:
    """What a page says of a key in its own HTML, before static/js/i18n.js writes it in the reader's language."""

    #: An element with its attributes and the text up to the next tag.
    ELEMENT = re.compile(r'<[a-z][\w-]*((?:\s+[\w:-]+(?:="[^"]*")?)*)\s*/?>([^<]*)')
    ATTRIBUTE = re.compile(r'([\w:-]+)="([^"]*)"')
    #: What applyLanguage() writes from each attribute: the text of the element ("") or the attributes named here.
    WRITTEN = {"data-i18n": ("",), "data-i18n-placeholder": ("placeholder",), "data-title-i18n": ("title", "aria-label"),
               "data-i18n-tip": ("aria-label",), "data-i18n-aria": ("aria-label",)}
    #: An icon or a link written in a sentence (`[[page|URL]]`, i18n-data.js): the page's own text holds the word alone.
    MARK = re.compile(r"\[\[[^|\]]*\|([^\]]*)\]\]")

    def __init__(self, words: dict):
        self.words = words
        self.seen = 0

    @staticmethod
    def _flat(text: str) -> str:
        return " ".join(html.unescape(text).split())

    def _said(self, keys: str) -> str:
        """The dictionary's words of `keys`, joined as static/js/title-words.js joins a hover of several."""
        return self._flat(" — ".join(dict.fromkeys(self.MARK.sub(r"\1", self.words[key]) for key in keys.split(" "))))

    def of_page(self, name: str, text: str) -> list:
        """The words of one page that are not the dictionary's."""
        problems = []
        bar = BAR.search(text)
        for found in self.ELEMENT.finditer(text):
            has = dict(self.ATTRIBUTE.findall(found.group(1)))
            for asks, places in self.WRITTEN.items():
                # A key the shared dictionary has not is the tour's own, or an unknown one, which the lookup above names.
                if not all(key in self.words for key in has.get(asks, "?").split(" ")):
                    continue
                for place in places:
                    # The short name of a bar's icon is its label alone, by the template's own rule (gen_header.py, initial_name).
                    if place == "aria-label" and asks == "data-title-i18n" and bar and bar.start() <= found.start() < bar.end():
                        continue
                    held = self._flat(has.get(place, "") if place else found.group(2))
                    self.seen += 1
                    if held and held != self._said(has[asks]):
                        line = text.count("\n", 0, found.start()) + 1
                        problems.append(f"{name}:{line} {place or 'text'} of `{has[asks]}`: the page says {held[:90]!r}, "
                                        f"the English dictionary {self._said(has[asks])[:90]!r}")
        return problems

    def problems(self) -> list:
        """Every page's. None looked at is a failure: the pages name their words another way now."""
        found = [problem for path in sorted((ROOT / "static").glob("*.html"))
                 for problem in self.of_page(f"static/{path.name}", path.read_text(encoding="utf-8"))]
        return found or ([] if self.seen else ["no word of a page with a key was found: this guard is looking at nothing"])


class BareUnits:
    """A unit the code of the pages writes after a figure by itself (issue #794): the page then says «8 t/s» in every language. The words of the units are
    rows of the dictionaries, and static/js/units.js says them: `Units.say(8, "t/s")`, `Units.age(45, "second")`.

    Seen: a template that writes a unit after its figure (`${n} GB`, `${n}ms`, `</b> req`), a string of a unit after a space (`" GB"`) and a unit
    as a value of its own (`unit = "GB"`). Not seen: a unit of one letter as such a value, which is the «s» of an English plural more often.
    """

    MODULE = "units.js"
    ROWS = re.compile(r"static ROWS = \{(.*?)\};", re.S)
    ROW = re.compile(r'"?([\w/]+)"?: "unit\w+"')
    #: The words of a length of time that stand right beside the figure in English. Intl has them (`Units.age`), so they are no rows.
    TIMES = {"m", "h", "d"}
    #: What a browser reads and no person does: a style, and the hours asked of the controller.
    UNREAD = re.compile(r'style="[^"]*"|(?:animation-\w+:|setProperty\(|[?&]range=).*')
    #: Texts of the pages: the /hf page's table, held to its account above, and the tours.
    TABLES = {"hf-text.js", "onboarding-strings.js", "i18n-data.js"}
    #: Two letters that read as a unit and are none.
    NAMES = {("hardware-chip.js", "TB"): "the mark of a Thunderbolt port"}

    def __init__(self, folder: Path):
        self.folder = folder
        source = folder / self.MODULE
        rows = self.ROWS.search(source.read_text(encoding="utf-8")) if source.exists() else None
        self.units = set(self.ROW.findall(rows.group(1))) if rows else set()
        either = "|".join(sorted(map(re.escape, self.units | self.TIMES), key=len, reverse=True))
        tight = "|".join(sorted((unit for unit in self.units | self.TIMES if unit in self.TIMES or unit in {"s", "ms", "W"}), key=len, reverse=True))
        value = "|".join(re.escape(unit) for unit in sorted(self.units) if len(unit) > 1)
        space = r"(?: |\u00a0|\\u00a0)"
        self.marks = [re.compile(rf"(?:\}}|</\w+>){space}({either})(?:/\w+)?(?![\w/=-])"), re.compile(rf"\}}({tight})(?![\w:;(/=-])"),
                      re.compile(rf'"{space}({either})(?:/s)?(?![\w/=-])'), re.compile(rf'[=?:|+] "({value})"(?!:)')]

    def of_module(self, name: str, text: str) -> list:
        found = []
        for number, line in enumerate(text.splitlines(), 1):
            code = "" if line.lstrip().startswith(("//", "*", "/*")) else self.UNREAD.sub("", line.split(" // ")[0])
            for hit in (hit for mark in self.marks for hit in mark.finditer(code)):
                if (name, hit.group(1)) not in self.NAMES:
                    found.append(f"static/js/{name}:{number}: «{hit.group(0).strip()}»")
        return found

    def problems(self) -> list:
        """Every module's. No unit read off units.js is a failure: the rule would look for nothing."""
        if not self.units:
            return [f"static/js/{self.MODULE}: no `static ROWS` with the units found: this guard is looking at nothing"]
        return [found for path in sorted(self.folder.glob("*.js")) if path.name not in self.TABLES and path.name != self.MODULE
                for found in self.of_module(path.name, path.read_text(encoding="utf-8"))]


def main() -> int:
    # English is its own module since the split — and it is still the canonical
    # set, because t() falls back to it for every key another language lacks.
    if not EN.exists():
        print(f"cannot find {EN}", file=sys.stderr)
        return 1
    src = EN.read_text(encoding="utf-8")
    known = set(re.findall(r'^\s{2}([A-Za-z][\w]*)\s*:', src, re.M))
    known |= set(re.findall(r'^\s{2}"([A-Za-z][\w.-]*)"\s*:', src, re.M))
    # fieldHelp lives one level deeper and is looked up by its own helper.
    known |= set(re.findall(r'^\s{4}([A-Za-z][\w]*)\s*:', src, re.M))
    if TOURS.exists():
        tsrc = TOURS.read_text(encoding="utf-8")
        known |= set(re.findall(r'^\s{2}([A-Za-z][\w]*)\s*:', tsrc, re.M))

    # The /hf page carries its own table. Calls are checked against its `en`
    # block; check_hf_table() proves the other nineteen carry the same keys.
    if not HF.exists():
        print(f"cannot find {HF}", file=sys.stderr)
        return 1
    blocks = hf_blocks(HF.read_text(encoding="utf-8"))
    if "en" not in blocks:
        print("cannot find the en block of the HFS table in static/js/hf-text.js", file=sys.stderr)
        return 1
    hf_known = set(blocks["en"])
    hf_modules = sorted((ROOT / "static" / "js").glob("hf-*.js"))

    missing = {}
    checked = 0

    def note(key, where, pool):
        nonlocal checked
        checked += 1
        if key not in pool:
            missing.setdefault(key, []).append(where)

    for d in JS_DIRS:
        for path in sorted(d.glob("*.js")):
            if path.name == "i18n-data.js" or path in hf_modules:
                continue
            text = path.read_text(encoding="utf-8")
            rel = path.relative_to(ROOT)
            for m in CALL.finditer(text):
                note(m.group(1), f"{rel}:{text.count(chr(10), 0, m.start()) + 1}", known)
    for path in hf_modules:
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        for pattern, how in ((HF_CALL, "hfT"), (CALL, "HfText.t")):
            for m in pattern.finditer(text):
                note(m.group(1), f"{rel}:{text.count(chr(10), 0, m.start()) + 1} ({how})", hf_known)
    for path in sorted((ROOT / "static").glob("*.html")):
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        for m in ATTR.finditer(text):
            for key in m.group(2).split(" "):
                note(key,
                     f"{rel}:{text.count(chr(10), 0, m.start()) + 1} ({m.group(1)})",
                     known)

    wiring = check_lang_wiring() + check_error_words()
    table = check_hf_table(blocks)
    pace = check_pace_words(blocks) + check_models_words(blocks) + check_engine_names(blocks) + check_bar_words(blocks)

    if missing:
        print(f"i18n: {len(missing)} key(s) asked for but not defined:", file=sys.stderr)
        for key in sorted(missing):
            print(f"  - {key}  ({', '.join(missing[key][:3])})", file=sys.stderr)
        print("t()/[data-i18n*] keys go in every static/js/i18n/<lang>.js; "
              "hfT() keys go in the HFS table in static/js/hf-text.js", file=sys.stderr)
    if wiring:
        for problem in wiring:
            print(f"i18n wiring: {problem}", file=sys.stderr)
    if table:
        print(f"i18n /hf table: {len(table)} problem(s):", file=sys.stderr)
        for problem in table[:40]:
            print(f"  - {problem}", file=sys.stderr)
    if pace:
        print(f"i18n words /hf copies (time left, the models page, the registry's names, the bar): {len(pace)} problem(s):", file=sys.stderr)
        for problem in pace[:40]:
            print(f"  - {problem}", file=sys.stderr)
    first = FirstWords(shared_block("en"))
    stale = first.problems()
    if stale:
        print(f"i18n first words: {len(stale)} place(s) of a page say other words than static/js/i18n/en.js:", file=sys.stderr)
        for problem in stale[:40]:
            print(f"  - {problem}", file=sys.stderr)
    bare = BareUnits(ROOT / "static" / "js").problems()
    if bare:
        print(f"i18n units: {len(bare)} place(s) of the code write a unit in English for every language; let `Units` say it (static/js/units.js, #794):",
              file=sys.stderr)
        for problem in bare[:40]:
            print(f"  - {problem}", file=sys.stderr)
    if missing or wiring or table or pace or stale or bare:
        return 1
    print(f"i18n calls OK: {checked} lookups resolve — t(\"…\") in JS, "
          f"[data-i18n*] in HTML, hfT(\"…\") on /hf "
          f"({len(known)} shared keys + {len(hf_known)} hf keys defined, "
          f"the hf table whole in {len(blocks)} languages, {first.seen} first words of the pages are the dictionary's)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
