#!/usr/bin/env python3
"""One engines root (issue #7): every engine in ~/engines/<name>, an old home left alone;
an engine with a package in the folder of its version (issue #229).

The owner: "одна главная папка «движки», в ней подпапка с названием движка, в ней его файлы".
The rule has one home in the shell, cells/engine_home.sh: an explicit override wins, then the
version folder of the package the start names (CARAVAN_ENGINE_HOME, ~/engines/<engine>/<version>),
then an engine already installed in its old home KEEPS WORKING THERE (moving it is the owner's
separate decision), and a new install goes to ~/engines/<name> — unless ~/engines/<engine> holds
a package's versions (a folder with the installer's mark): no home of before is made among them.
The decision is rules::EngineHome, held to one table, contract/engine_home.json: this guard runs
the shell rule against every case of it, and pins every launcher, installer, asset group and the
Rust twins to it.

Why a guard: a launcher that grows back a literal $HOME/<engine> default installs a second
copy of a tens-of-gigabytes engine outside the root, and a launcher that forgets the legacy
branch re-installs an engine the machine already has — under a new path, beside the old one.
A home of before made among a package's versions mixes two installs in one folder, and
removing the old one takes the versions with it (!747). Nothing else catches any of these:
the cell starts and serves, the disk pays. And nothing makes a home of before anew (#420):
an engine is its package's, which the scout installs into the folder of its version, so a
launcher or the scout's installer that makes a venv, clones or builds an engine puts a home
of before where the package's install goes — moonshine's launcher made its venv in
~/engines/moonshine, and the scout's installer built ~/llama.cpp on every new machine.

The Rust twins (scout/src/paths.rs engine_home and package_home) run the same table as a unit
test; here their text is pinned, and the admin's shell resolve lines (vllm.rs, launch/migration.rs) with it.

The homes of before (issue #422): one table, contract/homes_before.json, says each home the
launchers' calls name — under the user's home and under the engines' root — and the scout's own
places for llama.cpp, its builds, PrismML's runtime and vLLM's venv; the scout reports which of
them stand on its machine (`homesBefore`). This guard holds the table equal to the calls and to
the scout's places, both ways: a home the table misses is one the owner is told is gone while it
stands, and a row nothing names is looked for on every machine for nothing.

Fails on: a wrong answer of the rule to a case of the table; a launcher without the helper or
with a wrong call; an installer that does not resolve through the helper; a runner group that
does not carry it; a synced scout copy that drifted; a missing twin or resolve line; the
installer's mark or the start's variable named otherwise in the shell than in rules; a file a
cell runs, or the scout's installer, that installs an engine; a home of before the table of
homes misses, or one it names that no launcher and no place of the scout does; a launcher that
takes other words in a variable of its homes than the guard expands.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_engine_home.py
"""
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _cell_files import CellFiles  # noqa: E402
from _contract import Contract  # noqa: E402
HELPER = ROOT / "cells" / "engine_home.sh"
SCOUT_HELPER = ROOT / "rust/crates/scout/scripts/engine_home.sh"

