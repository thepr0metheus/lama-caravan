#!/usr/bin/env python3
"""The caravan in Rust whole, its three programs together: a controller and its proxy with no Python, and a scout paired from the board.

Each program is compared to its kept answers elsewhere (scripts/test_rust_admin_conformance.py, scripts/test_rust_scout_conformance.py, scripts/test_rust_conformance.py), each
with stand-ins for the other two: what those comparisons cannot see is a seam between two of them. Here a machine is paired as the board pairs it, a model comes from the
controller's library to the scout's cache byte for byte, a cell starts, a client's request goes through the entry to it and is written in the journal, and all of it goes away
again. The card and the cell's server are stand-ins: scripts/test_rust_scout_conformance.py's. Nothing of the machine is touched but its processes.

That is the main story. The others are of groups on demand on a machine with two cards, and one is of a model that hangs on a machine whose scout may hold few
files (#781). All of them are told beside each other, each on a caravan of its own (scripts/_whole_stories.py, #759): nearly all of their minutes is waiting. CI
tells three beside the main one; a desk's machine, which other desks load, one, as before #759.

Run: python3 scripts/test_rust_whole.py [--beside N]    (after `cargo build --release -p proxy -p admin -p scout` in rust/)
"""
import argparse
import hashlib
import http.client
import io
import json
import os
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _ports import free_port  # noqa: E402
from _whole_hung_model import HungModel  # noqa: E402
from _whole_late_report import LateReport  # noqa: E402
from _whole_own_line import OwnLineInAGroup  # noqa: E402
from _whole_stories import Stories, Story  # noqa: E402
from _whole_transfer import GroupTransfer  # noqa: E402
from test_rust_alone import Caravan, Check, SlowClient, listening, until  # noqa: E402
from test_rust_scout_conformance import StandIns  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
MODEL = "Qwen/author/Q4/qwen-Q4.gguf"
#: What the library's file of MODEL holds.
MODEL_BYTES = b"GGUF" + bytes(range(256)) * 64
NAME = "whole-small"


def left_running(mark):
    """The processes of a run that are still alive, by the folder the run was made in: every program of it — the controller, the proxy,
    a scout, the stand-ins a scout runs — carries that path in its command line. Said, not guessed: `ps` is what the machine says."""
    listed = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout
    return [line.strip()[:160] for line in listed.splitlines()
            if mark in line and line.split(maxsplit=1)[0] != str(os.getpid())]


class Scout:
    """The scout of one machine, in a folder of its own, with stand-ins for the card and the server: a machine with the llama.cpp build of
    before (`llamaServerBin`), as `install.sh` left one before #420, and with the version of llama.cpp's package installed whole beside it
    — a start runs only on a version of its package (#424), and the scout runs that version's server, the same stand-in."""

    #: The version llama.cpp's package pins: the folder a start names (`engineHome`).
    LLAMA_PIN = tomllib.loads((ROOT / "engines/llama-server/engine.toml").read_text(encoding="utf-8"))["source"]["git"]["tag"]

    def __init__(self, base, program, host_id=None, *, two_cards=False, files=None):
        self.base = base
        self.program = program
        #: How many files it may hold; None: as many as this run may.
        self.files = files
        self.port = free_port()
        self.stand_ins = StandIns(base / "stand-ins", two_cards=two_cards)
        # It listens where its command says, as llama-server does (`--host`): the controller writes the machine's loopback there, and reaches
        # it through the scout's door (step 7 of the owner's plan, 2026-11-08). A real one says its places too.
        server = StandIns.CELL.replace('("127.0.0.1", port)', '(flag("--host", default="127.0.0.1"), port)')
        server = server.replace('if self.path == "/props":', 'if self.path == "/slots":\n            return self.reply(200, [{"id": 0}, {"id": 1}])\n        if self.path == "/props":')
        # What it was started with is said in its log: the story reads it.
        server = server.replace('print(f"cell on {port}', 'print("started with " + " ".join(argv), flush=True)\nprint(f"cell on {port}')
        # Asked to, it leaves a child with no environment: the mark gone, as vLLM's engine has it when it renames itself.
        server = server.replace('print("started with "', 'import os, subprocess\nif os.environ.get("STAND_IN_CHILD"): print("a child " + str(subprocess.Popen(["env", "-i", "sleep", "300"]).pid), flush=True)\nprint("started with "')
        # Asked to, it takes 3 s to refuse its version. The scout asks it with every report, and the controller waits 2 s for a machine's state
        # (`FleetReads::STATE_TIMEOUT`): what it asks a machine for after a stop does not come then, and the machine's next report is its first word.
        self.slow_version = base / "slow-version"
        server = server.replace('if "--version" in argv:', f'if "--version" in argv and os.path.exists({str(self.slow_version)!r}):\n    time.sleep(3)\nif "--version" in argv:', 1)
        # Asked to, it hangs on the question of its help, and leaves its number in the file: an engine that never answers (#787).
        self.hung_help = base / "hung-help"
        server = server.replace('if "--help" in argv:', f'if "--help" in argv and os.path.exists({str(self.hung_help)!r}):\n    open({str(self.hung_help)!r}, "w").write(str(os.getpid()))\n    time.sleep(300)\nif "--help" in argv:', 1)
        # Only the named copy refuses, so the next row gets the same request and can answer it.
        server = server.replace("        seen = {", '        if body.get("failPort") == port: return self.reply(502, {"error": "unavailable"})\n        seen = {')
        # Asked to, it pauses after each piece of a stream.
        server = server.replace("                self.wfile.flush()\n", "                self.wfile.flush()\n                time.sleep(float(body.get(\"pause\") or 0))\n", 1)
        # Asked to, it goes no further than the first piece of a stream while the file named lies there: a long answer, which a scout handed
        # a release is to wait for.
        server = server.replace("                self.wfile.flush()\n", "                self.wfile.flush()\n                while os.path.exists(body.get(\"held\") or \"\"):\n                    time.sleep(0.05)\n", 1)
        if two_cards:
            server = GroupTransfer.instrument(server, base)
        if files:
            server = HungModel.instrument(server, base)
        self.stand_ins.write("llama-server", server)
        self.stand_ins.answers_help()
        self.cache = base / "cache"
        self.cache.mkdir(parents=True)
        (base / "home").mkdir()
        version = base / "home" / "engines" / "llama-server" / self.LLAMA_PIN
        #: The file its starts run, and the one it asks for its help.
        self.engine = version / "build" / "bin" / "llama-server"
        self.engine.parent.mkdir(parents=True)
        self.engine.write_text(server, encoding="utf-8")
        self.engine.chmod(0o755)
        (version / ".caravan-engine.json").write_text(json.dumps({"state": "installed", "finishedAt": 1}), encoding="utf-8")
        self.config = base / "config.json"
        named = {"hostId": host_id, "displayName": host_id} if host_id else {}
        if two_cards:
            named.update(standAddress="127.0.0.1", listenHost="127.0.0.1")
        self.config.write_text(json.dumps({"llamaServerBin": str(self.stand_ins.cell), "modelsBasePath": str(self.cache), "llamaBuildsKeep": 5, "listenHost": "0.0.0.0", "listenPort": self.port, **named}))
        self.env = self.environment(base, self.stand_ins)
        self.log = open(base / "scout.log", "wb")
        self.start()

    @staticmethod
    def environment(base, stand_ins):
        """What the scout of the story runs with: its home and folders under `base`, the stand-ins first on its path, and the machine of
        the story — the stand's memory file, not the runner's. A start of no RAM promise is held to what the machine has free and refused
        with less than a GiB (#316), and the runner shares its machine with the fleet's cells: on 2026-11-30 a Basalt and an engine beside
        it left the runner 0.4 GiB, and three steps of this story were refused. `test_scout_machine_stand.py` holds this."""
        env = dict(os.environ)
        env.update({"HOME": str(base / "home"), "PATH": f"{stand_ins.folder}{os.pathsep}{env.get('PATH', '')}", "LAMA_CARAVAN_SERVER_CELLS_DIR": str(base / "server-cells"),
                    "CARAVAN_SCOUT_ROOT": str(base), "TZ": "UTC", "CARAVAN_SCOUT_MEMINFO": str(stand_ins.meminfo)})
        return env

    def start(self):
        command = [str(self.program), "--config", str(self.config), "--state", str(self.base / "state.json")]
        if self.files:
            # The soft limit, as the unit of a machine has it: what the scout starts may raise it for itself.
            command = ["/bin/sh", "-c", 'ulimit -S -n "$0" && exec "$@"', str(self.files), *command]
        self.process = subprocess.Popen(command, cwd=self.base, env=self.env, stdout=self.log, stderr=subprocess.STDOUT, start_new_session=True)

    def token(self):
        return json.loads(self.config.read_text()).get("controllerToken") or ""

    def stop(self):
        """The scout and what it started. It was asked for a session of its own, so everything it runs — a stand-in reading its help,
        a cell that stands — belongs to its group: the group is stopped, not the leader alone, which is how nine `llama-server --help`
        of these stand-ins came to sleep on the owner's Mac with no parent left (issue #247)."""
        for number in (signal.SIGTERM, signal.SIGKILL):
            try:
                os.killpg(self.process.pid, number)
            except ProcessLookupError:
                break  # the group is empty already: nothing is left to stop
            try:
                self.process.wait(5)
                break
            except subprocess.TimeoutExpired:
                continue  # SIGTERM did not move it in 5 s: the same group goes by SIGKILL
        self.log.close()


