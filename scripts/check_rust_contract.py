#!/usr/bin/env python3
"""Guard of how the caravan's Rust is written: the rules of docs/rust-code.md, read off the code.

The owner, 2026-11-01: "organise the architecture so that it is easy to keep up; do not write in anti-patterns". An agreement is
not kept, a guard is. Each rule here has its price on record in the `patterns` skill, and the compiler keeps the rest: the lints
in rust/Cargo.toml, which this also holds in place.

Rules, each read from the code and not from what it says of itself; tests are outside them.
1. A function lives in an `impl`. One outside is listed in FREE_FUNCTIONS with its reason, and `main` needs none.
2. No God object: a file up to FILE_LINES lines, a function up to FUNCTION_LINES. What is over is listed in LONG with its reason.
3. No mutable state at module level: no `static mut`, no `static` of a lock, a cell or an atomic, no `thread_local!`, no
   `lazy_static!`.
4. The clock is a parameter: `SystemTime::now` and `Instant::now` are read in crates/os/src/clock.rs alone. `rules` reads no
   file, socket, thread, process or environment, and `wire` no thread, process or environment; only wire/src/peer.rs holds a socket
   type, and TLS stands in `net` alone: a crate that names `rustls` has its own idea of what a provider's certificate must be.
5. Absence is named: `unwrap_or_default()`, `unwrap_or(0)` and their kin need `// absent-ok: why` on the line or just above, but for
   a slice's `get` and a `split(...).next()`, whose default cannot happen.
6. `unsafe` stands in crates/os/src/lib.rs alone. An `#[allow]` says its reason, there and everywhere.
7. Third-party packages: each one in Cargo.lock has its reason in THIRD_PARTY; one listed that is gone is an error too, or the list
   lies.
8. The lints stand in rust/Cargo.toml, and every crate takes them.
9. One table for the program and the browser: contract/*.json are the tables the program is held to, and a table it does not run holds nothing.
10. One compiler: rust-toolchain.toml's version is the version CI checks with and the live program is built with.
11. A comment does not point at the tree that left: no `caravan/*.py`, no "Python side", no "twin of". A pointer there leads nowhere, and a reader takes it for a place to look.
12. One lock to a statement: a method that hands out a guard (`fn facts(&self) -> MutexGuard<…>`) is not called twice in one statement.
    The first guard is let go only at the statement's end, and the second call waits for it forever: a llama start of 2026-11-19 stopped
    exactly there, its process running, its record never written, every reading of the cell queued behind the facts it held (#189).
13. A function has a caller in the program. One that its tests alone call, or nobody, is kept and moved from file to file for nothing, and the
    compiler does not say so of a `pub fn` (#787). What stood so on 2026-12-27 is in UNCALLED, and that list only shrinks.

Fails on any of them. Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_rust_contract.py
"""
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RUST = ROOT / "rust"
CRATES = RUST / "crates"

FILE_LINES = 400
FUNCTION_LINES = 60

#: Functions outside an `impl`: path relative to rust/crates, then name, with the reason. None yet, and that is how it should stay.
FREE_FUNCTIONS = {}

#: What is over the length limits: "path" or "path::function", with the reason.
LONG = {
    "os/src/lib.rs": "every unsafe call of the workspace, in the one file rule 6 allows them: each is short, and each stands by itself",
    "scout/src/scout.rs::new": "the assembly of a scout's parts: a flat list, no branch and no loop, one part to a line",
    "admin/src/paths.rs::from_env": "the controller's paths: a flat list, one environment variable to a line",
    "admin/src/app.rs::new": "the assembly of the controller's parts: a flat list, one part to a line",
    "admin/src/domain/runner/row_fields.rs::every_field": "every field of a runner's row, the struct taken apart whole with no `..` so that "
                                                           "a field added to the row is said here or the program does not compile: a flat "
                                                           "list, one field to a line, no branch and no loop",
    "rules/src/scope_ceiling.rs": "the ceiling of one cell's scope and the bound its machine draws for one more cell are one arithmetic over one figure: `weigh` weighs by the ceiling's own `need_room`, the ceiling is clamped by the bound's `highest_mib`, and the refusal and the interim log say one head sentence — cut the file in two and each half reaches into the other's private figures, and their tests read each other's numbers",
    "scout/src/process/cell_process.rs": "one process under one change-lock: `start`, `relaunch` and `stop` are the same child's three changes, each saying in place what it does with the machine's figures; the figures themselves already live apart in `bound.rs`",
    "admin/src/domain/runner/mod.rs": "what a runner is, in one file: the `Runner` trait, its `RunnerRow`, the `RunnerRegistry` that is the only list, and the unknown stand-in — one reason, the runner abstraction; the runners themselves already live apart, one to a file",
}

