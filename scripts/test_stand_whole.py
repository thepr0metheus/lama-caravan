#!/usr/bin/env python3
"""The stand whole (scripts/stand, docs/stand.md): run as a person runs it, on the programs of this tree, it starts an assembly of
llama.cpp and one of vLLM from its bench, as it promises (#571, #585).

A start of an engine of a package runs only on a version of the package installed whole on its machine (#424): with none in use the
controller refuses it, 409. The stand's scout installs nothing, so the stand lays out the versions the packages pin itself. Until #571
it laid out none, and from #424 on no assembly of llama.cpp started on a stand: a desk that checked one wrote a wrapper of its own
outside the tree. Until #585 it laid out none of vLLM, and no assembly of vLLM started. No test went red, for none ran the stand, and
then none started vLLM on it. Pinned here for each engine, by the programs' own answers:

- the controller reads the version its package pins as installed whole on the stand's machine: `uses`, state `pin`, as /engines says;
- the page gets the engine's own list of flags, whole, as the scout read it on that version (`GET /api/launch-sets`): vLLM's stands behind
  `--help=all`, and its `--help` names the sections alone (#653);
- the start of its assembly from the bench is not refused: 200 and `ok`;
- its engine runs from the folder of that version, as the controller named it to the scout (`engineHome`), and not from what the stand
  keeps of before: llama.cpp's build (`llamaServerBin`), vLLM's venv (`~/vllm-venv`);
- the check that nothing of the stand outlives it sees the stand's programs while they run, and none of them after its end.

One thing differs from a person's run: the scout weighs a start by the memory the stand says its machine has (`Stand.RAM`), in a file
the run names to it (`CARAVAN_SCOUT_MEMINFO`). Unnamed, a scout on Linux weighs by the runner's own memory, which the runner shares with
the fleet's cells, and refuses a start of no RAM promise with less than a GiB free (#316): `test_rust_whole.py` met it on 2026-11-30.

The stand listens on its own ports: where a stand runs already, this run says so and does not start a second one. Ended by SIGTERM or
SIGHUP, the run still ends its stand.

Run: python3 scripts/test_stand_whole.py    (after `cargo build --release -p admin -p proxy -p scout` in rust/)
Env: CARAVAN_RUST_ADMIN_BIN, CARAVAN_RUST_PROXY_BIN, CARAVAN_RUST_SCOUT_BIN say which programs to run; CARAVAN_RUST_REQUIRED=1 makes a
missing one a failure.
"""
import contextlib
import json
import os
import signal
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STAND = ROOT / "scripts" / "stand"
sys.path[:0] = [str(Path(__file__).resolve().parent), str(STAND)]
sys.dont_write_bytecode = True

from _outside import SilentOutside  # noqa: E402
from fake_llama import FakeServer  # noqa: E402
from fake_vllm import FakeVllm  # noqa: E402
from stand import Stand, StandControllerApi  # noqa: E402
from test_rust_alone import Check, listening, until  # noqa: E402
from test_rust_whole import left_running, programs  # noqa: E402


class StandRun:
    """The stand in the foreground, `python3 scripts/stand/stand.py`, in a folder of its own: its programs are links to the ones `found`
    names, for the stand takes its three programs from one folder (`CARAVAN_STAND_PROGRAMS`)."""

    def __init__(self, base, found):
        self.base = base
        self.folder = base / "stand"
        linked = base / "programs"
        linked.mkdir()
        for key, path in found.items():
            (linked / f"caravan-{key}").symlink_to(path)
        meminfo = base / "meminfo"
        meminfo.write_text(self.kernel_words(Stand.RAM), encoding="utf-8")
        self.outside = SilentOutside()
        env = {**os.environ, **self.outside.env(), "CARAVAN_STAND_DIR": str(self.folder), "CARAVAN_STAND_PROGRAMS": str(linked), "PYTHONDONTWRITEBYTECODE": "1",
               "CARAVAN_SCOUT_MEMINFO": str(meminfo)}
        self.log = base / "stand.log"
        with self.log.open("w", encoding="utf-8") as log:
            self.process = subprocess.Popen([sys.executable, str(STAND / "stand.py")], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT,
                                            start_new_session=True)
        self.api = StandControllerApi(f"http://127.0.0.1:{Stand.PORT}")

    @staticmethod
    def kernel_words(ram):
        """The two lines of `/proc/meminfo` the scout weighs by, of a machine of `ram`: its GB are the scout's own, KiB over 2^20."""
        kib = 1024 * 1024
        return f"MemTotal: {round(ram['totalGb'] * kib)} kB\nMemAvailable: {round((ram['totalGb'] - ram['usedGb']) * kib)} kB\n"

    def said(self):
        return self.log.read_text(encoding="utf-8", errors="replace")

    def up(self):
        """Whether the stand said it is up (its line `stand: <board>, …`) before it ended or two minutes passed."""
        until(lambda: "stand: http://" in self.said() or self.process.poll() is not None, 120)
        return "stand: http://" in self.said() and self.process.poll() is None

    def sign_in(self):
        self.api.call("POST", "/api/auth/login", json.loads((self.folder / "account.json").read_text(encoding="utf-8")))

    def ask(self, method, path, body=None):
        """The status and the body of the controller's answer: a refusal is an answer here, not an exception."""
        data = json.dumps(body).encode() if body is not None else None
        request = urllib.request.Request(self.api.url + path, data=data, method=method, headers={"Content-Type": "application/json"})
        try:
            with self.api.opener.open(request, timeout=60) as response:
                return response.status, json.loads(response.read() or b"{}")
        except urllib.error.HTTPError as error:
            raw = error.read()
            try:
                return error.code, json.loads(raw or b"{}")
            except ValueError:
                return error.code, raw.decode(errors="replace")

    def end(self):
        """SIGTERM, as the stand is ended (docs/stand.md): it ends what it started. Its code, None when it had to be killed."""
        if self.process.poll() is None:
            self.process.send_signal(signal.SIGTERM)
        try:
            return self.process.wait(30)
        except subprocess.TimeoutExpired:
            with contextlib.suppress(ProcessLookupError):  # its group may have ended since
                os.killpg(self.process.pid, signal.SIGKILL)
            self.process.wait()
            return None

    def logs(self):
        """The tail of what the stand and its programs said, for a run that went wrong."""
        parts = [("stand", self.log)] + [(name, self.folder / f"{name}.log") for name in ("controller", "scout")]
        return "\n".join(f"--- {name}\n{path.read_text(encoding='utf-8', errors='replace')[-1500:]}" for name, path in parts if path.exists())