#: Every launcher and the exact engine_home calls it must make: (engine name, old home, override[, the
#: version folder of its package]). A name with a $ in it is quoted in the call. translate ran in the
#: seamless venv before its package, and its old home is that venv. A launcher of an engine with a
#: package passes the folder its start names.
LAUNCHERS = {
    "run_basalt.sh": ("basalt", [("basalt", "$HOME/basalt", "${BASALT_HOME:-}")]),
    "run_inferssd.sh": ("inferssd", [("inferssd", "$HOME/inferssd", "${INFERSSD_HOME:-}", "${CARAVAN_ENGINE_HOME:-}")]),
    "run_gr00t.sh": ("gr00t", [("gr00t", "$HOME/Isaac-GR00T", "${GR00T_HOME:-}", "${CARAVAN_ENGINE_HOME:-}")]),
    "run_strata.sh": ("strata", [("strata", "$HOME/Strata", "${STRATA_HOME:-}", "${CARAVAN_ENGINE_HOME:-}")]),
    "run_lfm_audio.sh": ("lfm-audio", [("lfm-audio/liquid-audio", "$HOME/lfm25/liquid-audio", "${LFM_HOME:+$LFM_HOME/liquid-audio}",
                                         "${CARAVAN_ENGINE_HOME:-}")]),
    "run_moonshine.sh": ("moonshine", [("moonshine", "$HOME/moonshine-venv", "${VENV:-}",
                                         "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")]),
    "run_whisper.sh": ("whisper", [("whisper", "$HOME/wsr", "${VENV:-}", "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")]),
    "run_seamless.sh": ("seamless", [("seamless", "$HOME/seamless-venv", "${VENV:-}",
                                       "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")]),
    "run_translate.sh": ("translate", [("translate", "$HOME/seamless-venv", "${VENV:-}",
                                         "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")]),
    "run_transcribe.sh": ("transcribe", [("transcribe/venv", "$HOME/transcribe-venv", "${VENV:-}",
                                           "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/.venv}"),
                                          ("transcribe/clone", "$HOME/transcribe.cpp", "${TRANSCRIBE_DIR:-}", "${CARAVAN_ENGINE_HOME:-}")]),
    "run_tts.sh": ("tts", [("tts-$ENGINE", "$HOME/tts-$ENGINE", "${VENV:-}", "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv-$ENGINE}"),
                            ("cosyvoice", "$HOME/CosyVoice", "", "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/CosyVoice}")]),
    "run_personaplex.sh": ("personaplex", [("personaplex/venv", "$HOME/personaplex-venv", "${PPLEX_VENV:-}",
                                             "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}"),
                                            ("personaplex/assets", "$HOME/pplex-assets", "${PPLEX_ASSETS:-}")]),
    "run_vllm_omni.sh": ("vllm-omni", [("omni", "$HOME/omni", "${OMNI_HOME:-}"),
                                        ("omni/venvs/omni-$RECIPE", "$HOME/venvs/omni-$RECIPE", "${OMNI_VENV:-}",
                                         "${CARAVAN_ENGINE_HOME:+$CARAVAN_ENGINE_HOME/venv}")]),
    "run_minicpm_omni.sh": ("minicpm-omni", [("minicpm-omni/src", "$HOME/llama.cpp-omni", "${OMNI_SRC:-}", "${CARAVAN_ENGINE_HOME:-}"),
                                              ("minicpm-omni/layout", "$HOME/omni-gguf", "${OMNI_LAYOUT:-}")]),
}

#: What each installer must carry: (needle, how many times). The scout's update job builds the llama.cpp of before, and leaves with it
#: (#425); the controller's own build left with #428.
INSTALLERS = {
    "rust/crates/scout/scripts/update-llama.sh": [('. "$(dirname "$0")/engine_home.sh"', 1),
                                                   ('engine_home llama.cpp "$HOME/llama.cpp" ""', 1),
                                                   ('engine_home llama.cpp/builds "$HOME/.local/share/lama-caravan/llama-builds" ""', 1)],
}

