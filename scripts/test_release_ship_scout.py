#!/usr/bin/env python3
"""What a delivery carries and says (deploy/nas/release_ship.py, scout_ship.py): one commit for every part, and the content the controller follows by.

A delivery names its commit once, by the full hash, and reads every part of the release from it (Commit, issue #140): on 2026-11-16 another
session's fetch moved origin/main under a delivery, and the release was built of two commits. The controller hands a release to the machines by
itself, and only when the scout in it changed (rust/crates/admin/src/fleet/scout_follow.rs). It reads that from `content` in scout-bundle.json:
the program's bytes and its scripts' tree. Pinned here by values, with a fake world:

- one commit: origin/main is read once, right after the fetch, and moves under the delivery after that read; every archive, show and rev-parse
  still names the commit read, and the builder's source, the Mac's, the page, the cell servers, VERSION, each bundle's scripts, the release's
  folder, the facts and the name waited for are all of it. The same for scout_ship.py, which sends the builder contract/ of that commit too
  (negative: the fake's origin/main does move, or the pin would hold by luck);
- VERSION before the link: a release whose VERSION, as it arrived, names another commit, none, or this one abbreviated otherwise stops the
  delivery with the words why, the link where it was and the half-made folder gone (negative: VERSION as git archive writes it lets it through);
- one program and one tree are one content; another program or another tree is another (negative: the archive's own times are not in it);
- the facts the release brings carry the content beside the bundle's sum, a file of each for each kind of machine (contract/scout_platforms.json);
- what the running release says of its scout: its facts, or nothing for none, for an unreadable file and for one that is no object;
- the line the delivery ends with: the same scout, a changed one, and one said for the first time;
- the kinds of machine come from the table of the delivery's commit, and the builder's target is the table's;
- the scout for a Mac is built here only on a Mac with Apple Silicon and cargo, with the table's target, and a build that cannot be or that failed
  is said, not a release that stops: a whole delivery on a fake world carries both bundles, or the Linux one alone with the words why;
- the gauge of a card's link (rust/crates/scout/gauges/card_bandwidth.c, issue #109) is built beside the scout by the image's gcc and lies beside
  it, runnable, in the Linux bundle alone (negative: a Mac's scout measures no card); another gauge is another content, and a bundle with no
  gauge keeps the content it had before there were gauges.

The public mirror carries no deploy/nas/: there the test says so and passes.

Run: python3 scripts/test_release_ship_scout.py
"""
import hashlib
import importlib.util
import io
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAS = ROOT / "deploy" / "nas"
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402

PLATFORMS = Contract.table("scout_platforms")["platforms"]
LINUX, MAC = (next(row for row in PLATFORMS if row["platform"] == word) for word in ("linux-x86_64", "darwin-arm64"))
#: The commit origin/main names when a delivery starts, and the one it names after another session's fetch: the two of 2026-11-16.
FIRST = "6d2dbaaa" + "0" * 32
THEN = "1b295691" + "f" * 32


class FakeRun:
    """git as a delivery asks it, on a fake repository whose origin/main moves: the first read of the ref answers `first`, every later read `then`,
    as when another session fetches in the middle of a delivery (the refs of origin are shared by every worktree). Every commit has the scripts'
    tree `tree` and the table of the kinds of machine as this checkout has it; each part it archives says whose it is, `<part>/.commit` holding
    the full hash, and VERSION is what `stamp` makes of the hash: the short name with a newline, as git archive's export-subst writes it."""

    def __init__(self, tree="t1", first=FIRST, then=None, stamp=lambda full: full[:8] + "\n", version="2.2.0"):
        self.tree = tree
        #: The version the commit's lib.rs names; None, a lib.rs with no version line.
        self.version = version
        self.first = first
        self.then = then or first
        self.stamp = stamp
        self.reads_of_main = 0
        self.commands = []

    def named(self, name):
        """The full hash `name` stands for: origin/main as the ref stands at this read, a hash for itself."""
        if name != "origin/main":
            return name
        self.reads_of_main += 1
        return self.first if self.reads_of_main == 1 else self.then

    def archive(self, full, parts):
        out = io.BytesIO()
        with tarfile.open(fileobj=out, mode="w") as packed:
            for part in parts:
                name, data = ("VERSION", self.stamp(full).encode()) if part == "VERSION" else (f"{part}/.commit", full.encode())
                member = tarfile.TarInfo(name)
                member.size = len(data)
                packed.addfile(member, io.BytesIO(data))
        return out.getvalue()

    def __call__(self, command, **_):
        self.commands.append(command)
        words = git_words(command)
        verb, last = words[0], words[-1]
        said = b""
        if verb == "rev-parse" and "--verify" in words:
            said = self.named(last.removesuffix("^{commit}")).encode() + b"\n"
        elif verb == "rev-parse" and "--short" in words:
            said = self.named(last)[:8].encode() + b"\n"
        elif verb == "rev-parse":
            self.named(last.split(":", 1)[0])
            said = self.tree.encode() + b"\n"
        elif verb == "show" and last.endswith(":rust/crates/admin/src/lib.rs"):
            self.named(last.split(":", 1)[0])
            line = f'pub const VERSION: &str = "{self.version}";' if self.version else "// no version here"
            said = f"//! The controller.\n\n{line}\n".encode()
        elif verb == "show":
            self.named(last.split(":", 1)[0])
            said = (ROOT / "contract/scout_platforms.json").read_bytes()
        elif verb == "archive":
            said = self.archive(self.named(words[1]), words[2:])
        return subprocess.CompletedProcess(command, 0, stdout=said)