#: Functions no line of the program calls, by file relative to rust/crates, as counted on 2026-12-27. One that is gone or has a caller goes
#: from here, and a new one does not come.
UNCALLED = {
    "admin/src/cloud/data.rs": "delete_account",
    "admin/src/common/cloud_file/levels.rs": "is_set",
    "admin/src/common/window.rs": "props_served",
    "admin/src/domain/aliases/migration/fields_to_values.rs": "fields_by_alias",
    "admin/src/domain/client_proxy.rs": "for_port set_route",
    "admin/src/domain/engine_adds/mod.rs": "package_text",
    "admin/src/domain/param_agent/standing.rs": "bindings_of",
    "admin/src/domain/runner/mod.rs": "catalog_by_link",
    "admin/src/domain/runner/package/facts.rs": "licence_reads",
    "admin/src/domain/runner/row_fields.rs": "every_field",
    "admin/src/fleet/clients.rs": "fallback_port_for",
    "admin/src/fleet/launch/migration.rs": "before_shell_line",
    "admin/src/fleet/server_cells.rs": "delete_slot",
    "admin/src/models/locator.rs": "library_file",
    "admin/src/routes/asked.rs": "int_strict",
    "admin/src/routes/pages.rs": "static_subdir",
    "admin/src/status.rs": "models_disk",
    "admin/src/store/agent_access/call.rs": "holds_on_host",
    "admin/src/store/topology.rs": "model_params model_comments",
    "admin/src/web/table.rs": "add_files",
    "net/src/digest.rs": "verifies",
    "net/src/kept.rs": "idle_count",
    "net/src/stream.rs": "shut_down",
    "os/src/lib.rs": "terminate_this_thread",
    "rules/src/cell_config.rs": "refused_role refused_type",
    "rules/src/llama_memory.rs": "expert_mib",
    "rules/src/model_kind.rs": "of_jobs",
    "rules/src/responses_stream.rs": "as_summary",
}