#: The rule's twins and the places that read an engine's home: (file, needle).
PINS = [
    ("rust/crates/scout/src/paths.rs", 'pub fn engine_home(&self, name: &str, legacy: &Path) -> PathBuf'),
    ("rust/crates/scout/src/paths.rs", 'if legacy.is_dir() { legacy.to_path_buf() } else { self.home.join("engines").join(name) }'),
    ("rust/crates/scout/src/scout.rs", 'base.paths.engine_home("vllm", &base.paths.home.join("vllm-venv"))'),
    ("rust/crates/scout/src/runtimes/builds.rs", 'self.paths.engine_home("llama.cpp/builds", &self.paths.home.join(".local/share/lama-caravan/llama-builds"))'),
    ("rust/crates/scout/src/runtimes/build_flags.rs", 'self.paths.engine_home("vllm", &self.paths.home.join("vllm-venv")).join("bin/vllm")'),
    ("rust/crates/scout/src/paths.rs", 'pub fn package_home(&self, name: &str, legacy: &Path, said: Option<&Path>, package: Option<&Path>) -> Option<PathBuf>'),
    ("rust/crates/scout/src/paths.rs", 'match EngineHome::of(facts) {'),
    ("rust/crates/scout/src/runtimes/build_flags.rs", 'self.paths.package_home("strata", &legacy, said, package.as_deref().or(named))'),
    # The version a start runs on (#306): the one chosen for its machine, else the package's — one rule (EngineUse), which finds its folder.
    ("rust/crates/admin/src/fleet/start/version_home.rs", 'EngineUse::of(host.get("installedEngines"), engine, pin, chosen.as_deref())'),
    ("rust/crates/admin/src/domain/engine_choices.rs", 'InstalledEngines::folder(installed, engine, version)'),
    ("rust/crates/admin/src/domain/runner/vllm.rs", 'const VENV: &\'static str = "$VLLM_VENV";'),
    # vLLM's start (#229): the version in use, else the venv of before while it is there — the same words in the runner and in the page's
    # preview of its line.
    ("rust/crates/admin/src/domain/runner/vllm.rs", r'if [ -n \"${CARAVAN_ENGINE_HOME:-}\" ]; then VLLM_VENV=\"$CARAVAN_ENGINE_HOME/venv\"; elif [ -x \"$HOME/vllm-venv/bin/vllm\" ]; then VLLM_VENV=\"$HOME/vllm-venv\"; elif [ -x \"$HOME/engines/vllm/bin/vllm\" ]; then VLLM_VENV=\"$HOME/engines/vllm\"; else'),
    ("rust/crates/admin/src/fleet/launch/migration.rs", r'LLAMA_HOME=\"$HOME/llama.cpp\"; [ -d \"$LLAMA_HOME\" ] || LLAMA_HOME=\"$HOME/engines/llama.cpp\"'),
    ("rust/crates/admin/src/paths.rs", 'let llama_default = if llama_legacy.is_dir() { llama_legacy } else { home.join("engines/llama.cpp") };'),
    ("docs/adding-a-runner.md", 'One engines root (issue #7'),
]

#: The runner groups that need no helper: their engine (Ollama, LM Studio) is installed by its own
#: installer outside the caravan, and run_engine.sh only starts the plain-Python cell server.
NO_ENGINE = {"ollama", "lmstudio"}


