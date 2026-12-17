#!/usr/bin/env python3
"""Value snapshot: the file the comparisons read what was promised from (scripts/_frozen_answers.py).

Every comparison of a program stands on it: a key that comes back with another key's answer, or a word of one run that stays in an answer,
is a comparison that says nothing or goes red at random. Pinned, each with its negative: an answer is found by its key and by how many times
that key was asked; a request the file does not hold is said as NOTHING, not as a pass; a key nobody asked is named; writing keeps what it is
given and a file written reads back; half a letter stays an escape; the words of a run go, and what only looks like them stays — a port's
digits inside an identifier among them, while a cell of before, c<port>, is still said by the port's word (#506); this tree's
commit goes before every shape it can be or hold, by a commit the test names, so the pin does not wait for a HEAD of that form; and what a
machine cannot read of itself — keep(keep_from_file(...)) — stays as the file kept it when it writes the answers again (#294).

Run: python3 scripts/test_frozen_answers.py
"""
import json
import socket
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _frozen_answers import FrozenAnswers, OwnWords, keep_from_file  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class Folder:
    """The file's folder for one test: the kept files are never touched."""

    def __init__(self):
        self.box = tempfile.TemporaryDirectory(prefix="caravan-frozen-")
        self.kept = FrozenAnswers.FOLDER

    def __enter__(self):
        FrozenAnswers.FOLDER = Path(self.box.name) / "frozen"
        return FrozenAnswers.FOLDER

    def __exit__(self, *_):
        FrozenAnswers.FOLDER = self.kept
        self.box.cleanup()


def section_the_file():
    print("a file read and written:")
    with Folder() as folder:
        writing = FrozenAnswers("one", writing=True)
        check(writing.said("GET /a", {"n": 1}) == {"n": 1}, "writing: what is given is what comes back")
        writing.said("GET /a", {"n": 2})
        writing.said("GET /b", "b")
        writing.write()
        check((folder / "one.jsonl").is_file(), "the file stands under its name, the folder made if it was not there")
        reading = FrozenAnswers("one")
        check(reading.said("GET /a", {"n": 9}) == {"n": 1}, "reading: the kept answer comes back, not the one given")
        check(reading.said("GET /a", {"n": 9}) == {"n": 2}, "the same key asked again is its second answer")
        check(reading.said("GET /a", {"n": 9}) is FrozenAnswers.NOTHING, "negative: asked a third time, nothing is kept: NOTHING, not an answer")
        check(reading.said("GET /c", "c") is FrozenAnswers.NOTHING, "negative: a request the file does not hold is NOTHING")
        check(reading.unasked() == ["GET /b"], "a key the run never asked is named")
        reading.said("GET /b", "")
        check(reading.unasked() == [], "negative: every key asked, nothing is named")


def section_half_a_letter():
    print("half a letter:")
    with Folder() as folder:
        writing = FrozenAnswers("two", writing=True)
        writing.said("a body", "half \ud83d of a letter")
        writing.write()
        text = (folder / "two.jsonl").read_text(encoding="utf-8")
        check("\\ud83d" in text and "\ud83d" not in text, "it stays an escape: the file is plain UTF-8")
        check(FrozenAnswers("two").said("a body", "") == "half \ud83d of a letter", "and it reads back as it was")