class Whole:
    """The one story, step by step: each step reads what the one before left. A cell is known by its name, and holds a port only while it runs (Papyrus
    `caravan-scout-port-lease`): the board's cells get their names from the controller and their ports from the scout's lease, and a step that starts a cell on the
    scout itself names it as a controller would, its port leased from a range of one free port."""

    #: The cell a step starts on the scout itself.
    DIRECT = "c0a1b2c3d"

    def __init__(self, caravan, scout, check):
        self.caravan = caravan
        self.scout = scout
        self.check = check
        self.direct = free_port()
        #: The cell the steps look at, by its name, and the port its run holds, as its scout said it last.
        self.cell_id = None
        self.cell = None
        #: The board's cell, which the story starts, stops and brings back; and the one it keeps for a new scout.
        self.board_id = None
        self.kept_id = None
        self.host = None
        self.key = None
        self.entry = None

    def ask(self, *args, **kwargs):
        return self.caravan.ask(*args, **kwargs)

    def on_scout(self, method, target, body=None):
        return self.ask(method, target, body, port=self.scout.port, headers={"X-Caravan-Token": self.scout.token()})

    def scouts_cell(self):
        nodes = self.on_scout("GET", "/api/llama-node/status")[1].get("nodes") or []
        return next((node for node in nodes if node.get("id") == self.cell_id), None)

    def boards_cell(self):
        """The cell as the board reads it: the machine in the topology, and the cell's row in it."""
        for node in self.ask("GET", "/api/topology")[1].get("nodes") or []:
            for cell in node.get("servers") or []:
                if cell.get("cellId") == self.cell_id and node.get("id") == self.host:
                    return cell
        return None

    def ran(self, seconds=40):
        """Whether the cell runs, its port listening; the port is taken from what its scout says, for a start leases one."""
        def runs():
            node = self.scouts_cell() or {}
            if node.get("phase") != "running" or not node.get("port"):
                return False
            self.cell = node.get("port")
            return listening(self.cell)
        return until(runs, seconds)

    def start_direct(self, what, **fields):
        """A start sent to the scout itself, as a controller sends it: the cell's name and the range its port is leased from, no port."""
        self.cell_id, self.cell = self.DIRECT, self.direct
        start = {"cellId": self.DIRECT, "ports": {"base": self.direct, "upper": self.direct}, "modelPath": MODEL, "args": ["--port", "{{PORT}}", "-m", "{{MODEL_PATH}}"],
                 "config": {}, "cacheModels": True, **fields}
        status, said, _ = self.on_scout("POST", "/api/llama-node/start", start)
        self.check.that(status == 200 and said.get("cellId") == self.DIRECT and said.get("port") == self.direct, f"{what}: {status} {said}")
        return start

    def stop_direct(self):
        return self.on_scout("POST", "/api/llama-node/stop", {"cellId": self.DIRECT})

    def told(self, lines=20):
        """What the cell's log says now, in one line."""
        return " ".join(str(line) for line in self.on_scout("GET", f"/api/llama-node/log?cell={self.cell_id}&lines={lines}")[1].get("lines") or [])

    def parallel_alias(self):
        """The id of the alias that says the parallel requests: the controller makes the ready aliases on the first ask, and the build's values are named by their ids."""
        if getattr(self, "parallel_id", None) is None:
            self.check.that(self.ask("POST", "/api/aliases/ready", {})[0] == 200, "the ready aliases were not made")
            rows = self.ask("GET", "/api/aliases")[1].get("aliases") or []
            found = [row.get("id") for row in rows if row.get("role") == "parallel"]
            self.check.that(len(found) == 1, f"the alias of the parallel requests is not one: {found}")
            self.parallel_id = found[0] if found else "parallel"
        return self.parallel_id

    def saved(self, config, cell_id=None):
        """The board's settings of a cell: of the cell named, or of a new one on the machine, whose name the answer says. The engine of these
        cells starts from alias commands (#651, 5.5): its parallel requests are the value `parallel`, said with the save, and the rest of the
        save is the model and the name."""
        where = {"cellId": cell_id} if cell_id else {"hostId": self.host}
        fields = {key: value for key, value in config.items() if key != "PARALLEL"}
        values = {self.parallel_alias(): config["PARALLEL"]} if "PARALLEL" in config else {}
        status, said, _ = self.ask("POST", "/api/topology/server-cell/save-config", {**where, "values": values, "config": fields, "cacheModels": True})
        self.check.that(status == 200 and said.get("cellId"), f"the settings: {status} {said}")
        return said.get("cellId")

    def act(self, action, cell_id=None):
        return self.ask("POST", "/api/topology/server-cell/action", {"cellId": cell_id or self.cell_id, "action": action})

    def pair(self):
        status, said, _ = self.ask("POST", "/api/topology/scout/connect", {"address": "127.0.0.1", "port": self.scout.port})
        self.check.that(status == 200 and said.get("hostId"), f"pairing: {status} {said}")
        self.host = said.get("hostId")
        self.check.that(self.scout.token(), "the scout was not given the fleet's token")
        status, _, _ = self.ask("GET", "/api/state", port=self.scout.port)
        self.check.that(status == 401, f"a paired scout without the token: {status}")
        online = lambda: any(row.get("id") == self.host and row.get("online") for row in self.ask("GET", "/api/machines")[1].get("machines", []))  # noqa: E731
        self.check.that(until(online, 30), f"the machine is not online: {self.ask('GET', '/api/machines')[1]}")
        beat = self.ask("GET", "/api/pairing", port=self.scout.port)[1].get("heartbeat") or {}
        self.check.that(beat.get("state") == "ok", f"the scout's word on its heartbeat: {beat}")

    def model_comes(self):
        """A library on another machine: asked by its name, the file comes from the controller into the scout's cache. Beside each other, as here, a cell started from the board reads the library in place."""
        self.start_direct("a start by the model's name")
        self.check.that(self.ran(), f"the copy did not run: {self.scouts_cell()}")
        copied = self.scout.cache / MODEL
        original = self.caravan.base / "data" / "models" / MODEL
        self.check.that(copied.exists() and copied.read_bytes() == original.read_bytes(), "the model did not come byte for byte")
        self.check.that(self.stop_direct()[0] == 200, "the copy's cell did not stop")
        self.check.that(until(lambda: not listening(self.cell), 15), "the copy's cell still holds the port")

    def start_cell(self):
        config = {"MODEL_FILE": MODEL, "CTX_SIZE": "2048", "N_GPU_LAYERS": "99", "MODEL_NAME": NAME}
        self.board_id = self.cell_id = self.saved(config)
        self.cell = None
        stopped = self.boards_cell() or {}
        self.check.that(stopped and stopped.get("port") is None, f"a cell that does not run holds a port on the board: {stopped}")
        answer = self.act("start")
        self.check.that(answer[0] == 200, f"the start: {answer[1]}")
        self.check.that(self.ran(), f"the cell did not run on a port its scout leased: {self.scouts_cell()} {self.told()}")
        cells = self.caravan.cells
        self.check.that(cells.holds(self.cell or 0), f"the port is not of the cells' range {cells.base}–{cells.upper}: {self.cell}")
        # A beat says it now, not at the minute's end. The pull an open board kicks gives up after 2 s, and on a Mac the scout's state takes longer.
        beat = SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
        self.check.that(beat == 200, f"the scout did not beat when asked: {beat}")
        running = lambda: (self.boards_cell() or {}).get("phase") == "running"  # noqa: E731
        self.check.that(until(running, 30), f"the board does not show the cell running: {self.boards_cell()}")

    def a_fast_disk_for_the_groups(self):
        """Where the machine keeps the files of its groups' assemblies (issue #303): an assembly that joins a group is asked of that disk
        before its first start, so a machine the story makes a group on has one chosen, as the operator chooses it on the machine's page.
        Without it the board refuses the add and says these words, and the group steps would be about a machine nobody set up."""
        shelf = self.scout.base / "work"
        status, said, _ = self.ask("POST", "/api/topology/client-llama/cache-work", {"hostId": self.host, "path": str(shelf)})
        work = (said.get("modelCache") or {}).get("work") or {}
        self.check.that(
            status == 200 and work.get("chosen") is True and work.get("dir") == str(shelf),
            f"the machine's fast disk for its groups: {status} {said}",
        )

    def measured_in_a_group(self):
        """An on-demand group of the machine's one card takes the board's cell (issue #301), and once the cell answered its health its scout
        measured the run, and the controller keeps it with the assembly: the seconds from its launch to its first healthy answer, the card's
        memory its processes hold — none, read, on the stand-in's card — and the machine's. The group is made off (issue #460), and the
        running cell is taken in with the group switched on by one request (`switchOn`, issue #454): taken into a group still off, it would
        stop. The group goes after, and leaves the story the board it had. Its assembly's files lie on the machine's fast disk, which the
        step before chose (issue #303)."""
        status, said, _ = self.ask("POST", "/api/on-demand/group/create", {"hostId": self.host, "cards": [0]})
        group = (said.get("group") or {}).get("id")
        self.check.that(status == 200 and (said.get("group") or {}).get("on") is False, f"a group of the machine's card, made off: {status} {said}")
        status, said, _ = self.ask("POST", "/api/on-demand/group/add", {"groupId": group, "cellId": self.board_id, "switchOn": True})
        cells = [cell.get("cellId") for cell in (said.get("group") or {}).get("cells") or []]
        switched = (said.get("group") or {}).get("on") is True
        self.check.that(status == 200 and cells == [self.board_id] and switched, f"the board's cell taken in, and the group on: {status} {said}")
        copies = (said.get("copies") or {}).get("copies") or []
        self.check.that(len(copies) == 1 and copies[0].get("asked") is True,
                        f"joining asked the machine to copy the model: {copies}")
        copy = self.scout.base / "work" / MODEL
        self.check.that(until(copy.is_file, 15) and copy.read_bytes() == MODEL_BYTES, "joining put the model on the fast disk")
        last = {}
        for _ in range(30):
            SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
            groups = self.ask("GET", f"/api/on-demand/groups?hostId={self.host}")[1].get("groups") or [{}]
            last = ((groups[0].get("cells") or [{}])[0]).get("lastRun") or {}
            if last.get("state") == "measured":
                break
            time.sleep(1)
        seconds, ram = last.get("healthSeconds"), last.get("ramMiB")
        taken = isinstance(seconds, (int, float)) and seconds >= 0 and last.get("vramMiB") == [] and (ram is None or (isinstance(ram, int) and ram >= 0))
        self.check.that(last.get("state") == "measured" and taken, f"what the start took, as its scout measured it: {last} {self.scouts_cell()}")
        status, said, _ = self.ask("POST", "/api/on-demand/group/delete", {"groupId": group})
        self.check.that(status == 200, f"the group goes: {status} {said}")
        self.check.that(copy.is_file(), "the model stays on the fast disk after the group goes")

    def one_copy_of_an_assembly(self):
        """A machine keeps one copy of an assembly (issue #110): a new cell of the board cell's model and settings, by another name and on another
        card, is refused with the kept cell's name, and the board shows no second cell."""
        def cells_here():
            return [cell.get("cellId") for node in self.ask("GET", "/api/topology")[1].get("nodes") or [] if node.get("id") == self.host
                    for cell in node.get("servers") or []]
        before = cells_here()
        copy = {"MODEL_FILE": MODEL, "CTX_SIZE": "2048", "N_GPU_LAYERS": "99", "MODEL_NAME": f"{NAME}-copy", "MAIN_GPU": "0"}
        status, said, _ = self.ask("POST", "/api/topology/server-cell/save-config", {"hostId": self.host, "values": {}, "config": copy, "cacheModels": True})
        self.check.that(status == 409 and self.board_id in str(said.get("error")), f"a second copy of the board's cell: {status} {said}")
        self.check.that(cells_here() == before, f"a refused copy left a cell on the board: {before} -> {cells_here()}")

    def through_the_scout_s_door(self):
        """The cell listens on its machine's loopback, where its command says, and the controller reaches it through the scout's door alone:
        the board's word on its health comes that way, the door asks the fleet token, and a door to a cell the machine does not have says so."""
        self.check.that("--host 127.0.0.1" in self.told(), f"the cell was not told the loopback: {self.told()}")
        ready = lambda: (self.boards_cell() or {}).get("modelReady") is True  # noqa: E731
        self.check.that(until(ready, 20), f"the board does not read the cell's health: {self.boards_cell()}")
        door = f"/api/cell/{self.cell_id}"
        logged = lambda: f"GET {door}/health" in (self.scout.base / "scout.log").read_text(errors="replace")  # noqa: E731
        self.check.that(until(logged, 10), "the board's word on the cell's health did not come through the scout's door")
        status, said, _ = self.on_scout("GET", f"{door}/props")
        self.check.that(status == 200 and said.get("total_slots") == 2, f"the cell's own /props through the door: {status} {said}")
        status, said, _ = self.ask("GET", f"{door}/props", port=self.scout.port)
        self.check.that(status == 401, f"negative: the door without the fleet token: {status} {said}")
        status, said, _ = self.on_scout("GET", "/api/cell/c0f0f0f0f/health")
        self.check.that(status == 404 and "no cell c0f0f0f0f" in str(said), f"negative: a door to a cell the machine does not have: {status} {said}")
        status, said, _ = self.ask("POST", "/api/cell-talk", {"cellId": self.cell_id, "mode": "text-chat", "text": "hello", "history": []})
        talked = lambda: f"POST {door}/v1/chat/completions" in (self.scout.base / "scout.log").read_text(errors="replace")  # noqa: E731
        self.check.that(status == 200 and said.get("status") == 200 and until(talked, 10),
                        f"a question of the Talk tab, through the door: {status} {said}")

    def places_reach_the_board(self):
        """What a model says of its places, under the name the board looks for them by: the controller names the queue, the proxy counts it. An idle model's strip said "0 of ?" (the owner, 2026-10-26)."""
        def said():
            outputs = [out for router in self.ask("GET", "/api/topology")[1].get("routers") or [] for out in router.get("outputs") or [] if out.get("upstreamPort") in (self.cell, self.scout.port)]
            totals = ((self.ask("GET", "/api/system-monitor")[1].get("latest") or {}).get("agentProxies") or {}).get("slotTotals") or {}
            return outputs, totals
        def counted():
            outputs, totals = said()
            return outputs and all(totals.get(out.get("slotGroup")) == 2 for out in outputs if not out.get("stopped"))
        def proxy_saw():
            """What the board's figure is made of, said when it does not come: the proxy's sample as the monitor read it, and the end of the proxy's
            log. CI went red here two times in three on 2026-11-03 with `{}` and nothing else to read."""
            sample = (self.ask("GET", "/api/system-monitor")[1].get("latest") or {}).get("agentProxies") or {}
            log = self.caravan.base / "data" / "logs" / "rust-proxy.log"
            tail = log.read_text(errors="replace").splitlines()[-12:] if log.exists() else ["no proxy log"]
            return {key: sample.get(key) for key in ("ok", "error", "slotTotals", "pid", "startedAt")}, tail
        self.check.that(until(counted, 60), f"the board does not read the places: {said()} — the proxy: {proxy_saw()}")

    def through_the_entry(self):
        client = self.ask("POST", "/api/consumers/create", {"name": "Whole"})[1]
        self.key = client.get("key")
        self.entry = self.ask("GET", "/api/agent-proxy-entry")[1].get("port")
        self.check.that(self.entry == self.caravan.entry, f"the entry is not on the port this run gave it, {self.caravan.entry}: {self.entry}")
        auth = {"Authorization": f"Bearer {self.key}"}
        names = lambda: [row.get("id") for row in self.ask("GET", "/v1/models", port=self.entry, headers=auth)[1].get("data", [])]  # noqa: E731
        self.check.that(until(lambda: NAME in names(), 30), f"the client's list: {names()}")
        chat = {"model": NAME, "messages": [{"role": "user", "content": "hi"}]}
        status, said, _ = self.ask("POST", "/v1/chat/completions", chat, port=self.entry, headers=auth)
        self.check.that(status == 200 and said.get("path") == "/v1/chat/completions", f"a chat through the entry: {status} {said}")
        self.check.that(said.get("authorization") != auth["Authorization"], "the client's key went on to the cell")
        status, said, head = self.ask("POST", "/v1/chat/completions", {**chat, "stream": True}, port=self.entry, headers=auth)
        text = said if isinstance(said, str) else said.decode() if isinstance(said, bytes) else json.dumps(said)
        self.check.that(status == 200 and "text/event-stream" in head.get("content-type", "") and text.count("data: ") >= 2 and text.strip().endswith("[DONE]"), f"a stream through the entry: {status} {head} {text[:200]}")
        day = time.strftime("%Y-%m-%d", time.gmtime())
        rows = lambda: self.ask("GET", f"/api/agent-proxy-logs?date={day}&event=finished")[1].get("rows") or []  # noqa: E731
        self.check.that(until(lambda: len(rows()) >= 2, 10), f"the journal: {rows()}")
        talk = self.ask("POST", "/api/cell-talk", {"cellId": self.cell_id, "mode": "text-chat", "text": "hi"})
        self.check.that(talk[0] == 200, f"the board's talk to the cell: {talk[0]} {talk[1]}")

    def a_group_of_two(self):
        """A group of the card with two assemblies: the board's running cell, which keeps the card, and a second one, which stands. The
        group's id and the second one's cell."""
        other = self.saved({"MODEL_FILE": MODEL, "CTX_SIZE": "1024", "N_GPU_LAYERS": "99", "MODEL_NAME": f"{NAME}-b"})
        status, said, _ = self.ask("POST", "/api/on-demand/group/create", {"hostId": self.host, "cards": [0]})
        group = (said.get("group") or {}).get("id")
        # Made off (issue #460): the board's running cell goes in with the group switched on, and keeps the card; the other joins it after.
        taken = self.ask("POST", "/api/on-demand/group/add", {"groupId": group, "cellId": self.board_id, "switchOn": True})
        joined = self.ask("POST", "/api/on-demand/group/add", {"groupId": group, "cellId": other})
        self.check.that(status == 200 and taken[0] == 200 and joined[0] == 200, f"the group: {status} {said} {taken[:2]} {joined[:2]}")
        return group, other

    def group_goes(self, group, other):
        """The group and its second assembly are removed."""
        self.ask("POST", "/api/on-demand/group/delete", {"groupId": group})
        self.ask("POST", "/api/topology/server-slot/delete", {"cellId": other})

    def a_page_writes_to_a_stopped_assembly(self):
        """A person writes on the machine's page to the assembly of a group that stands (issue #746). The message is kept under a number at
        once, the switch starts the assembly for it, and the answer comes under the same number. Nobody asks the scout to report here: the
        controller reads the machine itself after its own start."""
        group, other = self.a_group_of_two()
        message = {"cellId": other, "mode": "text-chat", "text": "hello", "history": []}
        status, said, _ = self.ask("POST", "/api/cell-talk/message", message)
        number = said.get("id")
        self.check.that(status == 200 and number and said.get("state") == "waiting", f"a page's message to an assembly that stands: {status} {said}")
        became = lambda: self.ask("GET", f"/api/cell-talk/message?id={number}")[1]  # noqa: E731
        over = until(lambda: became().get("state") not in ("waiting", "running"), 60)
        said = became()
        self.check.that(over and said.get("state") == "done" and (said.get("answer") or {}).get("status") == 200,
                        f"the message brings its assembly onto the card, and is answered: {said}")
        # The removal stops the assembly, and the controller reads the machine after it: the next story makes its group on this card.
        self.group_goes(group, other)

    def a_retry_starts_the_next_assembly(self):
        """After a 502, the next assembly still needs the card. Counting the first one's slot as its own would leave it stopped (#773)."""
        group, other = self.a_group_of_two()
        self.on_scout("POST", "/api/heartbeat", {})

        def shown():
            groups = self.ask("GET", f"/api/on-demand/groups?hostId={self.host}")[1]["groups"]
            return next(row for row in groups if row["id"] == group)

        outputs = {cell["cellId"]: cell["output"] for cell in shown()["cells"]}
        pool = self.ask("POST", "/api/pools/create", {"name": "fallback", "target": {"output": outputs[self.board_id]}})[1]["pool"]
        pool = self.ask("POST", "/api/pools/add-row", {"poolId": pool["id"], "target": {"output": outputs[other]}})[1]["pool"]
        state = self.caravan.base / "data/state/agent-proxy-state.json"

        def both_rows():
            rows = json.loads(state.read_text())["nextRows"].get(pool["id"], {})
            return rows.get("order") == [step["id"] for step in pool["steps"]]

        self.check.that(until(both_rows, 15), "the proxy did not see both rows")
        chat = {"model": pool["name"], "messages": [{"role": "user", "content": "hi"}], "failPort": self.cell}
        status, said, _ = self.ask("POST", "/v1/chat/completions", chat, port=self.entry, headers={"Authorization": f"Bearer {self.key}"})
        starts = shown()["switch"]["history"]
        self.check.that(status == 200 and said.get("path") == "/v1/chat/completions" and starts and starts[-1]["to"] == other,
                        f"the retry did not start the second assembly: {status} {said} {starts}")
        self.ask("POST", "/api/pools/delete", {"id": pool["id"]})
        self.group_goes(group, other)

    def both_assemblies_answer_on_one_card(self):
        """The card holds both requested assemblies of its group (issue #468). The second waits to start during the first one's
        stream. The stream reaches its end, both assemblies answer, and the controller records the second start without a stop.
        The story removes the group and the second assembly afterward."""
        auth = {"Authorization": f"Bearer {self.key}"}
        group, other = self.a_group_of_two()
        names = lambda: [row.get("id") for row in self.ask("GET", "/v1/models", port=self.entry, headers=auth)[1].get("data", [])]  # noqa: E731
        beat = lambda: SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})  # noqa: E731
        self.check.that(until(lambda: beat() == 200 and f"{NAME}-b" in names(), 30), f"the assembly off the card is a model clients call: {names()}")
        answers = {}

        def shown():
            groups = self.ask("GET", f"/api/on-demand/groups?hostId={self.host}")[1].get("groups") or []
            return next((row for row in groups if row.get("id") == group), {})

        def holders():
            lanes = (shown().get("switch") or {}).get("lanes") or []
            return [holder["cellId"] for lane in lanes if lane.get("card") == 0 for holder in lane.get("holders", [])]

        def queues():
            return {row["cellId"]: row.get("queue") or {} for row in shown().get("cells", [])}

        def waiting_during_stream():
            said = queues()
            return said.get(self.board_id, {}).get("running", 0) > 0 and said.get(other, {}).get("waiting", 0) > 0

        def ask(key, body):
            answers[key] = self.ask("POST", "/v1/chat/completions", body, port=self.entry, headers=auth)

        self.check.that(until(lambda: holders() == [self.board_id], 15), f"only the first assembly is on the card: {holders()}")
        began = time.monotonic()
        # Keep the stream running across the proxy's state reports so the group's queues can show the overlap.
        streaming = threading.Thread(target=ask, args=("stream", {"model": NAME, "messages": [], "stream": True, "pause": 5.0}))
        streaming.start()
        self.check.that(until(lambda: queues().get(self.board_id, {}).get("running", 0) > 0, 15), f"the first assembly is streaming: {queues()}")
        waiting = threading.Thread(target=ask, args=("b", {"model": f"{NAME}-b", "messages": [{"role": "user", "content": "hi"}]}))
        waiting.start()
        self.check.that(until(waiting_during_stream, 10), f"the second assembly waits while the first answers: {queues()}")
        waiting.join(60)
        status, said, _ = answers.get("b", (0, {}, {}))
        self.check.that(status == 200 and said.get("path") == "/v1/chat/completions", f"the request that waited for the card: {status} {said}")
        switch = shown().get("switch") or {}
        history = switch.get("history") or []
        start = history[-1] if history else {}
        started_beside = start.get("to") == other and "from" in start and start["from"] is None
        both = sorted([self.board_id, other])
        self.check.that(holders() == both and started_beside, f"both assemblies hold the card after the second start: {switch}")
        streaming.join(60)
        status, said, _ = answers.get("stream", (0, b"", {}))
        text = said if isinstance(said, str) else said.decode() if isinstance(said, bytes) else json.dumps(said)
        self.check.that(status == 200 and text.count("data: ") == 4 and text.strip().endswith("[DONE]"), f"the stream that overlapped the wait finishes whole: {status} {text[:300]}")
        status, said, _ = self.ask("POST", "/v1/chat/completions", {"model": NAME, "messages": [{"role": "user", "content": "again"}]}, port=self.entry, headers=auth)
        self.check.that(status == 200 and said.get("path") == "/v1/chat/completions" and holders() == both, f"the first assembly still answers on the shared card: {status} {said} {holders()}")
        self.check.that(time.monotonic() - began < 120, "the stand-ins finish their requests within 120 seconds")
        self.group_goes(group, other)

    def stop_cell(self):
        answer = self.act("stop")
        self.check.that(answer[0] == 200, f"the stop: {answer[1]}")
        self.check.that(until(lambda: not listening(self.cell), 15), "the cell's port is still held after the stop")
        self.check.that(until(lambda: not self.scouts_cell(), 15), f"the scout still holds the cell: {self.scouts_cell()}")
        beat = SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
        self.check.that(beat == 200, f"the scout did not beat when asked: {beat}")
        portless = lambda: (self.boards_cell() or {"port": "gone"}).get("port") is None  # noqa: E731
        self.check.that(until(portless, 15), f"a stopped cell still holds a port on the board: {self.boards_cell()}")

    def cache_turned_off(self):
        """The cache turned off from the board: a fresh copy stays, a model is read where the library lies on the machine, and one that is not there is refused, not brought."""
        where = {"hostId": self.host}
        said = lambda: (self.ask("POST", "/api/topology/client-llama/cache-keep", {**where, "keep": 1})[1].get("modelCache") or {})  # noqa: E731
        self.check.that(said().get("off") is False, f"a scout that can says so: {said()}")
        copied = self.scout.cache / MODEL
        self.check.that(copied.exists(), "the copy the start brought is not there to clear")
        library = self.scout.base / "library"
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": True, "library": str(library)})
        self.check.that(status == 502 and "must be a folder" in str(answer), f"a library that is not there: {status} {answer}")
        self.check.that(copied.exists() and said().get("off") is False, "a refusal changed something")
        (library / MODEL).parent.mkdir(parents=True)
        original = self.caravan.base / "data" / "models" / MODEL
        (library / MODEL).write_bytes(original.read_bytes())
        # Backdating the file changes ctime now. The controller checks both clocks. The scout scenario
        # exercises the other case, a controller that confirms the file has been at rest for ten minutes.
        old = time.time() - 11 * 60
        os.utime(original, (old, old))
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": True, "library": str(library)})
        self.check.that(status == 200 and answer.get("result", {}).get("off") is True, f"turning it off: {status} {answer}")
        self.check.that((answer.get("modelCache") or {}).get("library") == str(library), f"the board does not read the library: {answer.get('modelCache')}")
        self.fresh_copy(copied, answer)
        # Start with no copy to prove the assembly reads the mounted library.
        copied.unlink(missing_ok=True)
        start = self.start_direct("a start with the cache off")
        self.check.that(self.ran(), f"it did not run: {self.scouts_cell()}")
        self.check.that(not copied.exists(), "the cache is off, and the model was copied here")
        self.check.that(str(library / MODEL) in " ".join(str(word) for word in (self.scouts_cell() or {}).get("args", [])) or (library / MODEL).exists(), "it does not read from the library")
        self.check.that(self.stop_direct()[0] == 200, "its stop")
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")
        self.check.that((library / MODEL).exists(), "the stop took the library's file")
        missing = {**start, "modelPath": "Qwen/author/Q4/not-there.gguf"}
        self.on_scout("POST", "/api/llama-node/start", missing)
        failed = lambda: "of that size" in str(self.scouts_cell() or {})  # noqa: E731
        self.check.that(until(failed, 20), f"a model the library has not is refused in words: {self.scouts_cell()}")
        self.check.that(not (self.scout.cache / "Qwen/author/Q4/not-there.gguf").exists(), "it was brought after all")
        self.stop_direct()
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": False})
        self.check.that(status == 200 and (answer.get("modelCache") or {}).get("off") is False, f"turning it on: {status} {answer}")
        self.check.that((answer.get("modelCache") or {}).get("library") == str(library), "turned on, the machine forgot where its library lies")
        other = self.scout.base / "another-library"
        other.mkdir()
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": False, "library": str(other)})
        self.check.that(status == 200 and (answer.get("modelCache") or {}).get("library") == str(other) and (answer.get("modelCache") or {}).get("off") is False, f"the library named with the cache on: {status} {answer}")

    def fresh_copy(self, copied, answer):
        kept = answer.get("result", {}).get("kept", [])
        self.check.that(copied.is_file() and copied.read_bytes() == MODEL_BYTES and any(row.get("pair") == "written" for row in kept),
                        f"the copy of a file just written must stay: {answer}")

    def cache_cleared(self):
        """A running cell holds its copy. After the stop the file's age keeps it."""
        self.start_direct("a start with the cache on again")
        self.check.that(self.ran(), f"it did not run: {self.scouts_cell()}")
        copied = self.scout.cache / MODEL
        self.check.that(copied.exists(), "the cache is on, and the model did not come")
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-clear", {"hostId": self.host})
        self.check.that(status == 200 and copied.exists(), f"a running cell keeps its files: {status} {answer}")
        self.stop_direct()
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-clear", {"hostId": self.host})
        self.check.that(status == 200, f"the clearing: {status} {answer}")
        self.fresh_copy(copied, answer)
        self.check.that((self.caravan.base / "data" / "models" / MODEL).exists(), "the library's file went with the copy")

    def through_the_controller(self):
        """The cache off by the long way, which is the default (the owner, 2026-11-02): no folder is mounted on the machine, nothing lands on its disk, and a program reads the controller's bytes from a file that is on no disk. Only where the machine has FUSE: elsewhere the step says it was not tried."""
        where = {"hostId": self.host}
        copied = self.scout.cache / MODEL
        # The controller's file is fresh. Set the protected copy aside for this start.
        copied.unlink(missing_ok=True)
        said = self.ask("POST", "/api/topology/client-llama/cache-keep", {**where, "keep": 1})[1].get("modelCache") or {}
        if not said.get("canThrough"):
            self.check.say("rust whole: no FUSE on this machine, the way through the controller was not tried")
            return
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": True, "library": ""})
        self.check.that(status == 200 and (answer.get("modelCache") or {}).get("through") is True, f"turning it off with no folder: {status} {answer}")
        self.start_direct("a start through the controller")
        self.check.that(self.ran(), f"it did not run: {self.scouts_cell()}")
        self.check.that(until(lambda: "library-view" in self.told(), 10), f"the program was not given a file of the view: {self.told()}")
        path = Path(next(word for word in self.told().split() if "library-view" in word).rstrip(","))
        whole = (self.caravan.base / "data" / "models" / MODEL).read_bytes()
        self.check.that(path.read_bytes() == whole, "what the program reads is not what the controller holds")
        self.check.that(not copied.exists(), "the model landed on the machine's disk")
        self.stop_direct()
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")
        status, answer, _ = self.ask("POST", "/api/topology/client-llama/cache-off", {**where, "off": False})
        self.check.that(status == 200 and (answer.get("modelCache") or {}).get("through") is False, f"turning it on: {status} {answer}")

    def what_a_cell_left_goes_with_its_stop(self):
        """A server that goes and leaves a child behind, its environment rewritten and the mark with it, holding the card. Its scope knows it, where the machine makes scopes."""
        self.start_direct("a start of a server with a child", env={"STAND_IN_CHILD": "1"})
        self.check.that(self.ran(), f"it did not run: {self.scouts_cell()}")
        self.check.that(until(lambda: "a child " in self.told(), 10), f"it named no child: {self.told()}")
        child = int(self.told().split("a child ")[1].split()[0])
        group = Path(f"/proc/{child}/cgroup")
        scoped = group.exists() and "/run-" in group.read_text(encoding="utf-8")
        self.stop_direct()
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")
        if scoped:
            self.check.that(until(lambda: not Path(f"/proc/{child}").exists(), 20), f"what the cell left stayed: pid {child}")
            return
        self.check.say("rust whole: the machine makes no scopes here, what a cell leaves behind was not looked for")
        os.kill(child, signal.SIGKILL)

    def comes_back_with_what_was_saved(self):
        """A cell that crashed comes back with the settings saved since, and with the old ones only when nothing changed: a start by itself asks the controller, whose settings they are (the owner, 2026-11-02)."""
        self.cell_id = self.board_id
        config = {"MODEL_FILE": MODEL, "CTX_SIZE": "2048", "PARALLEL": "2", "MODEL_NAME": NAME}
        self.saved(config, self.board_id)
        self.check.that(self.act("start")[0] == 200, "the start")
        self.check.that(self.ran(), f"it did not run: {self.scouts_cell()}")
        said = lambda: self.told(40)  # noqa: E731
        self.check.that(until(lambda: "--parallel 2" in said(), 10), f"its first start: {said()[:300]}")
        pid = (self.scouts_cell() or {}).get("pid")
        os.kill(pid, signal.SIGKILL)
        self.check.that(until(lambda: not listening(self.cell), 10), "it did not die")
        self.saved({**config, "PARALLEL": "5"}, self.board_id)
        came_back = lambda: (self.scouts_cell() or {}).get("pid") not in (None, pid) and self.ran(1) and "--parallel 5" in said()  # noqa: E731
        self.check.that(until(came_back, 40), f"it did not come back with what was saved: {said()[-400:]}")
        again = (self.scouts_cell() or {}).get("pid")
        self.check.that(again and again != pid, f"the same process: {pid} {again}")
        os.kill(again, signal.SIGKILL)
        self.check.that(until(lambda: not listening(self.cell), 10), "it did not die the second time")
        back = lambda: (self.scouts_cell() or {}).get("pid") not in (None, again) and self.ran(1)  # noqa: E731
        self.check.that(until(back, 40), f"nothing changed, and it did not come back: {self.scouts_cell()}")
        self.check.that("--parallel 5" in said(), f"it came back with something else: {said()[-300:]}")
        self.check.that(self.act("stop")[0] == 200, "its stop")
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")

    def a_machine_that_was_off_starts_what_was_saved(self):
        """The settings changed while the machine was off, and the scout could not be told: at its boot it asks the controller, and starts what is saved now. Only where a machine says which boot it is: elsewhere nothing starts at boot."""
        if not Path("/proc/sys/kernel/random/boot_id").exists():
            self.check.say("rust whole: this machine says no boot id, a start at boot was not tried")
            return
        self.cell_id = self.board_id
        config = {"MODEL_FILE": MODEL, "CTX_SIZE": "2048", "PARALLEL": "3", "MODEL_NAME": NAME}
        self.saved(config, self.board_id)
        self.check.that(self.act("enable")[0] == 200, "its autostart")
        self.scout.stop()
        self.check.that(until(lambda: not listening(self.scout.port), 10), "the scout did not stop")
        self.saved({**config, "PARALLEL": "9"}, self.board_id)
        state = self.scout.base / "state.json"
        kept = json.loads(state.read_text())
        kept["autostartBoot"] = "the boot before"
        state.write_text(json.dumps(kept))
        self.scout.log = open(self.scout.base / "scout.log", "ab")
        self.scout.start()
        self.check.that(until(lambda: listening(self.scout.port), 15), "the scout did not come up")
        self.check.that(self.ran(), f"the cell did not start at the boot: {self.scouts_cell()}")
        self.check.that(until(lambda: "--parallel 9" in self.told(40), 10), f"it started with what it kept, not what is saved: {self.told(40)[-300:]}")
        self.check.that(self.act("disable")[0] == 200, "its autostart off")
        self.on_scout("POST", "/api/llama-node/stop", {"cellId": self.board_id})
        self.check.that(until(lambda: not listening(self.cell), 15), "it still holds the port")

    def a_mark_outlives_its_model(self):
        """The owner's mark stays when the cell and the model's files go, for he may meet the model again on /hf (the owner, 2026-11-02): it is kept by the model's name, apart from both —
        and it is the number of his presses, not a word (issue #180)."""
        model = MODEL.split("/")[0]
        status, said, _ = self.ask("POST", "/api/model-rating", {"model": model, "rating": "like"})
        self.check.that(status == 200 and said.get("rating") == 1, f"the like, counted (issue #180): {status} {said}")
        # The owner, 2026-11-23 (issue #180): «нажал 2 раза лайк = 👍2, нажал после этого 1 дизлайк = 👍1» — one number, moved by every press.
        self.check.that(self.ask("POST", "/api/model-rating", {"model": model, "rating": "like"})[1].get("rating") == 2, "a second press of the like deepens the mark")
        self.check.that(self.ask("POST", "/api/model-rating", {"model": model, "rating": "dislike"})[1].get("rating") == 1, "a press of the dislike moves the same number back")
        self.check.that(self.ask("POST", "/api/model-rating", {"model": model, "rating": "love"})[0] == 400, "negative: a press of no kind the controller knows is refused")
        self.check.that(self.ask("POST", "/api/model-engines", {"model": model, "engines": ["llama-server", "vllm", "llama-server"]})[1].get("engines") == ["llama-server", "vllm"], "the engine marks, a repeat one mark (issue #23)")
        self.check.that(self.ask("POST", "/api/model-engines", {"model": model, "engines": ["nope"]})[0] == 400, "negative: an engine the registry does not name is refused")
        status, said, _ = self.ask("POST", "/api/topology/server-slot/delete", {"cellId": self.board_id})
        self.check.that(status == 200 and said.get("removed"), f"the cell's deletion: {status} {said}")
        original = self.caravan.base / "data" / "models" / MODEL
        status, said, _ = self.ask("POST", "/api/models/gc", {"files": [MODEL]})
        self.check.that(status == 200 and not original.exists(), f"the model's deletion: {status} {said}")
        self.check.that(self.ask("GET", "/api/model-notes")[1].get("ratings", {}).get(model) == 1, "the mark went with the model")
        self.check.that(self.ask("GET", "/api/model-notes")[1].get("engines", {}).get(model) == ["llama-server", "vllm"], "the engine marks went with the model too")
        self.check.that(self.ask("GET", "/api/topology")[1].get("modelRatings", {}).get(model) == 1, "the board lost the mark")
        self.check.that(self.ask("POST", "/api/model-rating", {"model": model, "rating": "dislike"})[1].get("rating") == 0, "presses balanced to nothing")
        self.check.that(model not in self.ask("GET", "/api/model-notes")[1].get("ratings", {}),
                         "negative: balanced presses leave no mark behind — no zero standing where an absence is")
        self.check.that(self.ask("POST", "/api/model-engines", {"model": model, "engines": []})[1].get("engines") == [], "taking the engine marks back")
        self.check.that(model not in self.ask("GET", "/api/model-notes")[1].get("engines", {}), "negative: engine marks taken back stay gone")

    def cannot_replace_itself(self):
        """A scout run from a build tree does not say a release: the board's button is refused in words, by the controller, before the scout is asked."""
        status, said, _ = self.ask("GET", f"/api/fleet/scout-release?hostId={self.host}")
        self.check.that(status == 200 and said.get("running") is None, f"a scout without a release: {status} {said}")
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.host})
        self.check.that(status == 404 and "carries no scout" in str(said), f"no bundle in the release: {status} {said}")
        Bundles(self.caravan).place("eeee5555", Bundles.pack(self.scout.program))
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.host})
        self.check.that(status == 409 and "not installed as a release" in str(said), f"a scout without a release is told to update: {status} {said}")
        Bundles(self.caravan).remove()

    def a_cell_to_keep(self):
        status, said, _ = self.ask("POST", "/api/topology/server-slot/add", {"hostId": self.host})
        self.kept_id = self.cell_id = (said.get("cell") or {}).get("id")
        self.check.that(status == 200 and self.kept_id, f"the slot to keep was not added: {status} {said}")
        config = {"MODEL_FILE": MODEL, "CTX_SIZE": "4096", "PARALLEL": "3", "MODEL_NAME": NAME}
        self.check.that(self.saved(config, self.kept_id) == self.kept_id, "the settings to keep went to another cell")
        self.kept = (self.boards_cell() or {}).get("slotConfig")
        self.check.that(((self.kept or {}).get("roleWords") or {}).get("parallel") == "3", f"the board does not hold the settings: {self.kept}")
        status, said, _ = self.ask("POST", "/api/pools/create", {"name": "Keeps a cell"})
        self.check.that(status == 200, f"the pool to keep: {status} {said}")
        # A pool's row goes to the machine's model, not to a cell: a cell's port is its run's (MachineOutputs::output_id).
        model_output = "mm:" + hashlib.sha1(f"{self.host}\n{NAME}".encode()).hexdigest()[:12]
        status, said, _ = self.ask("POST", "/api/pools/add-row", {"poolId": said.get("pool", {}).get("id"), "target": {"output": model_output}})
        self.check.that(status == 200, f"the pool's row on the cell: {status} {said}")
        # Two reports carry the new slot out and its model back. Reading the board updates the router outputs.
        self.kept_output = model_output

        def published():
            self.on_scout("POST", "/api/heartbeat", {})
            self.ask("GET", "/api/topology")
            self.documents_kept, outputs = self.documents()
            return self.kept_output in outputs

        self.check.that(until(published, 15), f"the machine's model is missing from the router outputs: {model_output}")
        # What the operator set on the machine: the new scout is to get it back.
        answer = self.ask("POST", "/api/topology/client-llama/cache-budget", {"hostId": self.host, "budgetBytes": 3 << 30})
        self.check.that(answer[0] == 200, f"the cache's limit: {answer[1]}")
        self.check.that(self.act("enable", self.kept_id)[0] == 200, "the cell's autostart")
        beat = SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
        self.check.that(beat == 200, f"the scout did not beat when asked: {beat}")
        said = lambda: next((row for row in self.ask("GET", "/api/topology")[1].get("nodes") or [] if row.get("id") == self.host), {})  # noqa: E731
        self.check.that(until(lambda: (said().get("modelCache") or {}).get("budgetBytes") == 3 << 30, 15), f"the board does not read the limit: {said().get('modelCache')}")

    def documents(self):
        """What the controller keeps beside the machine's own record: the cells' settings, the pools and their rows, the clients' routes.
        A change of the last seconds waits for the admin document's writer (issue #105): a settings export writes it to the file first."""
        status, _said, _ = self.ask("GET", "/api/settings/export")
        self.check.that(status == 200, f"the settings export, which writes the admin document first: {status}")
        data = self.caravan.base / "data"
        admin = json.loads((data / "state" / "admin.json").read_text(encoding="utf-8"))
        kept = {path.name: json.loads(path.read_text(encoding="utf-8")) for path in sorted((data / "config").glob("*.json"))}
        # ProxiesConfig::sync_router_outputs rebuilds the outputs from the current runs. Check the model ID separately.
        routers = kept.get("agent-proxies.json", {}).get("routers", [])
        outputs = {output.get("id") for router in routers for output in router.pop("outputs", [])}
        kept["topology"] = {key: value for key, value in admin.get("topology", {}).items() if key != "hosts"}
        return kept, outputs

    @classmethod
    def differences(cls, before, after, path=""):
        """Where two documents differ, by the path of each place."""
        if isinstance(before, dict) and isinstance(after, dict):
            return [found for key in sorted({*before, *after}) for found in cls.differences(before.get(key), after.get(key), f"{path}.{key}")]
        if isinstance(before, list) and isinstance(after, list) and len(before) == len(after):
            return [found for at, pair in enumerate(zip(before, after)) for found in cls.differences(*pair, f"{path}[{at}]")]
        return [] if before == after else [f"{path}: {str(before)[:300]} -> {str(after)[:300]}"]

    def changes_after_pairing(self):
        """The same saved documents and the same model among the outputs rebuilt from the new scout's reports."""
        kept, outputs = self.documents()
        changes = [place for place in self.differences(self.documents_kept, kept) if not place.startswith(".topology.machineSettings")]
        if self.kept_output not in outputs:
            changes.append(f"missing router output {self.kept_output}")
        return changes

    def a_new_scout_finds_its_cells(self):
        """A cell's settings are the controller's, not the machine's (the owner, 2026-11-02: "they must be kept on the caravan, not on the machines with a scout"). The
        scout let go and taken off with every file of its own, another one installed under the machine's name finds each cell as it was. Among them
        the fast disk the story chose for this machine's groups (issue #303): where an assembly of a group lies is the board's word, not the machine's."""
        machines = lambda: [row.get("id") for row in self.ask("GET", "/api/machines")[1].get("machines", [])]  # noqa: E731
        self.check.that(self.host not in machines(), f"the machine stayed after it was let go: {machines()}")
        self.scout.stop()
        self.scout = Scout(self.scout.base.parent / "scout-anew", self.scout.program, host_id=self.host)
        self.check.that(until(lambda: listening(self.scout.port), 15), "the new scout does not listen")
        self.check.that(not (self.on_scout("GET", "/api/pairing")[1].get("controllerUrl")), "the new scout already names a controller")
        status, said, _ = self.ask("POST", "/api/topology/scout/connect", {"address": "127.0.0.1", "port": self.scout.port})
        self.check.that(status == 200 and said.get("hostId") == self.host, f"pairing the new scout: {status} {said}")
        own = ["cacheLimit", "workFolder", f"cell:{self.kept_id}"]
        self.check.that(sorted(said.get("settingsBack") or []) == sorted(own), f"what came back: {said}")
        self.check.that(not said.get("settingsNotBack"), f"what did not come back: {said}")
        cache = self.on_scout("GET", "/api/llama-node/cache")[1]
        self.check.that(cache.get("budgetBytes") == 3 << 30, f"the new scout has no limit: {cache}")
        kept_cells = self.on_scout("GET", "/api/state")[1].get("autostart") or []
        self.check.that(self.kept_id in kept_cells, f"the new scout does not start the cell at boot: {kept_cells}")
        kept = lambda: (self.boards_cell() or {}).get("slotConfig")  # noqa: E731
        self.check.that(until(lambda: kept() == self.kept, 15), f"the cell's settings did not outlive the scout: {kept()} against {self.kept}")
        self.check.that((self.boards_cell() or {}).get("phase") in ("stopped", ""), f"the cell did not stand as it stood: {self.boards_cell()}")
        # A machine's model returns to the router outputs after the scout reports its cells, then its models.
        # Reading the board synchronizes the outputs with that report.
        def settled():
            SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
            self.ask("GET", "/api/topology")
            return not self.changes_after_pairing()
        self.check.that(until(settled, 30), f"letting a machine go and pairing it again changed more than its record: {self.changes_after_pairing()}")
        self.scout.stop()

    def let_go(self):
        answer = self.ask("POST", "/api/topology/scout/disconnect", {"hostId": self.host})
        self.check.that(answer[0] == 200, f"letting the scout go: {answer[1]}")
        pairing = lambda: self.ask("GET", "/api/pairing", port=self.scout.port)[1]  # noqa: E731
        self.check.that(until(lambda: not pairing().get("controllerUrl"), 15), f"the scout still names a controller: {pairing()}")

    def on_two_cards(self, story):
        """An independent machine and controller, with two simulated cards (#734): what `story` tells begins with the board's cell saved."""
        self.pair()
        cards = self.on_scout("GET", "/api/state")[1]["gpus"]
        identity = [(int(card["index"]), card["uuid"]) for card in cards]
        if identity != [(0, "GPU-stand"), (1, "GPU-second")]:
            raise AssertionError(f"two distinct cards required for the story, got {identity}")
        self.a_fast_disk_for_the_groups()
        self.board_id = self.cell_id = self.saved({"DEVICE": "CUDA0", "MODEL_FILE": MODEL, "CTX_SIZE": "2048", "N_GPU_LAYERS": "99", "MODEL_NAME": NAME})
        story(self)

    def run(self, its_cell_runs):
        """The steps in their order. `its_cell_runs` is told once a machine is paired, a model came to it and a cell ran."""
        for step in (self.pair, self.model_comes, self.start_cell, its_cell_runs, self.a_fast_disk_for_the_groups, self.measured_in_a_group, self.one_copy_of_an_assembly, self.through_the_scout_s_door, self.places_reach_the_board, self.through_the_entry, self.a_page_writes_to_a_stopped_assembly, self.both_assemblies_answer_on_one_card, self.a_retry_starts_the_next_assembly, self.stop_cell, self.cache_turned_off, self.cache_cleared, self.through_the_controller, self.what_a_cell_left_goes_with_its_stop, self.comes_back_with_what_was_saved, self.a_machine_that_was_off_starts_what_was_saved, self.a_mark_outlives_its_model, self.cannot_replace_itself, self.a_cell_to_keep, self.let_go, self.a_new_scout_finds_its_cells):
            step()
            if self.check.failed:
                return


