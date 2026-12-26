#!/usr/bin/env python3
"""THIRD-PARTY-NOTICES.md: the code of other people in the caravan's programs and files, with the licences it came under.

The caravan is MIT, and its programs (caravan-admin, caravan-proxy, caravan-scout) are built from crates that belong to their authors.
Their licences ask that whoever passes the programs on passes the notices on with them: the licence and the copyright lines each crate
carries. So the file names every crate compiled into a program, its licence and repository, and carries the licence texts the crates
ship, each distinct text once. Beside them: what the compiler links into every program (the Rust standard library, musl in the static
scout), the pieces this repository's own files took from other projects, and what rust/Cargo.lock names that no program compiles (the
build tools, the packages for other systems), so that the file covers the lock whole.

What is compiled is asked of cargo, never guessed, and offline:
- `cargo tree --locked --offline --target <machine> -p <program> -e normal` names the crates a program links, its features resolved as
  `cargo build` resolves them; `-e normal,build` adds the build tools. `cargo metadata`'s own graph does not do: it draws an optional
  dependency that a feature names weakly (`aho-corasick?/std` in regex) as an edge for the scout too, which does not turn it on, and would
  list a crate that program does not have.
- `cargo metadata --format-version 1 --locked --offline --filter-platform <machine>` says each crate's licence, repository and folder;
  the texts are read from the crate's own files in cargo's registry (LICENSE*, LICENCE*, COPYING*, NOTICE*, UNLICENSE*, COPYRIGHT*,
  and the file `license-file` names). A crate the cache lacks stops the run: `cargo fetch --locked` brings every machine's crates.

The machines are the builds the caravan ships: the controller's two programs as the image builds them (Linux on x86_64), the scout for
each kind of machine contract/scout_platforms.json names. The hand-kept parts — the compiler's runtime and the adapted code — are tables
of HandNotices below; a file that took code from elsewhere says so where the code stands, in a line `Third-party code: <name>`.

scripts/check_third_party_notices.py holds the file to rust/Cargo.lock and to these tables without cargo, in CI's checks job; this
script's --check compares the whole file, licence texts included, and needs cargo and its cache: CI's rust job runs it.

Run: python3 scripts/third_party_notices.py            write THIRD-PARTY-NOTICES.md
     python3 scripts/third_party_notices.py --check    say whether the file is what cargo says now; write nothing
"""
import difflib
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class NoticesRefusal(Exception):
    """What stops the notices from being written, in words: a crate with no licence, a package from no registry, cargo not answering."""


class Lockfile:
    """rust/Cargo.lock as the notices read it: the third-party packages, and who names each."""

    PATH = "rust/Cargo.lock"
    #: Where a crate of crates.io comes from, as the lock writes it: the git index, or the sparse one.
    REGISTRY = ("registry+https://github.com/rust-lang/crates.io-index", "sparse+https://index.crates.io/")

    def __init__(self, text):
        self.packages = tomllib.loads(text).get("package", [])

    @classmethod
    def of(cls, root=ROOT):
        return cls((Path(root) / cls.PATH).read_text(encoding="utf-8"))

    def foreign(self):
        """The packages from a source other than crates.io: (name, version, source). A workspace member names no source."""
        return [(row["name"], row["version"], row["source"]) for row in self.packages
                if row.get("source") and row["source"] not in self.REGISTRY]

    def third_party(self):
        """{(name, version)} of every crates.io package the lock names, for every system."""
        return {(row["name"], row["version"]) for row in self.packages if row.get("source") in self.REGISTRY}

    def named_by(self, name, version):
        """The packages whose dependencies name (name, version), as `name version`, sorted. The lock writes a dependency as its bare name
        when only one version of it is locked, and as `name version` when several are."""
        versions = [row["version"] for row in self.packages if row["name"] == name]
        found = set()
        for row in self.packages:
            for said in row.get("dependencies", []):
                words = said.split()
                if words[0] == name and (len(words) == 1 and len(versions) == 1 or len(words) > 1 and words[1] == version):
                    found.add(f"{row['name']} {row['version']}")
        return sorted(found)


class Build:
    """One program for one kind of machine: the workspace package it is built from, the target cargo builds for, the machine's words."""

    def __init__(self, package, target, machine):
        self.package = package
        self.target = target
        self.machine = machine


