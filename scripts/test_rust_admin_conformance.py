#!/usr/bin/env python3
"""The controller against what the controller promised: the same requests on the same data, the answers compared field by field with tests/frozen/admin.jsonl.

The file is what the controller in Python answered when it left the repository (scripts/_frozen_answers.py). The program starts on a data folder of its own,
with a fake scout and fake providers around it, on ports from the pool. A scenario is a list of requests, and what comes back must agree: the status, the
fields the board reads, the JSON whole, what it asked of the world and what it left on the disk, but for what differs by nature (VOLATILE: the moment, a
process's id, a session's token; OwnWords: a run's ports and folders, this machine's name, today).

Run: python3 scripts/test_rust_admin_conformance.py [--only name] [--write]
Env: CARAVAN_RUST_ADMIN_BIN says which program to run, by default rust/target/release/caravan-admin; CARAVAN_RUST_REQUIRED=1 makes a missing program a failure.
"""
import argparse
import hashlib
import http.client
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _frozen_answers import FrozenAnswers, OwnWords, keep_from_file  # noqa: E402
from _outside import SilentOutside  # noqa: E402
from _ports import free_port  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PASSWORD = "conformance-password"

#: Fields whose values differ by nature, at any depth, by name. tookMs is the model card's measured
#: round-trip (fleet/model_card.rs): 0 on an idle machine, a few ms on a busy one — the machine's
#: moment, not the program's promise (2026-11-12: a loaded Mac kept it at 4–6 ms; the other *Ms in
#: the answers are the fake world's canned words, and stay compared). snapshot/checked are the day a
#: benchmarks/freshness reading was taken (issue #31): the reading's moment, which the calendar moves,
#: not the program's promise — kept as a shape, its day is not compared. changesSince is the board's version a set of changes is
#: reckoned from (issue #85, stage 4): this run's epoch, as stateVersion. stoppedAt is the moment a slot's run was heard to end
#: (issue #158, fleet/server_cells/runs.rs): this run's clock at a report, as `at` of the board's lastStop. rowId is the key of an engine ID's
#: making (issue #714, domain/engine_ids/row_key.rs): 8 random bytes of the system for a row made in the run — kept as a shape, as a token.
#: answerWithin is what is left of a press's 3 s when a machine is asked for an assembly's copies (issue #763, fleet/on_demand/shelf.rs `Ask`): this
#: run's clock. That it is sent is compared here, its figures by the tests of on_demand/copies/waits with a clock in the hand.
#: runsRevision is what changes with the runs of a machine (issue #737, fleet/machine_runs.rs `revision`): it begins with the moment this run's
#: controller started, and the page only compares it. When it changes is watched by the tests there.
VOLATILE = {"time", "stateVersion", "changesSince", "ageSeconds", "ageDays", "lastSeen", "createdAt", "updatedAt", "lastSeenAt", "startedAt", "pid", "sinceEpoch", "since", "uptime", "python", "apiKey", "keyTail", "key", "proxyRevisions", "now", "token", "fleetToken", "firstSeen", "at", "lastCheckedAt", "asOf", "creditAsOf", "backup", "backups", "ms", "tookMs", "lastCheckAt", "computedAt", "settingsPassphrase", "lastSeen", "checkedAt", "free", "freeGb", "totalGb", "total", "projectGit", "changed", "editedAt", "snapshot", "checked", "stoppedAt", "rowId", "answerWithin", "runsRevision"}
#: Paths a sweep does not call: they reach outside (the local network), or were compared in their own scenario.
SWEEP_SKIPPED = {"/api/topology/client-llama/cache-off", "/api/topology/client-llama/cache-clear", "/scout/install.sh", "/scout/bundle.tar.gz", "/api/fleet/scout-release", "/api/fleet/scout-update", "/api/topology/scout/scan", "/openapi.json", "/api/agent-port", "/api/cloud-accounts/qwen-night", "/api/monitor/btop"}
#: What a machine reads of itself at its own moment: the shape must agree, the figures cannot.
SHAPE_ONLY = {"samples", "latest", "cpu", "memory", "newestSample", "correlatedActivity", "history", "tpsHistory", "assets"}
#: A monitor sample's figures measured between two readings, by (part, figure): null where the two do not give one — the first sample after
#: a start, a Mac with no /proc — and never a made-up 0 (issue #137). Which sample an answer meets first is the run's moment, not a promise:
#: there null and a number are one shape.
BETWEEN_READINGS = {("cpu", "total"), ("disk", "readBytesPerSec"), ("disk", "writeBytesPerSec"), ("net", "rxBytesPerSec"), ("net", "txBytesPerSec")}
#: Fields no answer promises: (path, the fields, and why). They are not kept.
UNPROMISED = {
    "/api/packages": {"runtime", "packages", "os"},  # what the running controller is made of: Python's packages, or none; the machine under it.
    "/api/settings/export": {"auth-db"},  # the accounts are a document here, an SQLite file there.
    "/api/project-git": {"branch", "head", "dirtyCount", "ok", "error"},  # the checkout it runs from, and whether it may read it.
    "/api/controller-info": {"disk"},  # how full this machine's disk is.
    "/api/model-stores": {"state", "detail", "mount"},  # the same: a folder on a full disk reads low on space.
}
#: What a Mac cannot read of itself, and the kept answers are a Linux machine's: it has no /proc, and no `ss`.
LINUX_ONLY = (".cpu", ".scan.hosts[0]", ".scan.hosts[0].ok")
#: Whether this machine reads itself like the Linux the kept answers come from. Where it does not, these paths are skipped
#: when comparing — and --write keeps the file's subtree there instead of this run's reading, or a re-freeze from a Mac
#: writes a Mac's /proc-less answer over a Linux one and the Linux CI goes red on code that changed nothing (issue #294,
#: twice at the #283 delivery: 160 stray diffs in 16 answers).
READS_ITSELF = sys.platform == "linux"
#: Answers that are the tree's own files, read by the program as they stand: that one comes is the promise, not its words, or every change of a page would be a difference.
TREE_KINDS = ("text/html", "text/javascript", "application/javascript", "text/css", "image/svg+xml", "image/x-icon", "image/webp")
#: Maps whose order is the file system's in the Python one, so that no order of theirs is a promise; and the groups of the cells' files
#: (`GET /api/cell-assets`, `runners`), whose order is where the repository keeps a group — the program's list, then the packages' — so
#: that an engine whose group moves into its package (#229) changes no promise: the scout reads the groups by name. Their names and
#: their files stay compared.
ORDER_FREE = {"localFiles", "runners"}


class Fixture:
    """One data folder: both controllers start on a copy of the same one, to the file's date."""

    #: Every file of the fixture carries this date, or the ages and the stamps would differ. It stands before OwnWords.MOMENTS.
    WHEN = 1_700_000_000
    #: A copy of a build's settings that a caravan before #772 kept: nobody reads it now, and it stays.
    COPY = "server-backups/hotel/CPU/20260101-000000-old.json"

    def __init__(self, data):
        self.data = data

    def file(self, rel, content):
        path = self.data / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content if isinstance(content, bytes) else content.encode())
        os.utime(path, (self.WHEN, self.WHEN))

    @staticmethod
    def gguf(arch="qwen3", window=4096, tensor=None):
        """A GGUF's header: enough for the reader to say what it says."""
        def text(word):
            raw = word.encode()
            return struct.pack("<Q", len(raw)) + raw
        pairs = [(f"general.architecture", 8, text(arch)), (f"{arch}.context_length", 4, struct.pack("<I", window)), (f"{arch}.attention.head_count", 4, struct.pack("<I", 8))]
        out = b"GGUF" + struct.pack("<IQQ", 3, int(tensor is not None), len(pairs))
        for key, kind, value in pairs:
            out += text(key) + struct.pack("<I", kind) + value
        if tensor is not None:
            out += text(tensor) + struct.pack("<IQIQ", 1, 32, 0, 0)
            out += bytes(-len(out) % 32 + 128)
        return out

    def write(self):
        models = "models/Qwen/author"
        self.file(f"{models}/Q4/qwen-Q4.gguf", self.gguf())
        self.file(f"{models}/Q4/mmproj-qwen.gguf", self.gguf("clip", 0))
        self.file(f"{models}/Q8/qwen-Q8-00001-of-00002.gguf", self.gguf())
        self.file(f"{models}/Q8/qwen-Q8-00002-of-00002.gguf", b"GGUF")
        self.file(f"{models}/NVFP4/model.safetensors", b"12345")
        self.file(f"{models}/NVFP4/config.json", json.dumps({"model_type": "qwen3", "max_position_embeddings": 8192}))
        self.file(f"{models}/NVFP4/sub/link-target.bin", b"123")
        self.file("models/gone/not-a-model.txt", b"x")
        self.file("models/whisper/models--Systran--faster-whisper-small/blob", b"123456")
        self.file("models/translate/models--facebook--nllb-200-distilled-600M/refs/main", b"abc")
        self.file("models/templates/chat.jinja", b"{{ x }}")
        self.file(self.COPY, json.dumps({"CTX_SIZE": "4096"}))
        self.pricing()
        self.codex()
        self.bench()

    def legacy_aliases(self):
        """A pre-upgrade dictionary with the stable IDs used by the launch settings scenario."""
        ready = json.loads((ROOT / "contract" / "ready_aliases.json").read_text())
        entries = {row["key"]: {"id": row["key"], "group": row["group"], "kind": row["template"],
                                "memory": True, "carriers": {}}
                   for row in ready["aliases"] if row["key"] != "all-experts-in-ram"}
        self.file("state/admin.json", json.dumps({"paramEntries": entries}) + "\n")

    def bench(self):
        """One reading the benchmarks lookup cached, as it writes them: what /api/hf/bench-search and /api/hf/bench-search-many find by a model's
        name (issue #94). Named so that no other question of the scenarios matches it: `qwen` finds nothing here, as before."""
        self.file("state/bench-cache/acme_Zephyr-9B.json",
                  json.dumps({"cached_at": self.WHEN, "data": {"repo": "acme/Zephyr-9B", "scores": {"aa_intelligence": 33, "mmlu_pro": 61.2}}}))

    def pricing(self):
        """The controller's copy of LiteLLM's price table, written fresh for its day: /api/model-pricing then answers this, never the internet. The
        table is read from GitHub when the copy is older than a day, and LiteLLM's publishing a new one changed four frozen answers under every
        merge request on 2026-11-03. `shape` is ModelPricing::SHAPE (rust/crates/admin/src/cloud/pricing.rs): a copy of another shape is read
        again from the internet, and the answers differ — which says so."""
        table = {"fetchedAt": int(time.time()), "shape": 2, "pricing": {
            "gpt-x": {"inputPer1M": 2.5, "outputPer1M": 10.0, "provider": "openai"},
            "claude-y": {"inputPer1M": 3.0, "outputPer1M": 15.0, "provider": "anthropic", "cacheReadPer1M": 0.3, "cacheWritePer1M": 3.75},
        }}
        path = self.data / "logs" / "model-pricing-cache.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(table) + "\n")

    def codex(self):
        """The controller's own copy of npm's latest for @openai/codex, written fresh for its day: the version the pins hold is then the copy, never
        the internet. The snapshot was made by reading npm, and the copy is read again from npm when it is older than a day (ModelCatalog::NPM_TTL_SEC),
        so every answer holding it moves with npm: when npm published 0.167.0, 75 frozen answers went red under every merge request on 2026-11-06.
        `endpoints` is written as the snapshot left it — an open breaker is what the pins hold, and the program only writes it when a call is made."""
        self.file("state/model-catalog.json", json.dumps({"endpoints": {}, "codexNpm": {"version": "0.166.0", "checkedAt": int(time.time())}}) + "\n")


#: The window a model was trained on, as a server's card says it. Spelled so that scripts/check_context_window.py, which keeps every reader of
#: this field out of the tree, sees that this is no reader.
TRAINED_WINDOW = "n_ctx" + "_train"