class Bundles:
    """The scout a release of the controller carries: what deploy/nas/release_ship.py leaves in its folder, for the kind of machine the scout under
    test was built for, the one this test runs on (contract/scout_platforms.json): Linux on x86_64 in CI, a Mac with Apple Silicon on a Mac."""

    def __init__(self, caravan):
        self.folder = caravan.release

    @staticmethod
    def kind():
        """The table's row for this machine; None for a machine no release is built for."""
        machine = f"{os.uname().sysname}-{os.uname().machine}"
        return next((row for row in Contract.table("scout_platforms")["platforms"] if row["uname"] == machine), None)

    @staticmethod
    def pack(program):
        """The bundle of `program`: a path, or the text of a small script."""
        out = io.BytesIO()
        with tarfile.open(fileobj=out, mode="w:gz") as bundle:
            if isinstance(program, Path):
                bundle.add(program, arcname="caravan-scout")
            else:
                info = tarfile.TarInfo("caravan-scout")
                info.size, info.mode, info.mtime = len(program), 0o755, int(time.time())
                bundle.addfile(info, io.BytesIO(program))
            bundle.add(ROOT / "rust/crates/scout/scripts", arcname="scripts")
        return out.getvalue()

    def place(self, commit, packed, named=None, content=None):
        """The bundle and its facts; `content`, what its scout is, as release_ship.py says it since the controller follows by it."""
        facts = {"commit": commit, "sha256": named or hashlib.sha256(packed).hexdigest(), "bytes": len(packed)}
        if content:
            facts["content"] = content
        (self.folder / self.kind()["bundle"]).write_bytes(packed)
        (self.folder / self.kind()["facts"]).write_text(json.dumps(facts))

    def keep(self, commit, content):
        """A release kept beside the running one, as release_ship.py keeps the ones before it: what its scout was."""
        kept = self.folder.parent / commit
        kept.mkdir(parents=True, exist_ok=True)
        (kept / self.kind()["facts"]).write_text(json.dumps({"commit": commit, "sha256": "ff", "bytes": 1, "content": content}))

    def remove(self):
        (self.folder / self.kind()["bundle"]).unlink()
        (self.folder / self.kind()["facts"]).unlink()


