#!/usr/bin/env python3
"""The script a new machine runs to get a scout: rust/crates/scout/install.sh, run by bash in a folder of its own.

The script is meant for `curl ... | bash` on a real machine: here its system commands are stand-ins (`uname`, `systemctl`, `loginctl`, `launchctl`), its
download comes from a local server and the program in the bundle is a small script. Pinned: what lands where, what the service runs, that a bundle that is not
the one named or a program that does not run leaves nothing behind, that a machine that ran a scout before keeps its pairing, that a download cut short runs
nothing, and that what was installed can be taken off again, with the record of the cells left where they may still run. A release carries a bundle for each kind of machine (contract/scout_platforms.json): a Linux
machine takes its own, a Mac with Apple Silicon its own, as a launchd agent with nothing else installed, and another machine is refused before anything.
It installs no engine, on a machine with an NVIDIA card too (#420): llama.cpp and whisper, which it installed before, are packages of the controller's
/engines, and their options of before still run and say they do nothing.

Run: python3 scripts/test_scout_install.py
"""
import hashlib
import http.server
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _ports import free_port  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
TEMPLATE = (ROOT / "rust/crates/scout/install.sh").read_text(encoding="utf-8")
COMMIT = "abc1234"
SCOUT = "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo caravan-scout 9.9.9; exit 0; fi\nexit 0\n"
MAC_SCOUT = "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo caravan-scout 9.9.9 for a Mac; exit 0; fi\nexit 0\n"
#: The kinds of machine a release carries a scout for, as the controller writes them into the script: the program's own table.
PLATFORMS = {row["platform"]: row for row in Contract.table("scout_platforms")["platforms"]}
LINUX, MAC = PLATFORMS["linux-x86_64"], PLATFORMS["darwin-arm64"]
BROKEN = "#!/bin/sh\nexit 3\n"
FAILED = []


def check(what, got, want):
    if got != want:
        FAILED.append(what)
        print(f"FAIL {what}\n  got  {got!r}\n  want {want!r}")
    else:
        print(f"  ok  {what}")


class Bundle:
    """What the controller hands out: a program, and the real scripts beside it."""

    @staticmethod
    def of(program):
        out = io.BytesIO()
        with tarfile.open(fileobj=out, mode="w:gz") as bundle:
            info = tarfile.TarInfo("caravan-scout")
            data = program.encode()
            info.size, info.mode = len(data), 0o755
            bundle.addfile(info, io.BytesIO(data))
            for script in sorted((ROOT / "rust/crates/scout/scripts").iterdir()):
                bundle.add(script, arcname=f"scripts/{script.name}")
        return out.getvalue()


class Server:
    """The controller's one address the script fetches from, and the scout's answer it waits for."""

    def __init__(self, files):
        files = dict(files)

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                # The whole target, the question after the path among it: the bundle is asked for by its platform.
                body = files.get(self.path)
                self.send_response(200 if body is not None else 404)
                self.send_header("Content-Length", str(len(body or b"")))
                self.end_headers()
                self.wfile.write(body or b"")

            def do_POST(self):
                self.rfile.read(int(self.headers.get("Content-Length") or 0))
                self.do_GET()

            def log_message(self, *_):
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.port = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