#: Each third-party package, with why it is here. A new one fails until it says.
THIRD_PARTY = {
    "serde_json": "JSON of the settings, the journal and the answers: a format full of traps, and the package everyone checks",
    "serde_core": "serde_json's own traits",
    "itoa": "serde_json's integers",
    "zmij": "serde_json's floats",
    "memchr": "serde_json's search for a string's end, and one of regex's accelerators",
    "indexmap": "serde_json's preserve_order: a body the caravan rewrites keeps its fields' order",
    "equivalent": "indexmap's own",
    "hashbrown": "indexmap's own",
    "foldhash": "hashbrown's own",
    "regex": "the scout's reading of a dead process's log and the scrubbing of keys out of it: patterns ported whole, with no engine of our own to get wrong",
    "aho-corasick": "one of regex's accelerators, which the controller alone takes: it cuts the names of models out of every answer a judge reads",
    "regex-automata": "regex's own",
    "regex-syntax": "regex's own",
    "miniz_oxide": "the controller's answers in gzip: deflate written by nobody here, in memory-safe code, with no C to build",
    "adler2": "miniz_oxide's own",
    "httparse": "HTTP heads: where attacks live, and what hyper itself parses with",
    "libc": "a thread's processor time, the local time and a lock shared between processes: the standard library has none of them",
    "rustls": "TLS to the providers: written by nobody here, and in memory-safe code; the one crate net uses it",
    "rustls-pki-types": "rustls's certificate types, and the reading of the system's certificate file",
    "rustls-webpki": "rustls's check of a provider's certificate",
    "ring": "rustls's cryptography: the provider without a build tool beyond a C compiler",
    "untrusted": "ring's and webpki's parsing of what comes from outside",
    "subtle": "rustls's comparisons in constant time",
    "zeroize": "rustls's wiping of keys from memory",
    "once_cell": "ring's and rustls's one-time setup",
    "getrandom": "ring's random numbers from the system",
    "cfg-if": "getrandom's own",
    "cc": "ring's build: it compiles a little C and assembly, on the build machine only",
    "find-msvc-tools": "cc's own, never run off Windows",
    "shlex": "cc's own",
    "rustls-native-certs": "the roots a Mac trusts, read from its keychains' trust settings: a scout on a Mac trusts what the Mac trusts, "
                           "and the caravan ships no root (issue #116); built for macOS alone",
    "security-framework": "rustls-native-certs's reading of macOS's trust settings, safe Rust over Apple's own Security framework",
    "security-framework-sys": "security-framework's own",
    "core-foundation": "security-framework's own",
    "core-foundation-sys": "security-framework's own",
    "bitflags": "security-framework's own",
    "toml": "the engines' packages (docs/engine-packages.md): TOML a person reads and writes, with comments; read into a table and coerced "
            "by hand, as JSON is, with no serde derive",
    "toml_parser": "toml's own parser",
    "toml_datetime": "toml's days: the day a package was tested on",
    "serde_spanned": "toml's own",
    "winnow": "toml_parser's own",
    "crypto_box": "the box a model's answer is shut in (#778): libsodium's sealed box, whole. ring exchanges keys once and keeps none, and a lock put "
                  "together here of its parts is what nobody should write; an older version, 0.7.1, was looked over by Cure53",
    "crypto_secretbox": "crypto_box's own: the cipher and its seal",
    "salsa20": "crypto_secretbox's own: the cipher",
    "poly1305": "crypto_secretbox's own: the seal over the cipher's text",
    "blake2": "crypto_box's own: a sealed box's nonce, out of the two open keys",
    "curve25519-dalek": "crypto_box's own: the exchange of keys",
    "curve25519-dalek-derive": "curve25519-dalek's own, on the build machine: it writes the code for a processor's wide instructions",
    "aead": "the RustCrypto trait crypto_box is called by",
    "cipher": "the RustCrypto trait of salsa20",
    "digest": "the RustCrypto trait of blake2",
    "universal-hash": "the RustCrypto trait of poly1305",
    "crypto-common": "the RustCrypto traits' own",
    "block-buffer": "blake2's own: whole blocks out of any length",
    "inout": "cipher's own: a buffer written over in place",
    "generic-array": "the RustCrypto traits' arrays of a length known to the type",
    "typenum": "generic-array's lengths",
    "cpufeatures": "whether the processor has the wide instructions, asked by curve25519-dalek and poly1305",
    "opaque-debug": "poly1305's own: a key is not printed",
    "rand_core": "crypto_box's random numbers, over getrandom",
    "rustc_version": "curve25519-dalek's build: which compiler it is",
    "semver": "rustc_version's own",
    "version_check": "generic-array's build: which compiler it is",
    "proc-macro2": "curve25519-dalek-derive's own, on the build machine",
    "quote": "curve25519-dalek-derive's own, on the build machine",
    "unicode-ident": "proc-macro2's own, on the build machine",
    "arrayref": "fixed-size pixel references used by tiny-skia",
    "arrayvec": "small fixed-size arrays in SVG geometry and paths",
    "bytemuck": "checked pixel and array casts in the rasterizer",
    "byteorder-lite": "reading the WebP container byte order",
    "crc32fast": "validation of PNG chunk checksums",
    "data-url": "the SVG parser’s URI tokenizer",
    "emojis": "Unicode emoji sequences for engine icon validation",
    "fdeflate": "PNG compressed pixel decoding",
    "flate2": "PNG compressed pixel encoding",
    "float-cmp": "coordinate tolerances in the SVG renderer",
    "image-webp": "WebP content and dimension validation for engine icons",
    "imagesize": "image dimension support in the SVG parser",
    "kurbo": "Bezier geometry in the SVG parser and rasterizer",
    "log": "diagnostics within the SVG and image libraries",
    "phf": "Unicode emoji and SVG dictionaries generated as perfect hash tables",
    "phf_shared": "perfect hash tables’ shared arithmetic",
    "pico-args": "resvg and usvg’s command argument dependency",
    "png": "PNG content and dimension validation for engine icons",
    "polycool": "polynomial geometry in kurbo",
    "quick-error": "WebP decoding errors",
    "resvg": "rasterizes engine SVG icons into inert PNG without resource loading",
    "rgb": "pixel types in the SVG renderer",
    "roxmltree": "XML parsing with SVG’s namespaces",
    "simd-adler32": "checksums for PNG’s compressed data",
    "simplecss": "SVG style parsing",
    "siphasher": "perfect hash tables’ hash function",
    "smallvec": "compact path and geometry buffers",
    "strict-num": "finite normalized coordinates in SVG trees",
    "svgtypes": "SVG attribute and path parsing",
    "tiny-skia": "software rasterization for engine icons",
    "tiny-skia-path": "geometry and path data for tiny-skia",
    "usvg": "resvg’s SVG tree parser",
}