class TakingARelease:
    """A machine's scout takes a new release from the board, as the ⋯ menu asks, and from the controller by itself when its scout changed: the real
    controller and the real scout, installed as install.sh leaves it. Up to `service_starts_the_new_one` the releases say nothing of their scout,
    and the controller hands none of them by itself: the steps would not stand if it did (negative)."""

    OLD = "aaaa1111"
    NEW = "bbbb2222"
    ONE_PROGRAM = "eeee5555"
    CHANGED = "ffff6666"
    WAITED = "abab7777"
    HOST = "whole-release"
    #: The cell whose stream a release waits for, started on the scout itself as a controller starts one.
    CELL = "c0b1c2d3e"
    #: How long the scout is watched while a stream passes through it, seconds: it must not end.
    WATCHED = 1.5

    def __init__(self, caravan, base, program, check):
        self.caravan = caravan
        self.check = check
        self.bundles = Bundles(caravan)
        self.program = program
        self.home = base / "scout-home"
        #: While this file lies there, the stream of the last story does not go on (`Scout`).
        self.held = base / "stream-held"
        (self.home / "releases" / self.OLD).mkdir(parents=True)
        shutil.copy2(program, self.home / "releases" / self.OLD / "caravan-scout")
        (self.home / "current").symlink_to(Path("releases") / self.OLD)
        base.mkdir(exist_ok=True)
        self.scout = Scout(base, self.home / "current" / "caravan-scout", host_id=self.HOST)

    def ask(self, *args, **kwargs):
        return self.caravan.ask(*args, **kwargs)

    def open_door(self, path):
        """A new machine has no token and no session: what it fetches is open."""
        return self.ask("GET", path, port=self.caravan.port)

    def status(self, host=""):
        return self.ask("GET", f"/api/fleet/scout-release?hostId={host}")

    def link(self):
        return os.readlink(self.home / "current")

    def nothing_to_hand_out(self):
        status, said, _ = self.status()
        nothing = {"ok": True, "release": None, "running": None, "sameScout": None, "installCommand": None, "platform": None, "platforms": []}
        self.check.that((status, said) == (200, nothing), f"no bundle: {status} {said}")
        for path in ("/scout/install.sh", "/scout/bundle.tar.gz"):
            status, said, _ = self.open_door(path)
            self.check.that(status == 404 and "carries no scout" in str(said), f"{path} with no bundle: {status} {str(said)[:200]}")

    def handed_out(self):
        packed = Bundles.pack(self.program)
        self.bundles.place(self.NEW, packed)
        sum_of = hashlib.sha256(packed).hexdigest()
        kind = Bundles.kind()
        status, said, _ = self.status()
        # With no machine asked about, the release on offer is the Linux bundle: a scout of before 2026-11-15 says no platform, and was one.
        on_offer = {"commit": self.NEW, "sha256": sum_of, "bytes": len(packed)} if kind["platform"] == "linux-x86_64" else None
        self.check.that(status == 200 and said.get("release") == on_offer, f"the release on offer: {status} {said}")
        self.check.that(said.get("platforms") == [kind["platform"]] and said.get("platform") is None, f"the kinds carried: {said}")
        self.check.that(said.get("installCommand") == f"curl -fsSL http://127.0.0.1:{self.caravan.port}/scout/install.sh | bash", f"the command: {said.get('installCommand')}")
        status, _, _ = self.open_door("/api/fleet/scout-release")
        self.check.that(status == 401, f"what the board reads is not open: {status}")
        status, said, _ = self.open_door(f"/scout/bundle.tar.gz?platform={kind['platform']}")
        self.check.that(status == 200 and said == packed, f"the bundle is not the file that was placed: {status}, {len(said)} bytes")
        status, said, _ = self.open_door("/scout/bundle.tar.gz?platform=linux-riscv64")
        self.check.that(status == 404 and "no scout for linux-riscv64" in str(said), f"negative: a kind of machine the release has no scout for: {status} {str(said)[:200]}")
        status, script, _ = self.open_door("/scout/install.sh")
        script = script.decode() if isinstance(script, bytes) else str(script)
        for word in (f"{kind['uname']} {kind['platform']} {self.NEW} {sum_of}", f"http://127.0.0.1:{self.caravan.port}"):
            self.check.that(status == 200 and word in script, f"the script does not say {word}: {status}")
        self.check.that("@@" not in script, "the script has a blank left in it")
        checked = subprocess.run(["bash", "-n"], input=script, capture_output=True, text=True)
        self.check.that(checked.returncode == 0, f"the script is not whole: {checked.stderr}")

    def pair(self):
        until(lambda: listening(self.scout.port), 15)
        status, said, _ = self.ask("POST", "/api/topology/scout/connect", {"address": "127.0.0.1", "port": self.scout.port})
        self.check.that(status == 200 and said.get("hostId") == self.HOST, f"pairing: {status} {said}")
        says = lambda: self.status(self.HOST)[1].get("running")  # noqa: E731
        self.check.that(until(lambda: says() == self.OLD, 30), f"the board does not read the release it runs: {says()}")

    def refused_and_nothing_changes(self):
        """A bundle that is not what was named, and a program that does not run: said by the scout, the link unmoved, the process alive."""
        self.bundles.place("cccc3333", Bundles.pack(self.program), named="0" * 64)
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.HOST})
        self.check.that(status == 502 and "not what the controller named" in str(said), f"a wrong sum: {status} {said}")
        self.bundles.place("dddd4444", Bundles.pack(b"#!/bin/sh\nexit 3\n"))
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.HOST})
        self.check.that(status == 502 and "does not run on this machine" in str(said), f"a program that does not run: {status} {said}")
        self.check.that(self.link() == f"releases/{self.OLD}", f"the link moved: {self.link()}")
        self.check.that(sorted(path.name for path in (self.home / "releases").iterdir()) == [self.OLD], f"a refusal left a folder: {list((self.home / 'releases').iterdir())}")
        self.check.that(self.scout.process.poll() is None, "a refusal ended the scout")

    def taken(self):
        self.bundles.place(self.NEW, Bundles.pack(self.program))
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.HOST})
        self.check.that(status == 200 and said.get("commit") == self.NEW and said.get("restarting") is True, f"the update: {status} {said}")
        try:
            self.check.that(self.scout.process.wait(15) == 0, f"the scout ended with {self.scout.process.returncode}: its service would not read that as done")
        except subprocess.TimeoutExpired:
            self.check.that(False, "the scout did not end for its service to start the new one")
        self.check.that(self.link() == f"releases/{self.NEW}", f"the link: {self.link()}")
        release = self.home / "releases" / self.NEW
        self.check.that((release / "caravan-scout").is_file() and (release / "scripts/update-llama.sh").is_file(), "the program and its scripts are not in the release")
        self.check.that(not (release / "bundle.tar.gz").exists(), "the file it came in was left behind")
        self.check.that((self.home / "releases" / self.OLD).is_dir(), "the release before it is gone: there is no way back by hand")

    def service_starts_the_new_one(self):
        self.scout.hung_help.touch()
        self.scout.start()
        until(lambda: listening(self.scout.port), 15)
        says = lambda: self.status(self.HOST)[1].get("running")  # noqa: E731
        self.check.that(until(lambda: says() == self.NEW, 30), f"the board does not read the new release: {says()}")
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.HOST})
        self.check.that(status == 200 and said.get("restarting") is False, f"the same release again: {status} {said}")
        time.sleep(1)
        self.check.that(self.scout.process.poll() is None, "the same release asked twice restarted the scout")

    def beat(self):
        """The scout's report now, not at its next beat."""
        beat = SlowClient(self.scout.port).post("/api/heartbeat", b"{}", {"X-Caravan-Token": self.scout.token()})
        self.check.that(beat == 200, f"the scout did not beat when asked: {beat}")

    def asks_a_hung_engine(self):
        """One of a moment ago is under way as the scout is told to end. The question of its start may be long over on a slow machine: one that hangs ends by its own limit too, 45 s,
        and is asked again 300 s later, or at the scout's next look, a minute on, of an engine whose file is new (`BuildFlags`)."""
        asked = self.scout.hung_help
        os.utime(self.scout.engine)
        self.check.that(until(lambda: asked.read_text() and time.time() - asked.stat().st_mtime < 15, 130), "the scout did not ask its engine's help again")

    def nothing_it_asked_is_left(self):
        """The scout asks its engine's help as it starts, and the engine hung on it. Nobody would end that one once its scout is gone: the service leaves
        alone what a scout started, for its cells' sake."""
        asked = self.scout.hung_help.read_text()
        self.scout.hung_help.unlink()
        self.check.that(asked.isdigit(), f"the engine was not asked its help: {asked!r}")
        if asked.isdigit():
            try:
                os.kill(int(asked), 0)
            except ProcessLookupError:
                return
            self.check.that(False, f"the scout ended and left its question to a hung engine behind it: {asked}")

    def follows_only_a_changed_scout(self):
        """After a delivery the controller hands its release by itself at the machine's next report, and only a scout that is another program
        than the one the machine runs (rust/crates/admin/src/fleet/scout_follow.rs)."""
        self.bundles.keep(self.NEW, "one-program")
        self.bundles.place(self.ONE_PROGRAM, Bundles.pack(self.program), content="one-program")
        status, said, _ = self.status(self.HOST)
        self.check.that(status == 200 and said.get("sameScout") is True, f"one program under another commit: {status} {said}")
        self.beat()
        time.sleep(3)
        self.check.that(self.scout.process.poll() is None, "negative: the same program was handed, and the scout restarted for nothing")
        self.check.that(self.link() == f"releases/{self.NEW}", f"negative: the same program moved the link: {self.link()}")
        self.asks_a_hung_engine()
        self.bundles.place(self.CHANGED, Bundles.pack(self.program), content="another-program")
        status, said, _ = self.status(self.HOST)
        self.check.that(said.get("sameScout") is False, f"another program: {status} {said}")
        self.beat()
        try:
            self.check.that(self.scout.process.wait(30) == 0, f"the scout ended with {self.scout.process.returncode}")
        except subprocess.TimeoutExpired:
            self.check.that(False, "the controller did not hand the changed scout by itself")
            return
        self.check.that(self.link() == f"releases/{self.CHANGED}", f"the link after the controller handed it: {self.link()}")
        self.nothing_it_asked_is_left()
        self.scout.start()
        until(lambda: listening(self.scout.port), 15)
        says = lambda: self.status(self.HOST)[1].get("running")  # noqa: E731
        self.check.that(until(lambda: says() == self.CHANGED, 30), f"the board does not read the release it was handed: {says()}")

    def on_scout(self, method, target, body=None):
        return self.ask(method, target, body, port=self.scout.port, headers={"X-Caravan-Token": self.scout.token()})

    def cell_runs(self):
        """The cell once its server listens. Its scout says `running` from the moment the process is there, and a request that came before
        the server listened was refused (#654)."""
        nodes = self.on_scout("GET", "/api/llama-node/status")[1].get("nodes") or []
        cell = next((node for node in nodes if node.get("id") == self.CELL and node.get("phase") == "running" and node.get("port")), None)
        return cell if cell and listening(cell["port"]) else None

    def stream_through_the_entry(self, name, came, said):
        """A client's stream through the scout's entry, read to its end: `came` is set once its head is here, `said` holds what came. The
        client's patience is longer than the story holds the stream."""
        connection = http.client.HTTPConnection("127.0.0.1", self.scout.port, timeout=120)
        try:
            body = json.dumps({"model": name, "stream": True, "held": str(self.held), "messages": [{"role": "user", "content": "hi"}]})
            connection.request("POST", "/v1/chat/completions", body, {"Content-Type": "application/json"})
            answer = connection.getresponse()
            said["status"] = answer.status
            came.set()
            said["body"] = answer.read().decode(errors="replace")
        except OSError as error:
            said["error"] = repr(error)
        finally:
            came.set()
            connection.close()

    def waits_for_a_stream_through_its_entry(self):
        """A scout handed a release while a stream passes through its entry ends only once the stream is answered whole (the owner's plan of
        2026-11-07, step 6, Papyrus `caravan-scout-port-lease`): every request to a model of the machine passes through it. The cell outlives
        it, and the new scout holds it again."""
        # The story before deleted the library's model (`a_mark_outlives_its_model`): it is there again, for the cell to fetch.
        library = self.caravan.base / "data" / "models" / MODEL
        library.parent.mkdir(parents=True, exist_ok=True)
        library.write_bytes(MODEL_BYTES)
        port = free_port()
        start = {"cellId": self.CELL, "ports": {"base": port, "upper": port}, "modelPath": MODEL, "args": ["--port", "{{PORT}}", "-m", "{{MODEL_PATH}}"],
                 "config": {}, "cacheModels": True}
        status, said, _ = self.on_scout("POST", "/api/llama-node/start", start)
        self.check.that(status == 200, f"the cell's start: {status} {said}")
        self.check.that(until(lambda: self.cell_runs() is not None, 40), f"the cell does not run: {self.on_scout('GET', '/api/llama-node/status')[1]}")
        names = [row.get("id") for row in self.ask("GET", "/v1/models", port=self.scout.port)[1].get("data") or []]
        self.check.that(len(names) == 1, f"the entry's list: {names}")
        if self.check.failed:
            return
        # The stream ends when this story lets it: on a busy machine an answer of a set length was over before the update began (#654).
        self.held.touch()
        came, streamed = threading.Event(), {}
        reader = threading.Thread(target=self.stream_through_the_entry, args=(names[0], came, streamed), daemon=True)
        reader.start()
        self.check.that(came.wait(15) and streamed.get("status") == 200, f"the stream did not begin: {streamed}")
        self.bundles.place(self.WAITED, Bundles.pack(self.program))
        status, said, _ = self.ask("POST", "/api/fleet/scout-update", {"hostId": self.HOST})
        waits = said.get("waitsFor") if isinstance(said, dict) else None
        self.check.that(status == 200 and said.get("restarting") is True and (waits or {}).get("requests") == 1
                        and "1 request through the machine's entry" in (waits or {}).get("words", []), f"the update during the stream: {status} {said}")
        time.sleep(self.WATCHED)
        self.check.that(self.scout.process.poll() is None, "negative: the scout ended while the stream passed through it")
        self.held.unlink()
        reader.join(20)
        body = streamed.get("body") or ""
        self.check.that(body.count("data: {") == 3 and body.strip().endswith("[DONE]"), f"the stream was cut: {streamed}")
        try:
            self.check.that(self.scout.process.wait(10) == 0, f"the scout ended with {self.scout.process.returncode}")
        except subprocess.TimeoutExpired:
            self.check.that(False, "the scout did not end once the stream was done")
            return
        self.check.that(self.link() == f"releases/{self.WAITED}", f"the link: {self.link()}")
        self.check.that(listening(port), "the cell did not outlive its scout")
        self.scout.start()
        until(lambda: listening(self.scout.port), 15)
        says = lambda: self.status(self.HOST)[1].get("running")  # noqa: E731
        self.check.that(until(lambda: says() == self.WAITED, 30), f"the board does not read the release it waited to run: {says()}")
        self.check.that(until(lambda: self.cell_runs() is not None, 30), f"the new scout does not hold the cell: {self.on_scout('GET', '/api/llama-node/status')[1]}")
        status, said, _ = self.on_scout("POST", "/api/llama-node/stop", {"cellId": self.CELL})
        self.check.that(status == 200 and until(lambda: not listening(port), 15), f"the cell's stop: {status} {said}")

    def run(self):
        if Bundles.kind() is None:
            self.check.say("rust whole: the release stories skipped, no release is built for this machine's kind (contract/scout_platforms.json)")
            return
        for step in (self.nothing_to_hand_out, self.handed_out, self.pair, self.refused_and_nothing_changes, self.taken, self.service_starts_the_new_one,
                     self.follows_only_a_changed_scout, self.waits_for_a_stream_through_its_entry):
            step()
            if self.check.failed:
                return