class Machine:
    """A home of its own and the system commands of a Linux machine, each writing down how it was called."""

    STAND_INS = {
        # The scout's default port is a stand-in's too: the real curl, sent to the local server instead.
        "curl": "#!/usr/bin/env bash\nargs=(\"${@//127.0.0.1:8092/127.0.0.1:${SCOUT_ANSWERS_ON}}\")\nexec \"$REAL_CURL\" \"${args[@]}\"\n",
        "uname": "#!/bin/sh\nif [ \"$1\" = \"-s\" ]; then echo \"${FAKE_SYSTEM:-Linux}\"; else echo \"${FAKE_MACHINE:-x86_64}\"; fi\n",
        "systemctl": "#!/bin/sh\necho \"systemctl $*\" >> \"$CALLS\"\nexit 0\n",
        # launchd: an agent is loaded while its mark is there; a session that does not take agents refuses as macOS does.
        "launchctl": ("#!/bin/sh\necho \"launchctl $*\" >> \"$CALLS\"\ncase \"$1\" in\n"
                      "  print) [ -f \"$LAUNCHD_LOADED\" ] && exit 0; exit 113 ;;\n"
                      "  bootout) rm -f \"$LAUNCHD_LOADED\"; exit 0 ;;\n"
                      "  bootstrap) if [ -n \"$LAUNCHD_REFUSES\" ]; then echo 'Bootstrap failed: 125: Domain does not support specified action' >&2; exit 125; fi\n"
                      "    touch \"$LAUNCHD_LOADED\"; exit 0 ;;\nesac\nexit 0\n"),
        "loginctl": "#!/bin/sh\necho \"loginctl $*\" >> \"$CALLS\"\nif [ \"$1\" = \"show-user\" ]; then echo no; fi\nexit 0\n",
        # A Linux machine has this; a Mac has `shasum`, and a newer one this too.
        "sha256sum": "#!/usr/bin/env python3\nimport hashlib, sys\nprint(hashlib.sha256(open(sys.argv[1], 'rb').read()).hexdigest() + '  ' + sys.argv[1])\n",
    }
    #: A Mac's own: `shasum -a 256`, in place of sha256sum.
    MAC_STAND_INS = {
        "shasum": ("#!/usr/bin/env python3\nimport hashlib, sys\nassert sys.argv[1:3] == ['-a', '256'], sys.argv\n"
                   "print(hashlib.sha256(open(sys.argv[3], 'rb').read()).hexdigest() + '  ' + sys.argv[3])\n"),
    }
    #: What a Mac's PATH holds besides the stand-ins, each the real tool: no sha256sum, no systemctl, no apt-get.
    MAC_TOOLS = ("bash", "python3", "tar", "gzip", "cut", "mktemp", "rm", "mkdir", "mv", "ln", "cp", "sed", "head", "seq", "sleep", "dirname",
                 "cat", "grep", "id", "chmod", "rmdir", "touch")
    #: What fetches, builds or installs an engine: on a machine with a card each writes down its call and does nothing, and so does sudo.
    BUILDERS = ("git", "cmake", "apt-get", "pip", "pip3", "uv")

    def __init__(self, base, mac=False, card=False):
        self.base = base
        self.mac = mac
        self.answers_on = 0
        self.home = base / "home"
        self.home.mkdir(parents=True)
        self.bin = base / "bin"
        self.bin.mkdir()
        self.calls = base / "calls"
        self.calls.touch()
        stand_ins = dict(self.STAND_INS)
        if mac:
            del stand_ins["sha256sum"]
            stand_ins.update(self.MAC_STAND_INS)
            for name in self.MAC_TOOLS:
                found = shutil.which(name)
                if found:
                    (self.bin / name).symlink_to(found)
        if card:
            # nvidia-smi lists the card, as on the machines the script once built llama.cpp on.
            stand_ins["nvidia-smi"] = "#!/bin/sh\necho 'GPU 0: NVIDIA GeForce RTX 3090 (UUID: GPU-stand-in)'\nexit 0\n"
            for name in (*self.BUILDERS, "sudo"):
                stand_ins[name] = f"#!/bin/sh\necho \"{name} $*\" >> \"$CALLS\"\nexit 0\n"
        for name, text in stand_ins.items():
            path = self.bin / name
            path.write_text(text)
            path.chmod(path.stat().st_mode | stat.S_IXUSR)

    def environment(self, more=None):
        # A Mac's PATH is the stand-ins and the tools above alone, so that a sha256sum of this machine cannot answer for its shasum.
        path = str(self.bin) if self.mac else f"{self.bin}{os.pathsep}{os.environ['PATH']}"
        env = {"HOME": str(self.home), "USER": "owner", "PATH": path, "CALLS": str(self.calls), "LAUNCHD_LOADED": str(self.base / "launchd-loaded"),
               "REAL_CURL": shutil.which("curl"), "SCOUT_ANSWERS_ON": str(self.answers_on)}
        if self.mac:
            env.update({"FAKE_SYSTEM": "Darwin", "FAKE_MACHINE": "arm64"})
        env.update(more or {})
        return env

    def run(self, script, args=(), more=None):
        """The script through bash's input, as `curl ... | bash` feeds it."""
        return subprocess.run([shutil.which("bash"), "-s", "--", *args], input=script, capture_output=True, text=True, env=self.environment(more), cwd=self.base,
                              timeout=120)

    def told(self):
        return self.calls.read_text().splitlines()

    def built(self):
        """The calls that fetched, built or installed something for an engine, sudo's among them."""
        return [call for call in self.told() if call.split()[0] in self.BUILDERS
                or (call.startswith("sudo ") and len(call.split()) > 1 and call.split()[1] in self.BUILDERS)]

    @property
    def scout_home(self):
        return self.home / "caravan-scout"

    @property
    def unit(self):
        return self.home / ".config/systemd/user/caravan-scout.service"

    @property
    def agent(self):
        return self.home / "Library/LaunchAgents/com.caravan-scout.plist"

    def trail(self):
        """Everything the script left in the home, as paths."""
        return sorted(str(path.relative_to(self.home)) for path in self.home.rglob("*"))