class HomesBefore:
    """The table of the homes of before (issue #422), contract/homes_before.json, held equal to what names them: each launcher's
    calls of engine_home, and the scout's own places. A row is (engine, folder under the user's home, name under ~/engines or None).

    A launcher's home is of the package whose folder in engines/ holds the launcher; vLLM-Omni's launcher starts three packages, and
    the word of its recipe is the package's id. A call with a variable names one home a word the launcher takes.
    """

    TABLE = "homes_before"
    #: The words a launcher's call takes in a variable, and the text of that launcher that takes exactly them.
    WORDS = {
        "$ENGINE": ("run_tts.sh", "  xtts|cosyvoice|f5|mock) ;;", ("xtts", "cosyvoice", "f5", "mock")),
        "$RECIPE": ("run_vllm_omni.sh", "<step-audio2|qwen3-omni|qwen3-tts>", ("step-audio2", "qwen3-omni", "qwen3-tts")),
    }
    #: The variable whose word is the id of the package the home is of.
    PACKAGE_WORD = "$RECIPE"
    #: A launcher's place that is no install of its engine: vLLM-Omni's deploy file and work, PersonaPlex's assets, MiniCPM-o's
    #: layout of a model. No row: they leave the rule of an engine's home with the code of before (#427), and nobody removes them.
    WORK = {"omni", "personaplex/assets", "minicpm-omni/layout"}
    #: The homes the scout names itself, each with its program's text, written with the row's own folder and root: a place moved in
    #: the program and not in the table, or the other way round, finds no text.
    PROGRAM = [
        (("llama-server", "llama.cpp", "llama.cpp"), "rust/crates/scout/scripts/update-llama.sh",
         'engine_home {root} "$HOME/{folder}" ""'),
        (("llama-server", ".local/share/lama-caravan/llama-builds", "llama.cpp/builds"), "rust/crates/scout/src/runtimes/builds.rs",
         'self.paths.engine_home("{root}", &self.paths.home.join("{folder}"))'),
        (("prism", ".local/share/caravan/prismml", None), "rust/crates/scout/src/runtimes/prism.rs", '"~/{folder}"'),
        (("vllm", "vllm-venv", "vllm"), "rust/crates/scout/src/scout.rs",
         'base.paths.engine_home("{root}", &base.paths.home.join("{folder}"))'),
    ]

    @classmethod
    def table(cls):
        return {(row["engine"], row["folder"], row["root"]) for row in Contract.table(cls.TABLE)["homes"]}

    @classmethod
    def of_launchers(cls, errors):
        """Every home the launchers' calls name: row → the launcher that names it."""
        found = {}
        for name, (_, calls) in LAUNCHERS.items():
            path = CellFiles.named(name)
            if path is None:
                continue  # launchers() says so
            if path.parent.parent != ROOT / "engines":
                errors.append(f"{name}: лаунчер не в папке пакета — чьи его дома прежней установки, гварду не сказать")
                continue
            text = path.read_text(encoding="utf-8")
            for engine, legacy, *_ in calls:
                if engine in cls.WORK:
                    continue
                if not legacy.startswith("$HOME/"):
                    errors.append(f"{name}: дом прежней установки {legacy} не под $HOME — таблице домов его не назвать")
                    continue
                for package, root, folder in cls.expanded(name, text, path.parent.name, engine, legacy.removeprefix("$HOME/"), errors):
                    found[(package, folder, root)] = name
        return found

    @classmethod
    def expanded(cls, name, text, package, root, folder, errors):
        """One call's homes, one a word of the variable it names: (package, root, folder) each."""
        said = [variable for variable in cls.WORDS if variable in root or variable in folder]
        if not said:
            return [(package, root, folder)]
        variable = said[0]
        launcher, needle, words = cls.WORDS[variable]
        if launcher != name or needle not in text:
            errors.append(f"{name}: {variable} берёт не ровно {', '.join(words)} — дома прежней установки названы по этим словам: "
                          "назовите новые в HomesBefore.WORDS гварда и в contract/homes_before.json")
        return [(word if variable == cls.PACKAGE_WORD else package, root.replace(variable, word), folder.replace(variable, word))
                for word in words]

    @classmethod
    def of_program(cls, errors):
        """Every home the scout names itself, each held to its program's text: row → the file that names it."""
        found = {}
        for (engine, folder, root), rel, template in cls.PROGRAM:
            needle = template.format(folder=folder, root=root)
            path = ROOT / rel
            if not path.exists() or needle not in path.read_text(encoding="utf-8"):
                errors.append(f"{rel}: дом прежней установки ~/{folder} движка {engine} назван не так, как в таблице домов: нет {needle!r}")
            found[(engine, folder, root)] = rel
        return found

    @classmethod
    def check(cls, errors):
        named = {**cls.of_launchers(errors), **cls.of_program(errors)}
        table = cls.table()
        for engine, folder, root in sorted(set(named) - table, key=str):
            place = f"~/{folder}" + (f" (~/engines/{root})" if root else "")
            errors.append(f"contract/homes_before.json: нет дома {place} движка {engine}, который называет {named[(engine, folder, root)]}: "
                          "опись прежних установок его не увидит")
        for engine, folder, root in sorted(table - set(named), key=str):
            errors.append(f"contract/homes_before.json: дом ~/{folder} движка {engine} не называет ни один лаунчер и ни одно место скаута: "
                          "опись ищет то, чего никто не ставил")
        return len(table)


