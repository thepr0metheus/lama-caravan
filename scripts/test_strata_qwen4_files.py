#!/usr/bin/env python3
"""The files of the Qwen4-35B-A3B builds Strata's runner carries (#529): engines/strata/qwen4_files.json held to Strata's own lines.

The table lists, for each build the caravan keeps — Compact and Balanced —, the files its folder of the library holds: the build's
.strata file, the PLE table, the Loop file and four files of the tokenizer, each with the size and the checksum the hub's tree API gave
at the revision the row pins. Strata pins the same files at v0.2.28 (qwen4_family.FILES, TOKENIZER_FILES) and sizes a build's video
memory there (qwen4_fit.vram_need_gib). scripts/fixtures/strata-v0.2.28-qwen4.json quotes those lines as they are at the tag's commit;
this test runs them as Strata runs them — a copy of the rule here would agree with the table by construction — and holds the table to
them.

Pinned, each with its negative:
  - the extract is what it says it is: each block as many lines as its range, and the lines run as Python;
  - each row's build, PLE-Q4 and Loop: the bytes and the SHA-256 of FILES, the build's bytes BUILD_BYTES of the build the row names;
  - each row's tokenizer/ files: the names and the bytes of TOKENIZER_FILES, and the SHA-256 where the table says sha256
    (tokenizer.json, in Git LFS); the other three are out of LFS, the hub gives their Git blob id, which Strata does not pin, so their
    bytes alone are held;
  - the repository is HF_REPO, each row pins the revision its source read, and the source's address names it;
  - no row lists a file Strata keeps apart from a build: Ultra, MTP, Vision, PLE-Q8_0, tiktoken.model;
  - vram_mib: for each window of CONTEXTS_STRATA, Loop off and on, the MiB of vram_need_gib rounded up, with Strata's default K/V;
    the table's `vram` names the commit those figures come from;
  - window.default: DEFAULT_CONTEXT, the window a build takes when its line names none, which Strata's runner names in the line
    and weighs the card by (#546); the table's `window` names the commit it comes from;
  - ram.file: a file of every row, of the bytes of Strata's PLE table PLE_BYTES Q4, which a start of a build reserves in RAM (#546);
    the table's `ram` names the commit it comes from;
  - slots: the numbers of Strata's rule of the requests a build holds at once (#580): its PARALLEL_* constants, the GiB of the
    experts of each row's build, and the two numbers parallel_free_gib writes in its own lines, read off what it gives under the least
    size of card and over the greatest; the table's `slots` names the commit they come from. The runner's arithmetic of the rule is
    held by its Rust tests, to the counts Strata's own tests of the rule say.

Run: python3 scripts/test_strata_qwen4_files.py
"""
import copy
import json
import math
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parent.parent
TABLE = json.loads((ROOT / "engines/strata/qwen4_files.json").read_text(encoding="utf-8"))
EXTRACT = json.loads((ROOT / "scripts/fixtures/strata-v0.2.28-qwen4.json").read_text(encoding="utf-8"))
FAMILY = "terminal/strata_control/qwen4_family.py"
FIT = "terminal/strata_control/qwen4_fit.py"


class StrataLines:
    """The lines the extract quotes, run as Strata runs them: one namespace a file, holding only the builtins those lines name. They
    are constants and three small functions of arithmetic, quoted from a pinned commit and reviewed with the extract.

    Named means called or written in an annotation: a Python before 3.14 (CI runs 3.12) evaluates `-> float` and `vision: bool` when
    the `def` runs, so those types belong here though no line calls them."""

    BUILTINS = {"bool": bool, "float": float, "int": int, "list": list, "max": max, "min": min, "str": str, "zip": zip}

    def __init__(self, doc):
        self.names = {name: self.run(blocks) for name, blocks in doc["lines"].items()}

    @staticmethod
    def span(key):
        """The first and the last line of a block's key: `17`, `83-92`."""
        first, _, last = key.partition("-")
        return int(first), int(last or first)

    @classmethod
    def short_blocks(cls, doc):
        """The blocks whose lines are not as many as their range says: an extract cut or padded by hand."""
        return [f"{name}:{key}" for name, blocks in doc["lines"].items() for key, lines in blocks.items()
                if len(lines) != cls.span(key)[1] - cls.span(key)[0] + 1]

    def run(self, blocks):
        ordered = sorted(blocks.items(), key=lambda block: self.span(block[0]))
        source = "\n".join(line for _, lines in ordered for line in lines)
        space = {"__builtins__": dict(self.BUILTINS)}
        # The quoted lines and nothing else: Strata's constants and its rule of a build's video memory.
        exec(compile(source, "strata-extract", "exec"), space)
        return space