def script_for(controller, named):
    """The script as the controller writes it: a line for each bundle named, `{platform row: what its sum is of}`."""
    lines = "\n".join(f"{row['uname']} {row['platform']} {COMMIT} {hashlib.sha256(data).hexdigest()}" for row, data in named)
    return TEMPLATE.replace("@@CONTROLLER@@", controller).replace("@@BUNDLES@@", lines)


def asked_for(row):
    """What the script asks the controller for, for the bundle of `row`'s platform."""
    return f"/scout/bundle.tar.gz?platform={row['platform']}"


class Scene:
    """One machine and one controller, for one story. The controller carries a bundle for Linux and one for a Mac."""

    def __init__(self, base, name, served=None, named=None, with_config=True, mac=False, card=False):
        self.machine = Machine(base / name, mac=mac, card=card)
        self.bundle = Bundle.of(SCOUT)
        self.mac_bundle = Bundle.of(MAC_SCOUT)
        self.port = free_port()
        own, other = (MAC, LINUX) if mac else (LINUX, MAC)
        mine = served if served is not None else (self.mac_bundle if mac else self.bundle)
        files = {asked_for(own): mine, asked_for(other): self.bundle if mac else self.mac_bundle,
                 "/api/pairing": json.dumps({"ip": "192.0.2.7", "controllerUrl": ""}).encode()}
        self.server = Server(files)
        named_mine = named if named is not None else mine
        both = [(LINUX, self.bundle), (MAC, self.mac_bundle)]
        self.script = script_for(f"http://127.0.0.1:{self.server.port}", [(row, named_mine if row is own else data) for row, data in both])
        # The script waits for the scout on the port of its config: here the stand-in answers on the local server's.
        self.machine.answers_on = self.server.port
        if with_config:
            self.machine.scout_home.mkdir()
            (self.machine.scout_home / "config.json").write_text(json.dumps({"listenPort": self.server.port}, indent=2))

    def install(self, args=(), more=None):
        return self.machine.run(self.script, args, more)

    def installed(self):
        """The machine with its scout installed, and the controller gone."""
        self.install()
        self.server.stop()
        return self.machine