#: Named in Cargo.lock and never built: serde_json and serde hold each other's versions in step under a `cfg(any())`, a target that
#: never is; and rustls-native-certs, taken on macOS alone, names its halves for the other systems: openssl-probe for the other Unixes,
#: schannel with its windows-sys and windows-link for Windows; toml names toml_writer, its half that writes, which the controller never does: it
#: reads packages and writes none. SVG and PNG dependencies also name optional geometry and compression backends, and curve25519-dalek another arithmetic
#: (fiat-crypto). `cargo tree` does not show them, and GET /api/packages names what is built. One name stands for two: syn 3 is serde_derive's and never
#: built, syn 2 is curve25519-dalek-derive's and is, on the build machine.
LOCKED_NOT_BUILT = {"serde", "serde_derive", "fiat-crypto", "syn", "wasi", "windows-sys", "windows-targets",
                    "windows_aarch64_gnullvm", "windows_aarch64_msvc", "windows_i686_gnu", "windows_i686_gnullvm", "windows_i686_msvc",
                    "windows_x86_64_gnu", "windows_x86_64_gnullvm", "windows_x86_64_msvc", "openssl-probe", "schannel", "windows-link",
                    "toml_writer", "autocfg", "euclid", "num-traits", "zlib-rs"}

#: The lints every crate takes, as rust/Cargo.toml must keep them.
LINTS = ("missing_docs", "unsafe_code", "unused_must_use", "expect_used", "indexing_slicing", "let_underscore_must_use", "panic",
         "print_stderr", "print_stdout", "todo", "unimplemented", "unwrap_used", "dbg_macro")

#: The files that name the compiler's image: CI's is ci/rust.Dockerfile, and .gitlab-ci.yml names that one by its tag
#: (scripts/check_ci_image.py).
COMPILER_HOMES = ("ci/rust.Dockerfile", "Dockerfile", "deploy/nas/release_ship.py")

