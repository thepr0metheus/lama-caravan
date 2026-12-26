#!/usr/bin/env python3
"""The scout against what the scout promised, from outside: one scenario, and every answer compared with tests/frozen/scout.jsonl.

The file is what the scout in Python answered when it left (scripts/_frozen_answers.py). The scenario asks what a controller asks: the page and the open paths,
the fleet token's gate, the machine's tables, a llama cell and a command cell from their start to their stop, a model fetched from the controller into the cache
and the keeper's rules over it, a crash and the watchdog, a scout killed under a running cell and the cell held again, the entry by OpenAI's API, an engine next
to the cells, pairing and unpairing. The cells, the card and the controller are stand-ins written here: nothing of the machine is touched but its processes, and
the scout runs in a home of its own under a temporary folder.

What differs by nature is named in `VOLATILE` and `SAID_BY_THE_SYSTEM`; what differs by decision, in the rows kept for it.
Run: python3 scripts/test_rust_scout_conformance.py [--write]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from _frozen_answers import FrozenAnswers, OwnWords  # noqa: E402
from _ports import free_port  # noqa: E402

REPO = Path(__file__).resolve().parents[1]
RUST = REPO / "rust"
#: The scout's own folder: its `scripts/` lie there, as they lie beside the program on a machine.
SCOUT_ROOT = RUST / "crates" / "scout"
BINARY_NAME = "caravan-scout"
#: Fields whose value changes from one run to the next, wherever they stand.
VOLATILE = {
    "time", "startedAt", "uptimeSec", "pid", "pids", "listenerPid", "at", "generatedAt", "savedAt", "savedAtTs", "lastAt", "since", "created", "modifiedAt",
    "readBytes", "readBytesPerSec", "downloadBytesPerSec", "ramBytes", "ownRamBytes", "freeBytes", "totalBytes", "t", "checkedAt", "cpuPct", "seenAt", "bytes", "tail",
    # The bound over a shelf's budget is read off the disk the shelf lies on (#164), so here it is this machine's number and
    # on a machine it is that machine's: the shape of the answer is compared, its bytes are not, as for the disk they come from.
    "budgetMaxBytes",
    "startingTail", "ram", "cpu", "boot", "builtAt", "llamaBinaryMtime", "firstSeenAt", "lastSeenAt", "promptTps", "genTps", "uptime",
    # What a cell's own scope says of memory (scout 2.50, #183) is the machine's: its charge, the ceilings systemd gave the
    # scope, its counters. Here in Docker a cell runs with no scope and these are null; on a machine with a user systemd they
    # are that machine's numbers, and comparing them would compare the stand with the machine it runs on.
    "chargeBytes", "highBytes", "maxBytes", "highEvents", "stallMicros",
    # When the machine's cards were read (#751): a moment of its clock, as `time` is.
    "gpusReadAt",
}
#: Whole answers that are the machine's own and change by the moment: only their shape is compared.
SAID_BY_THE_SYSTEM = {"/api/host/processes", "/api/monitor/btop", "/api/monitor/nvidia-smi", "/api/host/listeners", "/api/telemetry", "/api/host/driver"}
#: What a server said of its window and its places is kept 30 s from the first asking, and a board may first ask before the server is up: whether it is said yet is a race, on either side. tables/probe.json holds the rule.
RACING = {"ctxMax", "ctxUsed", "slots"}
#: What races, and the two recordings that prove it. A name joins this list only with its witness: the day two recordings of one binary were
#: made, and what differed between them. `check_scout_rerecord.py` holds the ratchet — a witness that names no day is as good as no name, so a
#: field cannot be let out of the promise because it happened to be red once. Such a field is neither compared nor recorded: a recording that
#: kept the race makes the next run red for losing it, and `NEWER` alone does not help there, since it forgives only what a run says.
#: `ready` is the note of what a run took to get ready (issue #301): it comes into the view of a run once its server answered its health, and
#: whether a step reads the view before or after the scout's next turn asks is a race on either side; what it says are this run's seconds and
#: this machine's memory. Its rule and its shape live where they are made, in the scout's `cells/ready/tests.rs` and `rules::RunReady`.
#: Pipeline 2243 kept these different values at «its view #2». Pipeline 2264 (jobs 9452 and 9459) kept 0.3 both times.
RACING_BY_RECORDING = {"ready": "two recordings of one scout binary, minutes apart on 2026-12-01 (jobs 9325 and 9326): healthSeconds 0.3 and 0.2"}
#: What is not compared at all, and so never recorded either. The driver of the machine it runs on is that machine's: its kernel, what it has loaded.
UNPROMISED = RACING | set(RACING_BY_RECORDING) | {"driver"}
GIB = 1 << 30


class StandIns:
    """The programs a scout runs here: a `llama-server` that answers what a cell's server answers, and an `nvidia-smi` of one card.

    Beside them lie the two things here that are not programs: the file a Linux kernel keeps its memory figures in, and the folder it
    keeps its thermometers in. They are here because they belong to the same stand — the machine the scout is made to believe it runs
    on — and because both sides of every comparison read share them (issues #212 and #340): the runner's own sensors would put its
    temperatures into the promise.
    """

    CELL = r'''#!/usr/bin/env python3
"""A cell's server, for the comparison: says what it was asked, computes nothing."""
import json, os, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

argv = sys.argv[1:]
def flag(*names, default=""):
    for name in names:
        if name in argv and argv.index(name) + 1 < len(argv):
            return argv[argv.index(name) + 1]
    return default
if "--version" in argv:
    # No version in the recorded machine. Refuse immediately instead of serving on a new port for every report.
    sys.exit("stand-in: no version")
if "--help" in argv:
    # What a real llama.cpp does with the question: says its flags and goes. The scout asks it every minute
    # (rust/crates/scout/src/runtimes/build_flags.rs); a stand-in that served instead was still serving when its scout was
    # stopped, and went on living as a child of PID 1 (issue #247).
    print(__doc__.strip())
    print("options: --model <path> --mmproj <path> --alias <name> --host <ip> --port <n> --ctx-size <n> --n-gpu-layers <n> "
          "--api-key <key> --flash-attn")
    sys.exit(0)
port = int(flag("--port", default=os.environ.get("PORT", "0")))
mode = os.environ.get("FAKE_CELL", "")
print(f"cell on {port}, model {flag('-m', '--model')}", flush=True)
for name in sorted(k for k in os.environ if k.startswith(("FAKE_", "LLAMA_MODELS_DIR", "CARAVAN_CELL_SCRATCH", "CUDA"))):
    print(f"env {name}={os.environ[name]}", flush=True)
if mode == "die":
    print("error: Model loading failed: no such thing", flush=True)
    sys.exit(3)
if mode == "corrupt":
    print("error: tensor data is not within the file bounds, model is corrupted or incomplete", flush=True)
    sys.exit(1)

class Handler(BaseHTTPRequestHandler):
    def reply(self, status, payload, kind="application/json"):
        body = payload if isinstance(payload, bytes) else json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        if self.path == "/health":
            return self.reply(200, {"status": "ok"})
        if self.path == "/metrics":
            if mode == "no-metrics":
                return self.reply(501, {"error": "metrics not enabled"})
            return self.reply(200, b"# HELP x\nllamacpp:requests_processing 1\nllamacpp:prompt_tokens_seconds 12.5\nllamacpp:predicted_tokens_seconds 33.25\nllamacpp:kv_cache_usage_ratio 0.25\n", "text/plain")
        if self.path == "/props":
            return self.reply(200, {"default_generation_settings": {"n_ctx": 4096}, "total_slots": 2})
        if self.path == "/v1/models":
            return self.reply(200, {"data": [{"id": "own-name", "aliases": ["own-alias"]}]})
        self.reply(404, {"error": "no such path"})
    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length)
        try:
            body = json.loads(raw or b"{}")
        except ValueError:
            body = {}
        seen = {"path": self.path, "fields": sorted(key.lower() for key in self.headers.keys()), "model": body.get("model"), "length": length,
                "authorization": self.headers.get("Authorization"), "custom": self.headers.get("X-Custom")}
        if body.get("stream"):
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("X-Cell", "said")
            self.end_headers()
            for at in range(3):
                self.wfile.write(f"data: {{\"at\": {at}}}\n\n".encode())
                self.wfile.flush()
            self.wfile.write(b"data: [DONE]\n\n")
            return
        self.reply(200, seen)
    def log_message(self, *args):
        pass

ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
'''
    SMI = r'''#!/usr/bin/env python3
"""One GPU for conformance. Only the transfer test asks for a second."""
import sys