def a_new_machine(base):
    scene = Scene(base, "new")
    done = scene.install()
    machine = scene.machine
    check("a new machine: it ends well", (done.returncode, done.stderr), (0, ""))
    release = machine.scout_home / "releases" / COMMIT
    check("the link names the release", os.readlink(machine.scout_home / "current"), f"releases/{COMMIT}")
    check("the program stands in the release and runs", subprocess.run([str(release / "caravan-scout"), "--version"], capture_output=True, text=True).stdout, "caravan-scout 9.9.9\n")
    check("its scripts stand beside it", (release / "scripts/update-llama.sh").is_file() and (release / "scripts/uninstall.sh").is_file(), True)
    unit = machine.unit.read_text()
    for line in (f"WorkingDirectory={machine.scout_home}", f"Environment=CARAVAN_SCOUT_ROOT={machine.scout_home}/current",
                 f"Environment=LAMA_CARAVAN_SERVER_CELLS_DIR={machine.scout_home}/var/server-cells",
                 f"ExecStart={machine.scout_home}/current/caravan-scout --config {machine.scout_home}/config.json --state {machine.scout_home}/state.json",
                 "Restart=always", "KillMode=process"):
        check(f"the service says {line.split('=')[0]}", line in unit.splitlines(), True)
    told = machine.told()
    check("the service is read, enabled and started, in that order", [call for call in told if call.startswith("systemctl")],
          ["systemctl --user daemon-reload", "systemctl --user enable caravan-scout.service", "systemctl --user restart caravan-scout.service"])
    check("it stays after logout", "loginctl enable-linger owner" in told, True)
    check("negative: a Linux machine gets no launchd agent", (machine.agent.exists(), [call for call in told if call.startswith("launchctl")]), (False, []))
    check("it says the address to enter on the board", "192.0.2.7" in done.stdout and str(scene.server.port) in done.stdout, True)
    check("the bundle's temporary folder is gone, nothing stray in the release's place", sorted(path.name for path in (machine.scout_home / "releases").iterdir()), [COMMIT])
    scene.server.stop()
    return machine


def nothing_here_yet(base):
    """What a machine that never had a scout really looks like: no folder and no config. The scout makes its config when it is paired, and listens on its default until then."""
    scene = Scene(base, "bare", with_config=False)
    done = scene.install()
    machine = scene.machine
    check("a bare machine: it ends well, and does not stop in silence", (done.returncode, done.stderr), (0, ""))
    check("a bare machine: the service was started", "systemctl --user restart caravan-scout.service" in machine.told(), True)
    check("a bare machine: it says the default port", "8092" in done.stdout and "192.0.2.7" in done.stdout, True)
    check("a bare machine: no config was made up", (machine.scout_home / "config.json").exists(), False)
    scene.server.stop()


def run_again(base):
    """Safe to run again: the same release, the service restarted, its config untouched."""
    scene = Scene(base, "again")
    scene.install()
    config = scene.machine.scout_home / "config.json"
    before = config.read_text()
    done = scene.install()
    check("run again: it ends well", done.returncode, 0)
    check("run again: the config is the same", config.read_text(), before)
    check("run again: one release", sorted(path.name for path in (scene.machine.scout_home / "releases").iterdir()), [COMMIT])
    # llama.cpp (#420) and whisper (#229) are packages of the controller's /engines: the options that skipped their install here, or pinned
    # llama.cpp's tag, do nothing, and say so, so that a command saved with them still runs. The tag goes with its option: no word of its own.
    old = scene.install(args=("--skip-llama", "--llama-tag", "b9101", "--skip-whisper"))
    said = [f"{option} does nothing now" in old.stdout for option in ("--skip-llama", "--llama-tag", "--skip-whisper")]
    check("run again with the options of before: it ends well and says each does nothing now", (old.returncode, said), (0, [True, True, True]))
    check("negative: the tag after --llama-tag is not read as an option", "unknown arg" in old.stderr, False)
    check("negative: the scout's install makes no whisper venv and no llama.cpp",
          ((scene.machine.home / "wsr").exists(), (scene.machine.home / "llama.cpp").exists()), (False, False))
    bare = scene.install(args=("--llama-tag",))
    check("--llama-tag of before with no tag after it: it ends well and says it does nothing",
          (bare.returncode, "--llama-tag does nothing now" in bare.stdout), (0, True))
    scene.server.stop()


def a_machine_with_a_card(base):
    """A Linux machine with an NVIDIA card. Before #420 the script built llama.cpp on it, into ~/llama.cpp, and wrote that build and a model
    cache into the scout's config: a home of before on every machine it came to. Now the machine gets the scout alone, and its engines,
    llama.cpp among them, come as packages from the controller's /engines."""
    scene = Scene(base, "card", card=True)
    done = scene.install()
    machine = scene.machine
    check("a machine with a card: it ends well", (done.returncode, done.stderr), (0, ""))
    check("a machine with a card: the scout is started", "systemctl --user restart caravan-scout.service" in machine.told(), True)
    check("a machine with a card: it says where its engines come from",
          ("No engine is installed here" in done.stdout, "/engines" in done.stdout), (True, True))
    check("negative: nothing is fetched, built or installed for an engine", machine.built(), [])
    check("negative: no home of before is made", [name for name in ("llama.cpp", "engines", "llama-model-cache") if (machine.home / name).exists()], [])
    config = json.loads((machine.scout_home / "config.json").read_text())
    check("negative: its config names no build of before and no cache made for one", [key for key in ("llamaServerBin", "modelsBasePath") if key in config], [])
    scene.server.stop()


