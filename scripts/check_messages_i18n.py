#!/usr/bin/env python3
"""CI guard: every en message key (and en fieldHelp entry) must exist in all
languages of static/js/i18n-data.js — AND must actually be translated. Key
presence alone let anglicized strings ship for months (Russian grammar with
English noun phrases inline, or verbatim en copies in latin-script locales),
so the guard now also flags untranslated content:
  - non-latin-script locales: values still containing 3+ consecutive latin
    words after stripping genuine identifiers (--flags, /paths, ALLCAPS,
    snake_case, product names);
  - latin-script locales: values that are verbatim copies of the en string
    (3+ words) — short labels and shared terms pass;
  - locales with diacritics: words written plain ("modele", "uebersetzt")
    that the same file writes right elsewhere (DroppedLetters).
English is held to two more rules with the rest: a number and its unit stand
together (LooseUnits, issue #787), and a word beside a number has the form that
number asks for, not one for all of them (LoneForm, issue #787).
Deliberate exceptions live in TRANSLATION_ALLOWLIST. And no language file may
write a key twice: the later line silently wins (duplicate_keys).

A string that counts (`{n, plural, one {# token} other {# tokens}}`, the one
rule of i18n-data.js Counting, issue #135) is read by that rule itself, run
in node, and held to the plural forms of ITS language (Intl.PluralRules):
every form the language has, and none it lacks — a form left out falls back
to `other` and reads as Russian «131 072 токенов», a wrong form nobody sees
(count_problems). A block the rule cannot read is shown as written; and a
count the English string makes, every language makes: a translation that
writes `{n}` bare shows the figure unformatted and its word in one form."""
import json
import re
import subprocess
import sys
import unicodedata
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, node_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "static" / "js" / "i18n-data.js"
LANG_DIR = ROOT / "static" / "js" / "i18n"

NON_LATIN = {"ru", "zh", "hi", "ar", "bn", "ja", "ko", "te", "mr", "ta", "ur"}

#: Russian is the only Cyrillic language here, so Cyrillic anywhere else is a leak.
_CYRILLIC_RE = re.compile(r"[\u0400-\u04FF]")

# Keys that are intentionally identical / partly English in every language.
TRANSLATION_ALLOWLIST = {
    "appAcronym",              # the LAMA CARAVAN acronym expansion — English by design
    "tmPromptGenTps",          # "prompt / gen t/s" — all identifiers, identical in latin locales
    "rtTitleOutputServer",     # "Output → server" — literally the same words in it/id
    "cloudNameGlm",            # "GLM Coding Plan" — the product's own name
    "cloudNameQwen",           # "Qwen Token Plan" — the product's own name
    "runnerStrataDs",          # "Strata · DeepSeek" — two products' own names
    "nodeHeatWords",           # "🌡 {temp} °C · {part}" — a mark, a figure, a unit and a placeholder: the same in every latin locale
}

# Identifiers that legitimately stay latin inside any translation. Only the
# named products and terms ignore case. The ALLCAPS alternative must not:
# under one re.IGNORECASE for the whole pattern, `[A-Z]{2,}` matched every
# latin word, every word was stripped before _ENG_PHRASE looked, and the
# english-phrase rule could never fire (found 2026-10-07; a whole English
# sentence in the Chinese table passed).
_IDENT_RE = re.compile(
    r"--[a-z0-9-]+|/[A-Za-z]\w*|\b[A-Z]{2,}[A-Za-z0-9_]*\b"
    r"|[a-z_]{2,}_[a-z_]+"
    r"|(?i:\b(llama\.cpp|llama-server|Jinja|vLLM|PyPI|HuggingFace|Hugging Face|OpenClaw"
    r"|OpenAI|OpenRouter|Ollama|Qwen[\w.]*|gemma[\w.-]*|deepseek[\w.-]*|caravan[\w-]*"
    r"|GGUF|VRAM|CUDA|RoPE|flash[- ]attention|Prometheus|nvidia[\w/.-]*|whisper"
    r"|faster-whisper|Docker|systemd|launchd|token(s)?|prompt|batch|slot(s)?|cloud"
    r"|repo id|Blackwell|checkpoint|safetensors|webui|web UI|Routing|small|default"
    r"|embeddings?|main|spill|max_tokens|FIFO|heartbeat|API|url|json|yaml|ini|Exa|MCP"
    # Names of other products' things, quoted as their owners write them: a
    # license, and a ChatGPT setting the operator has to find by its label.
    r"|Moonshine Community License|Device code authorization)\b)"
)
_ENG_PHRASE = re.compile(r"\b[A-Za-z]{3,}(\s+[A-Za-z']{2,}){2,}\b")   # 3+ latin words