def git_words(command):
    """What git was asked, past `git` and its `-C <folder>`."""
    words = list(command[1:])
    return words[2:] if words[:1] == ["-C"] else words


class FakeMachines:
    """The machines: what was sent where (a tar sent to `tar -x… -C <folder>` lies there file by file), a file's sum as it arrived, a file as it
    lies, and the running release's facts."""

    def __init__(self, current=b""):
        self.current = current
        self.files = {}
        self.commands = []

    def on(self, host, command, stdin=None):
        self.commands.append(command)
        if command.startswith("cat > "):
            self.files[command.removeprefix("cat > ")] = stdin
            return b""
        if " tar -x" in command and stdin is not None:
            self.unpack(command.rsplit(" -C ", 1)[1].split()[0], stdin)
            return b""
        if command.startswith("sha256sum "):
            return hashlib.sha256(self.files[command.removeprefix("sha256sum ")]).hexdigest().encode() + b"  file\n"
        if command.startswith("cat ") and ("current/scout-bundle.json" in command or "current/SEMVER" in command):
            return self.current
        if command.startswith("cat ") and command.split()[1] in self.files:
            return self.files[command.split()[1]]
        return b""

    def unpack(self, folder, packed):
        with tarfile.open(fileobj=io.BytesIO(packed)) as tar:
            for member in tar.getmembers():
                if member.isfile():
                    self.files[f"{folder}/{member.name}"] = tar.extractfile(member).read()


class FakeWorld(FakeMachines):
    """The two machines for a whole delivery: the builder hands out its programs; once the link has moved, the NAS's controller says the VERSION of
    the release the link names, as the real one does at /healthz."""

    def __init__(self, scout=b"linux scout"):
        super().__init__()
        self.scout = scout
        self.moved = False
        self.says = "before"
        self.linked = None

    def on(self, host, command, stdin=None):
        if "curl -s --max-time 5" in command:
            return json.dumps({"version": self.says}).encode()
        if "mv -T current.new current" in command:
            place = command.split(" && mv ", 1)[1].split(".new ", 1)[0]
            self.linked = command.split("ln -sfn releases/", 1)[1].split()[0]
            self.says = self.files.get(f"{place}.new/VERSION", b"").decode().strip() or None
            self.moved = True
        if command.startswith("cat ") and "/target/" in command:
            return self.scout if "caravan-scout" in command else b"program"
        if command.startswith("cat ") and "/current/" in command:
            return b""
        return super().on(host, command, stdin)


class FakeScoutMachine(FakeMachines):
    """The machine scout_ship.py delivers to, and the builder: nothing in the middle of a start, the program the builder made, and the unit running
    the release the link names once it has moved."""

    def __init__(self):
        super().__init__()
        self.linked = None

    def on(self, host, command, stdin=None):
        if command.startswith("python3 - <<"):
            return json.dumps({"cells": {"22001": "ready"}, "jobs": []}).encode()
        if "ln -sfn releases/" in command:
            self.linked = command.split("ln -sfn releases/", 1)[1].split()[0]
        if "readlink /proc/" in command:
            return f"/home/someone/caravan-scout-rust/releases/{self.linked}/caravan-scout\n".encode() if self.linked else b""
        if "/api/pairing" in command:
            return b"200"
        if command.startswith("cat ") and "/target/" in command:
            return b"the scout"
        return super().on(host, command, stdin)