class Qwen4Files:
    """The table against the lines: each problem in words, none for a table that says what Strata says."""

    #: The files of the repository Strata keeps apart from a build: another build, the MTP draft, the picture encoder, the other PLE,
    #: and a tokenizer file Strata reads for reference only.
    APART = ("Qwen4-35B-A3B-Ultra.strata", "Qwen4-35B-A3B-MTP.strata", "Qwen4-35B-A3B-Vision.strata", "Qwen4-35B-A3B-PLE-Q8_0.gguf",
             "tiktoken.model")
    #: A row's files beside its build and its tokenizer.
    BESIDE = ("Qwen4-35B-A3B-PLE-Q4.gguf", "Qwen4-35B-A3B-Loop.safetensors")

    def __init__(self, lines):
        self.family, self.fit = lines.names[FAMILY], lines.names[FIT]

    def pinned(self, name):
        """Strata's (bytes, sha256) of a file of a row, by its path there: a build's own, or one of tokenizer/; none for another."""
        inside, _, own = name.rpartition("/")
        if inside == self.family["TOKENIZER_DIR"]:
            return self.family["TOKENIZER_FILES"].get(own)
        return None if inside else self.family["FILES"].get(own)

    def file_problems(self, row):
        problems = []
        for file in row["files"]:
            name, checksum = file["name"], file["checksum"]
            if any(name.endswith(apart) for apart in self.APART):
                problems.append(f"{row['word']}: {name} is a file Strata keeps apart from a build")
            pin = self.pinned(name)
            if pin is None:
                problems.append(f"{row['word']}: {name} is no file Strata pins")
                continue
            if file["bytes"] != pin[0]:
                problems.append(f"{row['word']}: {name} is {file['bytes']} bytes, Strata pins {pin[0]}")
            if checksum["algorithm"] == "sha256" and checksum["value"] != pin[1]:
                problems.append(f"{row['word']}: {name} sums to {checksum['value']}, Strata pins {pin[1]}")
            if checksum["algorithm"] not in ("sha256", "git-blob-sha1"):
                problems.append(f"{row['word']}: {name} is summed by {checksum['algorithm']}, none of the hub's numbers")
        names = [file["name"] for file in row["files"]]
        builds = [name for name in names if name.endswith(".strata")]
        if len(builds) != 1:
            problems.append(f"{row['word']}: one .strata build a row, not {builds}")
        elif row["files"][names.index(builds[0])]["bytes"] != self.fit["BUILD_BYTES"].get(row["build"]):
            problems.append(f"{row['word']}: {builds[0]} is not the bytes of Strata's build {row['build']}")
        tokenizer = sorted(f"{self.family['TOKENIZER_DIR']}/{own}" for own in self.family["TOKENIZER_FILES"])
        if sorted(name for name in names if "/" in name) != tokenizer:
            problems.append(f"{row['word']}: the tokenizer's files are not {tokenizer}")
        problems += [f"{row['word']}: no {wanted}" for wanted in self.BESIDE if wanted not in names]
        return problems

    def vram_problems(self, row):
        """The video memory of the row's build by Strata's own rule, for each window of CONTEXTS_STRATA, Loop off and on. The GiB the
        rule answers are sums of whole bytes over powers of two, exact in a float, so rounding them up to MiB is exact too."""
        def mib(window, loop):
            return math.ceil(self.fit["vram_need_gib"](row["build"], window, loop=loop) * 1024)

        said = [(entry["window"], entry["loop_off"], entry["loop_on"]) for entry in row["vram_mib"]]
        wanted = [(window, mib(window, False), mib(window, True)) for window in self.fit["CONTEXTS_STRATA"]]
        return [] if said == wanted else [f"{row['word']}: vram_mib {said}, Strata's rule gives {wanted}"]

    def source_problems(self, table, row):
        problems = []
        if row["repo"] != self.family["HF_REPO"]:
            problems.append(f"{row['word']}: {row['repo']} is not Strata's {self.family['HF_REPO']}")
        for file in row["files"]:
            source = table["sources"].get(file["source"], {})
            address = source.get("from", "")
            if f"/{row['repo']}/" not in address or row["revision"] not in address.split("/") or not source.get("date"):
                problems.append(f"{row['word']}: {file['name']}: its source was not read at {row['repo']} {row['revision']}")
        return problems

    def window_problems(self, table):
        """The window a build takes when its line names none, which the runner names in the line and weighs the card by (#546)."""
        said = table.get("window", {}).get("default")
        wanted = self.fit["DEFAULT_CONTEXT"]
        return [] if said == wanted else [f"window: default {said}, Strata's DEFAULT_CONTEXT is {wanted}"]

    def ram_problems(self, table):
        """The file of each build that stays in RAM, which a start reserves (#546): Strata's PLE table, Q4, in every row."""
        said = table.get("ram", {}).get("file")
        wanted = self.fit["PLE_BYTES"]["Q4"]
        problems = []
        for row in table["rows"]:
            sizes = [file["bytes"] for file in row["files"] if file["name"] == said]
            if sizes != [wanted]:
                problems.append(f"ram: {said} is {sizes} bytes in {row['word']}, Strata's PLE_BYTES Q4 is {wanted}")
        return problems

    #: The rule's numbers Strata names, by the table's key of each.
    NAMED = {"floor_gib": "PARALLEL_ENGINE_FLOOR_GIB", "slot_base_gib": "PARALLEL_SLOT_BASE_GIB", "slot_min_kv_gib": "PARALLEL_SLOT_MIN_KV_GIB",
             "slot_kv_gib_per_k": "PARALLEL_SLOT_KV_GIB_PER_K", "cap": "PARALLEL_DEFAULT_CAP"}

    def slots_problems(self, table):
        """The numbers of Strata's rule of the requests a build holds at once, which a start of a build counts and tells (#580)."""
        slots, family, problems = table.get("slots", {}), self.family, []
        for key, name in self.NAMED.items():
            if slots.get(key) != family[name]:
                problems.append(f"slots: {key} {slots.get(key)}, Strata's {name} is {family[name]}")
        free = [tuple(pair) for pair in slots.get("free_by_card_gib", [])]
        if free != list(family["PARALLEL_FREE_BY_CARD"]):
            problems.append(f"slots: free_by_card_gib {free}, Strata's PARALLEL_FREE_BY_CARD is {list(family['PARALLEL_FREE_BY_CARD'])}")
        for row in table["rows"]:
            said, wanted = slots.get("experts_gib", {}).get(row["build"]), family["PARALLEL_EXPERT_GIB"].get(row["build"])
            if said != wanted:
                problems.append(f"slots: experts_gib of {row['build']} {said}, Strata's PARALLEL_EXPERT_GIB is {wanted}")
        if free:
            (least, _), (most, most_free) = free[0], free[-1]
            under, over = least / 2, most * 2
            if family["parallel_free_gib"](under) != max(0.0, under - slots.get("free_under_least_gib", 0.0)):
                problems.append(f"slots: free_under_least_gib {slots.get('free_under_least_gib')}, Strata's parallel_free_gib({under}) is "
                                f"{family['parallel_free_gib'](under)}")
            if family["parallel_free_gib"](over) != most_free + (over - most) * slots.get("free_over_most_per_gib", 0.0):
                problems.append(f"slots: free_over_most_per_gib {slots.get('free_over_most_per_gib')}, Strata's parallel_free_gib({over}) is "
                                f"{family['parallel_free_gib'](over)}")
        return problems

    def problems(self, table):
        out = self.window_problems(table) + self.ram_problems(table) + self.slots_problems(table)
        for row in table["rows"]:
            out += self.file_problems(row) + self.vram_problems(row) + self.source_problems(table, row)
        return out