# allMessages() rather than `messages`: since the split, i18n-data.js holds only
# English at import time and pulls the rest on demand. Loading all twenty is
# exactly what this guard is for and exactly what the page must never do.
#
# The counts of a string are read by the page's own rule (Counting.BLOCK and
# BRANCH), not by a second copy of it here: which var each block counts and
# which plural forms it names, and `bare`, the string with its blocks taken out:
# a ", plural," left there is one the rule does not read as a block. `forms` is
# what the language has, by Intl.
NODE_SNIPPET = r"""
import(process.argv[1]).then(async ({ LANGS, allMessages, Counting }) => {
  const messages = await allMessages();
  const out = {};
  for (const { code } of LANGS) {
    const m = messages[code] || {};
    const strings = {};
    for (const [k, v] of Object.entries(m)) if (typeof v === "string") strings[k] = v;
    const counts = {}, slots = {};
    for (const [k, v] of Object.entries(strings)) {
      // A translation may write a bare {n} as a plural with a figure. A one-word branch is not a placeholder.
      const plain = v.replace(Counting.BLOCK, (_, name, branches) => branches.includes("#") ? "{" + name + "}" : "");
      const names = [...plain.matchAll(/\{(\w+)\}/g)].map(match => match[1]);
      if (names.length) slots[k] = names;
      if (!v.includes(", plural,")) continue;
      const blocks = [...v.matchAll(Counting.BLOCK)].map(([, name, branches]) => ({ name, forms: [...branches.matchAll(Counting.BRANCH)].map((b) => b[1]) }));
      counts[k] = { blocks, bare: v.replace(Counting.BLOCK, "") };
    }
    out[code] = { strings, fieldHelp: m.fieldHelp || {}, counts, slots, forms: new Intl.PluralRules(code).resolvedOptions().pluralCategories };
  }
""" + emit("out") + """
});
"""


def count_problems(entry, en_counts):
    """Why the counts of one language would read wrong, [(key, why)] (issue #135).

    `entry` is the language as the node snippet reads it; `en_counts` the English
    counts. A block must name every plural form its language has and none it
    lacks — or ask «one or several», `=1` and `other`, where the word stands
    beside names and not beside the figure (issue #760); a ", plural," the
    page's rule does not read is shown as written; and a var the English string
    counts, this one counts too."""
    forms = set(entry["forms"])
    problems = []
    for key, counted in sorted(entry["counts"].items()):
        if ", plural," in counted["bare"]:
            problems.append((key, "plural-unread: блок не читается правилом Counting и встанет на страницу как написан"))
        for block in counted["blocks"]:
            named = set(block["forms"])
            if "=1" in named:
                if named != {"=1", "other"}:
                    problems.append((key, f"plural-exact {{{block['name']}}}: «=1» спрашивает «один или несколько», рядом с ним стоит other и ничего больше"))
                continue
            if forms - named:
                problems.append((key, f"plural-missing {{{block['name']}}}: нет форм {' '.join(sorted(forms - named))} — число в них возьмёт other"))
            if named - forms:
                problems.append((key, f"plural-foreign {{{block['name']}}}: у языка нет форм {' '.join(sorted(named - forms))}"))
    for key, counted in sorted(en_counts.items()):
        if key not in entry["strings"]:
            continue
        own = {block["name"] for block in entry["counts"].get(key, {}).get("blocks", [])}
        for block in counted["blocks"]:
            if block["name"] not in own:
                problems.append((key, f"plural-uncounted {{{block['name']}}}: английская строка считает его, эта — нет"))
    return problems