FIELDS = {"index": "0", "name": "Stand Card 24GB", "uuid": "GPU-stand", "memory.total": "24576", "memory.used": "1024", "memory.free": "23552",
          "utilization.gpu": "0", "temperature.gpu": "41", "power.draw": "31.50", "driver_version": "570.100",
          "pcie.link.gen.max": "4", "pcie.link.width.current": "16"}
argv = sys.argv[1:]
gpu = [word.split("=", 1)[1] for word in argv if word.startswith("--query-gpu=")]
apps = [word for word in argv if word.startswith("--query-compute-apps=")]
cards = [FIELDS]
if TWO_CARDS:
    cards.append(dict(FIELDS, index="1", uuid="GPU-second"))
if gpu:
    for card in cards:
        print(", ".join(card[name] for name in gpu[0].split(",")))
elif TWO_CARDS and apps and apps[0].startswith("--query-compute-apps=gpu_uuid,"):
    from pathlib import Path
    try:
        pid, index = (Path(__file__).parent.parent / "device").read_text().split()
        print(f"{cards[int(index)]['uuid']}, {pid}, llama-server, 1024")
    except FileNotFoundError:
        pass
elif not apps:
    print("| NVIDIA-SMI 570.100   Driver Version: 570.100   CUDA Version: 13.3 |")