def not_what_was_named(base):
    scene = Scene(base, "wrong", served=Bundle.of(SCOUT) + b"")
    wrong = Scene(base, "wrong-sum", named=b"another bundle")
    done = wrong.install()
    check("another bundle than was named: refused", done.returncode, 1)
    check("another bundle: it says so", "not what the controller named" in done.stderr, True)
    check("another bundle: no release, no service", (wrong.machine.scout_home / "releases").exists() or wrong.machine.unit.exists(), False)
    check("another bundle: the system was not told", wrong.machine.told(), [])
    scene.server.stop()
    wrong.server.stop()


def a_program_that_does_not_run(base):
    broken = Bundle.of(BROKEN)
    scene = Scene(base, "broken", served=broken, named=broken)
    done = scene.install()
    check("a program that does not run here: refused", done.returncode, 1)
    check("a program that does not run: it says so", "does not run on this machine" in done.stderr, True)
    check("a program that does not run: no release, no service", (scene.machine.scout_home / "releases").exists() or scene.machine.unit.exists(), False)
    scene.server.stop()


def another_system(base):
    """A Mac on Intel: the release carries a scout for Linux on x86_64 and for a Mac with Apple Silicon, not for it."""
    scene = Scene(base, "intel-mac")
    done = scene.install(more={"FAKE_SYSTEM": "Darwin"})
    check("another system: refused", done.returncode, 1)
    check("another system: it names what it found and what there is", ("Darwin-x86_64" in done.stderr, "Linux-x86_64, Darwin-arm64" in done.stderr), (True, True))
    check("another system: nothing fetched, nothing placed", (scene.machine.scout_home / "releases").exists(), False)
    scene.server.stop()


def a_mac(base):
    """A Mac with Apple Silicon: its own bundle, checked by shasum, as a launchd agent of its user, and no llama.cpp, whisper or python3 asked for."""
    scene = Scene(base, "mac", mac=True)
    done = scene.install(args=())
    machine = scene.machine
    check("a Mac: it ends well", (done.returncode, done.stderr), (0, ""))
    release = machine.scout_home / "releases" / COMMIT
    check("a Mac: the program of its own kind runs in the release", subprocess.run([str(release / "caravan-scout"), "--version"], capture_output=True, text=True).stdout,
          "caravan-scout 9.9.9 for a Mac\n")
    check("a Mac: its scripts stand beside it", (release / "scripts/uninstall.sh").is_file(), True)
    agent = machine.agent.read_text() if machine.agent.exists() else ""
    for word in (f"<string>{machine.scout_home}/current/caravan-scout</string>", f"<string>{machine.scout_home}/config.json</string>",
                 f"<string>{machine.scout_home}/current</string>", f"<string>{machine.scout_home}/var/server-cells</string>",
                 "<key>KeepAlive</key>", "<key>AbandonProcessGroup</key>", f"<string>{machine.scout_home}/caravan-scout.log</string>"):
        check(f"a Mac: the agent says {word}", word in agent, True)
    told = machine.told()
    uid = str(os.getuid())
    check("a Mac: the agent is enabled and loaded into the user's session", [call for call in told if call.startswith("launchctl") and "print" not in call],
          [f"launchctl enable gui/{uid}/com.caravan-scout", f"launchctl bootstrap gui/{uid} {machine.agent}"])
    check("a Mac: no systemd, no linger", [call for call in told if call.startswith(("systemctl", "loginctl"))], [])
    check("a Mac: nothing for cells is installed", ((machine.home / "llama.cpp").exists(), (machine.home / "wsr").exists(), "runs no cells here" in done.stdout),
          (False, False, True))
    check("a Mac: it says the address to enter on the board", "192.0.2.7" in done.stdout, True)
    again = scene.install(args=())
    told = machine.told()[len(told):]
    check("a Mac, run again: the agent that runs is taken down and loaded anew", (again.returncode, [call for call in told if call.startswith("launchctl bootout")]),
          (0, [f"launchctl bootout gui/{uid}/com.caravan-scout"]))
    check("a Mac, run again: loaded again", f"launchctl bootstrap gui/{uid} {machine.agent}" in told, True)
    scene.server.stop()
    return machine