class Builds:
    """What the caravan ships: its programs, each for the machines it is built for."""

    #: The controller and its proxy as the image and the delivery build them (Dockerfile, deploy/nas/release_ship.py: `cargo build
    #: -p admin -p proxy` in the rust image on x86_64; docker-compose.yml runs the image as linux/amd64).
    CONTROLLER_TARGET = "x86_64-unknown-linux-gnu"
    CONTROLLER_MACHINE = "linux-x86_64"
    CONTROLLER = ("admin", "proxy")
    SCOUT = "scout"
    #: The kinds of machine a release carries a scout for, and the target of each: the table deploy/nas/release_ship.py builds by.
    PLATFORMS = "contract/scout_platforms.json"

    @classmethod
    def of(cls, root=ROOT):
        """Every build, the controller's first, then the scouts in the table's order."""
        rows = json.loads((Path(root) / cls.PLATFORMS).read_text(encoding="utf-8"))["platforms"]
        return ([Build(package, cls.CONTROLLER_TARGET, cls.CONTROLLER_MACHINE) for package in cls.CONTROLLER]
                + [Build(cls.SCOUT, row["target"], row["platform"]) for row in rows])

    @staticmethod
    def said(builds):
        """The builds in one line the guard reads back: `target: package, package; target: package`, in the order of `builds`."""
        targets = {}
        for build in builds:
            targets.setdefault(build.target, []).append(build.package)
        return "; ".join(f"{target}: {', '.join(packages)}" for target, packages in targets.items())


class Cargo:
    """What cargo says, by the lock and offline: the crates of a build, and the facts of a crate."""

    PACKAGE = re.compile(r"^(?P<name>[A-Za-z0-9_-]+) v(?P<version>\S+)(?: \((?P<where>[^)]*)\))?$")

    def __init__(self, folder, run=subprocess.run):
        self.folder = Path(folder)
        self.run = run

    def ask(self, words):
        done = self.run(["cargo", *words], cwd=self.folder, capture_output=True, text=True)
        if done.returncode != 0:
            tail = " ".join((done.stderr or "").split())[-400:]
            raise NoticesRefusal(f"cargo {words[0]} failed: {tail} — a crate missing from cargo's cache is brought by `cargo fetch --locked`")
        return done.stdout

    def tree(self, build, edges):
        """{(name, version)} of the packages build's program reaches by `edges`, the workspace's own among them."""
        said = self.ask(["tree", "--locked", "--offline", "--target", build.target, "-p", build.package, "-e", edges,
                         "--prefix", "none", "--format", "{p}"])
        found = set()
        for line in said.splitlines():
            line = line.strip().removesuffix(" (*)")
            match = self.PACKAGE.match(line)
            if match:
                found.add((match["name"], match["version"]))
        return found

    def packages(self, target):
        """{(name, version): package} of cargo metadata for `target`."""
        said = json.loads(self.ask(["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", target]))
        return {(package["name"], package["version"]): package for package in said["packages"]}