class Qwen4FilesTest(unittest.TestCase):
    def setUp(self):
        self.files = Qwen4Files(StrataLines(EXTRACT))

    def test_the_extract_is_whole(self):
        self.assertEqual(StrataLines.short_blocks(EXTRACT), [])
        cut = copy.deepcopy(EXTRACT)
        cut["lines"][FAMILY]["506-516"].pop()
        self.assertEqual(StrataLines.short_blocks(cut), [f"{FAMILY}:506-516"], "negative: a line cut from a block")
        self.assertIn(EXTRACT["commit"], TABLE["vram"]["from"], "the commit stands beside the figures it gave")
        self.assertIn(EXTRACT["commit"], TABLE["window"]["from"], "and beside the window")
        self.assertIn(EXTRACT["commit"], TABLE["ram"]["from"], "and beside the file kept in RAM")
        self.assertIn(EXTRACT["commit"], TABLE["slots"]["from"], "and beside the rule of the requests")

    def test_the_table_says_what_strata_pins(self):
        self.assertEqual(self.files.problems(TABLE), [])
        self.assertEqual([(row["word"], row["build"], len(row["files"])) for row in TABLE["rows"]],
                         [("compact", "Compact", 7), ("balanced", "Balanced", 7)])

    def test_a_byte_or_a_sum_or_a_figure_off_is_named(self):
        mtp = {"name": "Qwen4-35B-A3B-MTP.strata", "bytes": 375_226_368,
               "checksum": {"algorithm": "sha256", "value": "a88c15d27b271bb379ff03755c49bea761d5c17ec55ddb0b3ef36e1a3eebcbc2"}}
        for change, words in [
            (lambda table: table["rows"][0]["files"][2].update(bytes=147_355_425), "Qwen4-35B-A3B-Loop.safetensors is 147355425 bytes"),
            (lambda table: table["rows"][1]["files"][1]["checksum"].update(value="0" * 64), "Qwen4-35B-A3B-PLE-Q4.gguf sums to 000"),
            (lambda table: table["rows"][0]["vram_mib"][1].update(loop_on=13373), "compact: vram_mib"),
            (lambda table: table["rows"][1]["files"].pop(), "balanced: the tokenizer's files are not"),
            (lambda table: table["rows"][0]["files"].append(dict(mtp, source=table["rows"][0]["files"][0]["source"])),
             "Qwen4-35B-A3B-MTP.strata is a file Strata keeps apart from a build"),
            (lambda table: table["rows"][0].update(revision="0" * 40), "its source was not read at"),
            (lambda table: table["rows"][1].update(build="Compact"), "is not the bytes of Strata's build Compact"),
            (lambda table: table["window"].update(default=65536), "window: default 65536, Strata's DEFAULT_CONTEXT is 131072"),
            (lambda table: table["ram"].update(file="Qwen4-35B-A3B-Loop.safetensors"),
             "ram: Qwen4-35B-A3B-Loop.safetensors is [147355424] bytes in compact, Strata's PLE_BYTES Q4 is 11520226288"),
            (lambda table: table["ram"].update(file="Qwen4-35B-A3B-PLE-Q8_0.gguf"), "ram: Qwen4-35B-A3B-PLE-Q8_0.gguf is [] bytes"),
            (lambda table: table["slots"].update(slot_base_gib=0.108), "slots: slot_base_gib 0.108, Strata's PARALLEL_SLOT_BASE_GIB is 0.105"),
            (lambda table: table["slots"].update(cap=64), "slots: cap 64, Strata's PARALLEL_DEFAULT_CAP is 16"),
            (lambda table: table["slots"]["free_by_card_gib"][1].__setitem__(1, 21.0), "slots: free_by_card_gib"),
            (lambda table: table["slots"]["experts_gib"].pop("Balanced"), "slots: experts_gib of Balanced None"),
            (lambda table: table["slots"].update(free_under_least_gib=2.0), "slots: free_under_least_gib 2.0, Strata's parallel_free_gib(6.0) is 3.0"),
            (lambda table: table["slots"].update(free_over_most_per_gib=1.0), "slots: free_over_most_per_gib 1.0"),
        ]:
            changed = copy.deepcopy(TABLE)
            change(changed)
            said = self.files.problems(changed)
            self.assertTrue(any(words in problem for problem in said), f"negative: {words!r} in {said}")


if __name__ == "__main__":
    unittest.main()