class FakeClock:
    """Time that passes only while the delivery sleeps: a wait of 720 s ends at once."""

    def __init__(self):
        self.now = 1_800_000_000.0

    def __call__(self):
        return self.now

    def sleep(self, seconds):
        self.now += seconds


class FakeLocal:
    """This machine's builds: a program, or the words why there is none."""

    def __init__(self, program=None, why=None):
        self.program = program
        self.why = why
        self.started = []

    def start(self, row, commit):
        self.started.append((row["platform"], commit))
        return self

    def finish(self):
        return self.program, (None if self.program else self.why)


class Check:
    def __init__(self):
        self.failed = []

    def that(self, ok, words):
        if not ok:
            self.failed.append(words)

    def build_context(self, module):
        """The deploy build must see compile-time contracts beside Rust, as a checkout does."""
        run, machines = FakeRun("tree"), FakeMachines()
        ship = module.ReleaseShip(machines=machines, run=run)
        ship.build(commit(module, run))
        archive = next(command for command in run.commands if "archive" in command)
        self.that("rust" in archive and "contract" in archive, "the release source packet leaves out compile-time dictionaries")
        build = next(command for command in machines.commands if "docker run --rm" in command)
        self.that("/rust:/build/rust:ro" in build and "/contract:/build/contract:ro" in build and "-w /build/rust " in build,
                  "the deploy container cannot resolve ../contract beside its Rust workspace")