def programs():
    """The three programs, or None when this copy has not built them."""
    release = ROOT / "rust" / "target" / "release"
    named = {"admin": ("CARAVAN_RUST_ADMIN_BIN", "caravan-admin"), "proxy": ("CARAVAN_RUST_PROXY_BIN", "caravan-proxy"), "scout": ("CARAVAN_RUST_SCOUT_BIN", "caravan-scout")}
    found = {key: Path(os.environ.get(variable) or release / name).resolve() for key, (variable, name) in named.items()}
    return found if all(path.exists() for path in found.values()) else None


def one_machine(base, found, check, its_cell_runs):
    """The main story: a machine paired from the board, its model, its cell and a client's request, then a scout that takes a release."""
    library = base / "controller" / "data" / "models" / MODEL
    library.parent.mkdir(parents=True)
    library.write_bytes(MODEL_BYTES)
    # The controller runs in UTC. Include midnight if it passes before the first tick. Neither id names a real host.
    document = base / "controller/data/state/admin.json"
    document.parent.mkdir(parents=True, exist_ok=True)
    schedules = {f"timer-{index}": {"enabled": True, "at": minute, "daily": False}
                 for index, minute in enumerate((time.strftime("%H:%M", time.gmtime()), "00:00"))}
    document.write_text(json.dumps({"topology": {"hostPowerSchedules": schedules}}))
    caravan = Caravan(base / "controller", found["admin"], found["proxy"], {"LLAMA_TOPOLOGY_SERVER_URL": "http://127.0.0.1:{port}"})
    scout = None
    try:
        caravan.wait()
        caravan.sign_in()
        (base / "machine").mkdir()
        scout = Scout(base / "machine", found["scout"])
        until(lambda: listening(scout.port), 15)
        Whole(caravan, scout, check).run(its_cell_runs)
        log = (caravan.base / "controller.log").read_text(errors="replace")
        check.that("[host-power-schedule] timer-" in log, "the controller did not start its power schedule timer")
        if not check.failed:
            scout.stop()
            scout = None
            (base / "machine-two").mkdir()
            taking = TakingARelease(caravan, base / "machine-two", found["scout"], check)
            scout = taking.scout
            taking.run()
    finally:
        if scout:
            scout.stop()
        caravan.stop()