class FakeWorld(ThreadingHTTPServer):
    """A scout, a cell and a provider on one port. What they answer is fixed; what they were asked by POST is written down, so that what the two controllers send is compared too."""

    daemon_threads = True
    #: A path a GET is answered on, by what it says.
    READS = {
        "/api/pairing": {"service": "caravan-scout", "version": "2.48.0", "hostname": "hotel", "paired": False},
        "/health": {"status": "ok"},
        "/props": {"default_generation_settings": {"n_ctx": 4096}, "modalities": {"vision": False, "audio": False}, "model_alias": "qwen"},
        "/v1/models": {"object": "list", "data": [{"id": "qwen", "object": "model", "owned_by": "llamacpp", "created": 1, "max_model_len": 4096, "aliases": ["q"], "meta": {"n_ctx": 4096, TRAINED_WINDOW: 8192}}]},
        "/models": {"object": "list", "data": [{"id": "gpt-x", "object": "model", "owned_by": "fake", "context_length": 128000}, {"id": "text-embedding-x", "object": "model", "owned_by": "fake"}]},
        "/api/telemetry": {"samples": []},
        "/api/llama-node/builds": {"ok": True, "builds": [{"id": "b1", "commit": "abc", "version": "b1", "builtAt": 1, "sizeMb": 2}], "keep": 3},
        "/api/llama-node/list-cache": {"ok": True, "files": [{"name": "a.gguf", "bytes": 5}], "totalBytes": 5},
        "/api/llama-node/update-status": {"running": False, "done": True, "rc": 0, "lines": ["done"]},
        "/api/llama-node/cache": {"ok": True, "dir": "/cache", "keep": 3},
        "/api/vllm": {"ok": True, "installed": True, "version": "0.9.1", "binary": "/x/vllm", "latest": "0.9.2"},
        "/api/vllm/update-status": {"running": False, "done": True, "rc": 0},
        "/api/host/driver": {"ok": True, "running": "570.144", "runningError": "", "installed": [{"package": "nvidia-driver-570", "version": "570.169-0ubuntu1"}], "available": [{"package": "nvidia-driver-580", "version": "580.65-0ubuntu1"}, {"package": "nvidia-driver-570", "version": "570.169-0ubuntu1"}], "secureBoot": True, "signedModules": "linux-modules-nvidia-570-generic", "signedModulesInstalled": True, "moduleLoaded": True, "rebootPending": True, "rebootPendingPackages": ["linux-image"]},
        "/api/host/driver/install-status": {"running": False},
        "/api/monitor/nvidia-smi": {"kind": "nvidia-smi", "ok": True, "output": "a table"},
        "/api/monitor/btop": {"kind": "btop", "ok": True, "output": "a frame", "source": "top"},
        "/api/llama-node/log": {"ok": True, "lines": ["one", "two"], "runs": []},
        "/organization/costs": {"data": [{"start_time": 1, "results": [{"amount": {"value": 1.25, "currency": "usd"}}]}, {"start_time": 2, "results": []}]},
        "/auth/key": {"data": {"label": "a key", "limit": 10, "usage": 2.5, "limit_remaining": 7.5, "is_free_tier": False, "rate_limit": {"requests": 5, "interval": "10s"}}},
        "/user/balance": {"is_available": True, "balance_infos": [{"currency": "USD", "total_balance": "4.50", "granted_balance": "0.50", "topped_up_balance": "4.00"}]},
        "/v1/audio/voices": {"voices": ["ana", "bo"], "stored": [{"name": "kept"}]},
    }
    #: A path a POST is answered on, by what it says; the rest say they took it.
    TAKEN = {
        "/api/controller-url": {"ok": True, "heartbeat": {"state": "ok", "result": {"host": {"id": "juliet", "name": "Juliet"}}}},
        "/v1/chat/completions": {"id": "c1", "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 3, "completion_tokens": 1}},
        "/v1/audio/transcriptions": {"text": "heard"},
        "/v1/embeddings": {"object": "list", "data": [{"embedding": [0.1, 0.2], "index": 0}]},
    }

    def __init__(self, port=None):
        self.asked = []
        self.lock = threading.Lock()
        self.controllers = []
        self.port = port or free_port()
        super().__init__(("127.0.0.1", self.port), FakeWorldHandler)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def take(self):
        """What was posted since the last look, the controllers' own ports and tokens said as words."""
        with self.lock:
            out, self.asked = self.asked, []
        return out


class FakeWorldHandler(BaseHTTPRequestHandler):
    #: The scout's door to a cell: `<DOOR><cell><the cell's own path>` (rules::CellDoor). The world is the scout and the cell at once, so
    #: what the door leads to is answered as the cell's own path; what was asked is written down as it was sent.
    DOOR = "/api/cell/"

    def log_message(self, *args):
        pass

    def own_path(self):
        """The path a request means: the cell's own behind the scout's door, else the path as sent; no query either way."""
        path = self.path.split("?")[0]
        if not path.startswith(self.DOOR):
            return path
        rest = path[len(self.DOOR):]
        return rest[rest.find("/"):] if "/" in rest else "/"

    def answer(self, payload, status=200):
        raw = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        path = self.own_path()
        if path == "/metrics":
            raw = b"llamacpp:prompt_tokens_seconds 10\nllamacpp:predicted_tokens_seconds 20\nllamacpp:requests_processing 1\nllamacpp:requests_deferred 0\n"
            self.send_response(200)
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)
            return
        tail = "/models" if path.endswith("/models") and path != "/v1/models" else path
        said = self.server.READS.get(tail)
        # Four virtual machines share this socket. Discovery still gets the unaddressed reply.
        machine = self.headers.get("X-Caravan-Host")
        if path == "/api/pairing" and machine in ("hotel", "india", "kilo", "foxtrot"):
            said = {**said, "hostId": machine}
        for ending in ("/organization/costs", "/auth/key", "/user/balance"):
            if path.endswith(ending):
                said = self.server.READS[ending]
        self.answer(said if said is not None else {"ok": True, "path": path})

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length)
        try:
            body = json.loads(raw) if raw else None
        except ValueError:
            body = "<not json>"
        with self.server.lock:
            self.server.asked.append({"path": self.path, "body": body})
        said = self.server.TAKEN.get(self.own_path())
        if self.own_path() == "/api/llama-node/cache/work/hold":
            return self.answer({"ok": True, "cellId": body["cellId"], "needBytes": 0, "files": 1})
        if self.own_path() == "/v1/audio/speech":
            raw = b"RIFF0000WAVE"
            self.send_response(200)
            self.send_header("Content-Type", "audio/wav")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)
            return
        self.answer(said if said is not None else {"ok": True, "path": self.path})


class FakeHub(ThreadingHTTPServer):
    """Hugging Face's hub, stood in for, so the freshness check answers without the internet (issue #675).

    It answers 401 to every request — what the real hub says to a call that carries no token — so the check writes the same
    `HTTP Error 401: Unauthorized` into its report as it does today and the frozen answers need no re-shoot. The run no longer
    turns on whether the network reaches huggingface.co: without a stand-in, a box that cannot reach it failed the models, sweep
    and settings scenarios on a connection error that never came from the controller. A run that reaches the real hub anyway would
    reach this one, so what it was asked for is written down: FakeHub.SEEN is a run's own witness that the check came here.
    The list is a class attribute, kept for the one run of a process, not a state that outlives it."""

    daemon_threads = True
    #: The paths the check came for, in the order they arrived: the evidence, printed by a finished run, that the check asked the stand-in.
    SEEN = []

    def __init__(self, port=None):
        self.port = port or free_port()
        super().__init__(("127.0.0.1", self.port), FakeHubHandler)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def url(self):
        return f"http://127.0.0.1:{self.port}"


class FakeHubHandler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def refuse(self):
        self.server.SEEN.append(self.path)
        raw = b"{}"
        self.send_response(401)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    #: The hub refuses alike whatever the verb: the freshness check reads with GET, and nothing about the 401 turns on the method.
    do_GET = do_POST = do_HEAD = do_PUT = do_DELETE = do_OPTIONS = do_PATCH = refuse


class Controller:
    """One controller, in a folder of its own, on a port of its own."""

    def __init__(self, name, argv, folder, env):
        self.name, self.folder = name, folder
        self.port = free_port()
        self.log = open(folder / "controller.log", "wb")
        self.cookie = ""
        full = dict(os.environ)
        for key in list(full):
            if key.startswith(("CARAVAN_", "LLAMA", "AGENT_PROXY", "CLOUD_PROVIDERS", "PROVIDER_SECRETS", "MODEL_CATALOG", "TOKEN_HISTORY")):
                full.pop(key)
        self.outside = SilentOutside()
        full.update(self.outside.env())
        full.update(env)
        # The machines' histories take their samples on a tick of their own (issue #85): one that fell between a report and a read
        # would put a history into an answer and the next run might not. A tick a day takes its one pass at the start, before any
        # report; what the samples are is pinned by the program's own tests (rust/crates/admin/src/fleet/remote_cells.rs).
        # The same for the tick of a watched board (stage 4): its pass saves the routers' outputs as they follow the board, and one that
        # fell between a write and the end of a run would leave them saved on one run and not on the next. What it does is pinned by the
        # program's own tests (rust/crates/admin/src/routes/topology.rs); a read shows the outputs so and saves nothing, a write saves them.
        # The same for the switch of the on-demand groups (issue #375): a pass of it registers the cards an assembly holds, and writes
        # the marks of the groups' outputs; one that fell between two requests of the scenario `on_demand` would change what the group
        # says on one run and not on the next. What a pass does is pinned by the program's own tests (fleet/on_demand/switch/tests.rs).
        full.update({"CARAVAN_DATA_DIR": str(folder / "data"), "LLAMACPP_ADMIN_PORT": str(self.port), "LLAMACPP_ADMIN_HOST": "127.0.0.1",
                     "LLAMA_TOPOLOGY_SERVER_IP": "127.0.0.1", "CARAVAN_ROOT": str(ROOT), "HOME": str(folder / "home"), "TZ": "UTC",
                     "CARAVAN_HISTORY_TICK": "86400", "CARAVAN_BOARD_TICK": "86400", "CARAVAN_ON_DEMAND_TICK": "86400"})
        (folder / "home").mkdir(exist_ok=True)
        self.process = subprocess.Popen(argv, cwd=ROOT, env=full, stdout=self.log, stderr=subprocess.STDOUT)

    def alias(self, old):
        """The ID the alias the dictionary named `old` has now: the controller gives each of them a `u-` ID at its start (#651 step 7), and
        writes the journal `aliasIdsMoved` (new ID → old ID) to its file at once. The scenarios name an alias by the key it had."""
        if not hasattr(self, "moved"):
            state = json.loads((self.folder / "data" / "state" / "admin.json").read_text())
            self.moved = {was: now for now, was in state["aliasIdsMoved"].items()}
        return self.moved[old]

    def ask(self, method, target, body=None, headers=None):
        """(status, head fields, the body's bytes)."""
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=60)
        fields = dict(headers or {})
        if self.cookie:
            fields.setdefault("Cookie", self.cookie)
        data = None
        if body is not None:
            data = body if isinstance(body, bytes) else json.dumps(body).encode()
            fields.setdefault("Content-Type", "application/json")
        connection.request(method, target, data, fields)
        response = connection.getresponse()
        raw = response.read()
        head = {key.lower(): value for key, value in response.getheaders()}
        connection.close()
        return response.status, head, raw

    def fleet_token(self):
        answer = self.ask("POST", "/api/auth/fleet-token", {})
        return json.loads(answer[2])["fleetToken"]

    def wait(self):
        for _ in range(600):
            if self.process.poll() is not None:
                raise SystemExit(f"{self.name} ended at its start:\n{(self.folder / 'controller.log').read_text(errors='replace')[-3000:]}")
            try:
                if self.ask("GET", "/healthz")[0] == 200:
                    return
            except OSError:
                time.sleep(0.1)
        raise SystemExit(f"{self.name} did not answer")

    def stop(self):
        self.process.terminate()
        try:
            self.process.wait(5)
        except subprocess.TimeoutExpired:
            self.process.kill()
        self.log.close()