'''

    #: What this machine's kernel says of its memory, at the file `CARAVAN_SCOUT_MEMINFO` points the scout to
    #: (`rust/crates/scout/src/paths.rs`). Round GiB and a resident part of its own, because a refusal says the figures out loud:
    #: a start is weighed against what is left of these, so they are the scenario's promise and not the runner's machine (#212).
    MEMINFO = "MemTotal:        67108864 kB\nMemAvailable:    58720256 kB\nSwapTotal:             0 kB\n"
    #: The thermometers of this machine, at the folder `CARAVAN_SCOUT_HWMON` points the scout to (`rust/crates/scout/src/paths.rs`), as
    #: `/sys/class/hwmon` lays them: the processor's Tctl and a die, a disk's Composite and the two fields offset from it, a board chip
    #: with a fan and no thermometer. A chip: its folder, its `name`, the device its link names, its files.
    HWMON = (
        ("hwmon0", "asus", "asus-nb-wmi", {"fan1_input": "0"}),
        ("hwmon1", "nvme", "nvme0", {"temp1_label": "Composite", "temp1_input": "38850", "temp2_label": "Sensor 1", "temp2_input": "38850",
                                     "temp3_label": "Sensor 2", "temp3_input": "42850"}),
        ("hwmon2", "k10temp", "0000:00:18.3", {"temp1_label": "Tctl", "temp1_input": "61125", "temp3_label": "Tccd1", "temp3_input": "59000"}),
    )

    def __init__(self, folder: Path, *, two_cards=False):
        self.folder = folder
        folder.mkdir(parents=True, exist_ok=True)
        self.cell = self.write("llama-server", self.CELL)
        self.write("nvidia-smi", self.SMI.replace("TWO_CARDS", str(two_cards)))
        self.meminfo = folder / "meminfo"
        self.meminfo.write_text(self.MEMINFO, encoding="utf-8")
        self.hwmon = folder / "hwmon"
        for chip, name, device, files in self.HWMON:
            place = self.hwmon / chip
            place.mkdir(parents=True, exist_ok=True)
            (place / "name").write_text(f"{name}\n", encoding="utf-8")
            (place / "device").symlink_to(f"../../{device}")
            for file, text in files.items():
                (place / file).write_text(f"{text}\n", encoding="utf-8")

    def write(self, name: str, text: str) -> Path:
        path = self.folder / name
        path.write_text(text, encoding="utf-8")
        path.chmod(0o755)
        return path

    def answers_help(self) -> None:
        """The stand-in's one behaviour that is not a server's: asked its help, it says its flags and goes, as a real llama.cpp does.
        Checked here because both runs that use these stand-ins ask it — the scout reads the flags of the engines every minute, and a
        read that never ends is a process each run leaves behind (issue #247)."""
        said = subprocess.run([str(self.cell), "--help"], capture_output=True, text=True, timeout=20)
        assert said.returncode == 0 and "--port" in said.stdout, \
            f"the stand-in does not answer `--help` and go: {said.returncode} {said.stdout[:120]!r}"


class FakeController:
    """The controller, as a scout sees it: takes the heartbeats, serves the model files and the cell servers, and says the cells it keeps."""

    FILES = {"dl/model.gguf": b"M" * 4096, "dl/part-00001-of-00002.gguf": b"A" * 100, "dl/part-00002-of-00002.gguf": b"B" * 200, "dl/mmproj.gguf": b"P" * 50,
             "folder/config.json": b"{}", "folder/sub/weights.bin": b"W" * 300}
    FOLDER = {"files": [{"path": "config.json", "size": 2}, {"path": "sub/weights.bin", "size": 300}], "links": [{"path": "link.bin", "target": "sub/weights.bin"}], "size": 302}

    def __init__(self, port: int):
        self.port = port
        self.beats: list[dict] = []
        self.tokens: list[str] = []
        self.downloads: list[str] = []
        self.cells: list | None = None
        self.refuse_token = ""
        controller = self

        class Handler(BaseHTTPRequestHandler):
            def reply(self, status, payload, fields=None):
                body = payload if isinstance(payload, bytes) else json.dumps(payload).encode()
                self.send_response(status)
                for key, value in (fields or {}).items():
                    self.send_header(key, value)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                parsed = urllib.parse.urlsplit(self.path)
                asked = urllib.parse.parse_qs(parsed.query)
                if parsed.path == "/api/models/download":
                    name = asked.get("path", [""])[0]
                    if "copyBytes" in asked or self.headers.get("Range") == "bytes=0-0":
                        # The library and the scout have separate folders. No probe of the scout's is in this library.
                        if name not in controller.FILES:
                            return self.reply(404, {"error": "no such file", "unpaired": "goes-first"})
                        data = controller.FILES[name]
                        # All the stand's files fit in one piece.
                        fields = {"Content-Range": f"bytes 0-0/{len(data)}", "X-Caravan-Source": name,
                                  "X-Caravan-At-Rest": "yes", "X-Caravan-Pieces": hashlib.sha256(data).hexdigest()}
                        return self.reply(206, data[:1], fields)
                    if not self.headers.get("Range"):
                        controller.downloads.append(name)
                    return self.reply(200, controller.FILES[name]) if name in controller.FILES else self.reply(404, {"error": "no such file"})
                if parsed.path == "/api/models/folder":
                    return self.reply(200, controller.FOLDER)
                if parsed.path == "/api/cell-assets":
                    return self.reply(200, {"runners": {"stand": ["run_stand.sh"]}, "assets": {"run_stand.sh": {"sha256": "", "executable": True}}})
                if parsed.path == "/api/cell-assets/file":
                    return self.reply(200, b"#!/bin/sh\nexit 0\n")
                self.reply(404, {"error": "not found"})

            def do_POST(self):
                length = int(self.headers.get("Content-Length") or 0)
                raw = self.rfile.read(length)
                token = self.headers.get("X-Caravan-Token") or ""
                controller.tokens.append(token)
                if controller.refuse_token and token == controller.refuse_token:
                    return self.reply(401, {"error": "bad token"})
                controller.beats.append(json.loads(raw or b"{}"))
                answer = {"ok": True}
                if controller.cells is not None:
                    answer["cells"] = controller.cells
                self.reply(200, answer)

            def log_message(self, *args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self) -> None:
        self.server.shutdown()
        self.server.server_close()


class FakeOllama:
    """An Ollama next to the cells, on its usual port, when that port is free here."""

    def __init__(self):
        self.unloaded: list[str] = []
        self.deleted: list[str] = []
        engine = self

        class Handler(BaseHTTPRequestHandler):
            def reply(self, payload, status=200):
                body = json.dumps(payload).encode()
                self.send_response(status)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self):
                if self.path == "/api/version":
                    return self.reply({"version": "0.9.0"})
                if self.path == "/api/ps":
                    return self.reply({"models": [{"name": "loaded:1", "size": 2000, "size_vram": 1000, "context_length": 4096, "expires_at": "2099-01-01T00:00:00Z"}]})
                if self.path == "/api/tags":
                    return self.reply({"models": [
                        {"name": "loaded:1", "size": 1500, "details": {"format": "gguf", "family": "fam", "parameter_size": "7B", "quantization_level": "Q4"}},
                        {"name": "idle:1", "size": 900, "details": {}},
                        {"name": "cloud:1", "size": 1, "remote_host": "https://elsewhere"},
                    ]})
                self.reply({"error": "no"}, 404)

            def do_POST(self):
                length = int(self.headers.get("Content-Length") or 0)
                body = json.loads(self.rfile.read(length) or b"{}")
                engine.unloaded.append(body.get("model"))
                self.reply({"done": True})

            def do_DELETE(self):
                length = int(self.headers.get("Content-Length") or 0)
                body = json.loads(self.rfile.read(length) or b"{}")
                engine.deleted.append(body.get("model"))
                if body.get("model") == "idle:1":
                    return self.reply({"error": {"message": "cannot delete it"}}, 500)
                self.reply({})

            def log_message(self, *args):
                pass

        self.server = ThreadingHTTPServer(("127.0.0.1", 11434), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self) -> None:
        self.server.shutdown()
        self.server.server_close()


class Answer:
    """What a scout said."""

    def __init__(self, status: int, fields: dict, raw: bytes):
        self.status, self.fields, self.raw = status, fields, raw

    @property
    def json(self):
        try:
            return json.loads(self.raw)
        except ValueError:
            return None


class Asker:
    """A raw HTTP client: what goes out is what is written here, and the answer is read to its end."""

    def __init__(self, port: int):
        self.port = port

    def ask(self, method: str, path: str, body=None, fields: dict | None = None, raw: bytes | None = None, timeout: float = 30) -> Answer:
        data = raw if raw is not None else (b"" if body is None else json.dumps(body).encode())
        head = [f"{method} {path} HTTP/1.1", f"Host: 127.0.0.1:{self.port}", "Connection: close"]
        if body is not None or (raw is not None and not any(key.lower() == "content-length" for key in (fields or {}))):
            head.append(f"Content-Length: {len(data)}")
        head += [f"{key}: {value}" for key, value in (fields or {}).items()]
        with socket.create_connection(("127.0.0.1", self.port), timeout=timeout) as sock:
            sock.sendall(("\r\n".join(head) + "\r\n\r\n").encode() + data)
            sock.shutdown(socket.SHUT_WR)
            got = b""
            try:
                while True:
                    part = sock.recv(65536)
                    if not part:
                        break
                    got += part
            except TimeoutError as error:
                raise TimeoutError(f"{method} {path}: no complete answer from the scout in {timeout} s") from error
            except ConnectionResetError:
                pass
        top, _, rest = got.partition(b"\r\n\r\n")
        lines = top.decode("latin-1").split("\r\n")
        status = int(lines[0].split()[1]) if lines and len(lines[0].split()) > 1 else 0
        said = {}
        for line in lines[1:]:
            key, _, value = line.partition(":")
            said[key.strip().lower()] = value.strip()
        return Answer(status, said, rest)


class Side:
    """One scout, in a home of its own. The home's path is the same on both sides: what a path says needs no translating."""

    def __init__(self, name: str, root: Path, ports: dict, stand_ins: StandIns, argv: list[str]):
        self.name, self.root, self.ports, self.argv = name, root, ports, argv
        self.stand_ins = stand_ins
        self.home = root / "home"
        self.config_path = root / "config.json"
        self.state_path = root / "state.json"
        self.log = root / f"{name}.log"
        self.process: subprocess.Popen | None = None
        self.asker = Asker(ports["scout"])

    def write_config(self, token: str = "") -> None:
        config = {"hostId": "stand-host", "displayName": "stand", "listenHost": "127.0.0.1", "listenPort": self.ports["scout"],
                  "controllerUrl": f"http://127.0.0.1:{self.ports['controller']}", "heartbeatIntervalSeconds": 3600,
                  "llamaServerBin": str(self.stand_ins.cell), "modelsBasePath": str(self.home / "cache"), "llamaNodeDefaultPort": self.ports["cell"]}
        if token:
            config["controllerToken"] = token
        self.config_path.write_text(json.dumps(config, indent=2), encoding="utf-8")

    def environment(self) -> dict:
        env = dict(os.environ)
        env.update({"HOME": str(self.home), "PATH": f"{self.stand_ins.folder}{os.pathsep}{env.get('PATH', '')}", "LAMA_CARAVAN_SERVER_CELLS_DIR": str(self.root / "server-cells"),
                    "CARAVAN_SCOUT_ROOT": str(SCOUT_ROOT), "TZ": "UTC", "LLAMA_BUILDS_DIR": str(self.root / "builds"),
                    # The machine of the run: the RAM the board shows and the bound a start is refused by are read from this one file.
                    "CARAVAN_SCOUT_MEMINFO": str(self.stand_ins.meminfo),
                    # And its thermometers: the temperatures a report carries are the stand's, not the runner's.
                    "CARAVAN_SCOUT_HWMON": str(self.stand_ins.hwmon)})
        return env

    def start(self) -> None:
        with open(self.log, "ab") as log:
            self.process = subprocess.Popen([*self.argv, "--config", str(self.config_path), "--state", str(self.state_path)], cwd=str(self.root), env=self.environment(), stdout=log, stderr=log, start_new_session=True)
        for _ in range(200):
            try:
                if self.asker.ask("GET", "/api/health", timeout=1).status == 200:
                    return
            except OSError:
                pass
            if self.process.poll() is not None:
                raise RuntimeError(f"{self.name} did not start: {self.log.read_text(errors='replace')[-2000:]}")
            time.sleep(0.05)
        raise RuntimeError(f"{self.name} did not answer: {self.log.read_text(errors='replace')[-2000:]}")

    def kill(self) -> None:
        """The scout alone: its cells live on, as they do when systemd kills a scout."""
        if self.process is not None:
            self.process.kill()
            self.process.wait(timeout=10)
            self.process = None

    def stop_all(self) -> None:
        try:
            self.asker.ask("POST", "/api/llama-node/stop", {}, timeout=30)
        except OSError:
            pass
        self.kill()


class Record:
    """What one run said, step by step."""

    def __init__(self):
        self.steps: list[tuple[str, object]] = []

    def add(self, name: str, said) -> None:
        self.steps.append((name, said))


class Shape:
    """An answer brought to what can be compared."""

    @classmethod
    def clean(cls, value, key: str = "", *, file_fact=False):
        if (key in VOLATILE or (file_fact and key == "lastRun")) and value is not None:
            return f"<{type(value).__name__}>" if not isinstance(value, (list, dict)) else "<some>"
        if isinstance(value, dict):
            return {name: cls.clean(inner, name, file_fact=key == "fileFacts") for name, inner in value.items() if name not in UNPROMISED}
        if isinstance(value, list):
            return [cls.clean(inner, key) for inner in value]
        if isinstance(value, float) and value == int(value):
            return int(value)
        return value

    @classmethod
    def engine_data(cls, facts):
        """Only the disk readings vary. Keep exact file counts, byte totals and mount identity."""
        if isinstance(facts, dict):
            for row in facts.get("dirs", []):
                disk = row.get("disk") if isinstance(row, dict) else None
                if isinstance(disk, dict):
                    row["disk"] = {k: cls.clean(v, k) if k in ("freeBytes", "totalBytes") else v for k, v in disk.items()}
        return facts

    @classmethod
    def of(cls, value):
        """The shape of a machine's own table: its keys and kinds, not its figures."""
        if isinstance(value, dict):
            return {name: cls.of(inner) for name, inner in value.items() if name not in UNPROMISED}
        if isinstance(value, list):
            return ["<list>"] if value else []
        if value is None:
            return None
        return type(value).__name__


class Scenario:
    """What a controller asks of a scout, in order. Each step's answer goes into the record; a step that needs a state first waits for it."""

    def __init__(self, side: Side, controller: FakeController, ports: dict, record: Record, engine: FakeOllama | None):
        self.side, self.controller, self.ports, self.record, self.engine = side, controller, ports, record, engine
        self.cell = ports["cell"]
        #: The cell is known by its name (Papyrus `caravan-scout-port-lease`, step 2): its port is leased at each start, from a range of one port here, so a run of it is where the comparison expects.
        self.cell_id = self.CELL
        self.range = {"base": self.cell, "upper": self.cell}
        self.home = side.home

    #: The cell's name, and the names of the cells the controller keeps for the machine.
    CELL = "c0a1b2c3d"
    KEPT = ("c0a1b2c3e", "c0a1b2c3f", "c0a1b2c40")
    #: A second cell's name, for a start refused while the first runs (issue #212): no other scenario keeps it, so its record
    #: cannot be confused with one of theirs.
    SECOND = "c0a1b2c41"
    #: What a start's words carry where the leased port goes.
    PORT = "{{PORT}}"

    def started(self, **fields) -> dict:
        """A start of the cell, as the controller sends it: its name and the range its port is leased from, no port."""
        return {"cellId": self.cell_id, "ports": self.range, **fields}

    def ask(self, method, path, body=None, fields=None, raw=None, timeout=30) -> Answer:
        return self.side.asker.ask(method, path, body, fields, raw, timeout)

    def step(self, name, method, path, body=None, fields=None, raw=None, shape=False, status_only=False) -> Answer:
        answer = self.ask(method, path, body, fields, raw)
        if status_only:
            self.record.add(name, {"status": answer.status})
        elif shape or path.split("?")[0] in SAID_BY_THE_SYSTEM:
            self.record.add(name, {"status": answer.status, "shape": Shape.of(answer.json)})
        else:
            self.record.add(name, {"status": answer.status, "json": Shape.clean(answer.json) if answer.json is not None else answer.raw.decode("utf-8", "replace"), "type": answer.fields.get("content-type"), "cache": answer.fields.get("cache-control")})
        return answer

    def wait_cell(self, test, what, seconds=20):
        deadline = time.time() + seconds
        last = None
        while time.time() < deadline:
            nodes = self.ask("GET", "/api/llama-node/status").json.get("nodes") or []
            last = next((node for node in nodes if node.get("id") == self.cell_id), None)
            if test(last):
                return last
            time.sleep(0.1)
        raise RuntimeError(f"{self.side.name}: {self.cell_id} never {what}: {last}")

    def running(self, seconds=20):
        def ran(node):
            return bool(node) and node.get("running") and node.get("listening") is not False and node.get("port") == self.cell and self.answers(self.cell)
        self.wait_cell(ran, "ran", seconds)
        # What the server said while it was coming up is kept for two seconds: both scouts read it fresh from here on.
        time.sleep(2.1)
        # A run says it still loads until its health first answers (#751): from here on it does not, so its silence is compared too.
        return self.wait_cell(lambda node: bool(node) and not node.get("loading"), "got ready")

    def beaten(self, seconds=30):
        """Waits for the mark of the scout's first heartbeat. The scout answers its health at once and marks the beat once its whole
        report has gone out, seconds later: a step that read the mark before that read `pending` (issue #654)."""
        deadline = time.time() + seconds
        while time.time() < deadline:
            mark = self.ask("GET", "/api/pairing").json["heartbeat"]
            if mark["state"] != "pending":
                return
            time.sleep(0.1)
        raise RuntimeError(f"{self.side.name}: no mark of the first heartbeat in {seconds} s: {mark}")

    def answers(self, port) -> bool:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                return True
        except OSError:
            return False

    def surface(self):
        for path in ("/", "/index.html", "/?x=1", "/api/health", "/api/pairing", "/openapi.json", "/nope", "/api/health?x=1", "/v1/models", "/v1/models/none", "/v1/nope"):
            self.step(f"GET {path}", "GET", path)
        self.step("no model", "POST", "/v1/chat/completions", {"messages": []})
        self.step("a model of no cell", "POST", "/v1/chat/completions", {"model": "none"})
        self.step("a body that is no JSON", "POST", "/v1/chat/completions", raw=b"nonsense", fields={"Content-Type": "application/json"})
        self.step("a chunked body", "POST", "/v1/chat/completions", raw=b"10\r\n{\"model\": \"x\"  }\r\n0\r\n\r\n", fields={"Transfer-Encoding": "chunked"})
        self.step("a broken chunk", "POST", "/v1/chat/completions", raw=b"zz\r\n", fields={"Transfer-Encoding": "chunked"})
        self.step("too long", "POST", "/v1/chat/completions", raw=b"", fields={"Content-Length": str(300 << 20)})
        self.step("a negative length", "POST", "/v1/chat/completions", raw=b"", fields={"Content-Length": "-1"})
        self.step("a length of no number", "POST", "/v1/chat/completions", raw=b"", fields={"Content-Length": "x"})
        self.step("POST nowhere", "POST", "/nope", {})
        self.step("a list for a body", "POST", "/api/llama-node/stop", [1])
        self.step("broken JSON", "POST", "/api/llama-node/stop", raw=b"{bad", status_only=True)

    def tables(self):
        for path in ("/api/llama-node/status", "/api/monitor/nvidia-smi", "/api/monitor/btop", "/api/host/processes", "/api/host/driver/install-status", "/api/host/listeners",
                     "/api/llama-node/configs", "/api/llama-node/update-status", "/api/llama-node/builds", "/api/llama-node/list-cache", "/api/llama-node/cache", "/api/vllm",
                     "/api/vllm/update-status", "/api/telemetry?since=0", "/api/llama-node/log", "/api/llama-node/log?cell=x", "/api/llama-node/log?cell=c1", "/api/telemetry?since=9999999999"):
            self.step(f"GET {path}", "GET", path)
        self.step("the driver", "GET", "/api/host/driver")
        self.beaten()
        self.step("state", "GET", "/api/state")

    def refusals(self):
        start = "/api/llama-node/start"
        command = self.started(cellKind="command", shellLine=f"exec python3 {self.side.stand_ins.cell} --port {self.PORT}")
        self.step("no model", "POST", start, {})
        self.step("an unknown runner", "POST", start, {"config": {"RUNNER": "nope", "MODEL_FILE": "x"}})
        self.step("a bad env", "POST", start, {"modelPath": "x", "env": {"1bad": "x"}})
        self.step("an env of no text", "POST", start, {"modelPath": "x", "env": {"A": 1}})
        self.step("the scout's own mark", "POST", start, {"modelPath": "x", "env": {"CARAVAN_SCOUT_CELL": "1"}})
        self.step("no command", "POST", start, {"cellKind": "command"})
        self.step("no start line", "POST", start, {"cellKind": "command", "command": "x"})
        self.step("model files of no list", "POST", start, {**command, "command": "x", "modelFiles": "x"})
        self.step("a card too small", "POST", start, {**command, "command": "x", "vram": {"device": 0, "reserveMiB": 900000, "who": "vLLM", "why": "util", "lower": "utilization"}})
        self.step("a card short of room", "POST", start, {**command, "command": "x", "vram": {"device": 0, "reserveMiB": 24000}})
        self.step("a card that is not here is no refusal", "POST", start, {**command, "command": "x", "vram": {"device": 7, "reserveMiB": 24000}})
        self.running()
        self.step("it stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.step("configs delete, a bad name", "POST", "/api/llama-node/configs/delete", {"filename": "other.json"})
        self.step("configs delete, none", "POST", "/api/llama-node/configs/delete", {"filename": "llama-node.bak.x.json"})
        self.step("restore of no build", "POST", "/api/llama-node/restore", {})
        self.step("vllm, no venv", "POST", "/api/vllm/update", {})
        self.step("stop, no cell's name", "POST", "/api/llama-node/stop", {"cellId": "x y"}, status_only=True)
        self.step("a heartbeat now", "POST", "/api/heartbeat", {})
        self.step("dismiss nothing", "POST", "/api/llama-node/suspect-dismiss", {})

    def llama_cell(self):
        model = self.home / "library" / "held.gguf"
        model.parent.mkdir(parents=True, exist_ok=True)
        model.write_bytes(b"G" * 2048)
        payload = self.started(modelPath=str(model), args=["--port", self.PORT, "-m", "{{MODEL_PATH}}", "--mmproj", "{{MMPROJ_PATH}}"],
                               config={"MODEL_NAME": "my model", "N_GPU_LAYERS": "auto", "CTX_SIZE": 2048, "SPEC_TYPE": "mtp"}, env={"FAKE_ONE": "a b", "FAKE_PORT": self.PORT}, cacheModels=False)
        self.step("a llama cell starts", "POST", "/api/llama-node/start", payload)
        node = self.running()
        self.record.add("its view", Shape.clean(node))
        self.step("a second start is refused", "POST", "/api/llama-node/start", payload)
        self.step("listed by its name", "GET", "/v1/models")
        self.step("one model", "GET", "/v1/models/my%20model")
        self.step("metrics reach the view", "GET", "/api/llama-node/status")
        self.step("by its name", "POST", "/v1/chat/completions?x=1", {"model": "my model"}, fields={"Authorization": "Bearer secret", "X-Custom": "kept", "Connection": "X-Custom"})
        self.step("its answer's fields", "POST", "/v1/chat/completions", {"model": "my model"}, fields={"Authorization": "Bearer secret", "X-Custom": "kept"})
        answer = self.ask("POST", "/v1/chat/completions", {"model": "my model", "stream": True})
        self.record.add("a stream", {"status": answer.status, "body": answer.raw.decode(), "type": answer.fields.get("content-type"), "cell": answer.fields.get("x-cell")})
        form = b"--XX\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nmy model\r\n--XX--\r\n"
        self.step("a form", "POST", "/v1/audio/transcriptions", raw=form, fields={"Content-Type": "multipart/form-data; boundary=XX"})
        self.step("its log", "GET", f"/api/llama-node/log?cell={self.cell_id}")
        self.step("a run of no log", "GET", f"/api/llama-node/log?cell={self.cell_id}&run=nope")
        for name in ("start.sh", "cell.json"):
            path = self.side.root / "server-cells" / self.cell_id / name
            text = path.read_text(encoding="utf-8") if path.exists() else "(none)"
            self.record.add(f"the cell's {name}", Shape.clean(json.loads(text)) if name.endswith(".json") else text)
        self.step("it stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.step("stopped", "GET", "/api/llama-node/status")
        self.step("a stop of nothing", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.record.add("its model stays", model.exists())

    def cache(self):
        payload = self.started(modelPath="dl/model.gguf", args=["--port", self.PORT, "-m", "{{MODEL_PATH}}"], config={}, cacheModels=True)
        self.step("a model fetched", "POST", "/api/llama-node/start", payload)
        self.running()
        self.step("the cache", "GET", "/api/llama-node/cache")
        self.step("list-cache", "GET", "/api/llama-node/list-cache")
        self.step("a bad keep", "POST", "/api/llama-node/cache/keep", {"keep": 6})
        self.step("a keep of text", "POST", "/api/llama-node/cache/keep", {"keep": "2"})
        self.step("keep two", "POST", "/api/llama-node/cache/keep", {"keep": 2})
        self.step("a bad budget", "POST", "/api/llama-node/cache/budget", {"budgetBytes": 5})
        self.step("a budget", "POST", "/api/llama-node/cache/budget", {"budgetBytes": GIB})
        self.step("no budget", "POST", "/api/llama-node/cache/budget", {"budgetBytes": None})
        self.step("purge keeps what runs", "POST", "/api/llama-node/purge-cache", {})
        self.step("it stops, its model stays", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.record.add("kept on the disk", (self.home / "cache" / "dl" / "model.gguf").exists())
        foreign = self.home / "cache" / "theirs" / "other.gguf"
        foreign.parent.mkdir(parents=True, exist_ok=True)
        foreign.write_bytes(b"F" * 512)
        self.step("the foreign file shows", "GET", "/api/llama-node/cache")
        self.step("delete foreign, the wrong size", "POST", "/api/llama-node/cache/delete-foreign", {"expectBytes": 1})
        self.step("delete foreign, no size", "POST", "/api/llama-node/cache/delete-foreign", {})
        self.step("delete foreign", "POST", "/api/llama-node/cache/delete-foreign", {"expectBytes": 512})
        self.record.add("the foreign file went", foreign.exists())
        # A projector named is loaded by its placeholder, as the controller's builder writes it: a scout fetches only what the command reads (2026-11-07).
        split = self.started(modelPath="dl/part-00001-of-00002.gguf", args=["--port", self.PORT, "-m", "{{MODEL_PATH}}", "--mmproj", "{{MMPROJ_PATH}}"],
                             config={"MMPROJ_FILE": "dl/mmproj.gguf"}, cacheModels=False)
        self.step("a split model", "POST", "/api/llama-node/start", split)
        node = self.running()
        self.record.add("its files", sorted(path.name for path in (self.home / "cache" / "dl").iterdir()))
        self.record.add("what the view says of them", {key: node.get(key) for key in ("modelBytes", "modelPath", "mmprojPath")})
        self.step("purge at a stop", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        # A stop now returns while the scout is still asking about the copies it can release.
        deadline = time.monotonic() + 15
        folder = self.home / "cache" / "dl"
        while any(path.name != "model.gguf" for path in folder.glob("*")) and time.monotonic() < deadline:
            time.sleep(0.05)
        self.record.add("what is left", sorted(path.name for path in folder.glob("*")))
        self.step("a file the controller lacks", "POST", "/api/llama-node/start", {**payload, "modelPath": "dl/none.gguf"})
        node = self.wait_cell(lambda node: bool(node) and node.get("phase") == "error", "failed")
        self.record.add("its error", node.get("lastError", "").split(":")[0])
        self.step("the failed one goes", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.step("a new folder, not absolute", "POST", "/api/llama-node/cache/dir", {"path": "rel/path"})
        self.step("a new folder, none", "POST", "/api/llama-node/cache/dir", {})
        self.step("a new folder, the same", "POST", "/api/llama-node/cache/dir", {"path": str(self.home / "cache")})
        self.step("a new folder, inside", "POST", "/api/llama-node/cache/dir", {"path": str(self.home / "cache" / "inner")})
        self.step("a new folder", "POST", "/api/llama-node/cache/dir", {"path": str(self.home / "moved")})
        self.step("the cache there", "GET", "/api/llama-node/cache")

    def command_cell(self):
        script = self.side.stand_ins.cell
        hint = {"folder": {"dir": True}}
        payload = self.started(cellKind="command", command=f"python3 {script} --port $PORT", shellLine=f"exec python3 {script} --port {self.PORT}", healthPath="/health",
                               modelFiles=["folder"], inPlace=hint, env={"FAKE_ONE": "b"}, cacheModels=True, config={"MODEL_NAME": "voice", "RUNNER": "strata"})
        self.step("a command cell starts", "POST", "/api/llama-node/start", payload)
        node = self.running()
        self.record.add("its view", Shape.clean(node))
        self.record.add("its folder", sorted(str(path.relative_to(self.home / "moved")) for path in (self.home / "moved" / "folder").rglob("*")))
        self.record.add("its link", os.readlink(self.home / "moved" / "folder" / "link.bin"))
        self.step("its log says its environment", "GET", f"/api/llama-node/log?cell={self.cell_id}&lines=20")
        self.step("two kinds of one name, first", "GET", "/v1/models")
        self.step("autostart without a request", "POST", "/api/llama-node/autostart", {"cellId": self.cell_id, "enabled": True})
        self.step("autostart of no cell's name", "POST", "/api/llama-node/autostart", {"cellId": "C-1", "enabled": False})
        self.step("autostart on", "POST", "/api/llama-node/autostart", {"cellId": self.cell_id, "enabled": True, "payload": payload})
        self.step("kept in the state", "GET", "/api/state", shape=True)
        self.record.add("the kept request", Shape.clean(json.loads(self.side.state_path.read_text()).get("autostart")))
        self.step("autostart off", "POST", "/api/llama-node/autostart", {"cellId": self.cell_id, "enabled": False})
        self.step("it stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})

    def quiet_check(self):
        """The same command path, but the scout keeps only its explanation in the log of this run."""
        script = self.side.stand_ins.cell
        payload = self.started(cellKind="command", command=f"python3 {script} --port $PORT",
                               shellLine=f"exec python3 {script} --port {self.PORT}", modelFiles=[],
                               config={"MODEL_NAME": "quiet"}, quietCheck=True)
        self.step("a quiet model check starts", "POST", "/api/llama-node/start", payload)
        self.running()
        self.step("only the scout speaks in the check log", "GET", f"/api/llama-node/log?cell={self.cell_id}&lines=20")
        self.step("the quiet run stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})

    def strata_shelf(self):
        """The SSD cache, a shelf of its own (2026-11-03): a start marked `workFolder` is refused while none is chosen, then copies its model there with the cache off,
        keeps it after the stop, and the folder's limit and its move say what they did."""
        script = self.side.stand_ins.cell
        payload = self.started(cellKind="command", command=f"python3 {script} --port $PORT", shellLine=f"exec python3 {script} --port {self.PORT}", healthPath="/health",
                               modelFiles=["dl/model.gguf"], cacheModels=False, workFolder=True, config={"MODEL_NAME": "strata", "RUNNER": "strata"})
        self.step("a Strata cell with no folder", "POST", "/api/llama-node/start", payload)
        self.step("the SSD cache", "POST", "/api/llama-node/cache/work", {"path": str(self.home / "ssd" / "strata")})
        self.step("a limit too small", "POST", "/api/llama-node/cache/work/budget", {"budgetBytes": 5})
        self.step("a limit", "POST", "/api/llama-node/cache/work/budget", {"budgetBytes": 2 * GIB})
        self.step("the cache goes off", "POST", "/api/llama-node/cache/off", {"off": True, "library": str(self.home / "library")})
        self.step("a Strata cell starts", "POST", "/api/llama-node/start", payload)
        self.running()
        self.record.add("its copy and its files", sorted(str(path.relative_to(self.home / "ssd" / "strata")) for path in (self.home / "ssd" / "strata").rglob("*") if path.is_file()))
        self.step("it stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.record.add("the copy stays", (self.home / "ssd" / "strata" / "dl" / "model.gguf").exists())
        self.step("the shelf as the board reads it", "GET", "/api/llama-node/cache", shape=True)
        self.step("the limit taken off", "POST", "/api/llama-node/cache/work/budget", {"budgetBytes": None})
        self.step("the folder removed", "POST", "/api/llama-node/cache/work", {"path": ""})
        self.record.add("nothing of the scout's is left there", sorted(str(path.relative_to(self.home / "ssd")) for path in (self.home / "ssd").rglob("*")))
        self.step("the cache back on", "POST", "/api/llama-node/cache/off", {"off": False})

    def engine_data(self):
        """The engine's own data folders (issue #258): the operator names them, the scout weighs them and never touches them — Strata's `Strata-data` with its draft
        layer and packs, which no start of the caravan names. A folder that is gone is named as gone, not weighed as zero; a folder the caravan already counts is refused."""
        data = self.home / "Strata-data"
        (data / "mtp").mkdir(parents=True, exist_ok=True)
        (data / "mtp" / "mtp-q2_0.gguf").write_bytes(b"M" * 848)
        (data / "packs").mkdir(parents=True, exist_ok=True)
        (data / "packs" / "dense.bin").write_bytes(b"P" * 1500)
        self.step("not a list", "POST", "/api/llama-node/engine-data", {"dirs": "one path"})
        self.step("a relative path", "POST", "/api/llama-node/engine-data", {"dirs": ["relative/folder"]})
        self.step("inside the cache", "POST", "/api/llama-node/engine-data", {"dirs": [str(self.home / "moved" / "inner")]})
        self.step("holding the cache", "POST", "/api/llama-node/engine-data", {"dirs": [str(self.home)]})
        self.step("the folders named", "POST", "/api/llama-node/engine-data", {"dirs": [str(data / "mtp"), str(data / "packs"), str(data / "gone")]})
        facts = self.ask("GET", "/api/llama-node/cache").json.get("engineData")
        self.record.add("what the engine's folders weigh", Shape.engine_data(facts))
        self.record.add("the engine's files as they were", sorted(str(path.relative_to(data)) for path in data.rglob("*") if path.is_file()))
        self.step("the folders forgotten", "POST", "/api/llama-node/engine-data", {"dirs": []})
        self.record.add("nothing named", self.ask("GET", "/api/llama-node/cache").json.get("engineData"))

    def group_shelf(self):
        """Joining fetches a llama.cpp model once. Two starts read the shelf with the model cache off, and releasing keeps the file."""
        work = "/api/llama-node/cache/work"
        raw = "dl/model.gguf"
        folder = self.home / "group-shelf"
        file = folder / raw
        payload = self.started(modelPath=raw, args=["--port", self.PORT, "-m", "{{MODEL_PATH}}"], config={},
                               cacheModels=False, workFolder=True, inPlace={raw: {"size": len(self.controller.FILES[raw])}})
        self.step("group shelf not chosen", "POST", f"{work}/hold", payload)
        self.step("choose the group shelf", "POST", work, {"path": str(folder)})
        self.step("model cache off for the group shelf", "POST", "/api/llama-node/cache/off", {"off": True, "library": str(self.home / "library")})
        before = self.controller.downloads.count(raw)
        self.step("add the group model to the shelf", "POST", f"{work}/hold", payload)
        deadline = time.monotonic() + 15
        while not file.is_file() and time.monotonic() < deadline:
            time.sleep(0.1)
        if not file.is_file() or file.read_bytes() != self.controller.FILES[raw]:
            raise RuntimeError("the group model did not reach the shelf before its first start")
        original = file.stat()
        for turn in (1, 2):
            self.step(f"group model starts #{turn}", "POST", "/api/llama-node/start", payload)
            node = self.running()
            if node.get("modelPath") != str(file):
                raise RuntimeError(f"the group model did not start from the shelf: {node.get('modelPath')}")
            self.step(f"group model stops #{turn}", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
            after = file.stat()
            if (after.st_ino, after.st_mtime_ns) != (original.st_ino, original.st_mtime_ns):
                raise RuntimeError("starting or stopping the group model rewrote its copy")
        if self.controller.downloads.count(raw) != before + 1:
            raise RuntimeError("the group model was copied more than once")
        self.step("group model releases the shelf", "POST", f"{work}/let-go", {"cellId": self.cell_id})
        self.record.add("group model stays after release", file.exists())
        self.step("remove the group shelf", "POST", work, {"path": ""})
        self.step("model cache back on after the group shelf", "POST", "/api/llama-node/cache/off", {"off": False})

    def memory(self):
        """The memory a start is weighed by, on the machine the comparison names (issue #212).

        #166 holds the promises the cells that run have made, #189 weighs a cell's need by its parts, #203 draws a bound from what
        the machine reported and refuses a start that will not stand under it. None of it was promised here: no start this scenario
        made carried a need, and a refusal names the machine's own figures — so while the comparison could not name the machine
        there was nothing honest to promise, and `tests/frozen/scout.jsonl` said `ramNeed` zero times in its 206 answers. The
        machine is named now, by `StandIns.MEMINFO`: 64 GiB, 8 GiB of it resident, and the 2 GiB `rules::ScopeBound` never promises.

        Against that machine: a need whose every part is weighed and does not stand under the bound, refused before the port is
        leased; the same start with one part no longer weighed, which the rule lets through — the pair is what says the parts are
        weighed and not the promise alone, since one figure of the need flips the answer; a promise the kernel has no room for,
        which is another rule and another figure; a second cell whose promise, added to the one that runs, passes what all the
        promises together may be; what a kept launch holds of the weighing for a restart, which is the need where its parts were
        all weighed and the runner's promise alone where they were not; and the RAM the machine's own scout reports, which is the
        very reading the refusals were weighed by. The experts of a MoE are not one of the parts a start names: the
        weights the wire carries already hold them (`MemoryNeed::to_json`, issue #203 step A2.1), so the weighed need below is
        weighed with them and says them nowhere else.

        What a scope was actually given is not here: in Docker a cell runs with no user systemd, so `systemd-run` is not
        installed and the scope's `memory.high` and `memory.max` are absent, not small. `VOLATILE` says why they are never
        compared even where there is a systemd: they would be the runner's figures. The promises below are the ones a machine
        without a scope still keeps, because they are made before the process is spawned.
        """
        model = self.home / "library" / "weighed.gguf"
        model.parent.mkdir(parents=True, exist_ok=True)
        model.write_bytes(b"G" * 2048)
        start = "/api/llama-node/start"

        def parts(weights, kv=None, buffers=None, draft=None):
            """A cell's need as the controller says it. `totalMiB` is left out on purpose: it is the controller's own telling of the
            sum, and the scout draws the sum from the parts (`MemoryNeed::total_mib`), so the scenario would only be repeating a
            figure it does not weigh."""
            return {"weightsMiB": weights, "kvMiB": kv, "buffersMiB": buffers, "draftMiB": draft}

        def cell(need):
            """The start as the controller sends it: the promise the runner keeps, and beside it the whole of what the assembly will hold."""
            return self.started(modelPath=str(model), args=["--port", self.PORT, "-m", "{{MODEL_PATH}}"],
                                config={"MODEL_NAME": "weighed", "N_GPU_LAYERS": "auto", "CTX_SIZE": 2048}, cacheModels=False,
                                ram={"reserveMiB": need["weightsMiB"], "need": need})

        weighed = parts(50_000, kv=8_000, buffers=1_024, draft=512)

        # What the machine says of itself, as its own scout reports it. `cpu` and `ram` are VOLATILE by name — and here they are
        # not the runner's figures but the stand's, read through the same file the refusals below weigh by, so they are compared
        # on purpose: this is the machine, and a scout that read its memory somewhere else would say a different one.
        self.step("a beat says the machine's memory", "POST", "/api/heartbeat", {})
        beat = self.controller.beats[-1] if self.controller.beats else {}
        self.record.add("the machine a start is weighed by", Shape.clean((beat.get("cpu") or {}).get("ram")))

        # A need whose parts are all weighed, and which with the room `ScopeCeiling` leaves above it does not stand under what this
        # machine has left. Refused — and refused before the port is leased, so the machine is left holding nothing.
        self.step("a need the machine cannot hold", "POST", start, cell(weighed))
        self.record.add("the refused start holds no port", self.answers(self.cell))
        heard = next((node for node in self.ask("GET", "/api/llama-node/status").json.get("nodes") or [] if node.get("id") == self.cell_id), None) or {}
        self.record.add("the cell hears it too", {key: heard.get(key) for key in ("phase", "error")})

        # A promise the kernel has no room for: not a scope's bound but `MemAvailable` less what stays for the system (#166's rule,
        # the one that sees a cell that keeps its whole model in RAM). Said while nothing runs, so no neighbour's promise is in it.
        self.step("a promise the machine cannot give", "POST", start, cell(parts(60_000)))

        # The same assembly with one part no longer weighed: `totalMiB` is no sum, so the rule falls back to the promise and to the
        # wider room a promise is given, and this machine can hold the cell.
        self.step("the same need with a part unweighed starts", "POST", start, cell({**weighed, "kvMiB": None}))
        self.running()

        # While it runs, its promise stands against the machine's whole: a second cell whose own promise passes the part of the
        # machine all promises together may be (`cells::ledger::MemoryLedger::BUDGET`) is refused, by this machine's figures.
        over = {**cell(parts(10_000)), "cellId": self.SECOND}
        self.step("a second promise over the machine's part", "POST", start, over)
        second = next((node for node in self.ask("GET", "/api/llama-node/status").json.get("nodes") or [] if node.get("id") == self.SECOND), None) or {}
        self.record.add("the second cell runs nowhere", {key: second.get(key) for key in ("running", "port")})

        # What the launch of this start kept of the weighing. The parts were not all weighed — that is why the machine let the
        # cell through — so the launch keeps the runner's promise (`ramMiB`) and no need: a restart of this cell repeats the
        # promise, as `MemoryNeed::carried` says a controller too old to send a need was repeated. The words the launch runs by
        # are not here: they are the run's, and the ceiling the scope was sized by is the machine's (see above).
        def kept_launch(id: str) -> dict:
            launch = ((json.loads(self.side.state_path.read_text(encoding="utf-8")).get("cells") or {}).get(id) or {}).get("launch") or {}
            return Shape.clean({key: launch.get(key) for key in ("ramMiB", "ramNeed")})

        self.record.add("an unweighed part is kept as a promise", kept_launch(self.cell_id))

        self.step("the cell that started stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})

        # The same machine, a need whose parts are all weighed and which stands under its bound: it starts, and the launch keeps
        # the whole need beside the promise, so a restart after a crash sizes the same scope without the controller saying it
        # again (issue #189). This is the pair to the answer above: the parts decide both the refusal and what a restart repeats.
        self.step("a weighed need the machine holds starts", "POST", start, cell(parts(1_000, kv=500, buffers=100, draft=0)))
        self.running()
        self.record.add("a weighed need is kept for a restart", kept_launch(self.cell_id))
        self.step("the weighed cell stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})

    def crash(self):
        script = self.side.stand_ins.cell
        payload = self.started(cellKind="command", command=f"python3 {script}", shellLine=f"FAKE_CELL=die exec python3 {script} --port {self.PORT}", cacheModels=True, config={})
        self.step("a cell that dies", "POST", "/api/llama-node/start", payload)
        node = self.wait_cell(lambda node: bool(node) and (node.get("crash") or {}).get("count"), "crashed")
        self.record.add("its note", Shape.clean({key: (node.get("crash") or {}).get(key) for key in ("count", "reason", "gaveUp", "neverReady")}))
        self.record.add("its card", {key: node.get(key) for key in ("phase", "running", "exitCode", "crashed", "lastError")})
        node = self.wait_cell(lambda node: bool(node) and (node.get("crash") or {}).get("count", 0) >= 2, "crashed twice", 20)
        self.record.add("restarted the same way", Shape.clean((node.get("crash") or {}).get("reason")))
        self.step("a start by hand clears the note", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})

    def survivors(self):
        payload = self.started(modelPath=str(self.home / "library" / "held.gguf"), args=["--port", self.PORT, "-m", "{{MODEL_PATH}}"], config={"MODEL_NAME": "survivor"}, cacheModels=False)
        self.step("a cell", "POST", "/api/llama-node/start", payload)
        self.running()
        self.side.kill()
        self.side.start()
        node = self.running()
        self.record.add("held again", Shape.clean({key: node.get(key) for key in ("id", "running", "adopted", "phase", "port", "modelPath", "pids")}))
        self.step("its name kept", "GET", "/v1/models")
        self.step("it stops", "POST", "/api/llama-node/stop", {"cellId": self.cell_id})
        self.wait_cell(lambda node: not node, "went")
        self.record.add("nothing runs it", self.answers(self.cell))

    def known(self):
        first, second, third = self.KEPT
        self.controller.cells = [{"id": first, "config": {"MODEL_NAME": "kept one", "RUNNER": "vllm", "SECRET": "x"}, "modelPath": "a/b.gguf"},
                                 {"id": second, "config": {"MODEL_NAME": "kept one", "RUNNER": "llama-server"}},
                                 {"id": third, "config": {"MODEL_FILE": "c/d-00001-of-00002.gguf"}},
                                 {"id": "nope!"}]
        self.step("a beat brings the cells", "POST", "/api/heartbeat", {})
        self.step("the list says them", "GET", "/v1/models")
        self.step("a request for a stopped one", "POST", "/v1/chat/completions", {"model": "kept one@vllm"})
        self.controller.cells = None

    def beats(self):
        last = self.controller.beats[-1] if self.controller.beats else {}
        self.record.add("what a beat says, its keys", sorted(last))
        for key in ("host", "platform", "gpus", "gpuError", "computeApps", "scoutVersion", "autostart", "autostartRequests", "telemetry", "llamaUpdate", "llamaSuspect", "prismRuntime", "engines"):
            self.record.add(f"a beat's {key}", Shape.clean(last.get(key)))
        self.record.add("a beat's address", last.get("agentUrl"))

    def engines(self):
        if self.engine is None:
            return
        deadline = time.time() + 25
        state = {}
        while time.time() < deadline:
            state = self.ask("GET", "/api/state").json
            if state.get("engines"):
                break
            time.sleep(0.2)
        self.record.add("the engine found", Shape.clean(state.get("engines")))
        act = "/api/engines/unload"
        self.step("an action of no engine", "POST", act, {"kind": "none", "port": 1, "model": "x"})
        self.step("a port of no number", "POST", act, {"kind": "ollama", "port": "x", "model": "x"})
        self.step("a model not listed", "POST", act, {"kind": "ollama", "port": 11434, "model": "none"})
        self.step("not loaded", "POST", act, {"kind": "ollama", "port": 11434, "model": "idle:1"})
        self.step("delete, loaded", "POST", "/api/engines/delete", {"kind": "ollama", "port": 11434, "model": "loaded:1"})
        self.step("a server of no way to start", "POST", "/api/engines/start", {"kind": "ollama", "port": 11434})
        answer = self.step("unload", "POST", act, {"kind": "ollama", "port": 11434, "model": "loaded:1"})
        self.record.add("unload's answer", answer.status)
        self.settle_engine("loaded:1")
        answer = self.step("delete that fails", "POST", "/api/engines/delete", {"kind": "ollama", "port": 11434, "model": "idle:1"})
        failed = self.settle_engine("idle:1")
        self.record.add("the failure stays on the model", Shape.clean((failed or {}).get("actionError")))
        self.record.add("what the engine heard", {"unloaded": list(self.engine.unloaded), "deleted": list(self.engine.deleted)})
        self.engine.unloaded.clear()
        self.engine.deleted.clear()

    def settle_engine(self, model):
        deadline = time.time() + 10
        row = None
        while time.time() < deadline:
            engines = self.ask("GET", "/api/state").json.get("engines") or []
            rows = [row for view in engines for row in (view.get("models") or []) if row.get("name") == model]
            row = rows[0] if rows else None
            if row is None or "action" not in row:
                return row
            time.sleep(0.1)
        return row

    def pairing(self):
        pair = "/api/controller-url"
        address = f"http://127.0.0.1:{self.ports['controller']}"
        self.step("no address", "POST", pair, {})
        self.step("no web address", "POST", pair, {"url": "ftp://x"})
        self.step("paired again", "POST", pair, {"url": address + "/"})
        self.step("the page says it", "GET", "/api/pairing")
        self.step("let go", "POST", "/api/unpair", {})
        self.step("the page says that", "GET", "/api/pairing")
        self.step("no controller for a beat", "POST", "/api/heartbeat", {})
        self.record.add("the file forgot it", json.loads(self.side.config_path.read_text()).get("controllerUrl"))
        self.step("paired with a token", "POST", pair, {"url": address, "token": "fleet-one"})
        self.record.add("the token in the file", json.loads(self.side.config_path.read_text()).get("controllerToken"))
        self.record.add("the beat carried it", self.controller.tokens[-1])
        for name, path, fields in (("no token", "/api/state", None), ("a wrong one", "/api/state", {"X-Caravan-Token": "wrong"}), ("an unknown path", "/nope", None), ("the page", "/", None),
                                   ("open health", "/api/health", None), ("open list", "/v1/models", None), ("open spec", "/openapi.json", None)):
            self.step(f"gate: {name}", "GET", path, fields=fields, shape=path in ("/openapi.json",))
        other = {"X-Caravan-Host": "other"}
        for method, path in (("GET", "/api/state"), ("GET", "/api/cell/c22035/health"), ("POST", "/api/unpair"), ("POST", "/api/unpair?addressed")):
            self.step(f"token first: {method} {path}", method, path, fields=other)
            self.step(f"wrong machine: {method} {path}", method, path, fields={**other, "X-Caravan-Token": "fleet-one"})
        checked = self.step("the named machine", "GET", "/api/llama-node/status", fields={"X-Caravan-Token": "fleet-one", "X-Caravan-Host": "stand-host"})
        assert checked.fields.get("x-caravan-host") == "stand-host", "a checked reading must name its scout"
        self.step("gate: the right one", "GET", "/api/llama-node/status", fields={"X-Caravan-Token": "fleet-one"})
        self.step("gate: unknown with it", "GET", "/nope", fields={"X-Caravan-Token": "fleet-one"})
        self.step("gate: POST", "POST", "/api/llama-node/stop", {})
        self.step("gate: POST nowhere", "POST", "/nope", {})
        self.step("gate: a form's token", "POST", pair, {"url": "http://other:1", "token": "fleet-one"}, status_only=True)
        self.step("gate: another address, a wrong token", "POST", pair, {"url": "http://other:1", "token": "wrong"})
        self.controller.refuse_token = "refused"
        self.step("gate: a token the controller refuses", "POST", pair, {"url": address, "token": "refused"}, fields={"X-Caravan-Token": "no"})
        self.controller.refuse_token = ""
        self.step("back to the controller", "POST", pair, {"url": address, "token": "fleet-one"}, fields={"X-Caravan-Token": "fleet-one"})
        self.step("a rotated token, same controller", "POST", pair, {"url": address, "token": "fleet-two"})
        self.record.add("taken", json.loads(self.side.config_path.read_text()).get("controllerToken"))
        self.step("let go at last", "POST", "/api/unpair", {}, fields={"X-Caravan-Token": "fleet-two"})

    def run(self):
        self.controller.beats.clear()
        self.controller.tokens.clear()
        self.side.write_config()
        self.home.mkdir(parents=True, exist_ok=True)
        self.side.start()
        for part in (self.surface, self.tables, self.refusals, self.llama_cell, self.cache, self.command_cell, self.quiet_check, self.strata_shelf, self.group_shelf, self.engine_data, self.memory, self.crash, self.survivors, self.known, self.beats, self.engines,
                     self.pairing):
            part()
        self.side.stop_all()


class Differences:
    """What the run said against what is kept."""

    #: What the program has and the scout in Python never had: it takes a new release of itself from its controller, it can turn its cache off,
    #: and it looks at a folder before the operator names it the library (issue #119).
    #: `buildFlags` is NOT here, though the kept answers held it as `{}`: the state's key was there from the recording, empty because the read of
    #: the engines' launch flags never finished — the stand-in served `--help` the way it serves a cell and never went (issue #247), so neither
    #: side ever got to say what it reads. The map being empty is not the program's promise, it is the hung read; exempting the whole subtree
    #: would have made the flags unwatched forever. The stand-in answers and goes now, the read finishes, and the kept answer is the filled map.
    #: `ready` is NOT here, though a run's view says it and the Python scout never did: whether it is said yet is a race, so it is named
    #: `RACING_BY_RECORDING` above and is neither kept nor compared.
    NEWER = {"/api/scout/update", "/api/llama-node/cache/off", "/api/llama-node/cache/library", "off", "library"}

    def __init__(self, frozen: FrozenAnswers, own: OwnWords):
        self.frozen, self.own = frozen, own
        self.found: list[str] = []

    @classmethod
    def walk(cls, left, right, where=""):
        if isinstance(left, dict) and isinstance(right, dict):
            for key in sorted(set(left) | set(right)):
                if key not in left:
                    if key not in cls.NEWER:
                        yield f"{where}.{key}: only said now: {str(right[key])[:160]}"
                elif key not in right:
                    yield f"{where}.{key}: only kept: {str(left[key])[:160]}"
                else:
                    yield from cls.walk(left[key], right[key], f"{where}.{key}")
        elif isinstance(left, list) and isinstance(right, list) and len(left) == len(right):
            for at, (one, other) in enumerate(zip(left, right)):
                yield from cls.walk(one, other, f"{where}[{at}]")
        elif left != right:
            yield f"{where}: kept {str(left)[:220]} | said {str(right)[:220]}"

    def compare(self, record: Record, engine_ran: bool) -> list[str]:
        for name, said in record.steps:
            now = self.own.clean(said)
            kept = self.frozen.said(name, now)
            if kept is FrozenAnswers.NOTHING:
                self.found.append(f"{name}: no answer is kept for it, and it said {str(now)[:200]}")
            else:
                self.found.extend(f"{name}{line}" for line in self.walk(kept, now))
        if engine_ran:
            self.found.extend(f"{key}: kept, and nothing asked it" for key in self.frozen.unasked())
        return self.found


class Binary:
    """The Rust scout to compare."""

    @staticmethod
    def find() -> Path | None:
        said = os.environ.get("CARAVAN_RUST_SCOUT_BIN")
        if said:
            # The binary named is the one compared, or none: a named path with no file is absence, never another build (#370).
            path = Path(said).resolve()
            return path if path.exists() else None
        found = [RUST / "target" / kind / BINARY_NAME for kind in ("debug", "release")]
        found = [path for path in found if path.exists()]
        return max(found, key=lambda path: path.stat().st_mtime) if found else None


def run_side(name, argv, root, ports, controller, engine, stand_ins):
    shutil.rmtree(root / "home", ignore_errors=True)
    shutil.rmtree(root / "server-cells", ignore_errors=True)
    for file in ("state.json", "config.json"):
        (root / file).unlink(missing_ok=True)
    side = Side(name, root, ports, stand_ins, argv)
    record = Record()
    scenario = Scenario(side, controller, ports, record, engine)
    try:
        scenario.run()
    except Exception:
        print(f"{name}: the scenario stopped at step {len(record.steps)}: {record.steps[-1][0] if record.steps else 'none'}")
        print(side.log.read_text(errors="replace")[-3000:] if side.log.exists() else "")
        raise
    finally:
        side.stop_all()
        for port in (ports["cell"],):
            leftover = subprocess.run(["pgrep", "-f", f"--port {port}"], capture_output=True, text=True).stdout.split()
            for pid in leftover:
                try:
                    os.kill(int(pid), signal.SIGKILL)
                except OSError:
                    pass
    return record


class Run:
    """One whole run of the scenario on the program."""

    @staticmethod
    def argv(binary):
        """The command that starts it."""
        return [str(binary)]

    @classmethod
    def go(cls, binary, writing):
        frozen = FrozenAnswers("scout", writing=writing)
        with tempfile.TemporaryDirectory(prefix="scout-compare-") as folder:
            root = Path(folder).resolve()
            ports = {"scout": free_port(), "controller": free_port(), "cell": free_port()}
            stand_ins = StandIns(root / "bin")
            stand_ins.answers_help()
            controller = FakeController(ports["controller"])
            engine = None
            try:
                engine = FakeOllama()
            except OSError:
                print("port 11434 is taken here: the engines are not compared")
            try:
                record = run_side("program", cls.argv(binary), root, ports, controller, engine, stand_ins)
            finally:
                controller.close()
                if engine is not None:
                    engine.close()
            own = OwnWords({root: "<root>", SCOUT_ROOT: "<scout>"}, {ports["scout"]: "<scout port>", ports["controller"]: "<controller port>", ports["cell"]: "<cell port>", ports["cell"] + 1: "<cell port + 1>", ports["cell"] + 2: "<cell port + 2>"})
            differences = Differences(frozen, own)
            differences.compare(record, engine is not None)
        return frozen, differences.found, len(record.steps)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="keep what the program says now as what it promises: its diff is what changed")
    args = parser.parse_args()
    binary = Binary.find()
    if binary is None:
        print("rust scout conformance: the scout's binary is not here: nothing compared")
        return 1 if os.environ.get("CARAVAN_RUST_REQUIRED") else 0
    if sys.platform != "linux":
        print(f"rust scout conformance: the kept answers are a Linux machine's, and this is {sys.platform}: nothing compared")
        return 1 if os.environ.get("CARAVAN_RUST_REQUIRED") else 0
    frozen, found, steps = Run.go(binary, args.write)
    if args.write:
        frozen.write()
        print(f"rust scout conformance: kept {len(frozen.rows)} answers in {frozen.path.relative_to(REPO)}")
        return 0
    if found:
        print(f"rust scout conformance: FAILED, {len(found)} differences in {steps} steps")
        for line in found:
            print(" -", line)
        return 1
    print(f"rust scout conformance: ok, {steps} steps")
    return 0


if __name__ == "__main__":
    sys.exit(main())