def call_text(name, legacy, override, *package):
    quoted = f'"{name}"' if "$" in name else name
    return f'engine_home {quoted} "{legacy}" "{override}"' + "".join(f' "{folder}"' for folder in package)


class RuleWords:
    """What the shell names as rules::EngineHome does: the installer's mark and the start's variable, read off the program's text."""

    SOURCE = ROOT / "rust/crates/rules/src/engine_home.rs"

    @classmethod
    def const(cls, name):
        found = re.search(rf'pub const {name}: &\'static str = "([^"]+)";', cls.SOURCE.read_text(encoding="utf-8"))
        return found.group(1) if found else None

    @classmethod
    def check(cls, errors):
        mark, env = cls.const("MARK"), cls.const("ENV")
        helper = HELPER.read_text(encoding="utf-8")
        if not mark or not env:
            errors.append(f"{cls.SOURCE.relative_to(ROOT)}: нет MARK или ENV — гварду не с чем сверять оболочку")
            return
        if f'/*/{mark}; do' not in helper or f'%/{mark}}}' not in helper:
            errors.append(f"cells/engine_home.sh: метка версии не {mark}, как у rules::EngineHome::MARK — версии пакета не видны правилу")
        if f"({env})" not in helper:
            errors.append(f"cells/engine_home.sh: в словах отказа нет {env} — переменной, которой старт называет папку версии")
        for name, (_, calls) in LAUNCHERS.items():
            for call in calls:
                if len(call) > 3 and env not in call[3]:
                    errors.append(f"{name}: папку версии называет не {env}, как rules::EngineHome::ENV")


class Home:
    """One case's machine: a fresh home, laid out as its facts say; the shell rule run on it, and the place it ought to say."""

    def __init__(self, tmp, case):
        self.home, self.case = Path(tmp), case
        self.legacy = self.home / "old-home"
        self.version = self.home / "engines" / case["engine"] / "v1"
        if case["legacy"]:
            self.legacy.mkdir()
        if case["versions"]:
            self.version.mkdir(parents=True)
            (self.version / RuleWords.const("MARK")).write_text("{}")

    def args(self):
        said = "/said/place" if self.case["said"] else ""
        package = str(self.version) if self.case["package"] else ""
        return [self.case["name"], str(self.legacy), said, package]

    def wanted(self):
        return {"said": "/said/place", "package": str(self.version), "legacy": str(self.legacy),
                "root": str(self.home / "engines" / self.case["name"]), "taken": ""}[self.case["home"]]

    def run(self):
        r = subprocess.run(["/bin/bash", "-c", '. "$1"; engine_home "$2" "$3" "$4" "$5"', "bash", str(HELPER), *self.args()],
                           capture_output=True, text=True, env={"HOME": str(self.home), "PATH": "/usr/bin:/bin"}, timeout=30)
        return r.returncode, r.stdout.strip(), r.stderr.strip()


def value_cases(errors):
    """The rule itself, run in bash against a fresh home for every case of the table: what it answers is what the fleet gets."""
    cases = Contract.table("engine_home")["cases"]
    for case in cases:
        with tempfile.TemporaryDirectory(prefix="caravan-engine-home-") as tmp:
            home = Home(tmp, case)
            code, got, said = home.run()
            want = home.wanted()
            if case["home"] == "taken":
                if code == 0 or got:
                    errors.append(f"правило: {case['say']}: ожидался отказ, получено {got!r} (exit {code})")
                elif not said:
                    errors.append(f"правило: {case['say']}: отказ без слов — ячейка упадёт молча")
            elif code != 0 or got != want:
                errors.append(f"правило: {case['say']}: ожидалось {want}, получено {got!r} (exit {code}) {said[:120]}")
    # How the shell reads its facts: a file is no folder, and a mark counts only in a version's own folder.
    reading = [
        ("an old home that is a FILE is not an install", "legacy-file"),
        ("a mark in a hidden folder is no version", "hidden-mark"),
        ("a mark in the engine's own folder is no version", "own-mark"),
    ]
    for why, kind in reading:
        with tempfile.TemporaryDirectory(prefix="caravan-engine-home-") as tmp:
            case = {"name": "name", "engine": "name", "said": False, "package": False, "legacy": False, "versions": False, "home": "root"}
            home = Home(tmp, case)
            mark = RuleWords.const("MARK")
            engine = home.home / "engines" / "name"
            if kind == "legacy-file":
                home.legacy.write_text("not a directory")
            elif kind == "hidden-mark":
                (engine / ".hidden").mkdir(parents=True)
                (engine / ".hidden" / mark).write_text("{}")
            else:
                engine.mkdir(parents=True)
                (engine / mark).write_text("{}")
            code, got, said = home.run()
            if code != 0 or got != home.wanted():
                errors.append(f"правило: {why}: ожидалось {home.wanted()}, получено {got!r} (exit {code}) {said[:120]}")
    return len(cases) + len(reading)


