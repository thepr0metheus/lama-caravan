"""A string of the page's dictionary as the page writes it, for the tests that say in Python what a page must show: each count in the form its number
asks for, then the placeholders. The rule is `Counting` and `translate` of static/js/i18n-data.js, pinned by scripts/test_js_i18n.py; it stood in three
tests as a copy each until issue #787 made some forty more strings count.

English and Russian, the two languages the tests expect in Python. A count that was not given stops the test: the page would show the block unfilled."""
import re


class CountedWords:
    #: A block, `{n, plural, one {# file} other {# files}}`, and a branch of it.
    BLOCK = re.compile(r"\{(\w+), plural,((?:\s*(?:=1|zero|one|two|few|many|other)\s*\{[^{}]*\})+)\s*\}")
    BRANCH = re.compile(r"(=1|zero|one|two|few|many|other)\s*\{([^{}]*)\}")
    #: How a language groups the figures of a number.
    GROUPS = {"en": ",", "ru": "\u00a0"}

    @staticmethod
    def form(n, lang):
        """The plural form of a whole number, as the language's own rules give it (CLDR)."""
        if lang == "en":
            return "one" if n == 1 else "other"
        if n % 10 == 1 and n % 100 != 11:
            return "one"
        return "few" if n % 10 in (2, 3, 4) and n % 100 not in (12, 13, 14) else "many"

    @classmethod
    def written(cls, text, lang="en", **values):
        """`text` of the table `lang` with `values` in it."""
        def count(block):
            n = int(values[block.group(1)])
            said = dict(cls.BRANCH.findall(block.group(2)))
            words = said[f"={n}"] if f"={n}" in said else said.get(cls.form(n, lang), said["other"])
            return words.replace("#", f"{n:,}".replace(",", cls.GROUPS[lang]))
        text = cls.BLOCK.sub(count, text)
        for name, value in values.items():
            text = text.replace("{" + name + "}", str(value))
        return text