CLOCK_READS = re.compile(r"\b(SystemTime|Instant)::now\b")
CLOCK_HOME = "os/src/clock.rs"
UNSAFE_HOME = "os/src/lib.rs"
SOCKET_HOME = "wire/src/peer.rs"
TLS_HOME = "net"
GLOBAL_STATE = [
    (re.compile(r"\bstatic\s+mut\b"), "static mut"),
    (re.compile(r"\bstatic\s+[A-Z_0-9]+\s*:[^=]*\b(Mutex|RwLock|OnceLock|LazyLock|Atomic\w+|RefCell|Cell|Condvar)\b"), "a static of a lock, a cell or an atomic"),
    (re.compile(r"\bthread_local!"), "thread_local!"),
    (re.compile(r"\blazy_static!"), "lazy_static!"),
]
#: What a layer may not touch, by its crate.
LAYERS = {
    "rules": [("std::fs", "files"), ("std::net::Tcp", "sockets"), ("std::net::Udp", "sockets"), ("std::io", "input and output"),
              ("std::thread", "threads"), ("std::process", "processes"), ("std::env", "the environment"), ("std::time", "the clock")],
    "wire": [("std::fs", "files"), ("std::thread", "threads"), ("std::process", "processes"), ("std::env", "the environment"), ("std::time", "the clock")],
}
ABSENCE = re.compile(r"\.unwrap_or_default\(\)|\.unwrap_or\(0(\.0)?\)|\.map_or\(0(\.0)?,|\.unwrap_or_else\(\|\|\s*0(\.0)?\)")
ABSENCE_REASON = "// absent-ok:"
#: Where a comment must not point: the Python tree left the repository (2026-11-02).
GONE_TREE = re.compile(r"caravan/[a-z_/*]+\.py|the Python side|\b[Tt]wins? of\b")
#: A slice read within its bounds and the first piece of a split have a default that cannot happen.
NO_ABSENCE_THERE = re.compile(r"\.get(_mut)?\(\.\.|\.get(_mut)?\([a-z_.]+\.\.|\.split\(.*\)\.next\(\)")
FN_LINE = re.compile(r"^(\s*)(?:pub(?:\([a-z]+\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([a-z_0-9]+)")
#: A module of tests in a file of its own: `#[cfg(test)]`, other attributes, `mod name;`.
TEST_MODULE = re.compile(r'#\[cfg\(test\)\]\s*(?:#\[path = "([^"]+)"\]\s*|#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(\w+)\s*;')
NAME = re.compile(r"\b[a-z_][a-z_0-9]*\b")
#: A method that hands out a lock guard, found by its signature: `fn facts(&self) -> MutexGuard<…>`. Its name goes to LOCKED, so a
#: lock added tomorrow is guarded tomorrow; the call is read with what it stands on, since two locks of one name are two locks.
LOCK_FN = re.compile(r"\bfn\s+([a-z_0-9]+)\s*\([^)]*\bself\b[^)]*\)\s*->\s*(?:std::sync::)?(?:MutexGuard|RwLockReadGuard|RwLockWriteGuard)")


def statements(text):
    """(line, text) of each statement of a source, cut where Rust lets go of what an expression made: at a `;`, and at a line that
    closes a block. A struct literal's closing brace is followed by `;`, so its fields stay one statement — and a guard made while
    reading one of them outlives the next."""
    out, chunk, first = [], "", None
    for number, line in enumerate(text.split("\n")):
        if line.strip().startswith("}"):
            if chunk:
                out.append((first, chunk + line))
            chunk, first = "", None
            continue
        if first is None:
            first = number
        chunk += line + "\n"
        if ";" in line:
            out.append((first, chunk))
            rest = chunk.rsplit(";", 1)[1]
            chunk, first = (rest, number) if rest.strip() else ("", None)
    if chunk:
        out.append((first, chunk))
    return out


def locks_of(found):
    """The methods that hand out a lock guard, read off the whole workspace: `fn facts(&self) -> MutexGuard<…>`. A lock added
    tomorrow is guarded tomorrow, for nothing here names them."""
    return {name for source in found for name in LOCK_FN.findall("\n".join(source.lines[: source.end]))}


def check_locks(source, locks, problems):
    """Rule 12: one lock to a statement. The same lock asked twice in one statement waits for itself, for the guard of the first
    call is let go only at the statement's end — and everything else that reads the cell waits behind the thread that holds it."""
    for line, chunk in statements("\n".join(source.lines[: source.end])):
        asked = Counter()
        for name in locks:
            if name not in chunk:
                continue  # asked first: a search for every name in every statement took 17 s of this check, this way 0.6 s (#759)
            for match in re.finditer(rf"(?:(\w+)\s*\.\s*)?{re.escape(name)}\s*\(\s*\)", chunk):
                asked[(match.group(1) or "it", name)] += 1
        for (said, name), times in sorted(asked.items()):
            if times > 1:
                problems.append(
                    f"{source.rel}:{line + 1}: {said}.{name}() is asked twice in one statement: the guard of the first is let go "
                    "only at its end, and the second waits for it forever — ask the lock once and read both from it")