def load(name):
    """A module of deploy/nas by its file; registered by name, as scout_ship imports release_ship."""
    spec = importlib.util.spec_from_file_location(name, NAS / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def commit(module, run=None):
    """The delivery's commit, FIRST, as Commit.of_main names it, read through `run`."""
    return module.Commit(run or FakeRun(), FIRST, FIRST[:8])


def quietly(modules, call):
    """What `call` printed, and the words it stopped with (None when it ran through): its prints and its exit are caught, not shown."""
    printed = []
    for module in modules:
        module.print = lambda *words, **_: printed.append(" ".join(str(word) for word in words))
    try:
        call()
        return printed, None
    except SystemExit as stop:
        return printed, str(stop)
    finally:
        for module in modules:
            del module.print


def contents(module, check):
    ship = module.ReleaseShip(machines=FakeMachines(), run=FakeRun())
    content = lambda tree, program: ship.content(commit(module, FakeRun(tree)), program)  # noqa: E731
    one = content("t1", b"program")
    check.that(one == content("t1", b"program"), "one program and one tree are not one content")
    check.that(len(one) == 64 and int(one, 16) >= 0, f"the content is no sum: {one}")
    check.that(one != content("t1", b"program2"), "negative: another program is the same content")
    check.that(one != content("t2", b"program"), "negative: another tree of scripts is the same content")
    at = lambda moment: module.ReleaseShip(machines=FakeMachines(), run=FakeRun("t1"), clock=lambda: moment).content(commit(module), b"program")  # noqa: E731
    check.that(at(1.0) == at(9.0), "negative: the moment of the build is in the content")


def facts_brought(module, check):
    machines = FakeMachines()
    ship = module.ReleaseShip(machines=machines, run=FakeRun())
    ship.prune = lambda: None
    linux, mac = b"the bundle", b"the bundle for a Mac"
    _, stopped = quietly([module], lambda: ship.bring(commit(module), {}, b"", [(LINUX, linux, "c0ffee"), (MAC, mac, "beef")]))
    check.that(stopped is None, f"a release of the right VERSION was not brought: {stopped}")
    place = f"{ship.FOLDER}/releases/{FIRST[:8]}.new"
    for row, bundle, content in ((LINUX, linux, "c0ffee"), (MAC, mac, "beef")):
        facts = json.loads(machines.files.get(f"{place}/{row['facts']}", b"null"))
        want = {"commit": FIRST[:8], "version": "2.2.1", "sha256": hashlib.sha256(bundle).hexdigest(), "bytes": len(bundle), "content": content}
        check.that(facts == want, f"the facts brought for {row['platform']}: {facts}")
        check.that(machines.files.get(f"{place}/{row['bundle']}") == bundle, f"the bundle for {row['platform']} is not where the table says")
    check.that(LINUX["facts"] == "scout-bundle.json" and LINUX["bundle"] == "scout-bundle.tar.gz", "the Linux bundle keeps the names releases had")
    check.that(machines.files.get(f"{place}/{ship.SEMVER}") == b"2.2.1", "the release carries its bumped version beside the code")


def elsewhere(version):
    """release_ship as it stands in another checkout, whose lib.rs names `version`: a delivery run from a tree behind origin/main."""
    folder = Path(tempfile.mkdtemp())
    (folder / "deploy" / "nas").mkdir(parents=True)
    (folder / "deploy" / "nas" / "release_ship.py").write_bytes((NAS / "release_ship.py").read_bytes())
    (folder / "rust" / "crates" / "admin" / "src").mkdir(parents=True)
    (folder / "rust" / "crates" / "admin" / "src" / "lib.rs").write_text(f'pub const VERSION: &str = "{version}";\n', encoding="utf-8")
    spec = importlib.util.spec_from_file_location("release_ship_elsewhere", folder / "deploy" / "nas" / "release_ship.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return folder, module


def versions(module, check):
    bump = module.ReleaseShip.bump_patch
    check.that(bump("2.1.0", "2.2.0") == "2.1.1" and bump("2.1.9", "2.2.0") == "2.1.10" and bump("2.9.9", "2.2.0") == "2.9.10",
               "the patch grows, carrying into the next place")
    check.that(bump("3.4.5", "2.2.0") == "3.4.6", "major and minor stay; only the patch grows")
    for bad in ("", "2.1", "2.1.x", "v2.1.0", None):
        check.that(bump(bad, "2.2.0") == "2.2.1", f"negative: {bad!r} is not a version; the base starts")
    # The base is the version the delivery's commit names in lib.rs, the line the public copy's commit is named by too (issue #658): read
    # from that commit, as every other part of the release is, and not from the tree the delivery runs in.
    def ship(current, version="2.2.0", of=module):
        run = FakeRun("t1", version=version)
        return of.ReleaseShip(machines=FakeMachines(current), run=run).next_version(commit(of, run))
    check.that(ship(b"") == "2.2.1", "nothing runs yet: the base's next patch")
    check.that(ship(b"2.2.7") == "2.2.8", "the running version's patch grows")
    check.that(ship(b"2.1.260") == "2.2.0",
               f"the board ran 2.1.x when the code came to name 2.2.0: the delivery carries the base, not 2.1.261: {ship(b'2.1.260')}")
    check.that(ship(b"2.2.0") == "2.2.1", "the base running: its next patch")
    check.that(ship(b"3.0.4") == "3.0.5", "a version past the base keeps growing")
    check.that(ship(b"not a version") == "2.2.1", "negative: an unreadable SEMVER starts from the base")
    check.that(ship(b"2.2.7", version="2.3.0") == "2.3.0", "the commit names 2.3.0: its base, whatever the tree says")
    folder, behind = elsewhere("2.1.0")
    try:
        said = ship(b"2.1.260", of=behind)
    except SystemExit as stop:
        said = f"stopped: {stop}"
    finally:
        shutil.rmtree(folder)
    check.that(said == "2.2.0", f"the tree's lib.rs names 2.1.0, the delivery's commit 2.2.0: the board gets the commit's base, not {said}")
    _, stopped = quietly([module], lambda: ship(b"2.1.260", version=None))
    check.that(bool(stopped) and "no version line" in str(stopped),
               f"negative: the commit's lib.rs has no version line: the delivery stops with words, not a number: {stopped!r}")


def running(module, check):
    said = lambda current: module.ReleaseShip(machines=FakeMachines(current), run=FakeRun("t1")).running_scout(LINUX["facts"])  # noqa: E731
    facts = {"commit": "aaaa1111", "sha256": "ff", "bytes": 3, "content": "c1"}
    check.that(said(json.dumps(facts).encode()) == facts, "the running release's facts are not read")
    for nothing in (b"", b"  \n", b"not json", b"[1, 2]"):
        check.that(said(nothing) == {}, f"negative: {nothing!r} reads as something")


def lines(module, check):
    line = module.ReleaseShip.scouts_line
    same = line({"commit": "aaaa1111", "content": "c1"}, "c1")
    changed = line({"commit": "aaaa1111", "content": "c1"}, "c2")
    check.that("aaaa1111" in same and "same" in same and "keep theirs" not in same, f"the same scout: {same}")
    for line_with_content in (same, changed):
        check.that("differs" in line_with_content and "cannot be compared" in line_with_content and "next report" in line_with_content,
                   f"a machine may have missed a release or run one no longer kept: {line_with_content}")
    check.that("changed since aaaa1111" in changed and "next report" in changed, f"a changed scout: {changed}")
    first = line({"commit": "aaaa1111", "sha256": "ff"}, "c2")
    check.that("first time" in first and "next report" in first, f"negative: a release that said nothing is not the same scout: {first}")
    check.that("first time" in line({}, "c2"), "no running release")


def platforms(module, check):
    table = module.ScoutPlatforms.of(commit(module))
    check.that(table.on_builder()["platform"] == "linux-x86_64" and [row["platform"] for row in table.elsewhere()] == ["darwin-arm64"],
               f"the kinds of machine: {table.rows}")
    check.that(module.ReleaseShip.STATIC == LINUX["target"], "the builder builds the Linux scout for another target than the table says")


class Machine:
    """This machine's cargo, as LocalScout runs it: what it was asked, and a program it leaves where cargo would, or a failure."""

    def __init__(self, folder, fails=0):
        self.folder = Path(folder)
        self.fails = fails
        self.asked = None

    def spawn(self, argv, cwd, env, stdout, stderr):
        self.asked = (argv, Path(cwd), env)
        target = argv[argv.index("--target") + 1]
        program = Path(env["CARGO_TARGET_DIR"]) / target / "release" / "caravan-scout"
        program.parent.mkdir(parents=True, exist_ok=True)
        program.write_bytes(b"a scout for a Mac")
        stdout.write(b"   Compiling scout\nerror: it did not build\n" if self.fails else b"   Finished\n")
        stdout.flush()
        fails = self.fails

        class Done:
            def wait(self):
                return fails

        return Done()


def local_builds(module, check):
    with tempfile.TemporaryDirectory() as raw:
        def local(machine, cargo, fails=0):
            spawned = Machine(raw, fails)
            built = module.LocalScout(spawn=spawned.spawn, machine=lambda: machine, which=lambda _: cargo, folder=raw)
            built.CARGO = ()
            return built, spawned

        linux, _ = local("Linux-x86_64", "/usr/bin/cargo")
        program, why = linux.start(MAC, commit(module)).finish()
        check.that(program is None and "Linux-x86_64" in why and "Darwin-arm64" in why, f"negative: a Linux machine builds the Mac scout: {why}")
        bare, _ = local("Darwin-arm64", None)
        program, why = bare.start(MAC, commit(module)).finish()
        check.that(program is None and "no cargo" in why, f"negative: a Mac without cargo: {why}")
        mac, spawned = local("Darwin-arm64", "/opt/cargo")
        program, why = mac.start(MAC, commit(module)).finish()
        check.that((program, why) == (b"a scout for a Mac", None), f"a Mac with cargo builds it: {program!r} {why}")
        argv, cwd, env = spawned.asked
        check.that(argv == ["/opt/cargo", "build", "--locked", "--release", "--target", MAC["target"], "-p", "scout"], f"what cargo was asked: {argv}")
        check.that(cwd == Path(raw) / "src" / "rust" and env["CARGO_TARGET_DIR"] == str(Path(raw) / "target"), f"where it built: {cwd} {env['CARGO_TARGET_DIR']}")
        check.that(env["PATH"].split(":")[0] == "/opt", f"rustup's cargo finds rustc beside it only by PATH: {env['PATH'][:80]}")
        check.that(env["CARAVAN_BUILD_COMMIT"] == FIRST[:8], f"the Mac's build is named otherwise than the commit: {env['CARAVAN_BUILD_COMMIT']}")
        for part in ("rust", "contract"):
            built_from = Path(raw) / "src" / part / ".commit"
            check.that(built_from.is_file() and built_from.read_text() == FIRST, f"the Mac builds {part}/ of another commit than the delivery's")
        failed, _ = local("Darwin-arm64", "/opt/cargo", fails=101)
        program, why = failed.start(MAC, commit(module)).finish()
        check.that(program is None and "failed (101)" in why and "it did not build" in why, f"a build that failed says its last lines: {why}")


def deliveries(module, check):
    """A whole delivery on a fake world: both bundles when this machine built the Mac scout, the Linux one alone and the words why when it did not."""
    for local, carried in ((FakeLocal(program=b"mac scout"), ["linux-x86_64", "darwin-arm64"]), (FakeLocal(why="this machine has no cargo"), ["linux-x86_64"])):
        world, clock = FakeWorld(), FakeClock()
        ship = module.ReleaseShip(machines=world, run=FakeRun(), clock=clock, sleep=clock.sleep, local=local)
        printed, stopped = quietly([module], ship.deliver)
        check.that(stopped is None, f"a whole delivery stopped: {stopped}")
        place = f"{ship.FOLDER}/releases/{FIRST[:8]}.new"
        brought = [row["platform"] for row in PLATFORMS if f"{place}/{row['facts']}" in world.files]
        check.that(brought == carried, f"the bundles brought: {brought}, not {carried}")
        asked = [(platform, named.full) for platform, named in local.started]
        check.that(asked == [("darwin-arm64", FIRST)], f"the Mac scout is asked of this machine for the commit: {asked}")
        linux_bundle = members(world.files.get(f"{place}/{LINUX['bundle']}"))
        check.that("card-bandwidth" in linux_bundle, f"the Linux bundle carries the card's gauge: {sorted(linux_bundle)}")
        if "darwin-arm64" in carried:
            mac_bundle = world.files.get(f"{place}/{MAC['bundle']}")
            check.that(bool(mac_bundle) and "card-bandwidth" not in members(mac_bundle),
                       f"negative: the Mac's bundle is missing or carries a card gauge: {sorted(members(mac_bundle))}")
        said = "\n".join(printed)
        check.that("linux-x86_64: the scout is said for the first time" in said, f"the Linux scout's line: {said}")
        if "darwin-arm64" in carried:
            check.that("darwin-arm64: the scout is said for the first time" in said, f"the Mac scout's line: {said}")
        else:
            check.that("darwin-arm64: this release carries no scout, this machine has no cargo" in said, f"negative: a missing Mac scout is said: {said}")
        check.that(f"the caravan on the NAS runs {FIRST[:8]} (v2.2.1)" in printed, f"the delivery does not end on the commit running: {said}")


def members(bundle):
    """{name: (mode, bytes)} of a bundle's files; none when there is no bundle."""
    if not bundle:
        return {}
    with tarfile.open(fileobj=io.BytesIO(bundle)) as packed:
        return {member.name: (member.mode, packed.extractfile(member).read()) for member in packed.getmembers() if member.isfile()}


def member(bundle, name):
    """The bytes of one file of a bundle; None when there is no bundle or no such file."""
    return members(bundle).get(name, (None, None))[1]


def one_read(run, check, who, archived):
    """The git a delivery ran: the fetch, origin/main read once right after it, and every archive, show and rev-parse from then on naming the
    commit that read gave, with exactly these parts archived."""
    git = [git_words(command) for command in run.commands]
    reads = [words for words in git if any("origin/main" in word for word in words)]
    check.that(reads == [["rev-parse", "--verify", "origin/main^{commit}"]], f"{who}: origin/main is read more than once, or otherwise: {reads}")
    check.that(git[:2] == [["fetch", "-q", "origin"], ["rev-parse", "--verify", "origin/main^{commit}"]],
               f"{who}: the delivery does not begin with the fetch and its one read of the ref: {git[:2]}")
    for words in git[2:]:
        verb, last = words[0], words[-1]
        if verb == "archive":
            names_it = len(words) > 1 and words[1] == FIRST
        elif verb in ("show", "rev-parse"):
            names_it = last == FIRST or last.startswith(FIRST + ":")
        else:
            names_it = False
        check.that(names_it, f"{who}: git {' '.join(words)} does not name the commit the delivery read ({FIRST})")
    parts = sorted(tuple(words[2:]) for words in git if words[0] == "archive")
    check.that(parts == sorted(tuple(one) for one in archived), f"{who}: the parts archived: {parts}")


def one_commit(module, scout_module, check):
    """origin/main moves under a delivery after its one read (another session's fetch, 2026-11-16): every part still comes from the commit read."""
    moving = FakeRun(first=FIRST, then=THEN)
    check.that([moving.named("origin/main") for _ in range(3)] == [FIRST, THEN, THEN],
               "negative: the fake's origin/main does not move after its first read, and the pins below would hold by luck")
    short = FIRST[:8]
    run, world, clock = FakeRun(first=FIRST, then=THEN), FakeWorld(), FakeClock()
    with tempfile.TemporaryDirectory() as raw:
        mac = Machine(raw)
        local = module.LocalScout(spawn=mac.spawn, machine=lambda: "Darwin-arm64", which=lambda _: "/opt/cargo", folder=raw)
        local.CARGO = ()
        ship = module.ReleaseShip(machines=world, run=run, clock=clock, sleep=clock.sleep, local=local)
        printed, stopped = quietly([module], ship.deliver)
        mac_source = Path(raw) / "src" / "rust" / ".commit"
        mac_source = mac_source.read_bytes() if mac_source.is_file() else None
        mac_env = mac.asked[2] if mac.asked else {}
    check.that(stopped is None, f"origin/main moving under the delivery stopped it: {stopped}")
    one_read(run, check, "release_ship", [ship.SOURCE, ship.SOURCE, ship.FILES, (ship.SCOUT_SCRIPTS,), (ship.SCOUT_SCRIPTS,)])
    build, place = f"$HOME/{ship.BUILD}", f"{ship.FOLDER}/releases/{short}.new"
    arrived = {
        "the builder's rust/": world.files.get(f"{build}/rust/.commit"),
        "the builder's contract/": world.files.get(f"{build}/contract/.commit"),
        "the Mac's source": mac_source,
        "the release's static/": world.files.get(f"{place}/static/.commit"),
        "the release's cells/": world.files.get(f"{place}/cells/.commit"),
        "the Linux bundle's scripts": member(world.files.get(f"{place}/{LINUX['bundle']}"), "scripts/.commit"),
        "the Mac bundle's scripts": member(world.files.get(f"{place}/{MAC['bundle']}"), "scripts/.commit"),
    }
    for part, said in arrived.items():
        check.that(said == FIRST.encode(), f"release_ship: {part} is of {said!r}, not of the commit the delivery read ({short})")
    check.that(world.files.get(f"{place}/VERSION") == f"{short}\n".encode(), f"release_ship: the release's VERSION: {world.files.get(f'{place}/VERSION')!r}")
    for row in (LINUX, MAC):
        facts = json.loads(world.files.get(f"{place}/{row['facts']}", b"{}"))
        check.that(facts.get("commit") == short, f"release_ship: the {row['platform']} facts name {facts.get('commit')!r}, not {short}")
    built = next((command for command in world.commands if "docker run --rm" in command), "")
    check.that(f"CARAVAN_BUILD_COMMIT={short} " in built, "release_ship: the builder's programs are named otherwise than the commit")
    check.that(mac_env.get("CARAVAN_BUILD_COMMIT") == short, f"release_ship: the Mac's scout is named {mac_env.get('CARAVAN_BUILD_COMMIT')!r}")
    check.that((world.linked, world.says) == (short, short), f"release_ship: the link names {world.linked}, the controller says {world.says}")
    check.that(f"the caravan on the NAS runs {short} (v2.2.1)" in printed, f"release_ship: the delivery's last lines: {printed}")

    run, machine, clock = FakeRun(first=FIRST, then=THEN), FakeScoutMachine(), FakeClock()
    ship = scout_module.ScoutShip("machine", machines=machine, run=run, clock=clock, sleep=clock.sleep)
    printed, stopped = quietly([module, scout_module], ship.deliver)
    check.that(stopped is None, f"scout_ship: origin/main moving under the delivery stopped it: {stopped}")
    one_read(run, check, "scout_ship", [ship.SOURCE, (ship.SCOUT_SCRIPTS,)])
    place = f"{ship.FOLDER}/releases/{short}.new"
    arrived = {
        "the builder's rust/": machine.files.get(f"{build}/rust/.commit"),
        "the builder's contract/": machine.files.get(f"{build}/contract/.commit"),
        "the release's scripts": machine.files.get(f"{place}/scripts/.commit"),
    }
    for part, said in arrived.items():
        check.that(said == FIRST.encode(), f"scout_ship: {part} is of {said!r}, not of the commit the delivery read ({short})")
    sent = next((command for command in machine.commands if f"tar -x -C {build}" in command), "")
    check.that(f"rm -rf {build}/rust {build}/contract " in sent, f"negative: scout_ship builds beside a contract/ another delivery left: {sent}")
    check.that(machine.linked == short, f"scout_ship: the link names {machine.linked}, not {short}")
    check.that(f"machine runs the scout in Rust, {short}" in printed, f"scout_ship: the delivery's last lines: {printed}")


def version_gate(module, check):
    """Before the link moves, the release's VERSION as it arrived names the commit: else the delivery stops, switches nothing and says why."""
    named = commit(module)
    check.that(named.named_by(FIRST[:8]) and named.named_by(FIRST[:8] + "\n"), "VERSION as git archive writes it does not name its commit")
    for wrong in ("", "$Format:%h$", THEN[:8], FIRST[:9], FIRST[:7], FIRST):
        check.that(not named.named_by(wrong), f"negative: VERSION {wrong!r} names {FIRST[:8]}, and the wait would never end")
    for word, stamp in (("of another commit", lambda full: THEN[:8] + "\n"), ("left unfilled", lambda full: "$Format:%h$\n"),
                        ("empty", lambda full: ""), ("abbreviated otherwise", lambda full: full[:9] + "\n")):
        world, clock = FakeWorld(), FakeClock()
        ship = module.ReleaseShip(machines=world, run=FakeRun(stamp=stamp), clock=clock, sleep=clock.sleep, local=FakeLocal(why="no cargo here"))
        printed, stopped = quietly([module], ship.deliver)
        place = f"{ship.FOLDER}/releases/{FIRST[:8]}.new"
        check.that(bool(stopped) and "VERSION" in stopped and FIRST in stopped and "nothing was switched" in stopped,
                   f"negative: a VERSION {word} did not stop the delivery with the words why: {stopped!r}")
        check.that(not world.moved and not any("current.new" in command for command in world.commands),
                   f"negative: a VERSION {word}: the link moved")
        check.that(f"rm -rf {place}" in world.commands, f"a VERSION {word}: the half-made release is left behind")
        check.that(not any(" runs " in line for line in printed), f"negative: a VERSION {word}: the delivery said it runs: {printed}")


def gauges(module, check):
    """The card's gauge: built by the image's gcc beside the scout, packed beside it runnable, and part of what the scout is."""
    ship = module.ReleaseShip(machines=FakeMachines(), run=FakeRun("t1"), clock=lambda: 1.0)
    named = commit(module)
    script = ship.build_script()
    check.that("gcc -O2 -Wall -Wextra -Werror -o /target/card-bandwidth /build/rust/crates/scout/gauges/card_bandwidth.c -ldl" in script,
               f"the gauge is built beside the scout, every warning an error: {script}")
    check.that((ROOT / ship.CARD_GAUGE_SOURCE).is_file(), f"the gauge's source is where the build reads it: {ship.CARD_GAUGE_SOURCE}")
    beside = members(ship.bundle(named, b"scout", {"card-bandwidth": b"gauge"}))
    check.that(beside.get("card-bandwidth") == (0o755, b"gauge") and beside.get("caravan-scout") == (0o755, b"scout"),
               f"the gauge lies beside the scout, runnable: {sorted(beside)}")
    check.that("card-bandwidth" not in members(ship.bundle(named, b"scout")), "negative: a bundle given no gauge carries none")
    one = ship.content(named, b"scout", {"card-bandwidth": b"g1"})
    check.that(one != ship.content(named, b"scout", {"card-bandwidth": b"g2"}), "negative: another gauge is the same content, and no machine would take it")
    check.that(one != ship.content(named, b"scout"), "negative: a scout with its gauge is the same content as one without")
    check.that(ship.content(named, b"scout") == ship.content(named, b"scout", {}) == ship.content(named, b"scout", None),
               "a bundle with no gauge keeps the content it had before there were gauges")


def main():
    if not (NAS / "release_ship.py").is_file():
        print("release ship scout: skipped, this copy carries no deploy/nas/")
        return 0
    module, scout_module = load("release_ship"), load("scout_ship")
    check = Check()
    check.build_context(module)
    for step in (contents, facts_brought, versions, running, lines, platforms, local_builds, deliveries, version_gate, gauges):
        step(module, check)
    one_commit(module, scout_module, check)
    if check.failed:
        print("\n".join(check.failed))
        raise SystemExit(f"release ship scout: {len(check.failed)} failed")
    print("release ship scout: ok — every part of a delivery from the one commit it read, VERSION checked before the link moves, one content for "
          "one scout, brought beside the bundle's sum for each kind of machine, and said at the delivery's end")
    return 0


if __name__ == "__main__":
    sys.exit(main())