def own_stand(base, found, check, story, **machine_of):
    """Lifecycle wrapper only: a controller and a machine, `machine_of` what its scout is made with. Whole owns the actors, the story owns the
    assertions and main checks for leaks."""
    library = base / "controller" / "data" / "models" / MODEL
    library.parent.mkdir(parents=True)
    library.write_bytes(MODEL_BYTES)
    caravan = Caravan(base / "controller", found["admin"], found["proxy"], {"LLAMA_TOPOLOGY_SERVER_URL": "http://127.0.0.1:{port}"})
    try:
        caravan.wait()
        caravan.sign_in()
        machine = base / "machine"
        machine.mkdir()
        scout = Scout(machine, found["scout"], host_id="hotel", **machine_of)
        try:
            if not until(lambda: listening(scout.port), 15):
                raise AssertionError(f"the scout of {machine_of} did not start")
            story(Whole(caravan, scout, check))
        finally:
            scout.stop()
    finally:
        caravan.stop()


def told(base, found, beside_at_once):
    """The stories of this test, each on a caravan of its own in a folder of its own under `base`, `beside_at_once` of them beside the main one."""
    def on_two_cards(name, story):
        return Story(name, base / name, lambda folder, check: own_stand(folder, found, check, lambda whole: whole.on_two_cards(story), two_cards=True))

    def late(enabled, answers=False):
        name = f"late-{enabled}-answered" if answers else f"late-{enabled}"
        return on_two_cards(name, lambda whole: LateReport(whole, MODEL, MODEL_BYTES, NAME).run(enabled, answers))

    hung = Story("hung-model", base / "hung-model", lambda folder, check: own_stand(folder, found, check, lambda whole: HungModel(whole, MODEL).run(), files=HungModel.FILES))
    stories = Stories(
        Story("main", base / "main", lambda folder, check: one_machine(folder, found, check, stories.begin)),
        beside=[on_two_cards("own-line", lambda whole: OwnLineInAGroup(whole).run())],
        later=[on_two_cards("transfer", lambda whole: GroupTransfer(whole, MODEL, MODEL_BYTES, NAME).run()), late(False), late(True), late(True, answers=True), hung],
        beside_at_once=beside_at_once)
    return stories