class Source:
    """One Rust file with its comments and the insides of its strings blanked, so that braces and words count only as code. Lines stay
    where they were."""

    def __init__(self, path):
        self.path = path
        self.rel = path.relative_to(CRATES).as_posix()
        self.text = path.read_text(encoding="utf-8")
        self.code = self.blanked(self.text)
        self.lines = self.code.split("\n")
        self.raw_lines = self.text.split("\n")
        self.end = self.tests_start()

    @staticmethod
    def blanked(text):
        out, at, size = [], 0, len(text)
        while at < size:
            two = text[at:at + 2]
            letter = text[at]
            if two == "//":
                stop = text.find("\n", at)
                stop = size if stop < 0 else stop
                at = stop
            elif two == "/*":
                stop = text.find("*/", at + 2)
                stop = size if stop < 0 else stop + 2
                out.append(re.sub(r"[^\n]", " ", text[at:stop]))
                at = stop
            elif letter == '"' or (letter == "r" and re.match(r'r#*"', text[at:at + 8]) and not (at and (text[at - 1].isalnum() or text[at - 1] == "_"))):
                at = Source.skip_string(text, at, out)
            elif letter == "b" and two == 'b"':
                out.append("b")
                at += 1
            elif letter == "'":
                literal = re.match(r"'(\\.[^']*|[^\\'])'", text[at:at + 12])
                if literal:
                    out.append(" " * literal.end())
                    at += literal.end()
                else:
                    out.append(letter)
                    at += 1
            else:
                out.append(letter)
                at += 1
        return "".join(out)

    @staticmethod
    def skip_string(text, at, out):
        raw = re.match(r'r(#*)"', text[at:at + 8])
        if raw:
            closing = '"' + raw.group(1)
            stop = text.find(closing, at + raw.end())
            stop = len(text) if stop < 0 else stop + len(closing)
        else:
            stop = at + 1
            while stop < len(text) and text[stop] != '"':
                stop += 2 if text[stop] == "\\" else 1
            stop = min(stop + 1, len(text))
        out.append(re.sub(r"[^\n]", " ", text[at:stop]))
        return stop

    def tests_start(self):
        """The line where the file's tests begin: the rules stop there. Only a block of tests hides what follows it: a `#[cfg(test)]` on one
        item, or on `mod tests;` whose tests stand in a file of their own, does not. That file is all tests."""
        if self.rel.endswith("/tests.rs"):
            return 0
        for number, line in enumerate(self.lines[:-1]):
            if line.strip() == "#[cfg(test)]":
                item = next((one for one in self.lines[number + 1:] if not one.startswith("#[")), "")
                if re.match(r"(?:pub(?:\(\w+\))? )?mod .*\{$", item.rstrip()):
                    return number
        return len(self.lines)

    def working_lines(self):
        return list(enumerate(self.lines[:self.end]))

    def of_tests(self, line):
        """Whether the item of `line`, or the `impl` it stands in, says `#[cfg(test)]` above it: the tests' own way in, and no part of the program."""
        above = line - 2
        while above >= 0 and self.lines[above].strip().startswith("#["):
            if self.lines[above].strip() == "#[cfg(test)]":
                return True
            above -= 1
        if not self.lines[line - 1].startswith(" "):
            return False
        # The nearest line above at the left edge: the `impl` this item stands in, or the brace that closed one before it.
        around = next((at for at in range(above, -1, -1) if re.match(r"(?:unsafe )?impl\b|\}", self.lines[at])), None)
        return around is not None and self.lines[around] != "}" and self.of_tests(around + 1)

    def functions(self):
        """(name, line, length, column) of each function in the working part, by its braces."""
        found = []
        for number, line in self.working_lines():
            match = FN_LINE.match(line)
            if not match:
                continue
            depth, opened, at = 0, False, number
            while at < self.end:
                for letter in self.lines[at]:
                    if letter == "{":
                        depth += 1
                        opened = True
                    elif letter == "}":
                        depth -= 1
                if opened and depth <= 0:
                    break
                if not opened and self.lines[at].rstrip().endswith(";"):
                    break     # a trait's method without a body
                at += 1
            found.append((match.group(2), number + 1, at - number + 1, len(match.group(1))))
        return found


def sources():
    # A build script is the program's code too: the controller's finds the engines' catalog it compiles in (admin/build.rs).
    return [Source(path) for path in sorted([*CRATES.glob("*/src/**/*.rs"), *CRATES.glob("*/build.rs")])]