def untranslated(lang, key, value, en_value, allowlist=TRANSLATION_ALLOWLIST):
    """Why a value is not a translation, or None. Shared with the /hf table's
    guard (check_i18n_calls.py), which has an allowlist of its own."""
    if key in allowlist or not value:
        return None
    if en_value and en_value.startswith("{") is False and value == en_value:
        # verbatim en copy — flag for ANY locale when it's real prose
        if len(value) > 14 and len(value.split()) >= 3 and lang not in NON_LATIN:
            return "en-copy"
    if lang in NON_LATIN and _ENG_PHRASE.search(_IDENT_RE.sub(" ", value)):
        return "english-phrase"
    if lang != "ru" and _CYRILLIC_RE.search(value):
        # A Russian value left standing in another language's table. Neither
        # check above sees it: it is not latin words, and it is not a copy of
        # the en string — so `computeAuto: "авто"` sat in the Chinese table
        # until someone read the file by eye (found 2026-09-07). Russian is
        # the only Cyrillic language here, so anywhere else it is a leak.
        return "russian-leak"
    return None


#: Plain words that ARE words of their language although the file also writes their accented twin:
#: the rule in DroppedLetters would take them for dropped letters. Each with its reason; an entry
#: that stops being true is a lie, so the list holds only what the tables really contain. French and
#: Turkish, like the rules for other languages here (NON_LATIN, TONAL), wait for their tables: the owner
#: cut the list to six on 2026-11-01 and may widen it, and the rules are pinned on samples
#: (test_i18n_untranslated.py).
PLAIN_WORDS_ALLOWED = {
    "de": {
        "zahlt": "«die erste Anfrage zahlt den Preis» (fieldHelp.WARMUP): the present tense of «zahlen» (to pay), beside «zählt» (counts)",
    },
    "es": {
        "cuanto": "«en cuanto llegue»: the conjunction has no accent, «cuánto» is the question word",
        "cache": "the English word inside «KV-cache» and the spec type «ngram-cache»; Spanish is «caché»",
        "esta": "«Esta descarga» (HFS diskFitBody): the demonstrative «esta» (this), not the verb «está» (is)",
        "fallo": "«fallo al iniciar», «ningún fallo»: the noun «fallo» (a failure), not the verb «falló» (it failed)",
    },
    "fr": {
        "change": "«il change», the present tense, beside the participle «changé»",
        "configure": "«se configure», the present tense, beside «configuré»",
        "connecte": "«connecte», the present tense, beside «connecté»",
        "ferme": "«se ferme», the present tense, beside «fermé»",
        "refuse": "«refuse», the present tense, beside «refusé»",
        "supprime": "«supprime», the present tense, beside «supprimé»",
    },
    "tr": {
        "tensor": "a value of --split-mode as llama.cpp spells it: none, layer, row, tensor",
    },
}