def wait_for_exit(base, check):
    """A final check shared by a completed run and an interrupted one. Its folder must still exist."""
    # Nothing of the run outlives it (AGENTS.md; issue #247, where stand-ins of these runs slept on the owner's Mac with no parent
    # left). Each program of the run carries the run's folder in its command line, so the run can name what it left. The negative
    # self-test comes first, on a process left running on purpose: a check that cannot see a leak checks nothing.
    left = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(120)", str(base)], start_new_session=True)
    check.that(any(pid == str(left.pid) for pid in (line.split(maxsplit=1)[0] for line in left_running(str(base)))),
               f"the run does not see a process it left behind: {left.pid} names {base} and is alive")
    left.kill()
    left.wait()
    gone = lambda: not left_running(str(base))  # noqa: E731
    check.that(until(gone, 15), f"processes of this run are left running: {left_running(str(base))}")


def main():
    parser = argparse.ArgumentParser(description="The caravan in Rust whole, its three programs together.")
    parser.add_argument("--beside", type=int, default=1, metavar="N", help="how many stories are told beside the main one at a time (default: 1)")
    beside = parser.parse_args().beside
    if beside < 1:
        parser.error("--beside: one at least")
    found = programs()
    if found is None:
        if os.environ.get("CARAVAN_RUST_REQUIRED"):
            raise SystemExit("the three programs are not there")
        print("rust whole: skipped, the programs are not there")
        return 0
    check = Check()
    with tempfile.TemporaryDirectory(prefix="rust-whole-") as raw:
        base = Path(raw).resolve()
        try:
            failed = told(base, found, beside).run()
        finally:
            wait_for_exit(base, check)
    if check.failed:
        failed.append("nothing of the run outlives it")
    if failed:
        raise SystemExit(f"rust whole: not passed: {', '.join(failed)}")
    print("rust whole: ok, a machine, a model, a cell and a client's request, in Rust from end to end, and a scout that takes a new release from the board "
          "and from the controller by itself when it changed, and restarts only once a stream through its entry is answered whole; a model that hangs takes nothing "
          "from the other models of its machine")
    return 0


if __name__ == "__main__":
    sys.exit(main())