def launchers(errors):
    for name, (label, calls) in LAUNCHERS.items():
        # In cells/, or in the folder of the package whose cells it starts (engines/<id>/, its [assets]).
        path = CellFiles.named(name)
        if path is None:
            errors.append(f"{name}: лаунчера нет ни в cells/, ни в папке пакета — или он там дважды")
            continue
        text = path.read_text(encoding="utf-8")
        snippet = ('if [ -f "$(dirname "$0")/engine_home.sh" ]; then . "$(dirname "$0")/engine_home.sh"\n'
                   'elif [ -f "$HOME/engine_home.sh" ]; then . "$HOME/engine_home.sh"\n'
                   f'else echo "{label}: engine_home.sh not found beside the launcher or in \\$HOME" >&2; exit 1; fi')
        if snippet not in text:
            errors.append(f"{name}: нет подключения engine_home.sh (рядом, потом в $HOME, потом отказ)")
        for engine, legacy, override, *package in calls:
            call = call_text(engine, legacy, override, *package)
            if call not in text:
                errors.append(f"{name}: нет вызова {call}")
            # The old home is named ONLY inside the rule's call: a literal default beside it is the second copy.
            if text.count(legacy + '"') != sum(1 for c in calls if c[1] == legacy):
                errors.append(f"{name}: {legacy} встречается вне вызова engine_home — остался литеральный дефолт")
        r = subprocess.run(["/bin/bash", "-n", str(path)], capture_output=True, text=True, timeout=30)
        if r.returncode != 0:
            errors.append(f"{name}: bash -n: {r.stderr.strip()[:120]}")


def installers(errors):
    for rel, needles in INSTALLERS.items():
        path = ROOT / rel
        if not path.exists():
            errors.append(f"{rel}: установщик пропал")
            continue
        text = path.read_text(encoding="utf-8")
        for needle, times in needles:
            if text.count(needle) != times:
                errors.append(f"{rel}: {needle!r} встречается {text.count(needle)} раз, ожидалось {times}")
        r = subprocess.run(["/bin/bash", "-n", str(path)], capture_output=True, text=True, timeout=30)
        if r.returncode != 0:
            errors.append(f"{rel}: bash -n: {r.stderr.strip()[:120]}")