class DroppedLetters:
    """Words a language file writes WITHOUT the letters its spelling needs, found by the file itself.

    The strings of six commits of 2026-08-15 to 08-18 (the NLLB and Seamless runners, the delete-port
    dialog and its "no key" box, the language chip, a loading-wait label) stood in seven tables with
    every diacritic dropped: German
    «uebersetzt», French «modele», Spanish «peticion», Portuguese «nao», Turkish «yalnizca»,
    Vietnamese «Ngon ngu cua van ban VAO». Nothing flagged them for two months: the key was there, the
    text was no copy of the English, and a plain Latin word is no English phrase. The file is the
    witness. It writes the same word right a hundred times beside the wrong one, so:

    * a plain word is DROPPED when its accented twin stands at least RATIO times as often. A language
      has real plain words that sit beside an accented one («mas»/«más» is no such pair, «ferme»/«fermé»
      is): there the plain word is the common one, or it is listed in PLAIN_WORDS_ALLOWED with its reason.
    * Vietnamese puts a tone mark on nearly every sentence and its plain syllables are real words
      («con», «thu», «chi»), so a twin proves nothing there. A value of SILENT_WORDS words or more with
      no letter beyond ASCII is a sentence written plain.

    Not looked at: placeholders, --flags, `code`, snake_case, paths, ALLCAPS (they are not the
    language's words).

    What it does not see, so nobody trusts it for more: a word the file writes right fewer than RATIO
    times (nothing to hold it against: German «aufgeloest»), a short Vietnamese label (4 words and
    fewer), the Spanish «¿» that dropped with the accents, and Italian «e» for «è» (both are words).
    On the 81 strings that were found by hand in 2026-10 it finds 63; a batch is what it is for.
    """

    #: How many times more often the accented twin must stand than the plain word.
    RATIO = 3
    MIN_LETTERS = 3
    SILENT_WORDS = 5
    #: Languages whose tone marks go on nearly every sentence: the silent rule, not the twin rule.
    TONAL = frozenset({"vi"})

    _SKIP = re.compile(r"\{[^}]*\}|--[\w-]+|`[^`]*`|\b\w+_\w+\b|https?://\S+|/[\w./-]+|\b[A-Z0-9]{2,}\w*\b")
    _WORD = re.compile(r"[^\W\d_]+")
    _GERMAN_SPELLED_OUT = str.maketrans({"ä": "ae", "ö": "oe", "ü": "ue", "ß": "ss"})

    def __init__(self, lang, strings, allowlist=TRANSLATION_ALLOWLIST):
        """`strings`: key → value of one language (fieldHelp entries as "fieldHelp.<name>")."""
        self.lang = lang
        self.allowed_words = PLAIN_WORDS_ALLOWED.get(lang, {})
        self.strings = {key: value for key, value in strings.items()
                        if isinstance(value, str) and key.rsplit(".", 1)[-1] not in allowlist}

    def findings(self):
        """[(key, why)], one per string that holds a dropped word, in key order."""
        return sorted(self._silent() if self.lang in self.TONAL else self._twins())

    def _words(self, value):
        words = self._WORD.findall(self._SKIP.sub(" ", value))
        # Turkish capital İ is "i" and the dotted form must not look accented.
        return [word.replace("İ", "i").lower() if self.lang == "tr" else word.lower() for word in words]

    def _ascii_forms(self, word):
        """How the word looks when its letters beyond ASCII are dropped; German also spells them out."""
        dropped = word.replace("đ", "d").replace("ı", "i")
        forms = {"".join(c for c in unicodedata.normalize("NFD", dropped) if not unicodedata.combining(c))}
        if self.lang == "de":
            forms.add(word.translate(self._GERMAN_SPELLED_OUT))
        return forms

    def _twins(self):
        plain, accented, where = Counter(), defaultdict(Counter), defaultdict(list)
        for key, value in self.strings.items():
            for word in self._words(value):
                if word.isascii():
                    plain[word] += 1
                    where[word].append(key)
                else:
                    for form in self._ascii_forms(word):
                        accented[form][word] += 1
        found = {}
        for word, times in plain.items():
            twins = accented.get(word)
            if not twins or len(word) < self.MIN_LETTERS or word in self.allowed_words:
                continue
            if sum(twins.values()) >= self.RATIO * times:
                right = twins.most_common(1)[0][0]
                for key in where[word]:
                    found.setdefault(key, set()).add(f"«{word}» for «{right}»")
        return [(key, "dropped-letters " + ", ".join(sorted(words))) for key, words in found.items()]

    def _silent(self):
        found = []
        for key, value in self.strings.items():
            words = [word for word in self._words(value) if len(word) > 1]
            if len(words) >= self.SILENT_WORDS and all(word.isascii() for word in words):
                found.append((key, f"dropped-letters: no tone mark in a sentence of {len(words)} words"))
        return found