class Assembly:
    """An assembly of the bench the run starts: its engine, by id and by name, the setting that names its model, the model, the program in
    a version of the engine's package that a start runs, and the flags the stand's engine lists."""

    def __init__(self, engine, name, key, model, program, flags):
        self.engine, self.name, self.key, self.model, self.program, self.flags = engine, name, key, model, program, flags

    def holds(self, cell):
        """Whether the bench's `cell` is this assembly: its runner, and its model by name — vLLM's setting names the checkpoint's folder."""
        config = cell.get("slotConfig") or {}
        return config.get("RUNNER") == self.engine and Path(str(config.get(self.key) or "")).name == self.model


#: One assembly of each engine whose version the stand lays out: llama.cpp's server stands in its version's build, vLLM in its version's
#: venv, where the scout and a start look for them.
ASSEMBLIES = (
    Assembly("llama-server", "llama.cpp", "MODEL_FILE", Stand.CELLS[0][0], "build/bin/llama-server", FakeServer.HELP_FLAGS),
    Assembly("vllm", "vLLM", "VLLM_MODEL", Stand.VLLM_CELLS[0][0], "venv/bin/vllm", FakeVllm.HELP_FLAGS),
)


class StandWhole:
    """The steps for one assembly, each with the reason it would go red."""

    def __init__(self, run, check, assembly):
        self.run, self.check, self.assembly = run, check, assembly
        self.cell, self.port = None, None

    def bench_cell(self):
        """The bench's assembly, by its engine and model (`Stand.CELLS`, `Stand.VLLM_CELLS`): its name, given by the controller."""
        _, topology = self.run.ask("GET", "/api/topology")
        node = next((node for node in topology.get("nodes") or [] if node.get("id") == Stand.HOST_ID), {})
        cells = [cell for cell in node.get("servers") or [] if self.assembly.holds(cell)]
        self.check.that(len(cells) == 1, f"the bench holds one assembly of {self.assembly.name} over {self.assembly.model}: {cells}")
        self.cell = cells[0].get("cellId") if cells else None

    def version_whole(self):
        """What the controller reads of the engine on the stand's machine: the version its package pins, installed there whole."""
        def uses():
            _, said = self.run.ask("GET", "/api/engines/installed")
            machine = next((one for one in said.get("machines") or [] if one.get("hostId") == Stand.HOST_ID), {})
            return (machine.get("uses") or {}).get(self.assembly.engine), machine.get("installed")
        until(lambda: (uses()[0] or {}).get("state") == "pin", 30)
        found, installed = uses()
        self.check.that((found or {}).get("state") == "pin" and (found or {}).get("version"),
                        f"the controller reads no version of {self.assembly.name}'s package whole on the stand's machine: uses {found}, installed {installed}")

    def flags_known(self):
        """The list of flags the settings of a build are held to, as the page gets it: the engine's own, whole."""
        def reading():
            _, said = self.run.ask("GET", "/api/launch-sets")
            return ((said.get("flags") or {}).get(Stand.HOST_ID) or {}).get(self.assembly.engine) or {}
        until(lambda: reading().get("state") == "read", 60)
        found = reading()
        self.check.that(found.get("state") == "read" and set(found.get("flags") or []) - {"--help"} == set(self.assembly.flags),
                        f"the page has no whole list of {self.assembly.name}'s flags: {found}, the engine lists {sorted(self.assembly.flags)}")

    def starts(self):
        """The start, as the board sends it: not refused (#424's 409), and its port leased."""
        status, said = self.run.ask("POST", "/api/topology/server-cell/action", {"cellId": self.cell, "action": "start"})
        went = status == 200 and isinstance(said, dict) and said.get("ok") is True
        self.check.that(went, f"the start of an assembly of {self.assembly.name} on the stand is refused: {status} {said}")
        if went:
            self.port = (said.get("result") or {}).get("port")
            self.check.that(isinstance(self.port, int), f"the start leased no port: {said}")

    def launch(self):
        """What the engine wrote of its start (`launches/<port>.json`), or None while that is not there whole, or is another start's:
        the fake engine writes the file in place, and a read can meet it begun and not ended; and the scout leases a stopped assembly's
        port to the next, whose file holds what the engine before wrote there until this one writes its own — its model names it."""
        try:
            said = json.loads((self.run.folder / "launches" / f"{self.port}.json").read_text(encoding="utf-8"))
        except (FileNotFoundError, ValueError):
            return None
        return said if any(Path(str(word)).name == self.assembly.model for word in said.get("argv") or []) else None

    def runs_from_the_version(self):
        """The engine ran, with the command line the caravan built (`launches/<port>.json`), from the folder of its version: a start
        that the controller sent with no version, or the scout ran on what the stand keeps of before, would name `scripts/stand/bin` or
        `~/vllm-venv`."""
        self.check.that(until(lambda: self.launch() is not None, 60), f"the engine of the assembly did not run: no launches/{self.port}.json in 60 s")
        launch = self.launch()
        if launch is None:
            return
        pid = launch["pid"]
        # -ww: whole, for a ps with no terminal may cut the line at 80 letters, before the folder.
        line = subprocess.run(["ps", "-ww", "-o", "command=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
        version = f"{self.run.folder / 'home' / 'engines' / self.assembly.engine}/"
        self.check.that(version in line and f"/{self.assembly.program} " in line,
                        f"the engine does not run from a version of {self.assembly.name}'s package under the stand's HOME ({version}): {line[:300]}")
        # Its lines are cut to 160 letters, so the engine is found by its number, the programs by their names.
        seen = left_running(str(self.run.base))
        self.check.that(str(pid) in {line.split(maxsplit=1)[0] for line in seen}
                        and all(any(name in line for line in seen) for name in ("caravan-admin", "caravan-scout", "caravan-proxy")),
                        f"negative: the check of what outlives the stand does not see its programs while they run: {seen}")

    def stops(self):
        status, said = self.run.ask("POST", "/api/topology/server-cell/action", {"cellId": self.cell, "action": "stop"})
        self.check.that(status == 200 and isinstance(said, dict) and said.get("ok") is True,
                        f"the stop of the assembly of {self.assembly.name}: {status} {said}")

    def steps(self):
        """Each step in turn. A step that leaves the next nothing to act on ends the run: no cell to start, no start to follow."""
        for step, needed in ((self.bench_cell, True), (self.version_whole, False), (self.flags_known, False), (self.starts, True),
                             (self.runs_from_the_version, False), (self.stops, True)):
            before = len(self.check.failed)
            step()
            if needed and len(self.check.failed) > before:
                return


def main():
    found = programs()
    if found is None:
        if os.environ.get("CARAVAN_RUST_REQUIRED"):
            raise SystemExit("the three programs are not there")
        print("stand whole: skipped, the programs are not there")
        return 0
    taken = [port for port in (Stand.PORT, Stand.SCOUT_PORT) if listening(port)]
    if taken:
        raise SystemExit(f"stand whole: not run: a stand listens on this machine already ({taken}); end it, then run this again")
    # A time limit's SIGTERM or a closed terminal's SIGHUP ends this run by an exception, so `finally` ends the stand: left, the stand,
    # in a session of its own, would hold the stand's ports against the next run and a person's stand.
    for ending in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(ending, lambda signum, _frame: sys.exit(f"stand whole: ended by signal {signum}"))
    check = Check()
    with tempfile.TemporaryDirectory(prefix="stand-whole-") as raw:
        base = Path(raw).resolve()
        run = StandRun(base, found)
        try:
            check.that(run.up(), "the stand did not come up")
            if not check.failed:
                run.sign_in()
                for assembly in ASSEMBLIES:
                    StandWhole(run, check, assembly).steps()
        finally:
            code = run.end()
            check.that(code == 0, f"the stand ended with {code}: SIGTERM ends it with 0, having ended what it started")
            gone = until(lambda: not left_running(str(base)), 15)
            check.that(gone, f"processes of the stand are left running: {left_running(str(base))}")
            for line in [] if gone else left_running(str(base)):  # said above; not left on the machine for the next run
                with contextlib.suppress(ProcessLookupError):  # it may have ended since `ps` listed it
                    os.kill(int(line.split(maxsplit=1)[0]), signal.SIGKILL)
            if check.failed:
                print(run.logs())
    if check.failed:
        raise SystemExit(f"stand whole: {len(check.failed)} failed")
    print("stand whole: ok, a fresh stand of this tree reads the versions of llama.cpp and vLLM whole and the flags each lists, starts an "
          "assembly of each from the bench on its version's server, and leaves nothing running")
    return 0


if __name__ == "__main__":
    sys.exit(main())