def a_mac_nobody_is_logged_in_on(base):
    """An agent runs in the session of a user at the screen: with none, launchd refuses, and the script says what to do."""
    scene = Scene(base, "mac-no-session", mac=True)
    done = scene.install(args=(), more={"LAUNCHD_REFUSES": "1"})
    check("a Mac nobody is logged in on: refused", done.returncode, 1)
    check("a Mac nobody is logged in on: it says how to give the scout a session", "automatic login" in done.stderr, True)
    scene.server.stop()


def a_linux_machine_beside_a_mac_bundle(base):
    """negative: the release carries a Mac bundle too, and a Linux machine still takes its own."""
    scene = Scene(base, "linux-among")
    done = scene.install()
    release = scene.machine.scout_home / "releases" / COMMIT
    check("a Linux machine takes the Linux program", (done.returncode, subprocess.run([str(release / "caravan-scout"), "--version"], capture_output=True, text=True).stdout),
          (0, "caravan-scout 9.9.9\n"))
    scene.server.stop()


def a_machine_that_ran_a_scout(base):
    """Its pairing, its cells' records and its cache's settings stay: it does not have to be paired anew."""
    scene = Scene(base, "old")
    (scene.machine.scout_home / "config.json").unlink()
    old = scene.machine.home / "projects/caravan-scout"
    old.mkdir(parents=True)
    (old / "config.json").write_text(json.dumps({"listenPort": scene.server.port, "controllerUrl": "http://controller"}, indent=2))
    (old / "state.json").write_text('{"cells": 3}')
    done = scene.install()
    check("a machine that ran a scout: it ends well", done.returncode, 0)
    check("its config came along", json.loads((scene.machine.scout_home / "config.json").read_text())["controllerUrl"], "http://controller")
    check("its state came along", (scene.machine.scout_home / "state.json").read_text(), '{"cells": 3}')
    (old / "config.json").write_text('{"listenPort": 1}')
    scene.install()
    check("negative: a second run does not take the old one over the new one", json.loads((scene.machine.scout_home / "config.json").read_text()).get("listenPort"), scene.server.port)
    scene.server.stop()