class LooseUnits:
    """A number and its unit parted by a plain space (issue #787): in a narrow place «5» ends one line and «мин» begins the next.
    A no-break space keeps them together, written `\\u00a0` in the file, where a reader of the code sees it.

    A number is a placeholder, the `#` of a count or figures. A unit is known by its SIGN, a symbol or an abbreviation. Written
    out («5 minutes») it is a word of the sentence, and a line may break before it. Two kinds of word count as a unit only
    where the English string has a sign after the same number (WORDS):

    * the word of a language that has no sign for the unit: «5 分钟», «5 دقيقة»;
    * a sign that is a common word as well: the Russian «с» is the second and the preposition «with».
    """

    #: The signs every language of the pages writes alike, and the ones a language writes its own way. «req» and «tok» count requests and tokens.
    SIGNS = "B KB MB GB TB KiB MiB GiB MB/s GB/s MT/s Mbit/s Gbit/s t/s tok/s tokens/s ms s min h W °C %"
    OWN = {
        "en": "d req tok",
        "de": "Sek Min Std T Anfr Tok Tok/s Token/s Tokens/s",
        "es": "d sol tok",
        "ru": "Б КБ МБ ГБ ТБ КиБ МиБ ГиБ МБ/с ГБ/с МТ/с Мбит/с Гбит/с ток/с токена/с токенов/с мс мин ч дн Вт запр ток",
        "zh": "token/秒",
        "ar": "ب ك.ب م.ب غ.ب ت.ب م.ب/ث غ.ب/ث ميغابت/ث غيغابت/ث رمز/ث ث د س ي واط",
    }
    WORDS = {
        "ru": "с",
        "zh": "秒 分 分钟 小时 天 请求 Token",
        "ar": "كيبيبايت ميبيبايت ميغابايت غيغابايت جيجابايت مللي ث ثانية ثوانٍ دقيقة دقائق ساعة ساعات يوم أيام طلبات رموز",
    }
    #: The languages whose own sign never stands close to its number: «{total}с» is as wrong as «{total} с». English writes «45s», Chinese «5秒».
    APART = ("ru", "ar")
    _NUMBER = r"(\{\w+\}|#|(?<![A-Za-z0-9_.,])\d[\d.,]*)"

    def __init__(self, lang):
        self.signs = self._after_number(" ", f"{self.SIGNS} {self.OWN.get(lang, '')}")
        self.words = self._after_number(" ", self.WORDS[lang]) if lang in self.WORDS else None
        self.glued = self._after_number("", f"{self.OWN[lang]} {self.WORDS[lang]}") if lang in self.APART else None
        self.english = self._after_number("[ \u00a0]?", f"{self.SIGNS} {self.OWN['en']}")

    def _after_number(self, gap, units):
        """A number, `gap` and one of `units`, whole: «t/s» is not «t», and «分» begins other words than «分钟». An ideograph that follows
        a unit begins the next word all the same («5 秒后»), so only a letter that is none ends the match. An Arabic vowel mark is a letter's,
        though `\\w` leaves it out: «{name} يُنهي» begins no day."""
        either = "|".join(re.escape(unit) for unit in sorted(units.split(), key=len, reverse=True))
        return re.compile(f"{self._NUMBER}{gap}({either})(?:(?<=[秒钟时天求])|(?![\\w/\u064b-\u0652]))")

    def findings(self, value, english):
        """The pairs of `value` with no no-break space between, as they stand in it: «5 мин», «5мин». `english` is the English string of the same key."""
        loose = [hit[0] for hit in self.signs.finditer(value)]
        if self.words:
            signed = {self._figure(hit[1]) for hit in self.english.finditer(english)}
            loose += [hit[0] for hit in self.words.finditer(value) if self._figure(hit[1]) in signed]
        if self.glued:
            loose += [hit[0] for hit in self.glued.finditer(value)]
        return loose

    @staticmethod
    def _figure(number):
        """A number as the languages share it: Russian writes 0,1 where English has 0.1."""
        return number.replace(",", ".").rstrip(".")