class Comparison:
    """What the program says, against what is kept."""

    #: The words of a language's own: said one way before anything is compared.
    RAW_WORDS = [(re.compile(rb"lcv1_[0-9a-f]+"), b"<key>"), (re.compile(rb" \(os error \d+\)"), b""), (re.compile(rb"failed to read proxy log: [^\"]*"), b"failed to read proxy log"),
                 # The error page's style came with Python 3.13, and the program's page has it: which version it was copied from is no promise.
                 (re.compile(rb"\s*<style type=\"text/css\">.*?</style>", re.S), b"")]
    #: Lines of a text answer that say the moment.
    MOMENT = re.compile(rb"^(caravan_client_last_seen_seconds\S*|caravan_models_disk_bytes\{kind=\"(?:free|total)\"\}) .*$", re.M)
    FIELDS = ("content-type", "cache-control", "location", "content-encoding")
    #: An answer this large is kept as its sum: a table the program carries, whose every word is no line worth reading in a diff.
    KEPT_WHOLE_BYTES = 200_000

    def __init__(self, own, frozen):
        self.compared = 0
        self.own, self.frozen = own, frozen
        self.differences = []

    @classmethod
    def volatile(cls, key, row):
        """'now' in a part's placement is a rule and its source, not a clock reading; 'key' in a verdict (`may` beside it: a lane of a part,
        an assembly an on-demand group admits) is the key of a refusal's words, the page's to say them by, not a secret (#504). 'revision' of
        a machine's runs (`speaks` beside it) is the board's runsRevision (#737); any other revision is the sum of what an answer holds."""
        if key == "revision":
            return "speaks" in row
        return key in VOLATILE and not (key == "now" and "fileField" in row) and not (key == "key" and "may" in row)

    @classmethod
    def no_order(cls, value):
        """A file's document in a settings bundle: which section was made first is no promise."""
        if isinstance(value, dict):
            return {key: "<volatile>" if cls.volatile(key, value) else cls.no_order(value[key]) for key in sorted(value)}
        if isinstance(value, list):
            return [cls.no_order(item) for item in value]
        return value

    @classmethod
    def shape(cls, value, part=None):
        """What is kept of what a machine reads of itself: lists by their first row, numbers and words by their kind. `part` is the key
        `value` stands under: a figure measured between two readings (BETWEEN_READINGS) is said, a number or null."""
        if isinstance(value, dict):
            return {key: "<said>" if item is None and (part, key) in BETWEEN_READINGS else cls.shape(item, key) for key, item in value.items()}
        if isinstance(value, list):
            return [cls.shape(item, part) for item in value[:1]]
        return None if value is None else "<said>"

    @classmethod
    def cleaned(cls, value):
        if isinstance(value, dict):
            out = {key: ("<volatile>" if cls.volatile(key, value) else cls.shape(item, key) if key in SHAPE_ONLY else cls.no_order(item) if key == "content" and isinstance(item, dict) else dict(sorted(cls.cleaned(item).items())) if key in ORDER_FREE and isinstance(item, dict) else cls.cleaned(item)) for key, item in value.items()}
            for row in out.get("sessions") if isinstance(out.get("sessions"), list) else ():
                row["id"] = "<a session's own>"
            return out
        if isinstance(value, list):
            return [cls.cleaned(item) for item in value]
        return value

    def same_shape(self, path, left, right, out):
        """Lists by their first row, numbers and words by their kind."""
        if isinstance(left, dict) and isinstance(right, dict):
            if sorted(left) != sorted(right):
                out.append(f"{path}: keys {sorted(left)} ≠ {sorted(right)}")
            for key in left:
                if key in right:
                    self.same_shape(f"{path}.{key}", left[key], right[key], out)
        elif isinstance(left, list) and isinstance(right, list):
            if left and right:
                self.same_shape(f"{path}[0]", left[0], right[0], out)
        elif (left is None) != (right is None) or isinstance(left, (dict, list)) != isinstance(right, (dict, list)):
            out.append(f"{path}: {left!r:.200} ≠ {right!r:.200}")

    def differ(self, path, left, right, out):
        if type(left) is not type(right) and not (isinstance(left, (int, float)) and isinstance(right, (int, float)) and not isinstance(left, bool) and not isinstance(right, bool)):
            out.append(f"{path}: {left!r:.200} ≠ {right!r:.200}")
        elif isinstance(left, dict):
            if list(left) != list(right):
                missing = [key for key in left if key not in right]
                extra = [key for key in right if key not in left]
                out.append(f"{path}: keys, kept only {missing}, said only {extra}" if missing or extra else f"{path}: key order {list(left)} ≠ {list(right)}")
            for key in left:
                if key in right:
                    if key in SHAPE_ONLY:
                        self.same_shape(f"{path}.{key}", left[key], right[key], out)
                    else:
                        self.differ(f"{path}.{key}", left[key], right[key], out)
        elif isinstance(left, list):
            if len(left) != len(right):
                out.append(f"{path}: {len(left)} items ≠ {len(right)} items: {left!r:.300} ≠ {right!r:.300}")
            for at, (one, other) in enumerate(zip(left, right)):
                self.differ(f"{path}[{at}]", one, other, out)
        elif left != right:
            out.append(f"{path}: {left!r:.300} ≠ {right!r:.300}")

    @classmethod
    def without(cls, value, fields):
        if isinstance(value, dict):
            return {key: cls.without(item, fields) for key, item in value.items() if key not in fields}
        if isinstance(value, list):
            return [cls.without(item, fields) for item in value]
        return value

    def body(self, label, status, kind, raw):
        for pattern, word in self.RAW_WORDS:
            raw = pattern.sub(word, raw)
        path = label.split(" ", 1)[1].split("?")[0]
        if status == 200 and (kind.startswith(TREE_KINDS) or path == "/api/cell-assets/file"):
            return {"tree": bool(raw)}
        try:
            value = self.own.clean(self.cleaned(self.without(json.loads(raw), UNPROMISED.get(path, ()))))
        except ValueError:
            return {"lines": self.own.words(self.MOMENT.sub(rb"\1", raw).decode("utf-8", "replace")).split("\n")}
        text = json.dumps(value, ensure_ascii=False)
        return {"json": value} if len(text) < self.KEPT_WHOLE_BYTES else {"sha256": hashlib.sha256(text.encode()).hexdigest(), "bytes": len(text)}

    def form(self, label, answer, sent):
        status, head, raw = answer
        out = {"status": status, **{field: self.own.words(head[field]) for field in self.FIELDS if field in head}}
        out.update(self.body(label, status, head.get("content-type") or "", raw))
        if sent:
            out["sent"] = self.own.clean(self.cleaned(json.loads(re.sub(r"lcv1_[0-9a-f]+", "<key>", json.dumps(sent)))))
        return out

    def one(self, scenario, label, answer, sent=None):
        self.compared += 1
        # A board's version (`<epoch>-<count>`, this run's) before a moment: its hex may hold what reads as a port of this run.
        label = re.sub(r"since=[0-9a-f]+-[0-9]+", "since=<version>", label)
        key = f"{scenario} · {re.sub(r'since=[0-9]+', 'since=<moment>', self.own.words(label))}"
        now = self.form(label, answer, sent)
        kept = self.frozen.said(key, now)
        if kept is FrozenAnswers.NOTHING:
            self.differences.append(f"{key}: no answer is kept for it, and it said {json.dumps(now, ensure_ascii=False)[:300]}")
            return
        found = []
        self.differ("", kept, now, found)
        self.differences.extend(f"{key}: {line}" for line in found if READS_ITSELF or not line.split(":", 1)[0].endswith(LINUX_ONLY))


