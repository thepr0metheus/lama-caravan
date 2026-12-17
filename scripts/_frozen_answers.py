"""What the caravan's programs promised to answer, kept in a file: the comparisons read it instead of running a second program.

Each comparison used to run the Python twin beside the Rust program and hold the two to each other. Python left the repository
(2026-11-02) and what it last said stayed here, in tests/frozen: an answer that changes is a difference, as it was.

An answer changed on purpose: run the comparison with --write. The file's diff in the merge request says what changed.
"""
import functools
import json
import math
import re
import socket
import subprocess
import time
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class FrozenAnswers:
    """One comparison's file, a line per answer. An answer is found by its key and by how many times that key was asked before it, so a
    request added to a scenario moves nothing else."""

    FOLDER = ROOT / "tests" / "frozen"
    #: The answer of a key the file does not hold: a new request, or a file that was not written again.
    NOTHING = object()

    def __init__(self, name, writing=False, keep=None):
        """One comparison's file, a line per answer. An answer is found by its key and by how many times that key was asked before it, so a
        request added to a scenario moves nothing else.

        `keep(kept, said)` says what to write for an answer the file already kept: a machine that cannot re-read part of
        its own answers passes it, so a re-freeze rewrites only what it truly read (issue #294)."""
        self.path = self.FOLDER / f"{name}.jsonl"
        self.writing = writing
        self.keep = keep
        self.asked = Counter()
        self.seen = set()
        #: What the file kept. Writing, the run replaces the answers it re-asked — and what it did not ask stays as it was,
        #: so the file's word is not lost on a machine that cannot read it again; `keep` gets its kept answer from here too.
        self.rows = {}
        if self.path.exists():
            for line in self.path.read_text(encoding="utf-8").splitlines():
                row = json.loads(line)
                self.rows[row["key"]] = row["said"]

    def said(self, key, now):
        """What is kept for this asking of `key`. Writing, `now` is what gets kept, and it is what comes back; where the file
        already kept an answer, `keep` says what of it to hold (issue #294)."""
        self.asked[key] += 1
        full = key if self.asked[key] == 1 else f"{key} #{self.asked[key]}"
        self.seen.add(full)
        if self.writing:
            self.rows[full] = self.keep(self.rows[full], now) if self.keep and full in self.rows else now
        return self.rows.get(full, self.NOTHING)

    def unasked(self):
        """Keys the file holds and a whole run never asked: a request taken out, with its answer left behind."""
        return [key for key in self.rows if key not in self.seen]

    def write(self):
        """Half of a letter a request carried stays an escape: a file of plain UTF-8 reads anywhere."""
        self.path.parent.mkdir(parents=True, exist_ok=True)
        lines = (json.dumps({"key": key, "said": said}, ensure_ascii=False) for key, said in self.rows.items())
        text = "".join(re.sub("[\ud800-\udfff]", lambda half: f"\\u{ord(half.group()):04x}", line) + "\n" for line in lines)
        self.path.write_text(text, encoding="utf-8")


def keep_from_file(paths):
    """A `keep` for FrozenAnswers: at these paths the answer the file kept stands as it was, the rest of the answer is this run's.

    For a machine that cannot re-read part of its own answers — a Mac has no /proc — so that --write rewrites only what it
    truly read (#294: a re-freeze from a Mac wrote `{"ok": false, "error": …}` over a Linux cpu reading, and the Linux CI
    went red on code that changed nothing). A path reaches as deep as it is named, the way the comparison names it: `.cpu`
    holds `cpu` wherever it sits inside the answer, `scan.hosts[0]` — that host's whole entry."""
    def keep(from_file, now, path=""):
        if path.endswith(paths):
            return from_file
        if isinstance(from_file, dict) and isinstance(now, dict):
            return {key: keep(from_file[key], value, f"{path}.{key}") if key in from_file else value for key, value in now.items()}
        if isinstance(from_file, list) and isinstance(now, list):
            return [keep(one, other, f"{path}[{at}]") for at, (one, other) in enumerate(zip(from_file, now))] + now[len(from_file):]
        return now

    return keep