def section_own_words():
    print("the words of one run:")
    own = OwnWords({"/tmp/box-1": "<data>"}, {23456: "<port>"})
    now = time.time()
    check(own.words("in /tmp/box-1/x") == "in <data>/x", "a folder has its word")
    check(own.words("at 23456.") == "at <port>.", "a port has its word")
    check(own.words("at 123456 and 234567") == "at 123456 and 234567", "negative: digits that only hold the port stay")
    own.name_port(34567, "<other>")
    check(own.words("34567") == "<other>", "a port opened on the way can be named")
    # main on 2026-12-06 (pipeline 2484): the entry the scenario opened on the way was port 32781, the tail of a model's id on a machine, and
    # three answers read `mm:4b9bacb<entry>` (issue #506).
    own.name_port(32781, "<entry>")
    check([own.words(word) for word in ("mm:4b9bacb32781", "cb32781")] == ["mm:4b9bacb32781", "cb32781"],
          "a port's digits inside an identifier stay its own: twelve hex letters of a model's id, and seven, the shortest a commit is said by")
    check([own.words(word) for word in ("c32781", "32781", "a32781-x")] == ["c<entry>", "<entry>", "a<entry>-x"],
          "negative: a cell of before, c<port>, is still said by the port's word, and so is a port in a hex word of six letters at most")
    check(own.words(time.strftime("%Y-%m-%d", time.gmtime(now))) == "<today>", "today")
    check(own.words(time.strftime("%Y-%m-%d", time.gmtime(now - 86400))) == "<yesterday>", "yesterday")
    check(own.words("2020-01-02") == "2020-01-02", "negative: a day the program quoted stays as it is written, so a promise reads the same next day")
    today = time.strftime("%Y-%m-%d", time.gmtime(now))
    check(own.clean({"date": today}) == {"date": "<today>"}, "a day the program computed is a word of the run")
    check(own.clean({"description": f"(today) {today}"}) == {"description": f"(today) {today}"},
          "negative: a day inside the program's own words is not a word of the run: it stays the day it names")
    check(own.clean({"from": time.strftime("%Y-%m-%d", time.gmtime(now - 29 * 86400))}) == {"from": "<day-29>"},
          "a period start the counters work out of the clock is said by how far back it lies")
    check(own.clean({"stored": time.strftime("%Y-%m-%d", time.gmtime(now - 20 * 86400))})
          == {"stored": time.strftime("%Y-%m-%d", time.gmtime(now - 20 * 86400))},
          "negative: a day a program stored stays as written — only `from` is the counters' computed start")
    check(own.words("since 1780000000.25") == "since <moment>", "a moment in a text, with its fraction")
    check(own.words("1700000000") == "1700000000", "negative: a number before 2025 is no moment of this run")
    check(own.words("x-20261102-153000.json") == "x-<stamp>.json", "a file named by when it was saved")
    check(own.words("/run/user/501/bus") == "/run/user/<uid>/bus", "a user's run folder")
    check(own.words(f"v{own.version}") == "v<version>", "this tree's version")
    check(own.words(f"{own.version}.1") == f"{own.version}.1", "negative: a longer version that only starts with it stays")
    if own.commit:
        check(own.words(own.commit[:9]) == "<commit>", "this tree's commit, by any length from seven")
        check(own.words(own.commit[:6]) == own.commit[:6], "negative: six letters of it are no commit")
    machine = socket.gethostname().split(".")[0]
    check(own.words(f"on {machine}.") == "on <this machine>.", "this machine's name")
    check(own.words(f"on {machine}-other") == f"on {machine}-other", "negative: a longer name that holds it stays")
    if own.address:
        check(own.words(f"{own.address}:80") == "<this machine's address>:80", "this machine's address")
        check(own.words(f"1{own.address}") == f"1{own.address}", "negative: an address that only holds it stays")
    met = own.words("client-0a1b2c3d then client-ffffffff then client-0a1b2c3d")
    check(met == "<client 1> then <client 2> then <client 1>", "a client's random id is said by the order the run met it")
    check(own.words("client-hermes0 client-0a1b2c3dx") == "client-hermes0 client-0a1b2c3dx",
          "negative: an id a scenario named, and one that only starts like a drawn id, stay as written")
    groups = own.words("g3f9a02b1 then g00000001 then g3f9a02b1")
    check(groups == "<group 1> then <group 2> then <group 1>", "an on-demand group's random id is said by the order the run met it (issue #375)")
    check(own.words("g3f9a02b1x g3f9a02b gpu-0") == "g3f9a02b1x g3f9a02b gpu-0",
          "negative: what only starts like a group's id, one hex digit short, and a word of g stay as written")