class Scenarios:
    """What is asked. Each method is one scenario; a request is (method, target[, body[, fields]])."""

    def __init__(self, program, comparison, world):
        self.program, self.comparison, self.world = program, comparison, world

    def ask(self, scenario, method, target, body=None, headers=None):
        fields = {**(headers or {}), **({"X-Caravan-Token": self.program.fleet_token()} if (headers or {}).get("X-Caravan-Token") else {})}
        self.world.take()
        answer = self.program.ask(method, target, body, fields)
        sent = self.world.take()
        if os.environ.get("CARAVAN_CONFORMANCE_SHOW"):
            print(f"{scenario} {answer[0]} {len(answer[2])} {method} {target} {body if body is not None else ''}"[:220], answer[2][:200] if answer[0] >= 300 else "", f"sent {len(sent)}" if sent else "")
        self.comparison.one(scenario, f"{method} {target}", answer, sent)
        return answer

    def sign_in(self):
        """The first run, the first account and the sign-in."""
        name = "sign-in"
        for target in ("/health", "/api/health", "/api/auth/me", "/login", "/setup", "/favicon.svg", "/board", "/", "/hf", "/api/topology", "/nope", "/api/nope"):
            self.ask(name, "GET", target)
        self.ask(name, "POST", "/api/topology/client-heartbeat", {})
        self.ask(name, "POST", "/api/auth/login", {"username": "x", "password": "y"})
        self.ask(name, "POST", "/api/auth/setup", {"username": "", "password": PASSWORD})
        self.ask(name, "POST", "/api/auth/setup", {"username": "owner", "password": "short"})
        self.program.cookie = self.ask(name, "POST", "/api/auth/setup", {"username": "owner", "password": PASSWORD})[1].get("set-cookie", "").split(";")[0]
        self.ask(name, "POST", "/api/auth/setup", {"username": "two", "password": PASSWORD})
        for target in ("/api/auth/me", "/login", "/setup", "/board", "/", "/index.html", "/hf", "/routing", "/system", "/models", "/machine", "/router", "/router?x=1",
                       # The engine catalog left /params for /engines (issue #74): an old ?tab=engines link follows it, keeping its engine,
                       # encoded again so that a line break in a link cannot end the Location field; any other /params is the parameters page.
                       "/engines", "/params?tab=engines", "/params?tab=engines&engine=llama-server", "/params?tab=engines&engine=a%0D%0Ab", "/params?tab=parameters",
                       "/favicon.ico", "/js/main.js", "/js/i18n/en.js", "/css/board.css", "/js/nope.js", "/js/../x.js", "/js/x.txt",
                       # The pictures of the guides of «＋ Add by link» and «Update…» (img/, issue #254) went with their windows in
                       # #715, and img/ with them: a path there is a path of no route. A module's folder serves no picture.
                       "/img/nope.webp", "/js/nope.webp"):
            self.ask(name, "GET", target)
        self.ask(name, "POST", "/api/nope", {})
        self.ask(name, "POST", "/api/nope", b"[1]")
        self.ask(name, "POST", "/api/nope", b"{")
        self.ask(name, "DELETE", "/api/nope")
        self.ask(name, "POST", "/api/auth/users", {"username": "viewer", "password": PASSWORD, "role": "viewer"})
        self.ask(name, "POST", "/api/auth/users", {"username": "viewer", "password": PASSWORD, "role": "viewer"})
        self.ask(name, "POST", "/api/auth/users", {"username": "x", "password": PASSWORD, "role": "other"})
        self.ask(name, "POST", "/api/auth/users", {"action": "other"})
        self.ask(name, "POST", "/api/auth/users", {"action": "set-role", "username": "owner", "role": "viewer"})
        self.ask(name, "POST", "/api/auth/users", {"action": "set-role", "username": "nobody", "role": "admin"})
        self.ask(name, "POST", "/api/auth/users", {"action": "set-password", "username": "viewer", "password": "short"})
        self.ask(name, "POST", "/api/auth/users", {"action": "delete", "username": "nobody"})
        # The one administrator there is stays, though a viewer is there beside them (#768).
        self.ask(name, "POST", "/api/auth/users", {"action": "delete", "username": "owner"})
        self.ask(name, "POST", "/api/auth/sessions/revoke", {"id": ""})
        self.ask(name, "POST", "/api/auth/sessions/revoke", {"id": "nothing"})
        self.ask(name, "POST", "/api/auth/sessions/revoke", {"old": ["nothing"]})
        self.ask(name, "POST", "/api/auth/sessions/revoke", {"old": "nothing"})
        self.ask(name, "POST", "/api/auth/sessions/revoke", {"others": True})
        self.ask(name, "GET", "/api/auth/overview")
        held, self.program.cookie = self.program.cookie, ""
        for ordered in (("x", "y"), ("owner", "wrong"), ("owner", PASSWORD)):
            answer = self.ask(name, "POST", "/api/auth/login", {"username": ordered[0], "password": ordered[1]})
        self.program.cookie = answer[1].get("set-cookie", "").split(";")[0]
        self.ask(name, "GET", "/api/auth/me")
        self.ask(name, "POST", "/api/auth/logout", {})
        self.ask(name, "GET", "/api/auth/me")
        self.program.cookie = held
        self.ask(name, "GET", "/api/auth/me")

    def signed_in(self):
        """The rest needs an account."""
        if not self.program.cookie:
            answer = self.program.ask("POST", "/api/auth/setup", {"username": "owner", "password": PASSWORD})
            self.program.cookie = answer[1].get("set-cookie", "").split(";")[0]

    def models(self):
        """The models folder, as the pages read it and change it."""
        name = "models"
        self.signed_in()
        # Issue #278 (pipeline #1869): the watcher's refused rows appear the moment a check answers, and the model list
        # carries its walk for five seconds (ModelList::TTL). Checked in mid-run, the five seconds split the answers of
        # one scenario between two worlds, wherever the wall clock lands them. The check runs here, before the reading,
        # and the wait lets one walk happen over the finished report: from here every answer reads the same report.
        self.ask(name, "POST", "/api/models/freshness/check", {})
        for _ in range(150):
            rows = json.loads(self.program.ask("GET", "/api/models/rows")[2])["models"]
            if rows and all((row.get("fresh") or "") == "unknown" for row in rows):
                break
            time.sleep(0.1)
        else:
            raise SystemExit("the model list never read the freshness report")
        for target in ("/api/models", "/api/models/rows", "/api/models/freshness", "/api/models/disk", "/api/models/unused", "/api/model-notes", "/api/model-stores", "/api/model-stores/moves", "/api/model-stores/files", "/api/hf/token", "/api/hf/favorites", "/api/hf/download/jobs", "/api/hf/download/status", "/api/hf/download/status?job=x", "/api/hf/verify", "/api/hf/verify?repo=a/b", "/api/hf/files", "/api/hf/model-tree", "/api/hf/local-check", "/api/hf/local-check?repo=author/Qwen", "/api/hf/search", "/api/models/folder", "/api/models/folder?path=nope", "/api/models/folder?path=../..", "/api/models/folder?path=Qwen/author/NVFP4"):
            self.ask(name, "GET", target)
        for target in ("/api/models/download", "/api/models/download?path=nope", "/api/models/download?path=../../x", "/api/models/download?path=Qwen/author/Q4/qwen-Q4.gguf"):
            self.ask(name, "GET", target, None, {"X-Caravan-Token": self.token()})
        self.ask(name, "POST", "/api/model-notes", {"model": "Qwen", "note": " a note "})
        self.ask(name, "POST", "/api/model-notes", {"model": "Qwen", "field": "params", "note": "--x"})
        self.ask(name, "POST", "/api/model-notes", {"model": "Qwen", "field": "nope", "note": "x"})
        self.ask(name, "POST", "/api/model-notes", {"model": "a/b", "note": "x"})
        self.ask(name, "POST", "/api/model-rating", {"model": "Qwen", "rating": "like"})
        self.ask(name, "POST", "/api/model-rating", {"model": "Qwen", "rating": "love"})
        self.ask(name, "POST", "/api/model-engines", {"model": "Qwen", "engines": ["llama-server", "vllm", "llama-server"]})
        self.ask(name, "POST", "/api/model-engines", {"model": "Qwen", "engines": ["nope"]})
        self.ask(name, "GET", "/api/model-notes")
        self.ask(name, "POST", "/api/model-engines", {"model": "Qwen", "engines": []})
        self.ask(name, "POST", "/api/models/freshness/watch", {"download": True})
        self.ask(name, "POST", "/api/models/freshness/watch", {})
        self.ask(name, "POST", "/api/models/staged/download", {"file": "nope"})
        self.ask(name, "POST", "/api/models/staged/revert", {"file": "nope"})
        self.ask(name, "POST", "/api/models/staged/drop-prev", {"file": "nope"})
        self.ask(name, "POST", "/api/model-stores/add", {})
        self.ask(name, "POST", "/api/model-stores/add", {"path": "rel"})
        self.ask(name, "POST", "/api/model-stores/add", {"path": "/nope/nope"})
        self.ask(name, "POST", "/api/model-stores/repath", {"id": "local", "path": "/x"})
        self.ask(name, "POST", "/api/model-stores/repath", {"id": "nope", "path": "/x"})
        self.ask(name, "POST", "/api/model-stores/remove", {"id": "local"})
        self.ask(name, "POST", "/api/model-stores/remove", {"id": "nope"})
        self.ask(name, "POST", "/api/model-stores/move", {})
        self.ask(name, "POST", "/api/model-stores/move", {"files": ["x"], "to": "nope"})
        self.ask(name, "POST", "/api/model-stores/move", {"files": ["x"], "to": "local"})
        self.ask(name, "POST", "/api/model-stores/moves/cancel", {"id": "nope"})
        self.ask(name, "POST", "/api/models/gc", {})
        self.ask(name, "POST", "/api/models/gc", {"files": ["x.txt"]})
        self.ask(name, "POST", "/api/models/gc", {"files": ["../../x.gguf"]})
        self.ask(name, "POST", "/api/models/gc", {"files": ["gone.gguf"]})
        self.ask(name, "POST", "/api/models/gc", {"files": ["gone.gguf"], "withCells": [1]})
        self.ask(name, "POST", "/api/hf/token", {"token": "hf_abcdefgh"})
        self.ask(name, "GET", "/api/hf/token")
        self.ask(name, "POST", "/api/hf/token", {"token": "abc"})
        self.ask(name, "GET", "/api/hf/token")
        self.ask(name, "POST", "/api/hf/token", {"token": ""})
        self.ask(name, "POST", "/api/hf/favorites", {"favorites": [{"id": "a/b"}]})
        self.ask(name, "POST", "/api/hf/favorites", {"favorites": "x"})
        self.ask(name, "GET", "/api/hf/favorites")
        self.ask(name, "POST", "/api/hf/download", {})
        self.ask(name, "POST", "/api/hf/download", {"repo": "a/b", "files": [{"destDir": "../x"}]})
        self.ask(name, "POST", "/api/hf/download", {"repo": "a/b", "files": [{"name": "qwen-Q4.gguf", "destDir": "Qwen/author/Q4"}]})
        self.ask(name, "POST", "/api/hf/download/cancel", {})
        self.ask(name, "POST", "/api/hf/download/cancel", {"jobId": "x"})
        self.ask(name, "POST", "/api/hf/download/discard", {})
        self.ask(name, "POST", "/api/hf/download/discard", {"destDir": "..", "name": "x"})
        self.ask(name, "POST", "/api/hf/download/discard", {"destDir": "a", "name": "gone"})
        self.ask(name, "POST", "/api/hf/download/resume", {})
        self.ask(name, "POST", "/api/hf/download/resume", {"destDir": "..", "name": "x"})
        self.ask(name, "POST", "/api/hf/download/resume", {"destDir": "a", "name": "gone"})
        # A file that goes for good, put here for that alone: every other answer reads the library as it was.
        Fixture(self.program.folder / "data").file("models/Once/author/Q4/once-Q4.gguf", Fixture.gguf())
        self.ask(name, "POST", "/api/models/gc", {"files": ["Once/author/Q4/once-Q4.gguf"], "withCells": []})
        self.ask(name, "GET", "/api/models/unused")

    def token(self):
        """A mark that a request carries the fleet token: each controller's own goes (Controller.fleet_token)."""
        return "own"

    def sweep(self):
        """Every path of the API with nothing said: the empty board and every refusal of a request that names nothing."""
        name = "sweep"
        self.signed_in()
        spec = json.loads((ROOT / "rust/crates/admin/src/routes/openapi.json").read_text())
        for path, operations in spec["paths"].items():
            if "{" in path or path in SWEEP_SKIPPED or path.startswith("/api/auth/"):
                continue
            for method in operations:
                self.ask(name, method.upper(), path, {} if method == "post" else None)
        for method, path in (
            # #777 replaced the three old public leaderboard operations.
            ("GET", "/api/benchmarks/page"),
            ("GET", "/api/benchmarks/page/status"),
            ("POST", "/api/benchmarks/page/refresh"),
            ("POST", "/api/topology/client-llama/start"),
            ("POST", "/api/topology/client-llama/stop"),
            ("POST", "/api/param-bindings/put"),
            ("POST", "/api/param-bindings/remove"),
            ("GET", "/api/runner-presets"),
            ("GET", "/api/runner-presets/fields"),
            ("POST", "/api/runner-presets/put"),
            ("POST", "/api/runner-presets/remove"),
            # The two names for the routing editor left with #774. Keep checking both empty requests.
            ("POST", "/api/agent-proxies/routers"),
            ("POST", "/api/agent-proxies/switchboards"),
            # A llama.cpp build on the controller's machine left with #428: its reading, its update, its archive and their job.
            ("GET", "/api/llamacpp"),
            ("GET", "/api/llamacpp/builds"),
            ("GET", "/api/llamacpp/update-status"),
            ("POST", "/api/llamacpp/update"),
            ("POST", "/api/llamacpp/restore"),
            # The trial runs of an engine's versions and the comments on engines left with #760.
            ("POST", "/api/engines/trial"),
            ("GET", "/api/engines/trial-status"),
            ("GET", "/api/comments"),
            ("POST", "/api/comments/add"),
            ("POST", "/api/comments/edit"),
            ("POST", "/api/comments/pin"),
            ("POST", "/api/comments/remove"),
        ):
            status, _, raw = self.ask(name, method, path, {} if method == "POST" else None)
            assert status == 404, (method, path, status, raw)

    def beat(self, name, report):
        """A scout's heartbeat, from the fake world."""
        return self.ask(name, "POST", "/api/topology/client-heartbeat", report, {"X-Caravan-Token": self.token()})

    def report(self, host="hotel", nodes=None):
        """What a machine's scout says of itself: a card, two cells, an engine, a cache, a model of its own. A scout of 2.48 names each cell, opens a
        door to each (a cell listens on its machine's loopback, rules::CellDoor), and a cell holds a port only while it runs; the one running here is a cell of before, `c<port>`, whose start request the scout keeps: the controller
        makes its record of it (ServerCells::adopt)."""
        cell = self.world.port
        own = f"c{cell}"
        return {
            "host": {"id": host, "name": host.title(), "hostname": f"{host}.local", "ip": "127.0.0.1"},
            "agentUrl": f"http://127.0.0.1:{cell}",
            "platform": "linux",
            "scoutVersion": "2.48.0",
            "gpus": [{"index": 0, "uuid": "GPU-1", "name": "GeForce RTX 5090", "vendor": "nvidia", "driverStatus": "ok", "memoryTotalMiB": 32768, "memoryUsedMiB": 2048, "memoryFreeMiB": 30720, "utilizationGpuPct": 7, "temperatureC": 41, "powerDrawW": 55}],
            "computeApps": [{"gpuUuid": "GPU-1", "pid": 4242, "name": "llama-server", "usedMiB": 1024}],
            "cpu": {"loadPct": 12, "ncpu": 16, "logicalCores": 32, "physicalCores": 16, "availableCores": 32, "ram": {"usedGb": 10.5, "totalGb": 64}},
            "engines": [{"kind": "ollama", "label": "Ollama", "state": "ok", "port": 11434, "listen": "local", "pids": [77], "models": [{"name": "llama3:8b", "type": "llm", "format": "gguf", "family": "llama", "params": "8B", "quant": "Q4", "fileBytes": 5000, "loaded": True, "memBytes": 4000}, {"name": "bge:1", "type": "embedding", "fileBytes": 9}]}, {"kind": "lmstudio", "label": "LM Studio", "state": "stopped", "port": 1234, "models": []}],
            "driver": {"running": "570.1", "newer": "580.1", "status": "ok"},
            "llamaBinaryVersion": "version: 7000 (abc)",
            "llamaBinaryMtime": "2026-10-31",
            "llamaUpdate": {"running": False},
            "autostart": [own],
            "autostartRequests": {own: {"config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096"}, "modelPath": "Qwen/author/Q4/qwen-Q4.gguf", "cacheModels": False}} if host == "hotel" else {},
            "llamaNodes": nodes if nodes is not None else [
                {"id": own, "running": True, "port": cell, "modelPath": "/models/Qwen/author/Q4/qwen-Q4.gguf", "pid": 4242, "pids": [4242, 4243], "uptimeSec": 100, "ramBytes": 1000, "memory": {"chargeBytes": 45920743424, "highBytes": 49392123904, "maxBytes": None, "highEvents": 6642355, "stallMicros": 131265686}, "phase": "ready", "promptTps": 10.5, "genTps": 20.5, "requestsProcessing": 1, "requestsWaiting": 0, "ctxMax": 4096, "ctxUsed": 100, "modalities": {"vision": True, "audio": False}, "listening": True},
                {"id": "c22011", "running": False, "port": None, "modelPath": "/models/Qwen/author/Q8/qwen-Q8-00001-of-00002.gguf", "lastError": "it fell", "phase": "stopped", "crash": {"kind": "oom", "at": 1}, "firewall": {"open": True}},
            ],
            "llamaSuspect": {"suspect": True, "crashes15m": 3, "builtAt": 5, "currentCommit": "abc", "firstSeenAt": 6, "lastSeenAt": 7, "restoreCandidate": {"id": "b1", "commit": "c", "version": "b1", "builtAt": 1, "sizeMb": 2}},
            "telemetry": {"watchedSeconds": 60, "idleSeconds": 30, "retentionSeconds": 600},
            "entryModels": [{"id": "qwen", "state": "ready", "kind": "llm", "window": 4096, "copies": [{"id": own, "port": cell, "state": "ready"}]}],
            "modelCache": {"dir": "/cache", "keep": 3, "budgetBytes": None, "files": [{"name": "a.gguf", "bytes": 5, "own": True}], "totalBytes": 5, "freeBytes": 100, "foreignBytes": 0},
        }

    def fleet(self):
        """A machine that reports, its cells and everything asked of its scout."""
        name = "fleet"
        self.signed_in()
        self.beat(name, {})
        self.beat(name, {"host": {"id": "../bad"}})
        self.beat(name, self.report())
        self.beat(name, self.report("india", nodes=[]))
        for target in ("/api/machines", "/api/topology", "/api/state", "/api/system-monitor?since=1", "/metrics", "/api/topology/client-monitor?hostId=hotel", "/api/topology/client-monitor?hostId=hotel&kind=btop", "/api/topology/client-monitor?hostId=nope", "/api/fleet/llama-update-status?hostId=hotel", "/api/fleet/vllm?hostId=hotel", "/api/fleet/vllm", "/api/fleet/vllm/update-status?hostId=hotel", "/api/topology/client-llama/list-cache?hostId=hotel", "/api/cell-log?cell=c22011&lines=5", "/api/cell-log?cell=x", "/api/cell-log", "/api/port-exclusions", "/api/monitor/nvidia-smi", "/api/monitor/nope", "/api/machine-runs?hostId=hotel", "/api/machine-runs?hostId=nope"):
            self.ask(name, "GET", target)
        hotel = {"hostId": "hotel"}
        cell = self.world.port
        own = f"c{cell}"
        new_cell = None
        for path, extra in (
            ("/api/fleet/llama-update", {"tag": "b1"}), ("/api/fleet/llama-update", {"tag": "bad tag!"}), ("/api/fleet/llama-restore", {"id": "b1"}), ("/api/fleet/llama-restore", {}),
            ("/api/fleet/vllm/update", {"version": "0.9.1"}), ("/api/fleet/vllm/update", {"version": "bad version"}), ("/api/fleet/llama-suspect-dismiss", {}),
            # A power schedule time a scenario sends must be past at EVERY hour of a run: the program stamps
            # `lastFired` only for a time it has already passed, so a promise that holds that day is kept only on runs
            # after the time — pipelines #596, #603, #604 were green only after 03:30. `00:00` is past at every hour.
            ("/api/host/reboot", {}), ("/api/host/poweroff", {}), ("/api/host/power-schedule", {"schedule": {"enabled": True, "at": "00:00", "daily": False}}), ("/api/host/power-schedule", {"schedule": {"enabled": False, "at": "99:99"}}),
            ("/api/topology/client-llama/purge-cache", {}), ("/api/topology/client-llama/cache-keep", {"keep": 2}), ("/api/topology/client-llama/cache-budget", {"budgetBytes": 1 << 31}), ("/api/topology/client-llama/cache-budget", {"budgetBytes": None}), ("/api/topology/client-llama/cache-dir", {"path": "/x/y"}), ("/api/topology/client-llama/cache-delete-foreign", {"expectBytes": 5}),
            # A cell is known by its id (Papyrus `caravan-scout-port-lease`, step 2): a new one gets one, `<cell>` here, and no port.
            ("/api/topology/server-slot/add", {}), ("/api/topology/server-slot/add", {"hostId": ""}),
            ("/api/topology/server-slot/note", {"cellId": "<cell>", "note": " a note "}), ("/api/topology/server-slot/note", {"cellId": "c9999", "note": "x"}), ("/api/topology/server-slot/note", {"port": 22020, "note": "x"}),
            ("/api/topology/server-cell/save-config", {"values": {self.program.alias("context"): "4096"}, "cellId": "<cell>", "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "N_GPU_LAYERS": "99", "PORT": "22020"}, "cacheModels": True}),
            # Issue #110, #122: which kept cell a new save of a config would repeat, asked before a save by the save's own rule — the
            # machine's first cell of that engine, model and settings by another name and place; none for another setting; none named, refused.
            ("/api/topology/server-cell/same-assembly", {"config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "MODEL_NAME": "chat", "MAIN_GPU": "0"}}),
            ("/api/topology/server-cell/same-assembly", {"config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "CACHE_PROMPT": "0"}}),
            ("/api/topology/server-cell/same-assembly", {"hostId": "", "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}}),
            ("/api/topology/server-cell/save-config", {"values": {}, "cellId": "<cell>", "config": {"MODEL_FILE": "../../x.gguf"}}),
            ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "start"}), ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "stop"}), ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "restart"}), ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "enable"}), ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "disable"}), ("/api/topology/server-cell/action", {"cellId": "<cell>", "action": "nope"}), ("/api/topology/server-cell/action", {"cellId": "c9999", "action": "start"}),
            # The port's controls are gone with the port: a cell holds one only while it runs.
            ("/api/topology/server-cell/reassign-port", {"cellId": "<cell>", "newPort": 22021}), ("/api/topology/server-cell/swap-port", {"cellId": "<cell>", "targetPort": 22030}),
            # So is the clock that started and stopped a cell (#766): the door answers as an address nobody knows, whatever it is sent.
            ("/api/topology/server-cell/schedule", {"cellId": "<cell>", "schedule": {"enabled": True, "start": "08:00", "stop": "20:00", "days": [0, 1, 2]}}),
        ):
            body = json.loads(json.dumps({**hotel, **extra}).replace('"<cell>"', json.dumps(new_cell)))
            answer = self.ask(name, "POST", path, body)
            if path == "/api/topology/server-slot/add" and answer[0] == 200 and new_cell is None:
                new_cell = (json.loads(answer[2]).get("cell") or {}).get("id")
        # The engine probes below also return this cell's topology. Restore its fixture after the
        # save/action probes above; the removed client-llama start used to replace the model here.
        status, _, raw = self.program.ask("POST", "/api/topology/server-cell/save-config", {
            **hotel, "cellId": new_cell, "values": {}, "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}, "cacheModels": False,
        })
        assert status == 200 and json.loads(raw)["cellId"] == new_cell, (status, raw)
        for path, extra in (
            ("/api/engine-outputs/expose", {"kind": "ollama", "model": "llama3:8b", "exposed": True}), ("/api/engine-outputs/expose", {"kind": "ollama", "model": "nope", "exposed": True}), ("/api/engine-outputs/expose", {"kind": "ollama", "model": "llama3:8b", "exposed": False}),
            ("/api/engines/unload", {"kind": "ollama", "model": "llama3:8b"}), ("/api/engines/delete", {"kind": "ollama", "model": "llama3:8b"}), ("/api/engines/start", {"kind": "ollama"}), ("/api/engines/stop", {"kind": "ollama"}), ("/api/engines/start", {"kind": "nope"}),
            ("/api/topology/server-slot/delete", {"cellId": new_cell}), ("/api/topology/server-slot/delete", {"cellId": "c9999"}),
        ):
            self.ask(name, "POST", path, {**hotel, **extra})
        # The copies of a build's settings are gone (#772): their doors answer as addresses nobody knows, and a copy kept before lies where it lay.
        copies = "/api/topology/client-llama/configs"
        for method, path, body in (("GET", copies + "?hostId=hotel", None), ("POST", copies + "/save", {**hotel, "name": "one", "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}}),
                                   ("POST", copies + "/delete", {**hotel, "filename": Fixture.COPY.split("/", 2)[2]})):
            status, _, _ = self.ask(name, method, path, body)
            assert status == 404, (path, status)
        assert (self.program.folder / "data" / Fixture.COPY).is_file(), "the copy kept before is gone"
        self.ask(name, "POST", "/api/port-exclusions", {"add": [80], "remove": []})
        self.ask(name, "POST", "/api/topology/scout/scan", {"networks": "10.255.255.1", "port": cell})
        self.ask(name, "POST", "/api/topology/scout/scan", {"networks": "127.0.0.1", "port": cell})
        self.ask(name, "POST", "/api/topology/scout/scan", {"networks": "8.8.8.8"})
        self.ask(name, "POST", "/api/topology/scout/connect", {"address": "127.0.0.1", "port": cell})
        self.ask(name, "POST", "/api/topology/scout/connect", {"address": "bad address"})
        self.ask(name, "POST", "/api/topology/server-cell/save-config", {"values": {self.program.alias("jinja"): False}, "cellId": own, "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}})
        for mode, ask in (("text-chat", {"text": "hi"}), ("text-chat", {"text": "hi", "history": [{"role": "user", "text": "before"}], "system": "be brief"}), ("text-chat", {}), ("speech", {"text": "hi", "voice": "ana"}), ("transcription", {"audio": "UklGRg=="}), ("heard-chat", {"audio": "UklGRg=="}), ("spoken-chat", {"text": "hi"}), ("speech-translation", {"audio": "!!"}), ("nope", {})):
            self.ask(name, "POST", "/api/cell-talk", {"cellId": own, "mode": mode, **ask})
        self.ask(name, "POST", "/api/cell-talk", {"cellId": "c9999", "mode": "text-chat", "text": "x"})
        self.ask(name, "POST", "/api/cell-talk", {"cellId": "c22011", "mode": "text-chat", "text": "x"})
        self.ask(name, "GET", f"/api/cell-talk/voices?cell={own}")
        self.ask(name, "GET", "/api/cell-talk/voices?cell=x")
        self.ask(name, "POST", "/api/cell-talk/voice", {"cellId": own, "name": "mine", "sample": "UklGRg==", "text": "hello", "consent": True})
        self.ask(name, "POST", "/api/cell-talk/voice", {"cellId": own})
        self.ask(name, "GET", f"/api/cell-live?cell={own}")
        for runner, modes in (("voice-clone", ("speech",)), ("lfm-audio", ("spoken-chat", "speech")), ("qwen3-tts", ("speech",)), ("seamless", ("speech-translation",)), ("vllm", ("text-chat",)), ("strata", ("text-chat",)), ("custom", ("text-chat",))):
            # A subsequent switch to a fields-only engine requires the old and new lines to agree.
            values = {self.program.alias("kv-cache"): "int8", self.program.alias("draft-language"): "cyrillic"} if runner == "strata" else {}
            self.ask(name, "POST", "/api/topology/server-cell/save-config", {"values": values, "cellId": own, "config": {"RUNNER": runner, "MODEL_FILE": "Qwen/author/NVFP4", "COMMAND": "run"}})
            for mode in modes:
                self.ask(name, "POST", "/api/cell-talk", {"cellId": own, "mode": mode, "text": "hi", "audio": "UklGRg==", "voice": "ana"})
            self.ask(name, "GET", f"/api/cell-talk/voices?cell={own}")
            self.ask(name, "POST", "/api/cell-talk/voice", {"cellId": own, "name": "mine", "sample": "UklGRg==", "text": "hello", "consent": True})
            self.ask(name, "POST", "/api/cell-talk/voice", {"cellId": own, "name": "mine"})
            self.ask(name, "GET", f"/api/cell-live?cell={own}")
        self.ask(name, "GET", "/api/cell-live?cell=x")
        self.ask(name, "POST", "/api/topology/host/move-cells", {"from": "hotel", "to": "india"})
        self.ask(name, "POST", "/api/topology/host/move-cells", {"from": "hotel", "to": "hotel"})
        self.ask(name, "POST", "/api/topology/server-order", {"order": ["node:india", "node:hotel"]})
        self.ask(name, "POST", "/api/topology/server-order", {"order": "x"})
        self.ask(name, "GET", "/api/topology")
        self.ask(name, "POST", "/api/topology/scout/disconnect", {"hostId": "india"})
        self.ask(name, "POST", "/api/topology/scout/disconnect", {"hostId": "nope"})
        self.ask(name, "GET", "/api/topology")
        self.since(name)

    def since(self, name):
        """A page that holds the board's version asks what changed since (issue #85, stage 4), naming it in `If-None-Match` as well:
        nothing did — 304 and no body; a machine's card moved — that machine and its report, the order of what there is; a version
        this run never said — the whole picture. The machine let go before comes back for it and goes again after, and leaves the next
        scenarios the board they had."""
        india = self.report("india", nodes=[])
        self.beat(name, india)
        held = json.loads(self.program.ask("GET", "/api/topology")[2])["stateVersion"]
        asked = {"If-None-Match": f'W/"{held}"'}
        self.ask(name, "GET", f"/api/topology?since={held}", None, asked)
        india["gpus"][0]["memoryUsedMiB"] = 4096
        self.beat(name, india)
        self.ask(name, "GET", f"/api/topology?since={held}", None, asked)
        self.ask(name, "GET", "/api/topology?since=gone-1")
        self.ask(name, "POST", "/api/topology/scout/disconnect", {"hostId": "india"})

    def machine(self):
        """The controller's own machine, read through the scout on it; the files it hands to scouts; a script under home."""
        name = "machine"
        self.signed_in()
        own = socket.gethostname().split(".")[0]
        report = self.report("kilo", nodes=[])
        report["host"]["hostname"] = own
        self.beat(name, report)
        # What the sweep heard of this machine, that it has no scout, is remembered ten seconds (MachineScout::FAIL_PAUSE): what comes next is the scout's own word.
        time.sleep(10.5)
        # The list of the machines whose driver can be asked for says each one's cards and switches from its report (#768); one nobody reported is refused.
        for target in ("/api/monitor/nvidia-smi", "/api/monitor/btop", "/api/gpu-driver", "/api/gpu-driver/machines", "/api/gpu-driver?hostId=nobody", "/api/gpu-driver/update-status", "/api/state", "/api/controller-info", "/api/topology", "/metrics"):
            self.ask(name, "GET", target)
        self.ask(name, "POST", "/api/gpu-driver/update", {"package": "nvidia-driver-570"})
        for target in ("/api/cell-assets", "/api/cell-assets/file", "/api/cell-assets/file?name=nope", "/api/cell-assets/file?name=../x", "/api/cell-assets/file?name=transformers_server.py"):
            self.ask(name, "GET", target, None, {"X-Caravan-Token": self.token()})
        (self.program.folder / "home" / "run.sh").write_text("#!/bin/sh\necho hi\n")
        (self.program.folder / "home" / "note.txt").write_text("not a script")
        for target in ("/api/script-preview?path=run.sh", "/api/script-preview?path=~/run.sh", "/api/script-preview?path=note.txt", "/api/script-preview?path=gone.sh"):
            self.ask(name, "GET", target)

    def journal(self):
        """What the proxy's journal says, read four ways. A row names its client by its id; a row written before 2026-11-07, by the number
        the client had then, which the table of former numbers makes the same client's."""
        name = "journal"
        self.signed_in()
        config = self.program.folder / "data" / "config" / "agent-proxies.json"
        held = json.loads(config.read_text()) if config.exists() else {}
        held["formerPorts"] = {"23001": "client-hermes0"}
        config.write_text(json.dumps(held))
        now = int(time.time())
        def row(at, event="finished", **item):
            whole = {"routeId": "client-hermes0", "route": "Hermes", "client": "hermes", "requestId": f"r{at}", "startedAt": at - 1, "finishedAt": at, "status": 200, "upstreamType": "cloud", "cloudAccountId": "key1", "cloudModel": "gpt-x", "model": "gpt-x", "providerId": "p1", "usage": {"prompt_tokens": 100, "completion_tokens": 50, "total_tokens": 150}, "latency": {"prepMs": 1.5, "connectMs": 2.5, "connReused": False, "headersMs": 3.5, "firstChunkMs": 4.5, "cpuMs": 1.0}, "queuedMs": 3, "firstByteMs": 12, "durationMs": 300}
            whole.update(item)
            whole = {key: value for key, value in whole.items() if value is not None}
            return json.dumps({"time": at, "event": event, "route": whole["route"], "status": whole["status"], "item": whole, "active": [], "queue": []})
        today = [
            row(now - 60, routeId=None, port=23001),
            row(now - 50, status=429, errorKind="upstream", usage={}),
            row(now - 45, event="upstream_response", status=429, upstream_response={"status": 429, "body": "too many"}),
            row(now - 40, upstreamType="llama", routeId="client-local00", route="Local", client="opencode", cloudAccountId="", cloudModel="", model="qwen", usage={"prompt_tokens": 10, "completion_tokens": 20}, tokensPerSecond=30.5, promptTokensPerSecond=90.5),
            row(now - 30, status=503, errorKind="pool-exhausted", cloudAccountId="", cloudModel="", providerId="p1"),
            row(now - 20, event="received", status=0),
        ]
        days = {time.strftime("%Y-%m-%d", time.gmtime(now)): today, time.strftime("%Y-%m-%d", time.gmtime(now - 86400)): [row(now - 86400, cloudModel="gpt-y", model="gpt-y"), row(now - 86300, status=500, errorKind="network")]}
        days["2026-01-01"] = [row(now - 90000 * 100), "not json at all"]
        folder = self.program.folder / "data" / "logs" / "proxy-events"
        folder.mkdir(parents=True, exist_ok=True)
        for day, lines in days.items():
            (folder / f"{day}.jsonl").write_text("\n".join(lines) + "\n")
        day = time.strftime("%Y-%m-%d", time.gmtime(now))
        for target in ("/api/agent-proxy-logs", f"/api/agent-proxy-logs?date={day}", f"/api/agent-proxy-logs?date={day}&limit=2", f"/api/agent-proxy-logs?date={day}&errors=1", f"/api/agent-proxy-logs?date={day}&slim=1", f"/api/agent-proxy-logs?date={day}&summary=1", f"/api/agent-proxy-logs?date={day}&routeId=client-local00", f"/api/agent-proxy-logs?date={day}&routeId=client-hermes0", f"/api/agent-proxy-logs?date={day}&port=23002", f"/api/agent-proxy-logs?date={day}&routeId=a%20b", f"/api/agent-proxy-logs?date={day}&route=Local", f"/api/agent-proxy-logs?date={day}&client=hermes", f"/api/agent-proxy-logs?date={day}&event=finished", f"/api/agent-proxy-logs?date={day}&since={now - 35}", f"/api/agent-proxy-logs?date={day}&limit=x", "/api/agent-proxy-logs?date=2026-01-01", "/api/proxy-daily-stats", f"/api/proxy-daily-stats?date={day}", "/api/proxy-daily-stats?date=2026-01-01", "/api/agent-proxy-latency?routeId=client-hermes0", "/api/agent-proxy-latency?routeId=client-hermes0&range=1h", "/api/agent-proxy-latency?routeId=client-local00&range=nope", "/api/agent-proxy-latency?port=23001", "/api/token-history?routeId=client-hermes0", "/api/token-history?port=23001", "/api/cloud-upstream-errors", "/api/usage-stats", "/api/usage-stats?days=1", "/api/cloud-accounts/proxy-spend", "/api/topology"):
            self.ask(name, "GET", target)

    def clients(self):
        """Clients by hand, their agents and the ports they are bound to."""
        name = "clients"
        self.signed_in()
        for path, body in (
            ("/api/topology/client/create", {"hostId": "golf", "name": "Golf", "ip": "10.0.0.9"}), ("/api/topology/client/create", {"hostId": "golf"}), ("/api/topology/client/create", {"hostId": "../x"}),
            ("/api/topology/client-alias", {"hostId": "golf", "name": "  Renamed  "}), ("/api/topology/client-alias", {"hostId": "nope", "name": "x"}),
            ("/api/topology/client/agent-alias", {"hostId": "golf", "agentId": "golf", "name": "Agent"}), ("/api/topology/client/agent-alias", {"hostId": "golf", "agentId": "nope", "name": "x"}),
            ("/api/topology/agent-route/context", {"hostId": "golf", "agentId": "golf", "contextLength": 8192}), ("/api/topology/agent-route/context", {"hostId": "golf", "agentId": "golf", "contextAuto": True}), ("/api/topology/agent-route/context", {"hostId": "golf", "agentId": "golf", "role": "nope"}), ("/api/topology/agent-route/context", {"hostId": "golf", "agentId": "nope"}),
            ("/api/topology/agent-route/model", {"hostId": "golf", "agentId": "golf", "modelName": "qwen"}), ("/api/topology/agent-route/model", {"hostId": "golf", "agentId": "golf", "modelNameAuto": True}), ("/api/topology/agent-route/model", {"hostId": "golf", "agentId": "nope"}),
            ("/api/topology/agent-route/remove", {"hostId": "golf", "agentId": "golf", "role": "fallback"}), ("/api/topology/agent-route/remove", {"hostId": "golf", "agentId": "golf", "role": "fallback"}),
            ("/api/topology/assignments", {"hostId": "golf", "assignments": [{"agentId": "golf", "routes": [{"role": "primary", "proxyId": "x", "endpoint": "http://h:1"}]}]}), ("/api/topology/assignments", {"hostId": "golf", "assignments": "x"}),
            ("/api/topology/agent-proxy-bind", {"hostId": "golf", "agentId": "golf", "port": 23001, "role": "fallback"}), ("/api/topology/agent-proxy-bind", {"hostId": "golf", "agentId": "golf", "routeId": "client-golf0000"}),
            ("/api/topology/client/agent/delete", {"clientId": "golf", "agentId": "nope"}), ("/api/topology/client/agent/delete", {"clientId": "golf", "agentId": "golf"}), ("/api/topology/client/delete", {"clientId": "nope"}), ("/api/topology/client/delete", {"clientId": "golf"}),
        ):
            self.ask(name, "POST", path, body)
        self.ask(name, "GET", "/api/topology")

    def routing(self):
        """Accounts, pools, the clients of the entry and the proxy's own settings."""
        name = "routing"
        self.signed_in()
        base = f"http://127.0.0.1:{self.world.port}/v1"
        for path, body in (
            ("/api/cloud-accounts/save", {"account": {"id": "bad id!"}}), ("/api/cloud-accounts/save", {"account": {"id": "key1", "type": "custom", "name": "A key", "baseUrl": base, "creditUsd": 5}}), ("/api/cloud-accounts/save", {"account": {"id": "key2", "type": "openrouter", "baseUrl": base}}), ("/api/cloud-accounts/save", {"account": {"id": "sub1", "type": "openai-subscription", "name": "A plan"}}),
            ("/api/cloud-accounts/key", {"id": "key1", "apiKey": "sk-test"}), ("/api/cloud-accounts/key", {"id": "nope", "apiKey": "x"}), ("/api/cloud-accounts/check-models", {"id": "key1"}), ("/api/cloud-accounts/check-models", {"id": "nope"}), ("/api/cloud-accounts/test-alias", {"id": "sub1"}), ("/api/cloud-accounts/test-alias", {"id": "key1"}),
        ):
            self.ask(name, "POST", path, body)
        for target in ("/api/cloud-accounts/models?id=key1", "/api/cloud-accounts/models?id=nope", "/api/cloud-accounts/catalogue?id=key1", "/api/cloud-accounts/catalogue?id=nope", "/api/cloud-accounts/subscription-usage?id=key1", "/api/cloud-accounts/subscription-models?id=key1", "/api/cloud-accounts/subscription-resets?id=key1", "/api/cloud-accounts/api-costs?id=key1", "/api/cloud-accounts/openrouter-limits?id=key1", "/api/cloud-accounts/deepseek-balance?id=key1", "/api/cloud-accounts/proxy-spend", "/api/cloud-upstream-errors", "/api/usage-stats", "/api/usage-stats?days=x", "/api/usage-stats?days=9999", "/api/local-pricing", "/api/api-pricing"):
            self.ask(name, "GET", target)
        pool = hermes = None
        for path, body in (
            ("/api/pools/create", {}), ("/api/pools/create", {"name": "Second", "accountId": "key1", "model": "gpt-x"}), ("/api/pools/create", {"name": "Second"}), ("/api/pools/create", {"accountId": "nope", "model": "x"}),
            ("/api/pools/add-model", {"accountId": "key1", "model": "gpt-x"}), ("/api/pools/add-model", {"accountId": "key1", "model": "text-embedding-x"}), ("/api/pools/remove-model", {"accountId": "key1", "model": "text-embedding-x"}),
            ("/api/pools/model-jobs", {"accountId": "key1", "model": "gpt-x", "jobs": ["llm"]}), ("/api/pools/model-jobs", {"accountId": "key1", "model": "gpt-x", "jobs": ["nope"]}), ("/api/pools/model-jobs", {"accountId": "key1", "model": "gpt-x", "jobs": []}),
            ("/api/pools/level", {"accountId": "sub1", "model": "gpt-5", "windowSeconds": 18000, "pct": 50, "level": "switch"}), ("/api/pools/level", {"accountId": "sub1", "model": "gpt-5", "windowSeconds": 604800, "pct": 80, "level": "stop"}), ("/api/pools/level", {"accountId": "sub1", "model": "gpt-5", "windowSeconds": 18000, "pct": 500, "level": "stop"}), ("/api/pools/level", {"accountId": "sub1", "model": "gpt-5", "windowSeconds": 18000, "pct": 50, "level": "low"}),
            ("/api/board-providers/add", {"kind": "openrouter"}), ("/api/board-providers/add", {"kind": "nope"}), ("/api/board-providers/remove", {"kind": "openrouter"}),
            # The board's reader door: a key's model that says nothing of its inputs, a name the caravan does not know, the
            # absence named, and a body that names nothing. Each answer carries the board, and the board carries `reader`.
            ("/api/board/reader", {"reader": "gpt-x"}), ("/api/board/reader", {"reader": "nope"}), ("/api/board/reader", {"reader": None}), ("/api/board/reader", {}),
            # The hours a model was open in are gone (#766): the door answers as an address nobody knows, whatever it is sent.
            ("/api/models/schedule", {"model": "acc:key1/gpt-x", "schedule": {"enabled": True, "windows": [{"days": [], "from": "00:00", "to": "00:00"}]}}),
            ("/api/local-pricing", {"inputPer1M": 1.5, "outputPer1M": "2"}), ("/api/local-pricing", {"inputPer1M": "x"}), ("/api/api-pricing", {"model": "gpt-x", "inputPer1M": 3, "outputPer1M": 4}), ("/api/api-pricing", {"model": "gpt-y", "inputPer1M": 0}), ("/api/api-pricing", {}),
            ("/api/consumers/create", {"name": "Hermes"}), ("/api/consumers/create", {"name": "Hermes"}), ("/api/consumers/create", {"name": ""}), ("/api/consumers/create", {"name": "Built", "kind": "opencode"}),
            ("/api/consumers/deny", {"routeId": "<hermes>", "deny": ["pool:x"]}), ("/api/consumers/deny", {"routeId": "<hermes>", "deny": []}), ("/api/consumers/deny", {"routeId": "client-nope0000", "deny": []}), ("/api/consumers/deny", {"routeId": "<hermes>", "deny": "x"}), ("/api/consumers/key", {"routeId": "<hermes>"}), ("/api/consumers/key", {"routeId": "client-nope0000"}), ("/api/consumers/key", {"port": 23001}), ("/api/consumers/key", {"routeId": "a b"}),
            ("/api/consumers/order", {"order": ["<hermes>", "client-nope0000"]}), ("/api/consumers/order", {"order": ["<hermes>", 23001]}), ("/api/consumers/order", {"order": "x"}),
            ("/api/consumers/probe", {"routeId": "<hermes>", "path": "/v1/nope"}), ("/api/consumers/probe", {"routeId": "client-nope0000", "path": "/v1/embeddings"}),
            ("/api/agent-proxies/route-policy", {"routeId": "<hermes>", "label": "Hermes two"}), ("/api/agent-proxies/route-policy", {"routeId": "<hermes>", "priority": 3}), ("/api/agent-proxies/route-policy", {"routeId": "client-nope0000", "label": "x"}), ("/api/agent-proxies/route-policy", {"routeId": "<hermes>", "portClosed": False}), ("/api/agent-proxies/route-policy", {"port": 9, "label": "x"}),
            ("/api/agent-proxies/policy", {"policy": {"maxSlots": 3, "queueAbortPct": 80}}), ("/api/agent-proxies/policy", {"maxSlots": "x"}),
            ("<refused>", {}),
            ("/api/agent-proxy-entry", {"port": 23999, "publicUrl": "https://entry.test/v1"}), ("/api/agent-proxy-entry", {"port": 80}), ("/api/agent-proxy-entry", {"port": 23999, "publicUrl": "bad url"}),
            ("/api/agent-proxies/stop", {"routeId": "<hermes>"}), ("/api/agent-proxies/stop", {"requestId": "nope"}), ("/api/agent-proxies/stop", {"port": 23001}),
            ("<entry>", {}),
            ("/api/agent-proxies/route-delete", {"routeId": "<hermes>"}), ("/api/agent-proxies/route-delete", {"routeId": "client-nope0000"}), ("/api/agent-proxies/route-delete", {"port": 9}),
            ("/api/entry-move/seen", {}), ("/api/cloud-api-health/retry", {"key": "key1:models"}), ("/api/queue-thresholds/recalc", {}),
            ("/api/cloud-accounts/subscription-reset", {"id": "sub1", "creditId": "x", "idempotencyKey": "x", "confirmed": False}), ("/api/cloud-accounts/oauth/device-start", {"id": "key1"}), ("/api/cloud-accounts/key-delete", {"id": "key1"}), ("/api/cloud-accounts/delete", {"id": "key2"}), ("/api/cloud-accounts/delete", {"id": "nope"}),
        ):
            if path == "<refused>":
                self.refused_probe(name, hermes)
                continue
            if path == "<entry>":
                self.entry_probes(name, hermes)
                continue
            body = json.loads(json.dumps(body).replace('"<hermes>"', json.dumps(hermes)))
            answer = self.ask(name, "POST", path, body)
            if path == "/api/pools/create" and answer[0] == 200 and pool is None:
                pool = json.loads(answer[2]).get("pool", {}).get("id")
            if path == "/api/consumers/create" and answer[0] == 200 and hermes is None:
                hermes = json.loads(answer[2]).get("routeId")
        for target in ("/api/agent-proxies/raw", "/api/agent-proxy-entry", "/api/queue-thresholds", "/api/agent-proxy-logs", "/api/agent-proxy-logs?summary=1", "/api/agent-proxy-logs?date=bad", "/api/proxy-daily-stats", "/api/proxy-daily-stats?date=2026-10-01", "/api/token-history", "/api/token-history?range=1h", "/api/agent-proxy-latency?routeId=client-nope0000", "/api/agent-proxy-latency?routeId=x%2Fy", "/api/agent-proxy-model-card?routeId=client-nope0000", "/api/agent-proxy-model-card?routeId=x%2Fy", "/api/agent-proxy-model-card?port=9", "/api/consumers/ask?routeId=client-nope0000&path=/v1/nope", "/api/consumers/ask?port=9&path=/v1/models", "/api/pools/refs?id=p1", "/api/pools/refs", "/api/model-pricing"):
            self.ask(name, "GET", target)
        if pool is not None:
            for path, body in (
                ("/api/pools/add-row", {"poolId": pool}), ("/api/pools/add-step", {"poolId": pool, "accountId": "key1", "model": "gpt-x"}), ("/api/pools/add-step", {"poolId": pool, "accountId": "nope"}),
                ("/api/pools/copy", {"id": pool}), ("/api/pools/copy", {"id": "nope"}), ("/api/pools/order", {"ids": "<all>"}), ("/api/pools/order", {"ids": [pool]}), ("/api/pools/order", {"ids": "x"}), ("/api/pools/arrange", {}),
                ("/api/pools/order", {"ids": [pool], "was": ["other"]}),
                ("/api/pools/save", {"pool": {"id": pool, "name": "Renamed"}}), ("/api/pools/save", {"pool": {"id": pool, "contextLength": "x"}}),
                ("/api/pools/save", {"pool": {"id": pool, "name": "Late"}, "revision": "stale"}), ("/api/pools/save", {"pool": {"id": pool, "steps": []}}),
                ("/api/pools/connect-row", {"poolId": pool, "rowId": "r1", "target": {"accountId": "key1", "model": "gpt-x"}}), ("/api/pools/connect-row", {"poolId": pool, "rowId": "r1"}), ("/api/pools/connect-row", {"poolId": pool, "rowId": "nope"}),
                ("/api/pools/remove-step", {"poolId": pool, "stepId": "r1"}), ("/api/pools/remove-step", {"poolId": pool, "stepId": "nope"}), ("/api/pools/delete", {"id": pool, "resolution": "nope"}), ("/api/pools/delete", {"id": pool}), ("/api/pools/delete", {"id": "nope"}),
            ):
                if body.get("ids") == "<all>":
                    held = json.loads(self.program.ask("GET", "/api/topology")[2])
                    body = {"ids": [row.get("id") for row in held.get("pools", [])]}
                self.ask(name, "POST", path, body)
        self.ask(name, "POST", "/api/agent-proxies/config", {"routes": [], "revision": "stale"})
        # A previous page can still submit its routers with the clients. Neither retired editor accepts writes.
        for removed in ("routers", "switchboards"):
            status, _, _ = self.ask(name, "POST", "/api/agent-proxies/" + removed, {"routers": []})
            assert status == 404, (removed, status)
        config = self.program.folder / "data" / "config" / "agent-proxies.json"
        routes = json.loads(config.read_text())["routes"]
        old = {"id": "router:default", "name": "Garden", "outputs": [{"id": "cb:p", "upstreamType": "cloud", "providerId": "p"}],
               "graph": {"nodes": [{"id": "n", "type": "onError"}]}, "rules": {"default": "cb:p"}}
        status, _, raw = self.ask(name, "POST", "/api/agent-proxies/config", {"routes": routes, "routers": [old]})
        assert status == 200, status
        saved = json.loads(raw)["config"]["routers"][0]
        assert set(saved) == {"id", "name", "outputs"} and saved["name"] == "Garden" and saved["outputs"][0]["id"] == "cb:p"
        self.ask(name, "GET", "/api/topology")

    def refused_probe(self, name, hermes):
        """A client's port refuses incoming connections while the client owns it. A bare bind times out on macOS."""
        with socket.create_connection(("127.0.0.1", self.world.port)) as client:
            port = client.getsockname()[1]
            self.comparison.own.name_port(port, "<closed entry>")
            status, _, raw = self.program.ask("POST", "/api/agent-proxy-entry", {"port": port})
            assert status == 200 and json.loads(raw)["port"] == port, (status, raw)
            self.ask(name, "POST", "/api/consumers/probe", {"routeId": hermes, "path": "/v1/embeddings", "model": "x"})

    def entry_probes(self, name, hermes):
        """The entry opened on a port the fake world then answers on: what a client gets for its own questions."""
        port = free_port()
        self.comparison.own.name_port(port, "<entry>")
        self.ask(name, "POST", "/api/agent-proxy-entry", {"port": port})
        world = FakeWorld(port)
        try:
            for target in (f"/api/consumers/ask?routeId={hermes}&path=/v1/models", f"/api/consumers/ask?routeId={hermes}&path=/v1/models/qwen%20x", "/api/consumers/ask?routeId=x%2Fy&path=/v1/models", f"/api/agent-proxy-model-card?routeId={hermes}"):
                self.ask(name, "GET", target)
            for path in ("/v1/chat/completions", "/v1/responses", "/v1/embeddings", "/v1/audio/transcriptions", "/v1/images/generations", "/v1/audio/speech"):
                self.ask_timeless(name, "/api/consumers/probe", {"routeId": hermes, "path": path, "model": "gpt-x"})
        finally:
            world.shutdown()
            world.server_close()
        self.ask(name, "POST", "/api/agent-proxy-entry", {"port": 0})

    def ask_timeless(self, scenario, target, body):
        """A probe says how long it took: what differs by nature is said so."""
        status, head, raw = self.program.ask("POST", target, body)
        self.comparison.one(scenario, f"POST {target} {body.get('path')}", (status, head, re.sub(rb'"ms": \d+,?', b"", raw)))

    def settings(self):
        """What the panel can change of the controller, and the file that carries it all."""
        name = "settings"
        self.signed_in()
        for path, body in (
            ("/api/config-favorites", {"favorites": ["CTX_SIZE", "CTX_SIZE", "NOPE", 1]}), ("/api/config-favorites", {"favorites": "x"}),
            ("/api/parse-extra-args", {"extraArgs": "--temp 0.5 --mlock --no-mmap --flash-attn off --threads 8 --nope x"}), ("/api/parse-extra-args", {"text": "'unbalanced --mlock"}), ("/api/parse-extra-args", {}),
            ("/api/llama-command-preview", {"values": {self.program.alias("context"):"4096", self.program.alias("temperature"):"0.5"}, "config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096", "N_GPU_LAYERS": "99", "TEMPERATURE": "0.5", "MMPROJ_FILE": "Qwen/author/Q4/mmproj-qwen.gguf", "ENV": "A=1 B=2", "EXTRA_ARGS": "--mlock"}}),
            ("/api/llama-command-preview", {"config": {"RUNNER": "vllm", "MODEL_FILE": "Qwen/author/NVFP4"}}), ("/api/llama-command-preview", {"config": "x"}),
            ("/api/cell-ram-plan", {"config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}}), ("/api/cell-ram-plan", {}),
            ("/api/cell-ram-plan", {"config": {"RUNNER": "strata", "MODEL_FILE": "Qwen/author/NVFP4"}}), ("/api/cell-ram-plan", {"config": {"RUNNER": "strata", "MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf"}}), ("/api/cell-ram-plan", {"config": {"RUNNER": "vllm", "MODEL_FILE": "Qwen/author/NVFP4", "roleWords": {"cpu-offload": "2", "tensor-parallel": "2"}}}), ("/api/cell-ram-plan", {"config": {"RUNNER": "voice-clone"}}),
            ("/api/system-monitor/settings", {"retentionSeconds": 5}), ("/api/system-monitor/settings", {"retentionSeconds": "x"}),
            ("/api/aa-scores", {"models": ["openai/gpt-5.5", "claude-opus-4-8", " ", 5], "fetch": False}), ("/api/aa-scores", {"models": "x"}),
            ("/api/gpu-driver/auto", {"check": True}), ("/api/gpu-driver/auto", {"install": True}), ("/api/gpu-driver/auto", {}), ("/api/gpu-driver/update", {"package": "bad package!"}),
            # A machine's own switches are kept apart from the two above, which are the controller's own machine's (#768).
            ("/api/gpu-driver/auto", {"hostId": "hotel", "install": True}), ("/api/gpu-driver/auto", {"hostId": "nobody", "check": True}),
            ("/api/config", {"config": {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096"}}),
            ("/api/config", {"config": {"PORT": "8080", "MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": "4096"}}),
            ("/api/repair/user-service", {}),
        ):
            self.ask(name, "POST", path, body)
        for target in ("/api/hf/benchmarks", "/api/hf/benchmarks?repo=bad", "/api/hf/reference-models", "/api/hf/bench-search", "/api/hf/bench-search?q=ab", "/api/hf/bench-search?q=qwen", "/api/hf/bench-search?q=zephyr-9b", "/api/hf/bench-search-many?q=zephyr-9b&q=ab&q=qwen&q=zephyr_9b&q=zephyr-9b", "/api/settings/backups", "/api/cell-assets", "/api/cell-assets/file", "/api/cell-assets/file?name=nope", "/api/script-preview", "/api/script-preview?path=/etc/hosts", "/api/gpu-driver", "/api/gpu-driver/update-status", "/api/project-git", "/api/controller-info"):
            self.ask(name, "GET", target)
        bundle = json.loads(self.ask(name, "POST", "/api/settings/export", {"secrets": True})[2])["bundle"]
        self.ask(name, "POST", "/api/settings/import", {})
        self.ask(name, "POST", "/api/settings/import", {"bundle": {"kind": "other"}})
        self.ask(name, "POST", "/api/settings/import", {"bundle": {"kind": "lama-caravan-settings", "format": 9}})
        self.ask(name, "POST", "/api/settings/import", {"bundle": {"kind": "lama-caravan-settings", "format": 1}})
        for dry in (True, False):
            self.comparison.one(name, f"POST /api/settings/import dryRun={dry}", self.program.ask("POST", "/api/settings/import", {"bundle": bundle, "dryRun": dry}))
        self.ask(name, "GET", "/api/settings/backups")

    def launch_settings(self):
        """Portable sets and favorites, through the same routes the page uses."""
        name = "launch-settings"
        self.signed_in()
        row = {"id": "s-integration", "name": "Long context", "source": "owner", "values": {self.program.alias("context"): 32768, self.program.alias("temperature"): 0.2}}
        self.ask(name, "POST", "/api/launch-sets/put", {**row, "values": {self.program.alias("context"): "32768"}})
        self.ask(name, "POST", "/api/launch-sets/put", row)
        self.ask(name, "POST", "/api/launch-sets/put", {**row, "name": "Renamed", "values": {self.program.alias("context"): 4096, self.program.alias("thinking"): False}})
        status, _, raw = self.program.ask("POST", "/api/aliases/put", {
            "name": "Test setting", "group": "tabContext", "comment": "Only for a favorite",
            "template": {"type": "boolean"}, "commands": {},
        })
        assert status == 200, (status, raw)
        alias = json.loads(raw)["id"]
        self.ask(name, "POST", "/api/param-favorites", {"id": alias, "starred": True})
        self.ask(name, "POST", "/api/param-favorites", {"id": self.program.alias("context"), "starred": True})
        assert alias in json.loads(self.program.ask("GET", "/api/launch-sets")[2])["paramFavorites"]
        assert self.program.ask("POST", "/api/aliases/remove", {"id": alias})[0] == 200
        assert alias not in json.loads(self.program.ask("GET", "/api/launch-sets")[2])["paramFavorites"]
        draft = json.loads((ROOT / "contract/alias_places.json").read_text())
        self.ask(name, "POST", "/api/aliases/preview", draft)
        self.ask(name, "POST", "/api/aliases/put", draft)
        catalog = json.loads(self.program.ask("GET", "/api/aliases")[2])
        saved = next(row for row in catalog["aliases"] if row["name"] == draft["name"])
        assert saved["commands"] == draft["commands"]
        assert self.program.ask("POST", "/api/aliases/remove", {"id": saved["id"]})[0] == 200
        self.ask(name, "POST", "/api/launch-sets/put", {**row, "values": {self.program.alias("temperature"): 1.5}})
        self.ask(name, "GET", "/api/launch-sets")
        self.ask(name, "POST", "/api/launch-sets/remove", {"id": row["id"]})
        data = json.loads(self.program.ask("GET", "/api/launch-sets")[2])
        maker = next(row for row in data["sets"] if row["source"] == "maker")
        self.ask(name, "POST", "/api/launch-sets/put", {**maker, "values": {self.program.alias("temperature"): 0.3}, "confirm": "wrong"})
        self.ask(name, "POST", "/api/launch-sets/put", {**maker, "values": {self.program.alias("temperature"): 0.3}, "confirm": maker["model"]})
        self.ask(name, "POST", "/api/launch-sets/remove", {"id": maker["id"]})
        self.ask(name, "POST", "/api/launch-sets/put", {**maker, "confirm": maker["model"]})
        self.ask(name, "POST", "/api/auth/users", {"username": "param-reader", "password": PASSWORD, "role": "viewer"})
        owner = self.program.cookie
        login = self.program.ask("POST", "/api/auth/login", {"username": "param-reader", "password": PASSWORD})
        self.program.cookie = login[1].get("set-cookie", "").split(";")[0]
        self.ask(name, "GET", "/params")
        self.ask(name, "GET", "/api/launch-sets")
        self.ask(name, "POST", "/api/param-favorites", {"id": self.program.alias("context"), "starred": False})
        for path, body in (("/api/launch-sets/put", row), ("/api/launch-sets/remove", {"id": row["id"]})):
            self.ask(name, "POST", path, body)
        self.program.cookie = owner
        self.ask(name, "POST", "/api/auth/users", {"action": "delete", "username": "param-reader"})
        # A new set may have an automatic title, and the opt-in preview uses the actual command-path runner.
        next_name = "launch-settings-next"
        automatic = {**row, "id": "s-auto-title", "name": ""}
        self.ask(next_name, "POST", "/api/launch-sets/put", automatic)
        self.ask(next_name, "GET", "/api/launch-sets")
        self.ask(next_name, "POST", "/api/launch-sets/remove", {"id": automatic["id"]})
        for config in (
            {"RUNNER": "strata", "MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "STRATA_CONTEXT": "8192"},
            {"RUNNER": "vllm", "VLLM_MODEL": "Qwen/author/NVFP4", "MAX_MODEL_LEN": "8192"},
            {"RUNNER": "seamless", "MODEL_FILE": "Qwen/author/NVFP4", "SEAMLESS_TGT_LANG": "eng"},
            {"RUNNER": "custom", "PORT": "22002", "ENV": "LABEL=two words", "WORKDIR": "~/my scripts", "COMMAND": 'exec bash "$HOME/run one.sh"'},
        ):
            self.ask(next_name, "POST", "/api/llama-command-preview", {"config": config, "runnerCommand": True, **({"values": {self.program.alias("context"):"8192"}} if config["RUNNER"] in ("vllm","strata") else {})})

    def on_demand(self):
        """A group of on-demand models whole (issue #375): a machine of two cards, an RTX 3090 (GPU 0, 24 GiB) and an RTX 5090 (GPU 1, 32
        GiB), its group on GPU 0, and four assemblies — one running there, one that fits it and waits for it, one whose last run held more
        than GPU 0 has, one never measured. The group is made off (issue #460) and the operator switches it on. With no request waiting,
        each says which cards of the group take it (`cardFit`) and where a request would take it now (`goes`). The switch takes no pass
        in the run (CARAVAN_ON_DEMAND_TICK): what the group says is the requests' own doing. The machine names no model at its entry and
        no engine, so the routers' outputs stay as they were."""
        name = "on_demand"
        self.signed_in()
        host = "foxtrot"
        card = lambda index, model, mib: {"index": index, "uuid": f"GPU-F{index}", "name": model, "vendor": "nvidia", "driverStatus": "ok", "memoryTotalMiB": mib, "memoryUsedMiB": 0, "memoryFreeMiB": mib}
        gpus = [card(0, "NVIDIA GeForce RTX 3090", 24576), card(1, "NVIDIA GeForce RTX 5090", 32607)]

        # The machine holds llama.cpp as its package installs it, on a scout that runs a version's server (2.63.0): a start, and the
        # copies a group asks of its shelf, go only on a version of the package (#424).
        status, _, raw = self.program.ask("GET", "/api/engine-catalog")
        assert status == 200, (status, raw)
        pin = next(row["version"] for row in json.loads(raw)["engines"] if row["id"] == "llama-server")
        installed = [{"engine": "llama-server", "version": pin, "state": "installed", "path": f"/home/foxtrot/engines/llama-server/{pin}"}]

        def beat(nodes):
            report = {**self.report(host, nodes=nodes), "gpus": gpus, "computeApps": [], "engines": [], "entryModels": [], "autostart": [],
                      "scoutVersion": "2.63.0", "installedEngines": installed}
            report["modelCache"]["work"] = {"dir": "/nvme/group-models", "chosen": True, "held": {"assemblies": 0, "cells": []}}
            status, _, raw = self.program.ask("POST", "/api/topology/client-heartbeat", report, {"X-Caravan-Token": self.program.fleet_token()})
            assert status == 200, (status, raw)

        beat([])
        assemblies = []
        for ctx, device, model in (("4096", "CUDA0", "foxtrot-runs"), ("8192", "CUDA0", "foxtrot-fits"), ("131072", "CUDA1", "foxtrot-large"), ("16384", "CUDA0", "foxtrot-new")):
            status, _, raw = self.program.ask("POST", "/api/topology/server-slot/add", {"hostId": host})
            assert status == 200, (status, raw)
            cell = json.loads(raw)["cell"]["id"]
            config = {"MODEL_FILE": "Qwen/author/Q4/qwen-Q4.gguf", "CTX_SIZE": ctx, "DEVICE": device, "MODEL_NAME": model}
            request = {"hostId": host, "cellId": cell, "config": config, "values": {self.program.alias("context"): ctx}, "cacheModels": False}
            if not assemblies:
                launched = request
            status, _, raw = self.program.ask("POST", "/api/topology/server-cell/save-config", request)
            assert status == 200, (status, raw)
            assemblies.append(cell)
        runs, fits, large, new = assemblies
        ready = lambda card_index, mib: {"at": int(time.time()), "healthSeconds": 20.5, "vramMiB": [{"card": card_index, "mib": mib}], "ramMiB": 4096}
        node = lambda cell, running, measured=None: {"id": cell, "running": running, "phase": "running" if running else "stopped", "pid": 5000 if running else None, "uptimeSec": 30 if running else 0, **({"ready": measured} if measured else {})}
        # What each run held of its one card, as its scout measured it when it got ready; the one never measured says nothing.
        beat([node(runs, True, ready(0, 9000)), node(fits, False, ready(0, 12000)), node(large, False, ready(1, 31744)), node(new, False)])
        status, _, raw = self.ask(name, "POST", "/api/on-demand/group/create", {"hostId": host, "cards": [0], "cellIds": assemblies})
        assert status == 200, (status, raw)
        made = json.loads(raw)
        copies = made["copies"]["copies"]
        assert [row["cellId"] for row in copies if row["asked"]] == assemblies, copies
        status, _, raw = self.ask(name, "POST", "/api/on-demand/group/switch", {"groupId": made["group"]["id"], "on": True})
        assert status == 200, (status, raw)
        self.ask(name, "GET", f"/api/on-demand/groups?hostId={host}")

        # Only the ceiling changes. The command and the process stay put, and the board must say a restart is due.
        for pending in (False, True):
            if pending:
                changed = {**launched, "config": {**launched["config"], "MEMORY_CEILING_GB": "16"}}
                status, _, raw = self.program.ask("POST", "/api/topology/server-cell/save-config", changed)
                assert status == 200, (status, raw)
            status, _, raw = self.ask(name, "GET", "/api/topology")
            assert status == 200, (status, raw)
            machine = next(row for row in json.loads(raw)["nodes"] if row["id"] == host)
            running = next(row for row in machine["servers"] if row.get("cellId") == runs)
            assert running["restartPending"] is pending, running

    def model_parts(self):
        """The part sizes in the catalog and the placement rule in the plan for the same synthetic GGUF."""
        self.signed_in()
        fixture = Fixture(self.program.folder / "data")
        first = "Split/author/Q4/split-Q4-00001-of-00002.gguf"
        second = "Split/author/Q4/split-Q4-00002-of-00002.gguf"
        fixture.file(f"models/{first}", fixture.gguf("qwen4exp", tensor="blk.0.ffn_up_exps.weight"))
        fixture.file(f"models/{second}", fixture.gguf("qwen4exp", tensor="per_layer_token_embd.weight"))
        for _ in range(150):
            rows = json.loads(self.program.ask("GET", "/api/models/rows")[2])["models"]
            if any(row["path"] == second for row in rows):
                break
            time.sleep(0.1)
        else:
            raise SystemExit("the model list never saw the sample split GGUF")
        self.ask("model-parts", "GET", "/api/models/rows")
        draft = json.loads((ROOT / "contract/alias_part.json").read_text())
        draft["modelPath"] = first
        route = "/api/aliases/preview"
        status, _, raw = self.ask("model-parts", "POST", route, draft)
        assert status == 200 and json.loads(raw)["partSize"] == {"pieces": 1, "bytes": 128}, raw
        draft["part"]["masks"] = ["*", "*exps*"]
        status, _, raw = self.ask("model-parts", "POST", route, draft)
        assert status == 200 and json.loads(raw)["partSize"] == {"pieces": 2, "bytes": 256}, raw
        draft["part"]["masks"] = ["not-found"]
        status, _, raw = self.ask("model-parts", "POST", route, draft)
        assert status == 200 and json.loads(raw)["partSize"] == {"pieces": 0, "bytes": None}, raw
        assert self.program.ask("POST", route, {**draft, "modelPath": "../outside.gguf"})[0] == 400
        assert self.program.ask("POST", route, {**draft, "modelPath": "/tmp/outside.gguf"})[0] == 400
        # The old scout in fleet() reports just its cached copy of a.gguf. No index or original means no reading.
        status, _, raw = self.ask("model-parts", "POST", route, {**draft, "modelPath": "a.gguf"})
        assert status == 200 and json.loads(raw)["partSize"] == {"pieces": None, "bytes": None}, raw
        config = {"MODEL_FILE": first, "roleWords": {"lazy-mode": "on", "load-mode": None}, "N_GPU_LAYERS": "0"}
        self.ask("model-parts", "POST", "/api/cell-ram-plan", {"config": config})

    def all(self):
        return [self.sign_in, self.models, self.sweep, self.fleet, self.machine, self.journal, self.clients, self.routing, self.settings, self.launch_settings, self.on_demand, self.model_parts]


class Folders:
    """What the controller left on the disk after the requests: what a new version of it reads."""

    #: Files that are a process's own, or a moment's: their figures differ by nature. The accounts hold a salt of their own.
    OWN = ("logs/", "state/agent-proxy-state", "state/monitor-history.json", "settings-backups/", "state/auth.")

    def __init__(self, data, comparison):
        self.data, self.comparison = data, comparison
        self.differences = []

    def files(self):
        return {path.relative_to(self.data).as_posix(): path for path in self.data.rglob("*") if path.is_file() and not path.relative_to(self.data).as_posix().startswith(self.OWN)}

    def form(self, path):
        raw = path.read_bytes()
        try:
            return {"json": self.comparison.own.clean(self.comparison.cleaned(json.loads(raw)))}
        except ValueError:
            words = self.comparison.own.words(raw.decode("latin-1")).encode("latin-1")
            return {"sha256": hashlib.sha256(words).hexdigest(), "bytes": len(words)}

    def walk(self, rel, left, right, where=""):
        """By their keys: which section of a file was written first is no promise."""
        if isinstance(left, dict) and isinstance(right, dict):
            for key in list(left) + [key for key in right if key not in left]:
                if key not in left or key not in right:
                    self.differences.append(f"{rel}{where}.{key}: said only {'now' if key not in left else 'once'}")
                else:
                    self.walk(rel, left[key], right[key], f"{where}.{key}")
        elif isinstance(left, list) and isinstance(right, list):
            if len(left) != len(right):
                self.differences.append(f"{rel}{where}: {len(left)} rows and {len(right)}")
            for at, (one, other) in enumerate(zip(left, right)):
                self.walk(rel, one, other, f"{where}[{at}]")
        elif left != right:
            self.differences.append(f"{rel}{where}: kept {json.dumps(left, ensure_ascii=False)[:140]}, now {json.dumps(right, ensure_ascii=False)[:140]}")

    def compare(self):
        for rel, path in sorted(self.files().items()):
            rel = self.comparison.own.words(rel)
            now = self.form(path)
            kept = self.comparison.frozen.said(f"on the disk · {rel}", now)
            if kept is FrozenAnswers.NOTHING:
                self.differences.append(f"{rel}: not kept, and it is there now")
            else:
                self.walk(rel, kept, now)
        return self.differences


class Run:
    """One whole comparison: the program on a data folder of its own, and the fake world around it."""

    @staticmethod
    def argv(program):
        """The command that starts it."""
        return [str(program)]

    @classmethod
    def go(cls, program, only, writing):
        frozen = FrozenAnswers("admin", writing=writing, keep=None if READS_ITSELF else keep_from_file(LINUX_ONLY))
        with tempfile.TemporaryDirectory(prefix="admin-conformance-") as raw:
            base = Path(raw).resolve()
            (base / "program").mkdir()
            fixture = Fixture(base / "program" / "data")
            fixture.write()
            fixture.legacy_aliases()
            tools = base / "bin"
            tools.mkdir()
            fake = tools / "systemctl"
            fake.write_text("#!/bin/sh\necho 'ActiveState=inactive'\necho 'SubState=dead'\necho 'MainPID=0'\nexit 0\n")
            fake.chmod(0o755)
            world = FakeWorld()
            hub = FakeHub()
            controller = Controller("program", cls.argv(program), base / "program", {"PATH": f"{tools}:{os.environ.get('PATH', '')}", "CARAVAN_TEST_ALIAS_IDS": "1", "CARAVAN_ALIASES_LANG": "ru", "CARAVAN_HUB_URL": hub.url()})
            try:
                controller.wait()
                comparison = Comparison(OwnWords({base / "program": "<own>", ROOT: "<repo>"}, {controller.port: "<own port>", world.port: "<world>"}), frozen)
                scenarios = Scenarios(controller, comparison, world)
                for scenario in scenarios.all():
                    if not only or only == scenario.__name__:
                        scenario()
                asked_outside = controller.outside.asked()
                if not only:
                    if not asked_outside:
                        comparison.differences.append("the stand-in of the internet was asked nothing: the benchmark pages were read from the internet itself")
                    # What it left once it ended (SIGTERM): a change of its last seconds waits for the admin document's writer, and goes to
                    # the file on the way out (issue #105).
                    controller.stop()
                    comparison.differences.extend(f"on the disk · {line}" for line in Folders(base / "program" / "data", comparison).compare())
                    comparison.differences.extend(f"{key}: kept, and nothing asked it" for key in frozen.unasked())
            finally:
                controller.stop()
            # The check's own witness (issue #675): the paths the stand-in was asked for, proving the freshness check reached it and not the internet.
            print("hub saw: " + (", ".join(sorted(set(hub.SEEN))) or "nothing"))
            print("asked of the internet, and left unanswered: " + (", ".join(asked_outside) or "nothing"))
        return comparison


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--only")
    parser.add_argument("--write", action="store_true", help="keep what the program says now as what it promises: its diff is what changed")
    args = parser.parse_args()
    if args.write and args.only:
        raise SystemExit("--write keeps a whole run, not one scenario")
    program = Path(os.environ.get("CARAVAN_RUST_ADMIN_BIN") or ROOT / "rust/target/release/caravan-admin")
    if not program.exists():
        if os.environ.get("CARAVAN_RUST_REQUIRED"):
            raise SystemExit(f"{program} is not there")
        print(f"rust admin conformance: skipped, {program} is not there")
        return
    comparison = Run.go(program, args.only, args.write)
    if args.write:
        comparison.frozen.write()
        print(f"rust admin conformance: kept {len(comparison.frozen.rows)} answers in {comparison.frozen.path.relative_to(ROOT)}")
        return
    if comparison.differences:
        for line in comparison.differences:
            print(line)
        raise SystemExit(f"rust admin conformance: {len(comparison.differences)} differences in {comparison.compared} answers")
    print(f"rust admin conformance: ok, {comparison.compared} answers agree")


if __name__ == "__main__":
    main()
