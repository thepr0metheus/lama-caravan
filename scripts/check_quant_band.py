#!/usr/bin/env python3
"""A quant's quality band is made once, by the weights it has — not by the letters of its name (issue #274).

The defect this guard is for: the caravan judged a quant's quality in four places, and the places did not
read the same thing. `QuantName.qualityKey(bits)` and the page's own `bits <= 3` asked the DIGIT in a name,
`HfQuant.isLow` asked a REGEX over its letters (`LOW_QUANT_RE`), and `/hf` folded a shelf of the file list
by a third number of its own (`LOW_BITS`) written beside the table of weights. The same 3.8 average bits was
therefore «the usual balance» in one column and «loses too much» in the next one down the same page, Q3_K_XL
and IQ4_XS — two names, one weight — were judged apart, and a 3-bit shelf holding a 3.8-bit first choice was
folded away as if none of it were worth reading.

The verdict now has one home: `HfQuant.band(quant)`, keyed by the AVERAGE bits the one rank table holds (the
same table `/quants` prints and `/hf` sorts by). The float formats are the reference by what they are, not by
a number reaching a ceiling. `isLow` asks the band. `QuantName` holds the bands' WORDS (their short word,
their colour's name, their order), and asks the table for the verdict. Seven accounts:

  1. `static band(` stands once in the browser's code, and it is HfQuant's; `BAND_FLOORS` is defined once,
     there, and is the ordered floors of the four weighed bands starting at 0 — the top band has no ceiling.
  2. `isLow` asks `band(`. A second reading of «loses too much» is what disagreed with the column.
  3. The five band keys are named in three files only: the home that makes the verdict, `quant-name.js` that
     maps a band to its word and colour, and the six dictionaries of words. A page that names a band key is
     making a verdict; a page asks `HfQuant.band(`, `HfQuant.isLow(`, `QuantName.band(` or `QuantName.tone(`.
  4. `quant-name.js` keeps no floor of its own: no `BAND_FLOORS`, no comparison of an average with a number.
     Its `band()` delegates to the table.
  5. The old shapes are gone from the code: `LOW_QUANT_RE`, `LOW_BITS`, `qualityKey` (the prose that tells
     why they were removed is not the defect back, so comments are read out first).
  6. `/hf` folds a shelf of the file list only when EVERY row of it is low, and a row is low by asking the
     table: `row.low = HfQuant.isLow(`, `group.rows.every((row) => row.low)`, and no bit depth compared to a
     number decides a fold.
  7. The measured case is pinned: `test_js_quants_page.py` holds Q3_K_XL and IQ4_XS, both 3.8, to ONE band
     and names issue #274; `test_js_hf_repo_view.py` pins the fold of the shelf that mixes.

Run: python3 scripts/check_quant_band.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
JS = ROOT / "static" / "js"
#: Where the verdict is made, and where a band's words live. Both may name a band key; nobody else may.
HOME = "static/js/hf-repo-view.js"
WORDS = "static/js/quant-name.js"
I18N = "static/js/i18n/"
BAND_KEYS = ("quantsQualityLow", "quantsQualityMid", "quantsQualityHigh", "quantsQualityTop", "quantsQualityRef")
#: The three shapes the verdict took before issue #274. None of them may come back in code.
GONE = ("LOW_QUANT_RE", "LOW_BITS", "qualityKey")
PAGE_PIN = "scripts/test_js_quants_page.py"
FOLD_PIN = "scripts/test_js_hf_repo_view.py"


def strip_comments(text):
    """The source with its comments read out: prose that explains why a shape was removed is not that shape back."""
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.S)
    return re.sub(r"^\s*//.*$", " ", text, flags=re.M)


def js_files():
    """(path relative to the root, code without comments) for every browser module, the dictionaries apart."""
    for path in sorted(JS.rglob("*.js")):
        rel = str(path.relative_to(ROOT))
        if rel.startswith(I18N):
            continue
        yield rel, strip_comments(path.read_text(encoding="utf-8"))


def main():
    problems = []
    home_text = strip_comments((ROOT / HOME).read_text(encoding="utf-8"))
    words_text = strip_comments((ROOT / WORDS).read_text(encoding="utf-8"))

    # 1. The verdict is made once, by the table.
    keepers = [rel for rel, code in js_files() if "BAND_FLOORS" in code]
    if keepers != [HOME]:
        problems.append(f"the band floors are read in {keepers}, not only in {HOME}: the quality verdict has a second home, and the two disagree")
    floors = re.findall(r'\["(quantsQuality[A-Za-z]+)",\s*([\d.]+)\]', home_text)
    want = [("quantsQualityLow", "0"), ("quantsQualityMid", "3.5"), ("quantsQualityHigh", "5"), ("quantsQualityTop", "8")]
    if floors != want:
        problems.append(f"{HOME}: BAND_FLOORS is not the four weighed bands in order from 0 ({floors}) — the bands' floors are a guess, or a fifth ceiling was invented for the reference")
    if len(re.findall(r"\bBAND_FLOORS\s*=", home_text)) != 1:
        problems.append(f"{HOME}: BAND_FLOORS is not defined exactly once — two tables of floors is the defect back")
    # A second home need not carry the table: comparing what a quant weighs with a number decides a band where it
    # stands. Only files that read the table at all are asked — an average of frames per second is not a quant.
    weighers = [rel for rel, code in js_files()
                if rel != HOME and "avgBits(" in code and re.search(r"avg\w*\s*[<>]=?\s*\d", code)]
    if weighers:
        problems.append(f"{weighers} compare an average with a number: a quality verdict is made there, beside the table that makes it")

    # 2. «Loses too much» is one question, asked of the verdict.
    islow = re.search(r"static isLow\s*\([^)]*\)\s*\{(.*?)\}", home_text, re.S)
    if not islow or "HfQuant.band(" not in islow.group(1):
        problems.append(f"{HOME}: isLow no longer asks band( — a second reading of «loses too much», disagreeing with the column beside it")

    # 3. Only the two homes name a band.
    for rel, code in js_files():
        if rel in (HOME, WORDS):
            continue
        named = sorted({key for key in BAND_KEYS if key in code})
        if named:
            problems.append(f"{rel} names the band(s) {named}: a page that names a band is making the verdict a second time — it asks HfQuant.band()/isLow() or QuantName.band()/tone()")
    if not any(key in words_text for key in BAND_KEYS):
        problems.append(f"{WORDS} no longer names the bands: their words and colours have no home")

    # 4. The words hold no floor of their own.
    if "BAND_FLOORS" in words_text or re.search(r"avg\w*\s*[<>]=?\s*\d", words_text):
        problems.append(f"{WORDS} compares an average with a number of its own: the floors have left {HOME}")
    band_of = re.search(r"static band\s*\([^)]*\)\s*\{(.*?)\}", words_text, re.S)
    if not band_of or "HfQuant.band(" not in band_of.group(1):
        problems.append(f"{WORDS}: QuantName.band() no longer delegates to HfQuant.band() — the reading and the table would answer apart")

    # 5. The shapes of issue #274 stay gone, in the browser and in the server.
    elsewhere = []
    for rel, code in js_files():
        if rel in (HOME, WORDS):
            continue
        elsewhere.append((rel, code))
    rust = [(str(p.relative_to(ROOT)), strip_comments(p.read_text(encoding="utf-8"))) for p in sorted((ROOT / "rust/crates").rglob("*.rs"))]
    for needle in GONE:
        hits = [rel for rel, code in list(js_files()) + rust if re.search(r"\b" + needle + r"\b", code)]
        if hits:
            problems.append(f"{needle} (issue #274) stands in {hits}: the verdict is made beside the table again")

    # 6. The file list folds by the verdict, never by a bit depth.
    if "row.low = HfQuant.isLow(" not in home_text:
        problems.append(f"{HOME}: a row of the file list is no longer low by asking the table (row.low = HfQuant.isLow()")
    if not re.search(r"group\.low\s*=.*\.rows\.every\(\(row\)\s*=>\s*row\.low\)", home_text):
        problems.append(f"{HOME}: a shelf is no longer folded by «every row on it is low» — it is folded by a bit depth again, and hides an honest row")
    for rel, code in ((HOME, home_text),):
        for bad in re.findall(r"group\.low\s*=[^;]*bits\s*[<>=]", code):
            problems.append(f"{rel}: a shelf's fold compares a bit depth with a number ({bad}) — the LOW_BITS of issue #274 by another name")

    # 7. The measured case is pinned.
    page = (ROOT / PAGE_PIN).read_text(encoding="utf-8")
    one_band = re.search(r'\[\s*3\.8\s*,\s*"quantsQualityMid"\s*,\s*false\s*\]\s*,\s*\[\s*3\.8\s*,\s*"quantsQualityMid"\s*,\s*false\s*\]', page)
    if not (one_band and "Q3_K_XL" in page and "IQ4_XS" in page and "issue #274" in page):
        problems.append(f"{PAGE_PIN} no longer pins Q3_K_XL and IQ4_XS, both 3.8, to one band: the equal weights that were judged apart are held to nothing")
    fold = (ROOT / FOLD_PIN).read_text(encoding="utf-8")
    if "a_shelf_folds_only_when_every_quant_on_it_loses" not in fold or "issue #274" not in fold:
        problems.append(f"{FOLD_PIN} no longer pins the fold of a mixed shelf: a shelf would fold a first choice away again")

    if problems:
        print("quant band: FAILED — the quality verdict has a second home, or the one verdict is not held")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("quant band OK: вердикт качества делает HfQuant.band по средним битам (один дом), low спрашивает его, "
          "полка файла свёрнута только когда теряют все, слова полос — в quant-name.js, равные 3,8 бита закреплены пином")
    return 0


if __name__ == "__main__":
    sys.exit(main())