def check_functions(source, problems):
    lines = source.end
    if lines > FILE_LINES and source.rel not in LONG:
        problems.append(f"{source.rel}: {lines} lines, the limit is {FILE_LINES}: split it by what changes for one reason, or say why in LONG")
    for name, line, length, column in source.functions():
        if length > FUNCTION_LINES and f"{source.rel}::{name}" not in LONG:
            problems.append(f"{source.rel}:{line}: fn {name} is {length} lines, the limit is {FUNCTION_LINES}: this is how proxy() reached 1170")
        if column == 0 and name != "main" and name not in FREE_FUNCTIONS.get(source.rel, {}):
            problems.append(f"{source.rel}:{line}: fn {name} stands outside an impl: objects by default, or its reason in FREE_FUNCTIONS")


def test_files(found):
    """The files and folders `#[cfg(test)] mod name;` brings in."""
    out = set()
    for source in found:
        folder = source.path.parent if source.path.name in ("mod.rs", "lib.rs", "main.rs") else source.path.with_suffix("")
        for path, name in TEST_MODULE.findall(source.text):
            out |= {source.path.parent / path} if path else {folder / f"{name}.rs", folder / name}
    return out


def check_callers(found, problems):
    """Rule 13, by names: a function whose name stands on one working line of the workspace, its own, has no caller. Another function of the
    same name hides it, so this says less than there is and never more."""
    tests = test_files(found)
    working = [source for source in found if not tests & {source.path, *source.path.parents}]
    said = Counter(name for source in working for line in source.lines[: source.end] for name in NAME.findall(line))
    uncalled = {(source.rel, name): line for source in working for name, line, _length, _column in source.functions()
                if said[name] == 1 and name != "main" and not source.of_tests(line)}
    listed = {(rel, name) for rel, names in UNCALLED.items() for name in names.split()}
    problems += [f"{rel}:{line}: no line of the program calls fn {name}: it goes, with its test, or says #[cfg(test)] where only tests may ask it"
                 for (rel, name), line in uncalled.items() if (rel, name) not in listed]
    problems += [f"{rel}: UNCALLED names {name}, which has a caller or is gone: the list lies" for rel, name in sorted(listed - set(uncalled))]


def check_state(source, problems):
    for number, line in source.working_lines():
        for pattern, words in GLOBAL_STATE:
            if pattern.search(line):
                problems.append(f"{source.rel}:{number + 1}: {words}: state is a field of an object with one owner")


def check_layers(source, problems):
    crate = source.rel.split("/", 1)[0]
    for number, line in source.working_lines():
        if CLOCK_READS.search(line) and source.rel != CLOCK_HOME:
            problems.append(f"{source.rel}:{number + 1}: reads the clock: the clock is a parameter (os/src/clock.rs)")
        for word, what in LAYERS.get(crate, ()):
            if word in line:
                problems.append(f"{source.rel}:{number + 1}: {crate} touches {what}: {word}")
        if "rustls" in line and crate != TLS_HOME:
            problems.append(f"{source.rel}:{number + 1}: names rustls: TLS stands in crates/{TLS_HOME} alone")
        if crate == "wire" and "std::net" in line and source.rel != SOCKET_HOME:
            problems.append(f"{source.rel}:{number + 1}: a socket type outside {SOCKET_HOME}: this crate's reading is generic over Read")


def check_gone_tree(source, problems):
    for number, line in enumerate(source.raw_lines):
        said = GONE_TREE.search(line)
        if said:
            problems.append(f"{source.rel}:{number + 1}: points at the Python tree that left the repository: {said.group()!r}")


def check_absence(source, problems):
    for number, line in source.working_lines():
        if not ABSENCE.search(line) or NO_ABSENCE_THERE.search(line):
            continue
        said = source.raw_lines[number] + " " + (source.raw_lines[number - 1] if number else "")
        if ABSENCE_REASON not in said:
            problems.append(f"{source.rel}:{number + 1}: a default stands in for what is absent: {line.strip()[:90]} — name the state, or say `{ABSENCE_REASON} why`")