class OwnWords:
    """What belongs to one run and is no word of an answer: its ports, its folders, this machine's name, today, the moment, this tree's version and commit.

    A day belongs here only when the program COMPUTED it (the journal's date, a schedule's last firing). A day the program
    QUOTED — a date written in its own words, a description — is a word of the answer: it stays as written, else the promise
    is a different promise the day after the snapshot was written, and the comparison goes red on code that changed nothing
    (pipeline #581, 2026-11-04: four descriptions written on 2026-11-03). Guarded by scripts/check_frozen_day_words.py.
    """

    #: A field that holds the program's own words, written in its source. A day inside it is a word of the answer, not of the run.
    #: `released` is the day a package says a version of its engine came out (`[[newer]]`, #306): quoted from the package's text.
    OWN_WORDS = {"description", "released"}
    #: A number here is a moment, 2025 to 2030: nothing else the fake world says is this large and this close.
    MOMENTS = range(1_750_000_000, 1_900_000_000)
    MOMENT_WORDS = re.compile(r"(?<![0-9.])1(?:7[5-9]|8[0-9])[0-9]{7}(?:\.[0-9]+)?(?![0-9])")
    #: A file named by when it was saved.
    STAMP = re.compile(r"(?<![0-9])20[0-9]{6}-[0-9]{6}(?![0-9])")
    #: A client's id the controller drew at random (rust/crates/admin/src/proxies/client_ids.rs): said by the order the run first met
    #: it, the same on every run — a scenario makes its clients in one order.
    CLIENT_ID = re.compile(r"(?<![0-9A-Za-z_-])client-[0-9a-f]{8}(?![0-9A-Za-z_-])")
    #: A new cell's name, drawn at random the same way (rules::CellId::fresh): `c` and eight hex digits, said by the order the run first met
    #: it. A cell of before is `c<port>`, and its port is a word of the run already. Nine letters of a commit that starts with `c` have this
    #: shape too: `words` says the commit first.
    CELL_ID = re.compile(r"(?<![0-9A-Za-z_-])c[0-9a-f]{8}(?![0-9A-Za-z_-])")
    #: An on-demand group's id, drawn at random the same way (`OnDemandGroup::fresh_id`): `g` and eight hex digits, said by the order the run
    #: first met it (issue #375). No commit is in its way: a commit's letters are hex, and `g` is none.
    GROUP_ID = re.compile(r"(?<![0-9A-Za-z_-])g[0-9a-f]{8}(?![0-9A-Za-z_-])")
    #: A word of this many hex letters or more is an identifier — a commit, a hash, an id drawn at random — and the digits in it are its
    #: own, even where they read as a port of the run: main's pipeline 2484 on 2026-12-06 opened its entry on port 32781, the tail of a
    #: model's id on a machine (`mm:` and twelve letters of a SHA1), and three answers read `mm:4b9bacb<entry>` (issue #506). Seven is the
    #: shortest a commit is said by: the commit rule takes this tree's from seven letters, as git does, and every id the caravan makes is
    #: longer (eight letters after `client-`, `c` and `g`, twelve after `mm:`). The commit rule's own bound, no hex letter on either side,
    #: cannot be a port's: `c` is a hex letter, and a cell of before is `c<port>`. A port has five digits at most (65535), so `c<port>` is
    #: six letters at most, and its port is still said by the port's word.
    IDENTIFIER_LETTERS = 7

    def __init__(self, folders, ports, commit=None):
        """`folders` and `ports` map each to the word it is said by. `commit` is this tree's unless a test names another: a pin of a
        commit's form cannot wait for a HEAD of that form."""
        now = time.time()
        machine = socket.gethostname()
        self.folders = {str(folder): word for folder, word in folders.items()}
        self.ports = dict(ports)
        self.days = {time.strftime("%Y-%m-%d", time.gmtime(now)): "<today>", time.strftime("%Y-%m-%d", time.gmtime(now - 86400)): "<yesterday>"}
        #: The first day of a period the counters answer with, computed off the clock (rust/crates/admin/src/monitoring/token_counters/
        #: answers.rs `first_day`): a month counts back 30 days, a week 7, a day 1. It is a day of the run, not a day the program
        #: stored — so it is said by the word of how far back it lies, and the promise holds on every day (2026-11-20: the frozen
        #: answer said "2026-10-21", recorded on the 19th, and the comparison went red at 00:00 UTC on the 20th).
        self.period_days = {
            time.strftime("%Y-%m-%d", time.gmtime(now - days * 86400)): ("<today>" if days == 0 else f"<day-{days}>")
            for days in range(0, 31)
        }
        self.machines = sorted({machine, machine.split(".")[0], machine.lower(), machine.split(".")[0].lower()}, key=len, reverse=True)
        self.version = re.search(r'pub const VERSION: &str = "([^"]+)"', (ROOT / "rust/crates/admin/src/lib.rs").read_text()).group(1)
        self.commit = self.tree_commit() if commit is None else commit
        self.address = self.machine_address()
        self.clients = {}
        self.cells = {}
        self.groups = {}

    @staticmethod
    def tree_commit():
        """The commit this tree is at, as git says it. "" when git says none: outside a checkout no word is a commit."""
        return subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()

    @staticmethod
    def machine_address():
        """The address this machine says it is at: the interface the kernel picks towards the world, no packet sent. "" when it has none."""
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
            try:
                probe.connect(("8.8.8.8", 80))
            except OSError:
                return ""
            return probe.getsockname()[0]

    def name_port(self, port, word):
        """A port the scenario opened on its way."""
        self.ports[port] = word

    def port_words(self, text):
        """`text` with each port of the run said by its word, where it stands as a port: not inside a longer number, and not inside an
        identifier (IDENTIFIER_LETTERS). A match is the whole word of hex letters the port stands in, so its length is the word's."""
        for port, word in self.ports.items():
            alone = rf"(?<![0-9]){port}(?![0-9])"
            text = re.sub(rf"(?<![0-9a-f])[0-9a-f]*{alone}[0-9a-f]*", functools.partial(self.port_in_word, alone, word), text)
        return text

    def port_in_word(self, alone, word, found):
        """The word of hex letters a port stands in: an identifier stays as it is, and in a shorter word the port is said by its word."""
        hex_word = found.group()
        return hex_word if len(hex_word) >= self.IDENTIFIER_LETTERS else re.sub(alone, word, hex_word)

    def client_word(self, found):
        """The word of a client's random id: the first met is `<client 1>`."""
        return self.clients.setdefault(found.group(), f"<client {len(self.clients) + 1}>")

    def cell_word(self, found):
        """The word of a new cell's random name: the first met is `<cell 1>`."""
        return self.cells.setdefault(found.group(), f"<cell {len(self.cells) + 1}>")

    def group_word(self, found):
        """The word of a new on-demand group's random id: the first met is `<group 1>`."""
        return self.groups.setdefault(found.group(), f"<group {len(self.groups) + 1}>")

    def words(self, text, quoted: bool = False):
        """`text` with the words of this run said by their words. The rules run in order: what one took is not there for the next.

        This tree's commit goes right after the folders, before every rule of a shape: a commit is a word of hex letters, and a shape can be
        it or lie inside it. Said by nine letters, a commit that starts with `c` is `c` and eight hex digits, a new cell's name (main's
        c69c92f8 on 2026-11-08 read `<cell 1>`: one commit in 16 starts with `c`); a port's digits can stand between two of its letters, and
        ten of its digits can read as a moment. A word that is this tree's commit is the commit: a cell drawn with its first seven letters is
        one in 16⁶.
        """
        out = text
        for folder, word in self.folders.items():
            out = out.replace(folder, word)
        if self.commit:
            out = re.sub(rf"(?<![0-9a-f]){self.commit[:7]}[0-9a-f]*(?![0-9a-f])", "<commit>", out)
        out = self.port_words(out)
        if not quoted:
            for day, word in self.days.items():
                out = out.replace(day, word)
        out = self.STAMP.sub("<stamp>", self.MOMENT_WORDS.sub("<moment>", out))
        out = self.CLIENT_ID.sub(self.client_word, out)
        out = self.CELL_ID.sub(self.cell_word, out)
        out = self.GROUP_ID.sub(self.group_word, out)
        out = re.sub(r"/run/user/[0-9]+/", "/run/user/<uid>/", out)
        out = re.sub(rf"(?<![0-9.]){re.escape(self.version)}(?![0-9.])", "<version>", out)
        for machine in self.machines:
            out = re.sub(rf"(?<![\w-]){re.escape(machine)}(?![\w-])", "<this machine>", out)
        if self.address:
            out = re.sub(rf"(?<![0-9.]){re.escape(self.address)}(?![0-9.])", "<this machine's address>", out)
        return out

    def clean(self, value, key: str = ""):
        """`key` is the field the value sits under: it says whether the text is the program's own words, where a day is a word of the answer."""
        quoted = key in self.OWN_WORDS
        if isinstance(value, dict):
            return {self.words(name): self.clean(item, name) for name, item in value.items()}
        if isinstance(value, (list, tuple)):
            return [self.clean(item, key) for item in value]
        if isinstance(value, str):
            # The counters' period start is a day the program works out of the clock (`first_day`), so it is said by how far back
            # it lies: a promise recorded on one day holds on the next, and the machine's own day is no part of the answer.
            if key == "from":
                return self.period_days.get(value, self.words(value, quoted))
            return self.words(value, quoted)
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            return value
        if value != value:
            return "<not a number>"
        if value == 0 and math.copysign(1, value) < 0:
            return "<negative zero>"  # equal to 0 for Python, and an answer says it as "-0.0"
        if value in self.ports:
            return self.ports[value]
        return "<moment>" if abs(value) < 2_000_000_000 and int(value) in self.MOMENTS else value
