#!/usr/bin/env python3
"""The caravan with no Python in it: the controller in Rust, the proxy in Rust as its child, the entry on the entry's own port.

What can be seen only with the two running together: a client made on the board calls through the entry, the entry moves and closes as the
board says, the journal and the board read what the proxy wrote, and a new release starts in the controller's own place with neither door
ever refusing, while a release of before is started the old way.

Run: python3 scripts/test_rust_alone.py
Env: CARAVAN_RUST_ADMIN_BIN, CARAVAN_RUST_PROXY_BIN say which programs to run; CARAVAN_RUST_REQUIRED=1 makes a missing one a failure.
"""
import fcntl
import http.client
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from contextlib import closing
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _outside import SilentOutside  # noqa: E402
from _ports import PortBlock, free_port  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
PASSWORD = "alone-password"
RELEASE_LOOKS_EVERY = 5  # seconds; Startup::release_watch


class Provider(BaseHTTPRequestHandler):
    """A provider and a machine's entry: answers a list and a chat."""

    def log_message(self, *args):
        pass

    def say(self, payload, status=200):
        raw = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        self.say({"object": "list", "data": [{"id": "gpt-x", "object": "model", "owned_by": "fake", "context_length": 128000}]})

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(length) or b"{}")
        self.server.asked.append({"path": self.path, "model": body.get("model"), "authorization": self.headers.get("Authorization")})
        time.sleep(self.server.hold)
        self.say({"id": "c1", "object": "chat.completion", "model": body.get("model"), "choices": [{"index": 0, "message": {"role": "assistant", "content": "OK"}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 3, "completion_tokens": 1, "total_tokens": 4}})


class Check:
    """What was expected and did not come, and where it is said (`say`)."""

    def __init__(self, say=print):
        self.failed = []
        self.say = say

    def that(self, fact, words):
        if not fact:
            self.failed.append(words)
            self.say(f"FAIL {words}")


class Caravan:
    """The controller in a folder of its own, a release under a link, the entry's port and the cells' range its own."""

    def __init__(self, base, program, proxy_program, more_env=None):
        self.base = base
        self.port = free_port()
        #: The entry's port, written in the config before the start as an operator's earlier setting is: the built-in client (Open WebUI) leaves
        #: an entry that is open as it is, and opens one on the default port (23999) only when there is none. On that one port two runs on one Mac met: on
        #: 2026-11-08 another session's run held it, this run's controller could not open its entry, and `listening` said yes for the
        #: other's proxy. That a fresh controller opens 23999 itself is kept in tests/frozen/admin.jsonl (scripts/test_rust_admin_conformance.py).
        self.entry = free_port()
        #: The range its scouts lease the board's cells' ports from, held while it runs: two runs' scouts leased one port of the fleet's
        #: 22001–22999 for two cells (PortBlock).
        self.cells = PortBlock.take()
        self.cookie = ""
        self.proxy_pid = 0
        self.release = self.make_release("one", program, proxy_program)
        self.link = base / "current"
        self.link.symlink_to(self.release)
        self.log = open(base / "controller.log", "wb")
        self.outside = SilentOutside()
        env = {key: value for key, value in os.environ.items() if not key.startswith(("CARAVAN_", "LLAMA", "AGENT_PROXY"))}
        env.update(self.outside.env())
        env.update({
            "CARAVAN_DATA_DIR": str(base / "data"), "CARAVAN_CONTAINER": "1", "CARAVAN_ROOT": str(self.link),
            "LLAMACPP_ADMIN_PORT": str(self.port), "LLAMACPP_ADMIN_HOST": "127.0.0.1", "LLAMA_TOPOLOGY_SERVER_IP": "192.0.2.1",
            "AGENT_PROXY_HOST": "127.0.0.1", "HOME": str(base / "home"), "TZ": "UTC",
            "CARAVAN_CELL_BASE_PORT": str(self.cells.base), "CARAVAN_CELL_PORT_SPAN": str(self.cells.upper - self.cells.base),
        })
        env.update({name: value.format(port=self.port) for name, value in (more_env or {}).items()})
        (base / "home").mkdir(parents=True)
        config = base / "data" / "config"
        config.mkdir(parents=True, exist_ok=True)
        (config / "agent-proxies.json").write_text(json.dumps({"entry": {"port": self.entry}}))
        self.process = subprocess.Popen([str(self.link / "caravan-admin")], cwd=base, env=env, stdout=self.log, stderr=subprocess.STDOUT)

    def make_release(self, name, program, proxy_program):
        folder = self.base / "releases" / name
        (folder / "bin").mkdir(parents=True)
        os.symlink(program, folder / "caravan-admin")
        os.symlink(proxy_program, folder / "bin" / "caravan-proxy")
        os.symlink(ROOT / "static", folder / "static")
        os.symlink(ROOT / "cells", folder / "cells")
        return folder

    def install_proxy(self, program):
        """A new file of the proxy under the release that runs, put in its place at once."""
        place = self.release / "bin/caravan-proxy"
        tmp = place.with_suffix(".new")
        shutil.copy(program, tmp)
        tmp.replace(place)
        return place

    def ask(self, method, target, body=None, port=None, headers=None):
        connection = http.client.HTTPConnection("127.0.0.1", port or self.port, timeout=30)
        fields = dict(headers or {})
        if self.cookie and port is None:
            fields["Cookie"] = self.cookie
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            fields["Content-Type"] = "application/json"
        connection.request(method, target, data, fields)
        response = connection.getresponse()
        raw = response.read()
        head = {key.lower(): value for key, value in response.getheaders()}
        connection.close()
        try:
            said = json.loads(raw)
        except ValueError:
            said = raw
        return response.status, said, head

    def wait(self):
        for _ in range(300):
            if self.process.poll() is not None:
                raise SystemExit("the controller ended at its start:\n" + (self.base / "controller.log").read_text(errors="replace")[-3000:])
            try:
                if self.ask("GET", "/healthz")[0] == 200:
                    return
            except OSError:
                time.sleep(0.1)
        raise SystemExit("the controller did not answer")

    def sign_in(self):
        answer = self.ask("POST", "/api/auth/setup", {"username": "owner", "password": PASSWORD})
        self.cookie = answer[2].get("set-cookie", "").split(";")[0]

    def note_the_proxy(self):
        services = self.ask("GET", "/api/controller-info")[1].get("services") or []
        child = next((row for row in services if row.get("unit") == "agent-proxies (child)"), {})
        # A controller with no proxy names the process "0": that is no new proxy.
        self.proxy_pid = int(child.get("pid") or 0) or self.proxy_pid

    def stop(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(5)
            except subprocess.TimeoutExpired:
                self.process.kill()
        self.log.close()
        self.cells.release()


class Handover:
    """The real controller owns the entry. Only the machine and its admission mark are simulated."""

    #: What its controller starts with. It knows of neither: its tick brings the routers' outputs in line with the machines it has (`BoardWatch::pass`,
    #: issue #769), and would take the simulated one out of the clients' file 5 s after `mark` wrote it there. A tick a day takes its one pass at the start.
    ENV = {"CARAVAN_BOARD_TICK": "86400"}

    def __init__(self, caravan, machine, program):
        self.machine = machine
        self.program = program
        self.caravan = caravan
        self.config = caravan.base / "data/config/agent-proxies.json"
        self.state = caravan.base / "data/state/agent-proxy-state.json"

    def mark(self, state):
        settings = json.loads(self.config.read_text())
        output = {"id": "mm:test", "upstreamType": "machine", "upstreamModel": "test", "name": "test",
                  "hostId": "box", "upstreamHost": "127.0.0.1", "upstreamPort": self.machine.server_port,
                  "copyPorts": [self.machine.server_port], "jobs": ["llm"], "inputs": ["text"],
                  "onDemand": {"group": "only", "state": state}}
        settings["routers"] = [{"id": "router:default", "outputs": [output]}]
        tmp = self.config.with_suffix(".new")
        tmp.write_text(json.dumps(settings))
        tmp.replace(self.config)

    def sample(self):
        return json.loads(self.state.read_text())

    def active(self):
        return [item for agent in self.sample()["agents"].values() for item in agent["active"]]

    def held_by(self, leaving):
        """How many requests a proxy told to leave still holds, by its own report."""
        report = json.loads((self.state.with_suffix(".json.drains") / str(leaving)).read_text())
        return sum(len(agent["active"]) for agent in report["agents"].values())

    def replace(self, owner):
        old = self.sample()["pid"]
        self.caravan.install_proxy(self.program)
        assert until(lambda: self.sample()["pid"] != old)
        assert not gone(owner)
        assert len(self.active()) == 1, "one queued request must survive replacement"

    def request(self, key):
        client = http.client.HTTPConnection("127.0.0.1", self.caravan.entry, timeout=20)
        client.request("POST", "/v1/chat/completions", json.dumps({"model": "test", "messages": []}),
                       {"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
        return client

    def request_of_the_new(self, key, leaving):
        """One more request, held by the proxy that came. The one told to leave takes one more at the most: it is told while it waits for a
        connection (Listener::LOOK_TURN), and answers to its end what comes in that turn, for nobody's request may be lost. Such a one is taken
        back and asked again (#654, job 15342)."""
        client = self.request(key)
        assert until(lambda: len(self.active()) == 2)
        if self.held_by(leaving) == 1:
            return client
        client.close()
        assert until(lambda: len(self.active()) == 1)
        client = self.request(key)
        assert until(lambda: len(self.active()) == 2)
        assert self.held_by(leaving) == 1, "a proxy told to leave took a second connection"
        return client

    def prepare(self):
        self.caravan.wait()
        self.caravan.sign_in()
        key = self.caravan.ask("POST", "/api/consumers/create", {"name": "Only"})[1]["key"]
        self.mark("held")
        self.machine.asked.clear()
        self.machine.hold = 2
        return key

    def overtaken(self, writer):
        """A holds the public file throughout B's turn. B must report to C even while that lock stays busy."""
        key = self.prepare()
        journal = self.caravan.base / "data/logs/proxy-events"
        with closing(self.request(key)) as client:
            assert until(lambda: any('"queued"' in log.read_text() for log in journal.glob("*.jsonl")))
            self.caravan.note_the_proxy()
            owner = self.caravan.proxy_pid
            assert owner
            self.caravan.install_proxy(self.program)
            report = Path(writer.name).parent / str(owner)

            def replaced():
                self.caravan.note_the_proxy()
                return self.caravan.proxy_pid != owner

            assert until(replaced)
            assert until(report.exists, 3), "the middle proxy waited for the public lock after SIGTERM"
            assert not self.state.exists()
            [row] = [item for agent in json.loads(report.read_text())["agents"].values() for item in agent["active"]]
            assert row["phase"] == "queued"
            fcntl.flock(writer, fcntl.LOCK_UN)
            assert until(lambda: self.state.exists() and self.sample()["pid"] != owner and self.active())
            latest = self.caravan.proxy_pid
            assert [item["id"] for item in self.active()] == [row["id"]]
            self.mark("open")
            assert until(lambda: any(item.get("slotAt") for item in self.active()), 5)
            assert self.sample()["pid"] == latest and not self.sample().get("missingDrains")
            response = client.getresponse()
            assert response.status == 200 and json.loads(response.read())["choices"]
            assert until(lambda: gone(owner) and not report.exists() and not self.active())
            assert len(self.machine.asked) == 1

    def run(self):
        key = self.prepare()
        with closing(self.request(key)) as client:
            assert until(lambda: self.state.exists() and any(r["queue"].get("since") for r in self.active()), 5)
            [request] = self.active()
            old = self.sample()["pid"]
            self.replace(old)
            self.replace(old)
            [after] = self.active()
            assert after["id"] == request["id"] and after["phase"] == "queued"
            for field in ("since", "leaveAt", "leaveTo"):
                assert after["queue"][field] == request["queue"][field]
            assert after["clientDeadline"] == request["clientDeadline"]
            assert until(lambda: self.visible(request["id"]), 15), "the controller lost the waiting client"
            self.mark("open")
            assert until(lambda: any(r.get("slotAt") for r in self.active()), 5)
            response = client.getresponse()
            assert response.status == 200 and json.loads(response.read())["choices"]
            assert until(lambda: gone(old) and not self.active())
            assert len(self.machine.asked) == 1

        # The same route in two processes. Cancelling one of them leaves exactly the other.
        self.mark("held")
        with closing(self.request(key)) as first:
            assert until(lambda: len(self.active()) == 1)
            owner = self.sample()["pid"]
            old_id = self.active()[0]["id"]
            self.replace(owner)
            with closing(self.request_of_the_new(key, owner)):
                first.close()
                assert until(lambda: gone(owner) and len(self.active()) == 1)
                assert self.active()[0]["id"] != old_id
        assert until(lambda: not self.active())
        assert len(self.machine.asked) == 1
        assert not list(self.state.with_suffix(".json.drains").glob("[0-9]*"))

    def visible(self, request_id):
        latest = self.caravan.ask("GET", "/api/system-monitor")[1].get("latest") or {}
        sample = latest.get("agentProxies") or {}
        if sample.get("pid") != self.sample()["pid"]:
            return False
        agents = sample.get("agents") or {}
        return sum(item["id"] == request_id for row in agents.values() for item in row["active"]) == 1


class SlowClient:
    """A client whose body comes after its head: what a long body on a slow line looks like to a server that refuses at the head, or needs no body.
    Such a server has answered before the body arrives. Whether the client gets to read that answer is what is asked here."""

    PAUSE = 0.2

    def __init__(self, port):
        self.port = port

    def post(self, target, body=b"{}", fields=None):
        """The status of the answer, or the failure that took it."""
        lines = [f"POST {target} HTTP/1.1", "Host: 127.0.0.1", "Connection: close", f"Content-Length: {len(body)}", *(f"{name}: {value}" for name, value in (fields or {}).items()), "", ""]
        with socket.create_connection(("127.0.0.1", self.port), timeout=20) as client:
            client.sendall("\r\n".join(lines).encode())
            time.sleep(self.PAUSE)
            try:
                client.sendall(body)
                answer = b""
                while piece := client.recv(65536):
                    answer += piece
            except OSError as error:
                return repr(error)
        return int(answer.split(b" ", 2)[1]) if answer.startswith(b"HTTP/") else f"no answer: {answer[:80]!r}"


class Knocks:
    """Knocks on each port every KNOCK seconds while a release comes, and counts the knocks refused: a door that closed for a moment."""

    KNOCK = 0.05

    def __init__(self, ports):
        self.ports = ports
        self.refused = {}
        self.knocked = 0
        self.going = True
        self.thread = threading.Thread(target=self.knock, daemon=True)
        self.thread.start()

    def knock(self):
        while self.going:
            for port in self.ports:
                try:
                    socket.create_connection(("127.0.0.1", port), timeout=5).close()
                except OSError as error:
                    self.refused.setdefault(port, []).append(f"{time.strftime('%H:%M:%S')} {error!r}")
            self.knocked += 1
            time.sleep(self.KNOCK)

    def stop(self):
        self.going = False
        self.thread.join(10)


def gone(pid):
    """Whether a process is gone and reaped: a zombie still has its row in `ps`, with a Z."""
    row = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return row == ""


def listening(port):
    with socket.socket() as probe:
        probe.settimeout(0.3)
        return probe.connect_ex(("127.0.0.1", port)) == 0


def until(fact, seconds=15):
    limit = time.time() + seconds
    while time.time() < limit:
        if fact():
            return True
        time.sleep(0.1)
    return False


def main():
    program = Path(os.environ.get("CARAVAN_RUST_ADMIN_BIN") or ROOT / "rust/target/release/caravan-admin").resolve()
    proxy_program = Path(os.environ.get("CARAVAN_RUST_PROXY_BIN") or ROOT / "rust/target/release/caravan-proxy").resolve()
    if not program.exists() or not proxy_program.exists():
        if os.environ.get("CARAVAN_RUST_REQUIRED"):
            raise SystemExit(f"{program} or {proxy_program} is not there")
        print("rust alone: skipped, the programs are not there")
        return
    provider = ThreadingHTTPServer(("127.0.0.1", free_port()), Provider)
    provider.asked = []
    provider.hold = 0
    threading.Thread(target=provider.serve_forever, daemon=True).start()
    base_url = f"http://127.0.0.1:{provider.server_address[1]}/v1"
    check = Check()
    with tempfile.TemporaryDirectory(prefix="rust-alone-") as raw:
        # With no Python in it, nobody else takes a journal's old days away.
        journal = Path(raw).resolve() / "data" / "logs" / "proxy-events"
        journal.mkdir(parents=True)
        (journal / "2001-01-01.jsonl").write_text("{}\n")
        caravan = Caravan(Path(raw).resolve(), program, proxy_program)
        try:
            caravan.wait()
            caravan.sign_in()
            run(caravan, check, base_url, provider)
        finally:
            caravan.stop()
    with tempfile.TemporaryDirectory(prefix="rust-handover-") as raw:
        caravan = Caravan(Path(raw).resolve(), program, proxy_program, Handover.ENV)
        try:
            Handover(caravan, provider, proxy_program).run()
        finally:
            caravan.stop()
    with tempfile.TemporaryDirectory(prefix="rust-overtaken-") as raw:
        base = Path(raw).resolve()
        folder = base / "data/state/agent-proxy-state.json.drains"
        folder.mkdir(parents=True)
        with (folder / "writer").open("a") as writer:
            fcntl.flock(writer, fcntl.LOCK_EX)
            caravan = Caravan(base, program, proxy_program, Handover.ENV)
            try:
                Handover(caravan, provider, proxy_program).overtaken(writer)
            finally:
                fcntl.flock(writer, fcntl.LOCK_UN)
                caravan.stop()
    with tempfile.TemporaryDirectory(prefix="rust-alone-killed-") as raw:
        a_killed_controller_takes_its_proxy_along(Path(raw).resolve(), program, proxy_program, check)
    if check.failed:
        raise SystemExit(f"rust alone: {len(check.failed)} failed")
    print("rust alone: ok, the caravan runs with no Python in it")


def run(caravan, check, base_url, provider):
    asked = caravan.ask
    # The entry open from the start, on the port this run gave it: the built-in client leaves it there.
    entry = asked("GET", "/api/agent-proxy-entry")[1]
    first_port = entry.get("port")
    check.that(first_port, f"no entry at the start: {entry}")
    check.that(first_port == caravan.entry, f"the entry is not on the port this run gave it, {caravan.entry}: {entry}")
    check.that(until(lambda: listening(first_port)), f"the proxy does not listen on the entry's port {first_port}")
    # A client, an account with a key and a pool: as the board makes them.
    client = asked("POST", "/api/consumers/create", {"name": "Hermes"})[1]
    key = client.get("key")
    check.that(key, f"no key for the client: {client}")
    asked("POST", "/api/cloud-accounts/save", {"account": {"id": "key1", "type": "custom", "name": "A key", "baseUrl": base_url}})
    asked("POST", "/api/cloud-accounts/key", {"id": "key1", "apiKey": "sk-test"})
    pool = asked("POST", "/api/pools/create", {"name": "Fast", "accountId": "key1", "model": "gpt-x"})[1]
    check.that(pool.get("pool"), f"no pool: {pool}")
    auth = {"Authorization": f"Bearer {key}"}
    status, listed, _ = asked("GET", "/v1/models", port=first_port, headers=auth)
    names = [row.get("id") for row in listed.get("data", [])] if isinstance(listed, dict) else []
    check.that(status == 200 and "Fast" in names, f"the client's list: {status} {listed}")
    status, said, _ = asked("POST", "/v1/chat/completions", {"model": "Fast", "messages": [{"role": "user", "content": "hi"}]}, port=first_port, headers=auth)
    check.that(status == 200 and said.get("choices"), f"a chat through the entry: {status} {said}")
    check.that(provider.asked and provider.asked[-1]["authorization"] == "Bearer sk-test", f"what the provider got: {provider.asked}")
    # A port of its own is no more: nothing would listen on it. The owner's word of 2026-11-02.
    made = asked("POST", "/api/agent-port", {"clientId": "x", "agentId": "x", "label": "x"})
    check.that(made[0] == 404, f"a new port of its own: {made[0]} {made[1]}")
    reopened = asked("POST", "/api/agent-proxies/route-policy", {"routeId": client.get("routeId"), "portClosed": False})
    check.that(reopened[0] == 410, f"a client's port opened again: {reopened[0]} {reopened[1]}")
    # A client is known by its record's id and has no number (the owner, 2026-11-07).
    routes = asked("GET", "/api/topology")[1].get("proxies") or []
    check.that(routes and all(row.get("id") and "port" not in row and "portClosed" not in row for row in routes),
               f"every client stands by its id, with no number: {routes}")
    by_port = asked("POST", "/api/consumers/key", {"port": 23001})
    check.that(by_port[0] == 400 and "routeId" in str(by_port[1]), f"a client asked by a number: {by_port[0]} {by_port[1]}")
    # What the entry used to hand to Python.
    status, said, _ = asked("PUT", "/v1/chat/completions", {}, port=first_port, headers=auth)
    check.that(status == 501, f"a method no client uses: {status} {said}")
    status, said, _ = asked("GET", "http://x/v1/models", port=first_port, headers=auth)
    check.that(status == 200, f"a target with an address in it: {status} {said}")
    status, said, _ = asked("GET", "/v1/models", port=first_port, headers={"Authorization": "Bearer nobody"})
    check.that(status == 401, f"a key that names nobody: {status} {said}")
    # A refusal does not wait for the body it refuses, and the client still reads it.
    slow = SlowClient(first_port)
    check.that(slow.post("/v1/chat/completions", b"{}", {"Authorization": "Bearer nobody"}) == 401, "a slow client of the entry lost its refusal")
    long = slow.post("/v1/chat/completions", b"x" * (8 << 20), {"Authorization": "Bearer nobody"})
    check.that(long == 401, f"a long body lost its refusal: {long}")
    refused = SlowClient(caravan.port).post("/api/consumers/create", b"x" * (8 << 20))
    check.that(refused == 401, f"a slow client of the board lost its refusal: {refused}")
    # What the board reads of the proxy.
    day = time.strftime("%Y-%m-%d", time.gmtime())
    logs = asked("GET", f"/api/agent-proxy-logs?date={day}&event=finished")[1]
    check.that(logs.get("rows"), f"the journal has the chat: {logs}")
    check.that(not (caravan.base / "data" / "logs" / "proxy-events" / "2001-01-01.jsonl").exists(), "the journal's old day was not taken away")
    def monitor_sees():
        latest = asked("GET", "/api/system-monitor")[1].get("latest") or {}
        return (latest.get("agentProxies") or {}).get("ok") is True
    check.that(until(monitor_sees, 30), "the monitor does not read the proxy's state")
    door = asked("GET", "/api/topology")[1].get("portsReachable")
    check.that(door is False, f"the board's word on the door of a proxy that listens on loopback: {door}")
    services = asked("GET", "/api/controller-info")[1].get("services") or []
    child = next((row for row in services if row.get("unit") == "agent-proxies (child)"), {})
    check.that(child.get("active") == "active", f"the board's word on the proxy child: {services}")
    # The entry moves; it does not close under its clients.
    moved = free_port()
    answer = asked("POST", "/api/agent-proxy-entry", {"port": moved})
    check.that(answer[0] == 200, f"the entry did not move: {answer[1]}")
    check.that(until(lambda: listening(moved)), f"nothing listens on the entry's new port {moved}")
    check.that(until(lambda: not listening(first_port)), f"the old port {first_port} is still held")
    status, said, _ = asked("GET", "/v1/models", port=moved, headers=auth)
    check.that(status == 200, f"the client on the new port: {status} {said}")
    answer = asked("POST", "/api/agent-proxy-entry", {"port": 0})
    check.that(answer[0] == 409 and listening(moved), f"an entry its clients stand on stays open: {answer[1]}")
    a_release_starts_in_place(caravan, check, provider, moved, auth)
    a_release_of_before_is_started_the_old_way(caravan, check, moved)


def a_release_starts_in_place(caravan, check, provider, entry, auth):
    """A new release starts in the controller's own place: the same process, which a container would not restart. The entry's socket and the
    board's are handed to it open, so neither door refuses a knock meanwhile (the owner's choice, 2026-11-08: Docker's restart refused them
    7 s at every delivery), and the request under way when the release came is answered whole by the proxy that holds it."""
    asked = caravan.ask
    provider.hold = RELEASE_LOOKS_EVERY * 2
    provider.asked.clear()
    answers = []
    chat = {"model": "Fast", "messages": [{"role": "user", "content": "hi"}]}
    slow = threading.Thread(target=lambda: answers.append(asked("POST", "/v1/chat/completions", chat, port=entry, headers=auth)), daemon=True)
    slow.start()
    check.that(until(lambda: provider.asked), "the slow chat did not reach the provider")
    knocks = Knocks([entry, caravan.port])
    # A really new file of the proxy, as a release brings: the old one is told to leave and finishes what it holds, the new one takes from the
    # same socket. The file comes before the link moves. The controller looks at the file twice a second and at the link every
    # RELEASE_LOOKS_EVERY: moved with both new, the link left it to chance which look came first, and a release started first starts the only
    # new proxy, while the test waited for one more (#654, job 13032).
    caravan.note_the_proxy()
    first_proxy = caravan.proxy_pid
    new_proxy = caravan.install_proxy(os.readlink(caravan.release / "bin" / "caravan-proxy"))
    check.that(until(lambda: caravan.note_the_proxy() or caravan.proxy_pid != first_proxy, 5), "the new file of the proxy did not start")
    second_proxy = caravan.proxy_pid
    second = caravan.make_release("two", os.readlink(caravan.release / "caravan-admin"), new_proxy)
    temporary = caravan.base / "current.new"
    temporary.symlink_to(second)
    os.replace(temporary, caravan.link)
    log = caravan.base / "controller.log"
    started = lambda: log.read_text(errors="replace").count("lama-caravan listening on")  # noqa: E731
    check.that(until(lambda: started() == 2, RELEASE_LOOKS_EVERY * 3), f"the new release did not start in the controller's place: {log.read_text(errors='replace')[-1500:]}")
    check.that(caravan.process.poll() is None, f"the controller's process ended: a container would restart, its doors closed ({caravan.process.poll()})")
    check.that("this process starts it in its own place" in log.read_text(errors="replace"), "the controller does not say how it starts the new release")
    check.that(until(lambda: asked("GET", "/healthz")[0] == 200, 10), "the new release does not answer on the board")
    check.that(until(lambda: caravan.note_the_proxy() or caravan.proxy_pid not in (first_proxy, second_proxy), 10), "the new release started no proxy of its own")
    status, said, _ = asked("GET", "/v1/models", port=entry, headers=auth)
    check.that(status == 200, f"a client on the entry after the release: {status} {said}")
    slow.join(30)
    check.that(answers and answers[0][0] == 200, f"the request under way when the release came: {answers}")
    knocks.stop()
    check.that(knocks.knocked > 50 and not knocks.refused, f"a door refused while the release came, of {knocks.knocked} knocks: {knocks.refused}")
    # The proxies of the program before were told to leave once the new one's ran; they ended and were reaped, none left a zombie.
    check.that(until(lambda: gone(first_proxy) and gone(second_proxy), 20), f"a proxy of before still runs or is a zombie: {first_proxy} {second_proxy}")
    said = (caravan.base / "data" / "logs" / "rust-proxy.log").read_text(errors="replace")
    check.that("the controller told it to leave" in said, "a proxy of before does not say why it left")


def a_release_of_before_is_started_the_old_way(caravan, check, entry):
    """A release whose controller cannot be handed the sockets (one of before 2026-11-08) is started the old way: the process ends once no
    request runs, for the container's restart to start it, and its proxy goes with it. The program here is a stand-in: nothing starts it."""
    before = caravan.base / "caravan-admin-before"
    before.write_text("#!/bin/sh\n# A controller of before: it carries no word of a hand-over.\nexit 0\n")
    before.chmod(0o755)
    third = caravan.make_release("three", before, os.readlink(caravan.base / "releases" / "two" / "bin" / "caravan-proxy"))
    temporary = caravan.base / "current.new"
    temporary.symlink_to(third)
    os.replace(temporary, caravan.link)
    check.that(until(lambda: caravan.process.poll() is not None, RELEASE_LOOKS_EVERY * 4), "the old process did not end for a release of before")
    check.that(caravan.process.poll() == 0, f"it ended with {caravan.process.poll()}")
    check.that("one that cannot be handed this one's sockets" in (caravan.base / "controller.log").read_text(errors="replace"), "the controller does not say why it ends")
    # Nothing else ends a proxy in a session of its own: left behind, it would hold the entry's port against the proxy of the next controller.
    check.that(until(lambda: not listening(entry), 8), "the proxy outlived the controller that ended and holds the entry's port")


def a_killed_controller_takes_its_proxy_along(raw, program, proxy_program, check):
    """The same with no word from the controller: a `kill -9`, or a preview pane closing. It is told by its parent, not by a goodbye."""
    caravan = Caravan(raw, program, proxy_program)
    try:
        caravan.wait()
        caravan.sign_in()
        port = caravan.ask("GET", "/api/agent-proxy-entry")[1].get("port")
        check.that(port == caravan.entry, f"the entry is not on the port this run gave it, {caravan.entry}: {port}")
        check.that(until(lambda: listening(port)), f"the proxy does not listen on the entry's port {port}")
        caravan.process.kill()
        caravan.process.wait(5)
        killed = time.time()
        check.that(until(lambda: not listening(port), 8), "the proxy of a killed controller holds the entry's port")
        # The next controller's proxy waits for this port (issue #772): a look every 250 ms, and a loaded machine gets the rest of the second.
        check.that(time.time() - killed < 1.2, f"it held the port for {time.time() - killed:.1f} s")
        said = raw / "data" / "logs" / "rust-proxy.log"
        check.that(until(lambda: "this version ends" in said.read_text(errors="replace"), 8), "the proxy of a killed controller did not end")
        check.that("the controller that keeps it is gone" in said.read_text(errors="replace"), "the proxy does not say why it left")
    finally:
        caravan.stop()


if __name__ == "__main__":
    main()