class LoneForm:
    """A word beside a bare number, in the one form it has for several: «{n} cores» says «1 cores» (issue #787). The number and its word are one block,
    `{n, plural, one {# core} other {# cores}}`.

    Two marks are looked for:

    * in English, a word on «s» after a number, two others between them at most. Which placeholders hold a number the table says itself: the names
      some string of it counts. What the English string counts, every language counts (count_problems);
    * in a language that has more forms than one, a word written in two at once: «file(s)», «раз(а)».

    Not seen: a number under a name no string counts, and a plural that ends otherwise. A word before its number («Files: {n}») needs no form.
    """

    #: The number is never one here. An entry the string does not need is a lie, and fails.
    NEVER_ONE = {
        "hardwareArrayBehindChipsets": "one chipset has a string of its own, hardwareArrayBehindChipset",
        "machineCallMany": "one request has a string of its own, machineCallOne",
        "sysAgentsAllGroups": "said where there are several groups; the only one is named",
        "hardwareChipCoresSplit": "the word counts the sum: a chip of two kinds of cores has two at least",
        "machineNoteExpertsOnDisk": "the engine samples experts by the hundred",
        "offloadSplitValue": "the layers of a whole model",
        "placeFits": "the layers of a whole model",
        "placeSpillLayers": "the layers of a whole model",
        "placeSpillExperts": "the layers of a whole model",
        "placeSpillDense": "the layers of a whole model",
        "placeKvInRam": "the layers of a whole model",
    }
    #: Two forms at once that count nothing.
    TWO_FORMS = {"nomChanged": "«изменил(а) {who}»: the page does not know whether a man or a woman did"}
    _TWICE = re.compile(r"[^\W\d_]+\([^\W\d_]{1,4}\)")

    def __init__(self, names):
        """`names`: the placeholders that hold a number."""
        self._bare = re.compile(rf"(?<!\w)\{{(?:{'|'.join(sorted(names))})\}}[ \u00a0](?:[a-z-]+ ){{0,2}}?(?!(?:is|was|has|does|its|this|as|less|plus|ms)\b)[a-z-]+s(?![\w/'’-])")

    def plurals(self, english):
        """The numbers of an English string, its blocks taken out, that a plural stands after."""
        return [hit[0] for hit in self._bare.finditer(english)]

    @classmethod
    def twice(cls, value):
        """The words of a string written in two forms at once."""
        return [hit[0] for hit in cls._TWICE.finditer(value)]

    @classmethod
    def of(cls, entry, english):
        """[(key, words)] of one language as the node snippet reads it; `english` is the English entry, whose counts say which names hold numbers."""
        bare = {key: entry["counts"].get(key, {}).get("bare", value) for key, value in entry["strings"].items()}
        found = [(key, words) for key, value in bare.items() if len(entry["forms"]) > 1 and key not in cls.TWO_FORMS for words in cls.twice(value)]
        if entry is english:
            rule = cls({block["name"] for counted in english["counts"].values() for block in counted["blocks"]})
            plural = {key: words for key, value in bare.items() if (words := rule.plurals(value))}
            found += [(key, words) for key, each in plural.items() if key not in cls.NEVER_ONE for words in each]
            found += [(key, "NEVER_ONE names it, and no plural stands there") for key in cls.NEVER_ONE if key not in plural]
        return found


_KEY_LINE = re.compile(r'^( {2}| {4})(?:"([A-Za-z0-9_.-]+)"|([A-Za-z0-9_]+)):')


def duplicate_keys(text):
    """Keys written twice in one language file, as `key`, `"dotted.key"` or `fieldHelp.key`.

    Read from the text, because loading the table cannot see them: in an
    object literal the later line silently wins, and the earlier one stays as
    dead text that reads like a live translation. A new key for the cloud
    account window took a name Routing already used (2026-10-07): the new
    words were never shown, and Routing's would have been replaced by
    them in any table where the order ran the other way.
    """
    seen, twice, block = set(), [], ""
    for line in text.splitlines():
        if block and re.match(r"^  \},?\s*$", line):
            block = ""
            continue
        found = _KEY_LINE.match(line)
        if not found:
            continue
        raw_name = found.group(2) or found.group(3)
        if len(found.group(1)) == 2:
            name = raw_name
            if line.rstrip().endswith("{"):
                block = name
        elif block:
            name = f"{block}.{raw_name}"
        else:
            continue
        if name in seen:
            twice.append(name)
        seen.add(name)
    return twice