def section_the_commit_first():
    print("this tree's commit, before the shapes it can be or hold:")
    # main on 2026-11-08: nine letters of it are `c` and eight hex digits, a new cell's name, and they read `<cell 1>`.
    like_a_cell = "c69c92f834e0d2485fca2b010e67778f6aa648f4"
    own = OwnWords({}, {}, commit=like_a_cell)
    check([own.words(like_a_cell[:n]) for n in (7, 8, 9, 12, 40)] == ["<commit>"] * 5,
          "a commit that starts with c, by any length from seven: nine letters of it have a cell's shape")
    check(own.words(f"{like_a_cell[:9]} then c0a1b2c3d then c69c92aaa then c0a1b2c3d") == "<commit> then <cell 1> then <cell 2> then <cell 1>",
          "negative: a cell is still a cell, numbered as if the commit were not there, and so is one with six letters of the commit")
    check(own.words(like_a_cell[:6]) == like_a_cell[:6], "negative: six letters of it are no commit and no cell")
    holding_a_port = "f23456a1" + "0" * 32
    own = OwnWords({}, {23456: "<port>"}, commit=holding_a_port)
    check(own.words(holding_a_port[:8]) == "<commit>", "a commit with a port's digits between two of its letters")
    check(own.words("at 23456.") == "at <port>.", "negative: the port alone is still the port")
    like_a_moment = "1780000000" + "a" * 30
    own = OwnWords({}, {}, commit=like_a_moment)
    check(own.words(like_a_moment) == "<commit>", "a commit whose first ten digits read as a moment")
    check(own.words("since 1790000000") == "since <moment>", "negative: a moment of the run is still a moment")


def section_values():
    print("the words of one run, in a value:")
    own = OwnWords({"/tmp/box-2": "<data>"}, {23457: "<port>"})
    said = own.clean({"/tmp/box-2": ["/tmp/box-2/x", 23457, 1780000000, 1780000000.5, 5, True, None, 0.5]})
    check(said == {"<data>": ["<data>/x", "<port>", "<moment>", "<moment>", 5, True, None, 0.5]}, "keys, texts, ports and moments go; numbers, booleans and nothing stay")
    check(own.clean((1, 2)) == [1, 2], "a tuple reads as the list it goes out as")
    check(own.clean(float("nan")) == "<not a number>", "a value that is not equal to itself has a word: two runs compare equal")
    check(own.clean(-0.0) == "<negative zero>", "a negative zero has a word: it equals 0 for Python, and an answer says it as -0.0")
    check(own.clean(0.0) == 0 and own.clean(0) == 0, "negative: a zero stays a zero")
    check(own.clean(True) is True and own.clean(1) == 1, "negative: a boolean is no number and a small number no port")
    check(own.clean(3_000_000_000) == 3_000_000_000, "negative: past the moments a number is left alone")
    check(json.dumps(own.clean({"a": float("inf")})) == '{"a": Infinity}', "negative: an infinity is said as it is, so that a difference shows")


def section_what_this_machine_cannot_read():
    print("what only Linux can read, kept when a Mac writes the answers again:")
    keep = keep_from_file((".cpu", ".scan.hosts[0]"))
    linux = {"json": {"cpu": {"model": "Ryzen", "cores": 16}, "load": 0.4, "scan": {"hosts": [{"ok": True, "rtt": 3}]}, "up": 1}}
    mac = {"json": {"cpu": {"ok": False, "error": "no /proc"}, "load": 0.7, "scan": {"hosts": [{"ok": False, "rtt": 9}]}, "up": 1, "new": "a field"}}
    merged = keep(linux, mac)
    check(merged["json"]["cpu"] == linux["json"]["cpu"], "the cpu reading stays the Linux one, not this run's error")
    check(merged["json"]["scan"]["hosts"][0] == linux["json"]["scan"]["hosts"][0], "a named list entry stays too, the whole entry")
    check(merged["json"]["load"] == 0.7 and merged["json"]["up"] == 1, "negative: what this machine did read is rewritten, not held")
    check(merged["json"]["new"] == "a field", "a field the file never held is this run's, and nothing is held where nothing was kept")
    check(keep_from_file(())(linux, mac) == mac, "negative: with no named paths the whole answer is this run's — the danger as it was")
    with Folder() as folder:
        folder.mkdir(parents=True)
        (folder / "one.jsonl").write_text(
            json.dumps({"key": "GET /monitor", "said": linux}) + "\n" + json.dumps({"key": "GET /gone", "said": {"old": 1}}) + "\n",
            encoding="utf-8")
        writing = FrozenAnswers("one", writing=True, keep=keep)
        check(writing.said("GET /monitor", mac) == merged, "asked, kept and merged is what comes back")
        writing.said("GET /new", {"fresh": 1})
        writing.write()
        again = FrozenAnswers("one")
        check(again.said("GET /monitor", mac)["json"]["cpu"] == linux["json"]["cpu"], "the merged answer is in the file, through its writing")
        check(again.said("GET /new", mac) == {"fresh": 1}, "an answer the file did not hold is written whole, as it was said")
        check(again.said("GET /gone", mac) == {"old": 1}, "an answer this run never asked stays in the file: --write loses no words")
        without = FrozenAnswers("two", writing=True)
        without.said("GET /monitor", linux)
        without.write()
        over = FrozenAnswers("two", writing=True)
        over.said("GET /monitor", mac)
        over.write()
        check(FrozenAnswers("two").said("GET /monitor", "")["json"]["cpu"] == mac["json"]["cpu"],
              "negative: without keep the error wins over the reading — what --write did before #294")