class NothingInstalls:
    """Nothing makes a home of before anew (#420): no file a cell runs, and not the scout's installer, installs an engine.

    An engine is its package's: the scout installs it from the controller's /engines into the folder of its version. Whatever else
    makes a venv, fills one, clones or builds an engine makes a home of before where that version goes, and the package's install then
    finds the folder taken. Read off the lines of code: a comment may tell how it was before."""

    #: Installing an engine, as a line of shell says it: a venv made or filled, a clone, a build.
    WORDS = re.compile(r"-m\s+venv\b|\bvirtualenv\b|\bpip3?\b[\"']?(?:\s+-\S+)*\s+install\b|\buv\s+(?:venv|pip|sync)\b"
                       r"|\bgit\s+clone\b|\bcmake\s+[-.]")
    #: The script that puts the scout on a machine: the scout, and python3 where the machine has none.
    INSTALLER = ROOT / "rust/crates/scout/install.sh"

    @classmethod
    def check(cls, errors):
        """Every shell file a cell runs (cells/ and the packages' folders) and the scout's installer; how many of the cells' were read."""
        if not cls.INSTALLER.is_file():
            errors.append(f"{cls.INSTALLER.relative_to(ROOT)}: установщик скаута пропал — правилу «ничто не ставит движок» нечего читать")
            return 0
        cells = CellFiles.all(".sh")
        for path in [*cells, cls.INSTALLER]:
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                found = None if line.lstrip().startswith("#") else cls.WORDS.search(line)
                if found:
                    errors.append(f"{path.relative_to(ROOT)}:{number}: {found.group(0).strip()!r} ставит движок — движок ставит скаут из "
                                  "пакета (/engines), а запускатель и установщик скаута ничего не ставят (#420)")
        return len(cells)


def assets(errors):
    text = (ROOT / "rust/crates/admin/src/fleet/cell_assets.rs").read_text(encoding="utf-8")
    # rustfmt lays a short list on one line after the `=`, a long one an item a line: either is the list.
    m = re.search(r"const ASSETS: \[&'static str; (\d+)\]\s*=\s*\[(.*?)\];", text, re.S)
    if not m:
        errors.append("cell_assets.rs: не найден список ASSETS")
        return
    names = re.findall(r'"([^"]+)"', m.group(2))
    if len(names) != int(m.group(1)):
        errors.append(f"cell_assets.rs: ASSETS обещает {m.group(1)} имён, а в списке {len(names)}")
    if "engine_home.sh" not in names:
        errors.append("cell_assets.rs: ASSETS не везёт engine_home.sh")
    groups = {runner: re.findall(r'"([^"]+)"', files) for runner, files in re.findall(
        r'\("([a-z0-9-]+)", &\[([^\]]*)\]\)', text)}
    # A runner whose row is its package's names its cells' files there (engines/<id>/engine.toml, [assets]).
    for package in sorted((ROOT / "engines").glob("*/engine.toml")):
        listed = tomllib.loads(package.read_text(encoding="utf-8")).get("assets", {}).get("files")
        if listed:
            groups[package.parent.name] = listed
    for runner, files in groups.items():
        if runner not in NO_ENGINE and "engine_home.sh" not in files:
            errors.append(f"cell_assets.rs: группа {runner} не везёт engine_home.sh — её лаунчер откажет на машине")
    placed = {f for files in groups.values() for f in files}
    for name in LAUNCHERS:
        if name not in placed:
            errors.append(f"cell_assets.rs: лаунчер {name} не состоит ни в одной группе")


def main():
    errors = []
    if not HELPER.exists():
        print("engine home: FAILED\n  - cells/engine_home.sh пропал — правило негде жить", file=sys.stderr)
        return 1
    if HELPER.read_bytes() != SCOUT_HELPER.read_bytes():
        errors.append("rust/crates/scout/scripts/engine_home.sh расходится с cells/engine_home.sh — синхронная копия обязана совпадать")
    cases = value_cases(errors)
    RuleWords.check(errors)
    launchers(errors)
    installers(errors)
    quiet = NothingInstalls.check(errors)
    assets(errors)
    homes = HomesBefore.check(errors)
    for rel, needle in PINS:
        path = ROOT / rel
        if not path.exists() or needle not in path.read_text(encoding="utf-8"):
            errors.append(f"{rel}: нет пина {needle[:80]!r}")
    if errors:
        print("engine home: FAILED", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1
    print(f"engine home OK: правило отвечает на {cases} случаев, {len(LAUNCHERS)} лаунчеров и {len(INSTALLERS)} установщиков живут по нему; "
          f"{quiet} файлов ячеек и установщик скаута движок не ставят; таблица домов прежней установки ({homes}) равна лаунчерам и скауту")
    return 0


if __name__ == "__main__":
    sys.exit(main())