class LicenceFiles:
    """The licence texts a crate carries in its own folder."""

    #: The names a crate's licence files begin with, as crates name them (LICENSE-APACHE, LICENSE.txt, COPYING, NOTICE, UNLICENSE…).
    PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "COPYRIGHT")

    @classmethod
    def of(cls, folder, named=None):
        """[(file name, text)] of `folder`'s licence files, and of the file its manifest's `license-file` names, sorted by name."""
        folder = Path(folder)
        files = {path.name: path for path in folder.iterdir() if path.is_file() and path.name.upper().startswith(cls.PREFIXES)}
        if named and (folder / named).is_file():
            files.setdefault(named, folder / named)
        return [(name, cls.normal(path.read_bytes())) for name, path in sorted(files.items())]

    @staticmethod
    def normal(raw):
        """The text as the file has it, read as UTF-8 (Latin-1 for a file that is not), its line ends and trailing spaces aside."""
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            text = raw.decode("latin-1")
        lines = [line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
        return "\n".join(lines).strip("\n")


class Crate:
    """One third-party crate as the notices say it: its facts, the programs it is built into, the licence texts it carries."""

    def __init__(self, name, version, licence, repository, programs, texts=()):
        self.name = name
        self.version = version
        self.licence = licence
        self.repository = repository
        self.programs = programs
        self.texts = list(texts)

    @property
    def key(self):
        return (self.name, self.version)

    @classmethod
    def of(cls, package, programs, with_texts):
        """The crate of a cargo metadata package; refused when it says no licence, or carries no text of one while it is in a program."""
        licence = package.get("license") or (f"see {package['license_file']}" if package.get("license_file") else None)
        if not licence:
            raise NoticesRefusal(f"{package['name']} {package['version']} says no licence: its terms must be read and written by hand first")
        texts = LicenceFiles.of(Path(package["manifest_path"]).parent, package.get("license_file")) if with_texts else []
        if with_texts and not texts:
            raise NoticesRefusal(f"{package['name']} {package['version']} carries no licence file: its notice cannot be passed on as it is")
        return cls(package["name"], package["version"], licence, package.get("repository") or "", programs, texts)


class Entry:
    """A hand-kept notice: what it covers and where it came from, its licence, and the licence's own text."""

    def __init__(self, name, where, source, licence, text, changes=""):
        self.name = name
        self.where = where
        self.source = source
        self.licence = licence
        self.text = text
        self.changes = changes


class HandNotices:
    """The notices cargo cannot say: what the compiler links into the programs, and the code this repository's own files took from other
    projects. An adapted piece is marked where it stands, in a line that begins with MARK and its entry's name: the guard holds the
    marks and ADAPTED equal, so a file that takes code says so here too, and an entry whose code is gone goes red."""

    MARK = "Third-party code: "
    MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""
    #: CPython's LICENSE, its section "PYTHON SOFTWARE FOUNDATION LICENSE VERSION 2", as it stands on CPython's main branch (2026-11-21).
    PSF = """PYTHON SOFTWARE FOUNDATION LICENSE VERSION 2
--------------------------------------------

1. This LICENSE AGREEMENT is between the Python Software Foundation
("PSF"), and the Individual or Organization ("Licensee") accessing and
otherwise using this software ("Python") in source or binary form and
its associated documentation.

2. Subject to the terms and conditions of this License Agreement, PSF hereby
grants Licensee a nonexclusive, royalty-free, world-wide license to reproduce,
analyze, test, perform and/or display publicly, prepare derivative works,
distribute, and otherwise use Python alone or in any derivative version,
provided, however, that PSF's License Agreement and PSF's notice of copyright,
i.e., "Copyright (c) 2001 Python Software Foundation; All Rights Reserved"
are retained in Python alone or in any derivative version prepared by Licensee.

3. In the event Licensee prepares a derivative work that is based on
or incorporates Python or any part thereof, and wants to make
the derivative work available to others as provided herein, then
Licensee hereby agrees to include in any such work a brief summary of
the changes made to Python.

4. PSF is making Python available to Licensee on an "AS IS"
basis.  PSF MAKES NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR
IMPLIED.  BY WAY OF EXAMPLE, BUT NOT LIMITATION, PSF MAKES NO AND
DISCLAIMS ANY REPRESENTATION OR WARRANTY OF MERCHANTABILITY OR FITNESS
FOR ANY PARTICULAR PURPOSE OR THAT THE USE OF PYTHON WILL NOT
INFRINGE ANY THIRD PARTY RIGHTS.

5. PSF SHALL NOT BE LIABLE TO LICENSEE OR ANY OTHER USERS OF PYTHON
FOR ANY INCIDENTAL, SPECIAL, OR CONSEQUENTIAL DAMAGES OR LOSS AS
A RESULT OF MODIFYING, DISTRIBUTING, OR OTHERWISE USING PYTHON,
OR ANY DERIVATIVE THEREOF, EVEN IF ADVISED OF THE POSSIBILITY THEREOF.

6. This License Agreement will automatically terminate upon a material
breach of its terms and conditions.

7. Nothing in this License Agreement shall be deemed to create any
relationship of agency, partnership, or joint venture between PSF and
Licensee.  This License Agreement does not grant permission to use PSF
trademarks or trade name in a trademark sense to endorse or promote
products or services of Licensee, or any third party.

8. By copying, installing or otherwise using Python, Licensee
agrees to be bound by the terms and conditions of this License
Agreement."""

    @classmethod
    def mit(cls, copyright_line):
        return f"MIT License\n\n{copyright_line}\n\n{cls.MIT}"

    @classmethod
    def runtime(cls):
        """What the compiler links into the programs besides the crates: the standard library into each, musl's C library into the
        scout of Linux, which links statically (Dockerfile, contract/scout_platforms.json)."""
        return (
            Entry("The Rust standard library", "every program", "The Rust Project (std, core, alloc), https://github.com/rust-lang/rust",
                  "MIT OR Apache-2.0", cls.mit("Copyright (c) The Rust Project Contributors")),
            Entry("musl libc", "caravan-scout (linux-x86_64), linked statically", "musl, https://musl.libc.org", "MIT",
                  cls.mit("Copyright © 2005-2020 Rich Felker, et al.")),
        )

    @classmethod
    def adapted(cls):
        """The pieces of this repository's own files that came from other projects, each with the file that holds it."""
        return (
            Entry("Strata", "engines/strata/strata_launch.py",
                  "Strata v0.2.19, v0.2.13.1 and v0.2.28, setup.py: the engine's arguments and config of setup step 7 "
                  "(StrataLaunch, v0.2.19), of install_dsv41 (DeepSeekLaunch, v0.2.13.1) and of install_qwen4's step 7 for a .strata "
                  "build of Qwen4-35B-A3B (Qwen4Launch, v0.2.28), https://github.com/Niko1221/Strata",
                  "MIT", cls.mit("Copyright (c) 2026 Niko1221 and the Strata contributors"),
                  "rewritten as the launcher of one caravan cell: Strata's own tables and functions are called at run time, not "
                  "copied, and the steps of setup a cell does not take are named in DeepSeekLaunch and Qwen4Launch"),
            Entry("CPython difflib", "rust/crates/admin/src/config/shell.rs",
                  "CPython, Lib/difflib.py: SequenceMatcher.find_longest_match and get_matching_blocks (TokenDiff), "
                  "https://github.com/python/cpython",
                  "PSF-2.0", cls.PSF,
                  "written in Rust over a command line's words; no junk elements, so no b2j index: a row of match lengths over the "
                  "second sequence stands in its place; the adjacent blocks are not collapsed, only the parts of the first sequence "
                  "that no block covers are asked for"),
            Entry("Hash without Sine", "static/js/river-gl.js",
                  "Dave Hoskins, Hash without Sine: hash12 and hash42 (GLSL_NOISE), https://www.shadertoy.com/view/4djSRW",
                  "MIT", cls.mit("Copyright (c)2014 David Hoskins."), "taken as they are"),
            Entry("mulberry32", "static/js/river-core.js",
                  "Tommy Ettinger, mulberry32 (Rng.next), https://gist.github.com/tommyettinger/46a874533244883189143505d203312c",
                  "CC0-1.0",
                  "Written in 2017 by Tommy Ettinger.\n\nTo the extent possible under law, the author has dedicated all copyright\n"
                  "and related and neighboring rights to this software to the public domain\nworldwide. This software is distributed "
                  "without any warranty.\n\nSee <http://creativecommons.org/publicdomain/zero/1.0/>.",
                  "written in JavaScript, the state a field of the object"),
            Entry("Gustavson simplex noise", "static/js/river-core.js",
                  "Stefan Gustavson, the speed-improved 2D simplex noise of SimplexNoise.java (2012, optimisations by Peter Eastman; "
                  "Noise.n2), https://github.com/stegu/perlin-noise",
                  "public domain",
                  "This code was placed in the public domain by its original author, Stefan Gustavson. You may use it as you see fit,\n"
                  "but attribution is appreciated.",
                  "written in JavaScript, its permutation shuffled by a seeded generator, the 2D gradients its table of twelve"),
        )


class NoticesFile:
    """THIRD-PARTY-NOTICES.md: how it is written, and how its tables read back. One class for both, so that the guard reads the file the
    way this script writes it."""

    PATH = "THIRD-PARTY-NOTICES.md"
    PROGRAMS = "## Crates in the programs"
    RUNTIME = "## Linked in by the compiler"
    ADAPTED = "## Code adapted from other projects"
    TOOLS = "## Build tools"
    NEVER = "## In rust/Cargo.lock, never compiled"
    TEXTS = "## Licence texts of the crates"
    #: The hand-kept block: the guard renders it from HandNotices and finds it in the file whole.
    HAND = (RUNTIME, ADAPTED)
    BUILDS = re.compile(r"^<!-- builds: (?P<builds>.+) -->$", re.M)
    ROW = re.compile(r"^\| (?P<name>[A-Za-z0-9_-]+) \| (?P<version>[^ |]+) \|", re.M)
    CARRIED = re.compile(r"^Carried by: (?P<crates>.+)$", re.M)
    CARRIED_CRATE = re.compile(r"(?P<name>[A-Za-z0-9_-]+) (?P<version>[^ ,()]+) \([^)]*\)")

    @staticmethod
    def cell(text):
        return (text or "(not said)").replace("|", "\\|")

    @staticmethod
    def fenced(text):
        """The text in a fence longer than any run of backticks inside it, so that no licence can end its own block."""
        longest = max((len(run) for run in re.findall(r"`+", text)), default=0)
        fence = "`" * max(3, longest + 1)
        return f"{fence}text\n{text}\n{fence}"

    @classmethod
    def hand_block(cls):
        """The sections of the compiler's runtime and of the adapted code, as this script writes them."""
        lines = [cls.RUNTIME, "",
                 "The compiler builds these into the programs beside the crates.", "",
                 "| What | Licence | Built into |", "|---|---|---|"]
        runtime = HandNotices.runtime()
        lines += [f"| {cls.cell(entry.name)} | {cls.cell(entry.licence)} | {cls.cell(entry.where)} |" for entry in runtime]
        for entry in runtime:
            lines += ["", f"### {entry.name}", "", f"From: {entry.source}", "", cls.fenced(entry.text)]
        lines += ["", cls.ADAPTED, "",
                  "Pieces of this repository's own files that came from other projects. Each file says so where the piece stands, "
                  f"in a line that begins `{HandNotices.MARK}<name>`.", "",
                  "| Name | File | Licence |", "|---|---|---|"]
        adapted = HandNotices.adapted()
        lines += [f"| {cls.cell(entry.name)} | `{entry.where}` | {cls.cell(entry.licence)} |" for entry in adapted]
        for entry in adapted:
            lines += ["", f"### {entry.name}", "", f"In: `{entry.where}`", "", f"From: {entry.source}", "",
                      f"Changes: {entry.changes}.", "", cls.fenced(entry.text)]
        return "\n".join(lines)

    @classmethod
    def render(cls, builds, programs, tools, never, lock):
        """The whole file: `programs` and `tools` are Crates, `never` the {(name, version)} no build compiles, `lock` the Lockfile."""
        lines = ["# Third-party notices", "",
                 "The programs of LAMA CARAVAN — the controller `caravan-admin`, its proxy `caravan-proxy` and the scout "
                 "`caravan-scout` — are built from the Rust crates below. They belong to their authors and come under their own "
                 "licences; this file names each crate in the programs, its licence and its repository, and carries the licence "
                 "texts the crates ship. LAMA CARAVAN itself is under the MIT License: [LICENSE](LICENSE). Licences of the engines "
                 "and models the caravan runs are their own: [docs/licenses.md](docs/licenses.md).", "",
                 "Written by `scripts/third_party_notices.py` from `rust/Cargo.lock` (cargo tree and cargo metadata); do not edit it "
                 "by hand. `scripts/check_third_party_notices.py` holds it to the lock.", "",
                 "Builds: " + "; ".join(f"`{build.package}` for {build.target} ({build.machine})" for build in builds) + ".", "",
                 f"<!-- builds: {Builds.said(builds)} -->", "",
                 cls.PROGRAMS, "", "| Crate | Version | Licence | Repository | Built into |", "|---|---|---|---|---|"]
        lines += [f"| {crate.name} | {crate.version} | {cls.cell(crate.licence)} | {cls.cell(crate.repository)} | "
                  f"{', '.join(crate.programs)} |" for crate in programs]
        lines += ["", cls.hand_block(), "", cls.TOOLS, "",
                  "They run while the programs are compiled: none of their code is in the programs.", "",
                  "| Crate | Version | Licence | Repository |", "|---|---|---|---|"]
        lines += [f"| {crate.name} | {crate.version} | {cls.cell(crate.licence)} | {cls.cell(crate.repository)} |" for crate in tools]
        lines += ["", cls.NEVER, "",
                  "The lock names every package for every system; no build of the caravan compiles these.", "",
                  "| Crate | Version | Named by |", "|---|---|---|"]
        lines += [f"| {name} | {version} | {', '.join(lock.named_by(name, version)) or '(nothing)'} |" for name, version in sorted(never)]
        lines += ["", cls.TEXTS, "", "Each text once, with the crates that carry it.", ""]
        for number, (text, carriers) in enumerate(cls.grouped(programs), 1):
            lines += [f"### {number}. {', '.join(sorted({file for _, _, file in carriers}))}", "",
                      "Carried by: " + ", ".join(f"{name} {version} ({file})" for name, version, file in carriers), "",
                      cls.fenced(text), ""]
        return "\n".join(lines).rstrip("\n") + "\n"

    @staticmethod
    def grouped(crates):
        """[(text, [(name, version, file)])] of the crates' licence texts, each distinct text once, in the order of its first carrier."""
        groups = {}
        for crate in crates:
            for file, text in crate.texts:
                groups.setdefault(text, []).append((crate.name, crate.version, file))
        return sorted(groups.items(), key=lambda item: (item[1][0], item[0]))

    @staticmethod
    def outside_fences(text):
        """The lines of `text` that stand outside its fenced blocks: a licence's own lines never read as the file's."""
        fence, kept = "", []
        for line in text.split("\n"):
            opening = re.match(r"^(`{3,})text$", line)
            if not fence and opening:
                fence = opening.group(1)
            elif fence and line == fence:
                fence = ""
            elif not fence:
                kept.append(line)
        return kept

    @classmethod
    def section(cls, text, heading):
        """The lines of the section `heading` that stand outside fences, up to the next section; [] when the file has none."""
        lines, inside = [], False
        for line in cls.outside_fences(text):
            if line.startswith("## "):
                inside = line == heading
            elif inside:
                lines.append(line)
        return lines

    @classmethod
    def rows(cls, text, heading):
        """{(name, version)} of the table of section `heading`."""
        return {(match["name"], match["version"]) for match in map(cls.ROW.match, cls.section(text, heading))
                if match and match["name"] not in ("Crate", "What", "Name")}

    @classmethod
    def carried(cls, text):
        """{(name, version)} the licence texts name as their carriers."""
        found = set()
        for line in filter(None, map(cls.CARRIED.match, cls.section(text, cls.TEXTS))):
            found |= {(match["name"], match["version"]) for match in cls.CARRIED_CRATE.finditer(line["crates"])}
        return found

    @classmethod
    def builds(cls, text):
        """The builds line the file was written for; "" when it has none."""
        match = cls.BUILDS.search(text)
        return match["builds"] if match else ""


class Notices:
    """The file as cargo says it now."""

    def __init__(self, root=ROOT, cargo=None):
        self.root = Path(root)
        self.cargo = cargo or Cargo(self.root / "rust")

    def write_text(self):
        lock = Lockfile.of(self.root)
        foreign = lock.foreign()
        if foreign:
            name, version, source = foreign[0]
            raise NoticesRefusal(f"{name} {version} comes from {source}: the notices know crates.io packages; its licence needs reading first")
        builds = Builds.of(self.root)
        linked, built, facts = {}, set(), {}
        for build in builds:
            packages = self.cargo.packages(build.target)
            facts.update(packages)
            program = self.program(packages, build)
            for key in self.cargo.tree(build, "normal"):
                linked.setdefault(key, []).append(program)
            built |= self.cargo.tree(build, "normal,build")
        third = lock.third_party()
        in_programs = sorted(key for key in linked if key in third)
        tools = sorted(key for key in built - set(linked) if key in third)
        never = third - set(in_programs) - set(tools)
        programs = [Crate.of(facts[key], linked[key], True) for key in in_programs]
        return NoticesFile.render(builds, programs, [Crate.of(facts[key], [], False) for key in tools], never, lock)

    @staticmethod
    def program(packages, build):
        """The words of `build`'s program in the table: its file's name, and the machine for a program built for more than one."""
        package = next(row for (name, _), row in packages.items() if name == build.package and row.get("source") is None)
        names = [target["name"] for target in package["targets"] if "bin" in target["kind"]]
        name = names[0] if len(names) == 1 else build.package
        return name if build.package in Builds.CONTROLLER else f"{name} ({build.machine})"


def main(argv):
    """Why a function: the entry point, which only reads its flag and hands over to Notices."""
    check = "--check" in argv
    path = ROOT / NoticesFile.PATH
    try:
        text = Notices().write_text()
    except NoticesRefusal as refusal:
        print(f"third-party notices: {refusal}", file=sys.stderr)
        return 2
    if not check:
        path.write_text(text, encoding="utf-8")
        print(f"third-party notices: {path.relative_to(ROOT)} written")
        return 0
    have = path.read_text(encoding="utf-8") if path.is_file() else ""
    if have == text:
        print(f"third-party notices OK: {path.relative_to(ROOT)} is what cargo says")
        return 0
    print(f"third-party notices: {path.relative_to(ROOT)} is not what cargo says — run python3 scripts/third_party_notices.py")
    print("".join(list(difflib.unified_diff(have.splitlines(True), text.splitlines(True), "in the file", "from cargo", n=1))[:60]))
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