def main() -> int:
    # Written twice is a fault of the file, not of what node loads from it:
    # checked first, and on a host without node too.
    doubled = {path.stem: duplicate_keys(path.read_text(encoding="utf-8"))
               for path in sorted(LANG_DIR.glob("*.js"))}
    doubled = {lang: keys for lang, keys in doubled.items() if keys}
    for lang, keys in doubled.items():
        print(f"{lang}: {len(keys)} keys written twice — the later line wins, the earlier is dead: "
              + ", ".join(keys[:10]), file=sys.stderr)
    if doubled:
        print("keep one line per key in static/js/i18n/<lang>.js (a new key needs a name of its own)",
              file=sys.stderr)
        return 1
    # i18n-data.js is an ES module; reading it means running it, and that needs
    # node. A host that CANNOT run this check must say so and stand aside: a
    # traceback here is indistinguishable from the check having found a missing
    # translation, which teaches the reader to ignore a red line that usually
    # means something real.
    #
    # But standing aside for a reason that is not TRUE is worse than either.
    # This comment used to say the controller has no node; it has v22.22.2,
    # installed through nvm, reachable only from an interactive zsh — so every
    # scripted shell saw nothing and this check quietly stood aside there.
    # find_node looks where version managers actually put it (scripts/_node.py).
    node = find_node()
    if node is None:
        print("i18n messages: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: "
              + ", ".join(node_search_paths()), file=sys.stderr)
        return 0
    try:
        proc = subprocess.run(
            node_args(node, "--input-type=module", "-e", NODE_SNIPPET, DATA),
            capture_output=True, text=True,
        )
    except FileNotFoundError:
        print(f"i18n messages: SKIPPED — {node} перестал запускаться", file=sys.stderr)
        return 0
    if proc.returncode != 0:
        print(f"i18n-data.js failed to load: {proc.stderr.strip()}", file=sys.stderr)
        return 1
    data = json.loads(proc.stdout)
    en_strings, en_help = data["en"]["strings"], data["en"]["fieldHelp"]
    en_keys = set(en_strings)
    failed = False
    counted = sum(len(entry["counts"]) for entry in data.values())

    for lang, entry in data.items():
        # The counts are held in every language, English too: its forms are its own (one, other).
        counting = count_problems(entry, data["en"]["counts"])
        if counting:
            failed = True
            print(f"{lang}: {len(counting)} counts read wrong", file=sys.stderr)
            for k, verdict in counting[:10]:
                print(f"  - {verdict}: {k}", file=sys.stderr)
        strings, fh = entry["strings"], entry["fieldHelp"]
        units = LooseUnits(lang)
        loose = [(key, pair) for key, value in {**strings, **{"fieldHelp." + k: v for k, v in fh.items()}}.items()
                 for pair in units.findings(value, en_strings.get(key) or en_help.get(key.removeprefix("fieldHelp."), ""))]
        if loose:
            failed = True
            print(f"{lang}: {len(loose)} numbers with no no-break space before their units — write \\u00a0 between them (#787)", file=sys.stderr)
            for key, pair in loose[:10]:
                print(f"  - «{pair}»: {key}", file=sys.stderr)
        lone = LoneForm.of(entry, data["en"])
        if lone:
            failed = True
            print(f"{lang}: {len(lone)} words in one form for every number — write {{n, plural, …}} (#787)", file=sys.stderr)
            for key, words in lone[:10]:
                print(f"  - «{words}»: {key}", file=sys.stderr)
        if lang == "en":
            continue
        missing = sorted(en_keys - set(strings))
        missing_help = sorted(set(en_help) - set(fh))
        problems = []
        for key, names in data["en"]["slots"].items():
            for name in sorted(set(names) - set(entry["slots"].get(key, []))):
                problems.append((key, f"missing placeholder {{{name}}}"))
        for k, v in strings.items():
            verdict = untranslated(lang, k, v, en_strings.get(k, ""))
            if verdict:
                problems.append((k, verdict))
        for k, v in fh.items():
            verdict = untranslated(lang, k, v, en_help.get(k, ""))
            if verdict:
                problems.append(("fieldHelp." + k, verdict))
        if lang not in NON_LATIN:
            problems += DroppedLetters(lang, {**strings, **{"fieldHelp." + k: v for k, v in fh.items()}}).findings()
        if missing or missing_help or problems:
            failed = True
            print(f"{lang}: missing {len(missing)} keys, {len(missing_help)} fieldHelp, "
                  f"{len(problems)} translation problems", file=sys.stderr)
            for k in missing[:10]:
                print(f"  - missing {k}", file=sys.stderr)
            for k, verdict in problems[:10]:
                print(f"  - {verdict}: {k}", file=sys.stderr)
    if failed:
        print("add the missing/untranslated strings to static/js/i18n-data.js "
              "(or extend TRANSLATION_ALLOWLIST for deliberate exceptions)", file=sys.stderr)
        return 1
    print(f"messages i18n OK: {len(en_keys)} keys + {len(en_help)} fieldHelp across "
          f"{len(data)} languages (translation-quality check on; {counted} counting strings in their languages' plural forms)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