def check_unsafe(source, problems):
    for number, line in source.working_lines():
        if re.search(r"\bunsafe\b", line) and source.rel != UNSAFE_HOME:
            problems.append(f"{source.rel}:{number + 1}: unsafe outside {UNSAFE_HOME}")
        if re.search(r"#!?\[allow\(", line) and "reason" not in line and source.rel != UNSAFE_HOME:
            problems.append(f"{source.rel}:{number + 1}: an allow with no reason: #[allow(lint, reason = \"…\")]")


def check_third_party(problems):
    lock = RUST / "Cargo.lock"
    if not lock.exists():
        problems.append("rust/Cargo.lock is missing: a build would take whatever is newest")
        return
    packages = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "[^"]+"\nsource = "registry', lock.read_text(encoding="utf-8"))
    if not packages:
        problems.append("Cargo.lock names no third-party package: this reading of it is broken")
    for name in sorted(set(packages) - set(THIRD_PARTY) - LOCKED_NOT_BUILT):
        problems.append(f"Cargo.lock has {name}, with no reason in THIRD_PARTY: a new package is other people's code to watch")
    for name in sorted((set(THIRD_PARTY) | LOCKED_NOT_BUILT) - set(packages)):
        problems.append(f"THIRD_PARTY names {name}, which Cargo.lock no longer has: the list lies")


def check_lints(problems):
    workspace = (RUST / "Cargo.toml").read_text(encoding="utf-8")
    for lint in LINTS:
        if not re.search(rf'^{lint} = "deny"$', workspace, re.M):
            problems.append(f'rust/Cargo.toml: {lint} is not "deny"')
    for manifest in sorted(CRATES.glob("*/Cargo.toml")):
        if not re.search(r"^\[lints\]\nworkspace = true$", manifest.read_text(encoding="utf-8"), re.M):
            problems.append(f"{manifest.relative_to(ROOT)}: does not take the workspace's lints")


def check_tables(problems):
    on_disk = {path.stem for path in (ROOT / "contract").glob("*.json")}
    rust_half = "".join((CRATES / crate / "tests" / "contract.rs").read_text(encoding="utf-8") for crate in ("rules", "admin"))
    in_rust = set(re.findall(r'table\("([a-z_]+)"\)', rust_half))
    if not on_disk:
        problems.append("contract/ has no table")
    for name in sorted(on_disk - in_rust):
        problems.append(f"contract/{name}.json: the program is not held to it")
    for name in sorted(in_rust - on_disk):
        problems.append(f"the program's half names contract/{name}.json, which is not there")


def check_compiler(problems):
    said = re.search(r'^channel = "([0-9.]+)"$', (RUST / "rust-toolchain.toml").read_text(encoding="utf-8"), re.M)
    if not said:
        problems.append("rust/rust-toolchain.toml names no exact version: two builds could compile two ways")
        return
    version = said.group(1)
    for rel in COMPILER_HOMES:
        # The public mirror leaves deploy/nas/ out (scripts/sync-public.sh): where it stands, it is held; where it does not, there is nothing to hold.
        if rel.startswith("deploy/nas/") and not (ROOT / "deploy/nas").is_dir():
            continue
        text = (ROOT / rel).read_text(encoding="utf-8")
        images = re.findall(r"\brust:([0-9.]+[0-9])", text)
        if not images:
            problems.append(f"{rel}: builds no Rust image: the program would not be built or checked there")
        for image in images:
            if image != version:
                problems.append(f"{rel}: builds with rust:{image}, rust-toolchain.toml says {version}")


def main():
    problems = []
    found = sources()
    if not found:
        problems.append("rust/crates holds no source: nothing is guarded")
    locks = locks_of(found)
    for source in found:
        check_functions(source, problems)
        check_state(source, problems)
        check_layers(source, problems)
        check_absence(source, problems)
        check_locks(source, locks, problems)
        check_gone_tree(source, problems)
        check_unsafe(source, problems)
    check_callers(found, problems)
    check_third_party(problems)
    check_lints(problems)
    check_tables(problems)
    check_compiler(problems)
    if problems:
        print(f"rust contract: FAILED, {len(problems)}")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"rust contract: ok, {len(found)} files, {sum(len(s.functions()) for s in found)} functions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