class EngineReading:
    """Drive the same scenario with two fake readings, keeping its stable byte counts."""

    def __init__(self, home, free):
        from test_rust_scout_conformance import Record
        self.home, self.free, self.record = home, free, Record()

    def step(self, *args):
        pass

    def ask(self, *args):
        from types import SimpleNamespace
        disk = {"freeBytes": self.free, "totalBytes": self.free + 8100, "mount": "/data", "device": "ssd", "reserveBytes": 20 << 30}
        dirs = [{"bytes": 848, "disk": disk}, {"bytes": 1500, "disk": disk}, {"exists": False}]
        return SimpleNamespace(json={"engineData": {"dirs": dirs, "bytes": 2348}})

    @classmethod
    def read(cls, free):
        from test_rust_scout_conformance import Scenario
        with tempfile.TemporaryDirectory() as folder:
            fake = cls(Path(folder), free)
            Scenario.engine_data(fake)
            return fake.record.steps[0][1]

    @classmethod
    def verify(cls):
        first, second = cls.read(0), cls.read(513)
        check(first == second, "engine data keeps only the types of disk capacity and free space")
        check(first["bytes"] == 2348 and [r.get("bytes") for r in first["dirs"]] == [848, 1500, None],
              "the files still weigh exactly as much")
        check(first["dirs"][2] == {"exists": False}, "a missing disk stays absent")
        check(cls.read(0.5)["dirs"][0]["disk"]["freeBytes"] == "<float>", "a changed reading type remains visible")
        disk = {"totalBytes": "<int>", "freeBytes": "<int>", "mount": "/data", "device": "ssd", "reserveBytes": 20 << 30}
        check(all(row["disk"] == disk for row in first["dirs"][:2]), "both drives retain the full structure and every stable field")


def section_file_facts():
    from test_rust_scout_conformance import Shape
    fact = {"file": "q/a", "bytes": 17, "inUse": False, "lastRun": 105}
    for stamp, expected in [(105, "<int>"), (7200, "<int>"), (None, None), ("105", "<str>")]:
        row = Shape.clean({"fileFacts": [dict(fact, lastRun=stamp)]})
        check(row == {"fileFacts": [dict(fact, bytes="<int>", lastRun=expected)]},
              f"file facts retain path, use, timestamp type and absence for {stamp!r}")


def main():
    section_file_facts()
    EngineReading.verify()
    section_the_file()
    section_half_a_letter()
    section_what_this_machine_cannot_read()
    section_own_words()
    section_the_commit_first()
    section_values()
    print()
    if _fail:
        print(f"frozen answers FAILED ({len(_fail)}):")
        for one in _fail:
            print("  - " + one)
        return 1
    print("frozen answers OK: the file, half a letter, what this machine cannot read, the words of a run, the commit before the shapes, in text and in values")
    return 0


if __name__ == "__main__":
    sys.exit(main())