def a_download_cut_short(base):
    scene = Scene(base, "cut")
    half = scene.script[: len(scene.script) // 2]
    before = scene.machine.trail()
    done = scene.machine.run(half)
    check("a download cut short: bash says it is not whole", done.returncode != 0, True)
    check("a download cut short: nothing ran", (scene.machine.trail(), scene.machine.told()), (before, []))
    scene.server.stop()


def unknown_word(base):
    scene = Scene(base, "word")
    done = scene.machine.run(scene.script, ("--no-such",))
    check("an unknown word: refused before anything", (done.returncode, "unknown arg" in done.stderr, scene.machine.told()), (1, True, []))
    scene.server.stop()


def taken_off_a_mac(machine):
    """uninstall.sh of the release on a Mac: the agent is taken out of the session and its file goes, and so does the scout's folder."""
    script = machine.scout_home / "current/scripts/uninstall.sh"
    before = len(machine.told())
    done = subprocess.run([shutil.which("bash"), str(script)], capture_output=True, text=True, env=machine.environment(), cwd=machine.base, timeout=120)
    check("a Mac taken off: it ends well", (done.returncode, done.stderr.strip()), (0, ""))
    check("a Mac taken off: the agent is taken out of the session", f"launchctl bootout gui/{os.getuid()}/com.caravan-scout" in machine.told()[before:], True)
    check("a Mac taken off: the agent's file and the scout's folder are gone", (machine.agent.exists(), machine.scout_home.exists()), (False, False))


#: The cells of a scout as its record names them: a program of theirs runs on when nobody stopped it.
RECORD = '{"cells": {"c22001": {"pid": 4242}}}'


def scout_that_stops(*stopped):
    """A scout that answers, and says of each of its cells whether it stopped."""
    results = [{"ok": ok} for ok in stopped]
    return Server({"/api/health": b"{}", "/api/llama-node/stop": json.dumps({"ok": True, "results": results}).encode()})


def uninstalled(machine, scout=None):
    """uninstall.sh of the release run beside this `scout`; with none, nobody answers on the port of its config."""
    port = scout.port if scout else free_port()
    (machine.scout_home / "config.json").write_text(json.dumps({"listenPort": port}, indent=2))
    script = machine.scout_home / "current/scripts/uninstall.sh"
    done = subprocess.run([shutil.which("bash"), str(script)], capture_output=True, text=True, env=machine.environment(), cwd=machine.base, timeout=120)
    if scout:
        scout.stop()
    return done


def taken_off(machine):
    """uninstall.sh of the release: the cells are stopped, the service and the program go, what is expensive to make stays."""
    (machine.home / "llama.cpp").mkdir()
    # A state that did not read once is the scout's own too, and the keys of the cells are in it.
    for name in ("state.json", "state.json.unread", "state.json.unread-2"):
        (machine.scout_home / name).write_text(RECORD)
    # What a running scout writes beside its config: an engine's log (2026-11-02: this folder stayed behind on a real machine).
    (machine.scout_home / "engine-logs").mkdir(exist_ok=True)
    (machine.scout_home / "engine-logs" / "ollama.log").write_text("a line", encoding="utf-8")
    done = uninstalled(machine, scout_that_stops(True, True))
    check("taken off: it ends well", (done.returncode, done.stderr.strip()), (0, ""))
    check("taken off: the service is gone", machine.unit.exists(), False)
    check("taken off: the scout's folder is gone", machine.scout_home.exists(), False)
    check("taken off: llama.cpp stays and is named", ((machine.home / "llama.cpp").is_dir(), "rm -rf ~/llama.cpp" in done.stdout), (True, True))


def taken_off_while_cells_may_run(base):
    """A cell nobody stopped runs on without the scout, and state.json is the one record of it: a scout installed here again knows the cell by it. So it stays, and is named."""
    for name, scout, mac in (("silent", None, False), ("one-stays", scout_that_stops(True, False), False), ("no-python", scout_that_stops(True), True)):
        machine = Scene(base, f"off-{name}", mac=mac).installed()
        (machine.scout_home / "state.json").write_text(RECORD)
        if mac:
            (machine.bin / "python3").unlink()
        done = uninstalled(machine, scout)
        check(f"cells may run ({name}): it ends well", done.returncode, 0)
        left = {path.name: path.is_file() and path.read_text() for path in machine.scout_home.glob("*")}
        check(f"cells may run ({name}): their record stays as it was, and nothing else", left, {"state.json": RECORD})
        check(f"cells may run ({name}): it is named with the command that removes it", f"rm {machine.scout_home}/state.json" in done.stdout, True)


def main():
    if not shutil.which("bash") or not shutil.which("curl"):
        print("scout install: SKIPPED, this machine has no bash or curl")
        return 0
    with tempfile.TemporaryDirectory(prefix="scout-install-") as raw:
        base = Path(raw).resolve()
        machine = a_new_machine(base)
        nothing_here_yet(base)
        run_again(base)
        not_what_was_named(base)
        a_program_that_does_not_run(base)
        another_system(base)
        mac = a_mac(base)
        a_mac_nobody_is_logged_in_on(base)
        a_linux_machine_beside_a_mac_bundle(base)
        a_machine_that_ran_a_scout(base)
        a_download_cut_short(base)
        unknown_word(base)
        a_machine_with_a_card(base)
        taken_off(machine)
        taken_off_a_mac(mac)
        taken_off_while_cells_may_run(base)
    if FAILED:
        print(f"scout install: FAILED, {len(FAILED)}")
        return 1
    print("scout install: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
