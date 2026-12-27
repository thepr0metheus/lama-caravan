#!/usr/bin/env python3
"""The row the proxy names for a pool's next request is the one that takes it: the whole program, in every state a row can be in (issue #754).

The state file says the order a request would go through each pool's rows before one comes (`nextRows`, rust/crates/proxy/src/next_rows.rs), and
Routing marks the first of them with a triangle. The program runs here on a data folder of the test's own, with a fake machine and fake
providers behind it. Each state is a pool of its own: its first row, `r1`, is in that state, and its second, `r2`, is a live model. The row named
is read first; then one request is sent, and the model that answers it must be that row's. Between the two nothing may be asked of anybody.

What only the controller knows of a row — the silent machine of a model of no group, a model no card takes — is not here:
rust/crates/admin/src/cloud/next_row/tests.rs. The silence of a group's machine is on its mark (issue #761), and is here.

A binary not built is said out loud and skips, on a machine with no Rust; with CARAVAN_RUST_REQUIRED=1, as the CI job that built it sets, it is a
failure.

Run: cargo build -p proxy (in rust/), then python3 scripts/test_rust_next_row.py
"""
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
from pathlib import Path

from _ports import free_port
from test_rust_conformance import KEY, Binary, Client, Data, FakeMachine, a_picture

#: The least a request waits for a machine whose entry refuses, seconds: its row is given up after it (`EntryWait::PATIENCE`).
GIVEN_UP = 14
#: The most a connection may take, seconds: every address of the name, and a provider's handshake (`UpstreamCall::DIAL`, issue #761).
CONNECTED_IN = 10
#: The rest between two looks at the providers that took no connection, seconds (`UnreachedWatch::BEAT`, issue #772). They are looked at one by one.
LOOKED_IN = 10
#: The issue's own bound: what changed is told in this many seconds.
TOLD_IN = 5


def marked(state, **said):
    return {"onDemand": {"group": "g", "state": state, **said}}


#: The mark of a group's model whose machine does not report (issue #761).
SILENT = marked("silent", why="the machine box does not report: its models take no requests until it does")


class Providers(FakeMachine):
    """The machine and every provider: each model answers but the ones named to refuse, and an account's page says what is left of it."""

    USED = {"plenty": 5, "switch": 85, "stop": 96, "spent": 100, "reset": 100}
    REFUSALS = {"picture-1": (502, b'{"error":"try another"}'), "third-1": (502, b'{"error":"try another"}'), "cloud-1": (502, b'{"error":"try another"}'),
                "no-copy-1": (503, b'{"error":{"message":"not running","type":"server_error","code":"model_not_running"}}'),
                "refused-429-1": (429, b'{"error":{"message":"a limit"}}'), "refused-401-1": (401, b'{"error":{"message":"who are you"}}'),
                "refused-402-1": (402, b'{"error":{"message":"no money"}}'), "refused-500-1": (500, b'{"error":{"message":"it fell"}}')}

    def __init__(self):
        super().__init__(slots={"busy-1": 1, "busy-now-1": 1})
        #: The models whose answer waits for `release`.
        self.held = set()
        self.pages = 0

    def answer_usage_page(self, handler):
        self.pages += 1
        super().answer_usage_page(handler)

    def answer_unknown(self, handler, call):
        model = handler.payload.get("model")
        if model in self.held:
            self.release.wait(30)
        if model in self.REFUSALS:
            status, body = self.REFUSALS[model]
            self.json_answer(handler, status, body)
        elif handler.path.startswith("/backend-api/"):
            self.responses_stream(handler, self.SUBSCRIPTION_ANSWER)
        elif handler.path.endswith("/transcriptions"):
            self.answer_ear_hears(handler, call)
        else:
            self.json_answer(handler, 200, self.WHOLE)

    def models(self, pool=""):
        """The models asked so far, in order: of one pool, or every one."""
        with self.lock:
            return [name for name in (one["body"].get("model") for one in self.asked) if name.startswith(pool)]


class SilentPage:
    """A provider that takes a connection and never answers it: its page holds whoever asks for it."""

    def __init__(self):
        self.socket = socket.create_server(("127.0.0.1", 0))
        self.port = self.socket.getsockname()[1]
        self.asked = []
        threading.Thread(target=self.take, daemon=True).start()

    def take(self):
        while True:
            try:
                self.asked.append(self.socket.accept()[0])
            except OSError:
                return

    def holding(self):
        """Whether somebody still waits for its answer."""
        def open_(connection):
            connection.setblocking(False)
            try:
                return connection.recv(65536, socket.MSG_PEEK) != b""
            except BlockingIOError:
                return True
            except OSError:
                return False
        return any(open_(connection) for connection in self.asked)


class DeafAddress:
    """An address that takes no connection and refuses none, as a machine switched off: a listener whose queue is full."""

    def __init__(self):
        self.listener = socket.socket()
        self.listener.bind(("127.0.0.1", free_port()))
        self.listener.listen(1)
        self.port = self.listener.getsockname()[1]
        self.queued = []
        while not self.full():
            pass

    def full(self):
        self.queued.append(socket.socket())
        self.queued[-1].settimeout(0.5)
        try:
            self.queued[-1].connect(self.listener.getsockname())
        except OSError:
            return True
        return False


class World:
    """The data folder, the program over it and what it says."""

    #: State of the first row → what its output says beside a live one's.
    MACHINE = {
        "live": {}, "on-card": marked("open"), "says-no-copies": {"copyPorts": None}, "speech": {"jobs": ["asr"]},
        "failed": {"stopped": True, "copyPorts": [], **marked("failed", why="no room on GPU 0")},
        "group-off": {"stopped": True, "copyPorts": [], **marked("off", why="the group is off")},
        "machine-silent": {"stopped": True, "copyPorts": [], **SILENT},
        "stopped": {"stopped": True, "copyPorts": []}, "no-copy": {"copyPorts": []}, "model-of-hours": {},
        "parked": {"stopped": True, "copyPorts": [], **marked("held")}, "busy": {},
        "parked-now": {"stopped": True, "copyPorts": [], **marked("held")}, "busy-now": {},
        "falls-silent": {"stopped": True, "copyPorts": [], **marked("held")},
        "down": {}, "machine-off": {}, "moves": {}, "picture": {"inputs": ["text"]},
    }
    #: State of the first row → the row, where no output or account of its own makes it.
    ROWS = {"switched-off": {"output": "mm:switched-off-2", "enabled": False}, "no-cable": {}, "model-gone": {"output": "mm:nothing-here"},
            "account-gone": {"accountId": "nobody", "model": "m"}}
    #: The accounts of a key, and what a request finds there.
    KEYS = ("key", "signed-out", "not-listed", "account-of-hours", "refused-429", "refused-401", "refused-402", "refused-500", "no-handshake", "provider-gone")
    #: The subscriptions, by what their page says is used (`Providers.USED`).
    SUBSCRIPTIONS = ("plenty", "switch", "stop", "spent", "reset")

    def __init__(self, binary):
        self.binary = Path(binary).resolve()   # it runs in a folder of its own, and CI says it by a path from the repository's root
        self.folder = Path(tempfile.mkdtemp(prefix="caravan-next-row-")).resolve()
        for name in ("config", "state", "secrets", "logs/proxy-events"):
            (self.folder / name).mkdir(parents=True)
        self.state_file = self.folder / "state" / "agent-proxy-state.json"
        self.providers, self.silent, self.no_handshake, self.off = Providers(), SilentPage(), SilentPage(), DeafAddress()
        self.entry, self.down_port, self.gone_port = free_port(), free_port(), free_port()
        self.outputs = {}
        for state, said in self.MACHINE.items():
            port = {"down": self.down_port, "machine-off": self.off.port}.get(state, self.providers.port)
            self.outputs[f"{state}-1"] = {"copyPorts": [port], "upstreamPort": port, **said}
        for state in (*self.MACHINE, *self.ROWS, *self.KEYS, *self.SUBSCRIPTIONS, "silent"):
            self.outputs[f"{state}-2"] = {"jobs": ["asr"]} if state == "speech" else {}
        self.outputs["eyes"] = {"inputs": ["text", "image"]}
        self.outputs["picture-2"] = {"inputs": ["text"]}
        self.outputs.update({"cloud-1": {}, "third-1": {}, "third-2": dict(self.MACHINE["parked"]), "third-3": marked("open")})
        self.wait_for_a_busy_model = 60
        #: The row of the pool `silent` that goes first: an edit of it makes the watch of the pools decide it again.
        self.silent_first = True
        self.write_cloud()
        self.write_outputs()
        self.process = None

    def write(self, name, said):
        path = self.folder / name
        tmp = path.with_suffix(".tmp")
        tmp.write_text(said if isinstance(said, str) else json.dumps(said), encoding="utf-8")
        tmp.replace(path)

    def write_outputs(self):
        output = lambda name, said: {"id": f"mm:{name}", "upstreamType": "machine", "upstreamModel": name, "name": name, "hostId": "box", "jobs": ["llm"],
                                     "upstreamHost": "127.0.0.1", "upstreamPort": self.providers.port, "copyPorts": [self.providers.port], **said}
        policy = {"maxSlots": 1, "queueLimitSec": 0, "queueYieldSec": self.wait_for_a_busy_model, "loadingModelWaitSec": 0, "stickySlotSec": 0}
        route = {"label": "client", "id": "c-client", "kind": "consumer", "apiKey": KEY, "enabled": True, "upstreamType": "cloud"}
        self.write("config/agent-proxies.json", {"routes": [route], "policy": policy, "entry": {"port": self.entry}, "stopRequests": [],
                                                 "routers": [{"id": "router:default", "name": "r", "outputs": [output(*one) for one in self.outputs.items()]}]})

    def write_cloud(self):
        origin = f"http://127.0.0.1:{self.providers.port}"
        subscription = lambda id_, there: {"id": id_, "name": id_, "type": "openai-subscription", "accountType": "openai-subscription", "baseUrl": f"{there}/backend-api", "authMode": "oauth"}
        there = {"no-handshake": f"https://127.0.0.1:{self.no_handshake.port}/v1", "provider-gone": f"http://127.0.0.1:{self.gone_port}/v1"}
        accounts = [{"id": id_, "name": id_, "type": "custom", "baseUrl": there.get(id_, f"{origin}/provider/v1"), "authMode": "apiKey"} for id_ in self.KEYS]
        accounts += [subscription(id_, origin) for id_ in self.SUBSCRIPTIONS] + [subscription("silent", f"http://127.0.0.1:{self.silent.port}")]
        first = {**{state: {"output": f"mm:{state}-1"} for state in self.MACHINE}, **self.ROWS,
                 **{id_: {"accountId": id_, "model": f"{id_}-1"} for id_ in (*self.KEYS, *self.SUBSCRIPTIONS, "silent")}}
        rows = lambda state, row: [{"id": "r1", **row}, {"id": "r2", "output": f"mm:{state}-2"}]
        pools = [{"id": state, "name": f"pool {state}", "steps": rows(state, row)[::1 if state != "silent" or self.silent_first else -1]} for state, row in first.items()]
        pools += [{"id": "nobody", "name": "pool nobody", "steps": [{"id": "r1", "output": "mm:group-off-1"}, {"id": "r2"}]},
                  {"id": "last-resort", "name": "pool last-resort", "steps": [{"id": "r1", "accountId": "switch", "model": "switch-1"}, {"id": "r2", "output": "mm:failed-1"}]},
                  {"id": "came-back", "name": "pool came-back", "steps": [{"id": "r1", "output": "mm:down-1"}]}]
        pools += [{"id": "third", "name": "pool third", "steps": [{"id": f"r{i}", "output": f"mm:third-{i}"} for i in (1, 2, 3)]},
                  {"id": "cloud", "name": "pool cloud", "steps": [{"id": "r1", "output": "mm:cloud-1"}, {"id": "r2", "accountId": "key", "model": "cloud-2"}]}]
        levels = {id_: {f"{id_}-1": {"stopAt": {"18000": 5}, "switchAt": {"18000": 30}}} for id_ in ("plenty", "switch", "stop")}
        # A file of a release before #766: it kept the hours a model was open in, and these two were closed all week. Nobody reads them now.
        closed = {"enabled": True, "windows": []}
        self.write("config/cloud-providers.json", {"reader": "eyes", "accounts": accounts, "pools": pools, "levels": levels,
                                                   "schedules": {"acc:account-of-hours/account-of-hours-1": closed, "out:mm:model-of-hours-1": closed}})
        self.write("state/model-catalog.json", {"accounts": {"not-listed": {"models": [{"id": "another"}]}}})
        secrets = {id_: {"apiKey": f"a-key-of-{id_}"} for id_ in self.KEYS if id_ != "signed-out"}
        signed = lambda claim: {"oauth": {"accessToken": Data.token_for(claim), "refreshToken": "r", "expiresAt": int(time.time()) + 90_000}}
        self.write("secrets/provider-secrets.json", {**secrets, **{id_: signed(id_) for id_ in (*self.SUBSCRIPTIONS, "silent")}})

    def start(self):
        env = {key: value for key, value in os.environ.items() if not key.startswith(("AGENT_PROXY_", "CARAVAN_", "CLOUD_"))}
        env.update({"CARAVAN_DATA_DIR": str(self.folder), "AGENT_PROXY_HOST": "127.0.0.1", "CARAVAN_RUST_ENTRY_PORT": str(self.entry), "TZ": "UTC"})
        with open(self.folder / "processes.log", "ab") as log:
            self.process = subprocess.Popen([str(self.binary)], env=env, stdout=log, stderr=log, cwd=str(self.folder))
        self.until(lambda state: state.get("pid") == self.process.pid and "came-back" in state.get("nextRows", {}), "the program's first word")

    def stop(self):
        self.process.send_signal(signal.SIGTERM)
        self.process.wait(20)

    def state(self):
        try:
            return json.loads(self.state_file.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return {}

    def journal(self):
        """The rows of the program's journal, in their order."""
        return [json.loads(line) for path in sorted((self.folder / "logs" / "proxy-events").glob("*.jsonl")) for line in path.read_text(encoding="utf-8").splitlines()]

    def last_number(self):
        """The number of the last request: the program counts them, and each takes the next one."""
        return int([row for row in self.journal() if row["requestId"]][-1]["requestId"].rsplit("-", 1)[-1])

    #: What only the clock changes in the state: when it was written, and how old a model's verdict is.
    CLOCK = ("time", "ageSec", "retryInSec")

    @classmethod
    def unclocked(cls, said):
        return {name: cls.unclocked(part) for name, part in said.items() if name not in cls.CLOCK} if isinstance(said, dict) else said

    def remembers(self):
        """What the world and the program hold, whatever the time is."""
        return {"asked": self.providers.models(), "pages": self.providers.pages, "journal": len(self.journal()),
                **{f"the state's {name}": part for name, part in self.unclocked(self.state()).items()}}

    def until(self, said, what, seconds=10):
        """Waits for the state file to say it, and how long that took."""
        since = time.monotonic()
        while time.monotonic() - since < seconds:
            if said(self.state()):
                return time.monotonic() - since
            time.sleep(0.02)
        raise AssertionError(f"{what}: not said in {seconds} s; {(self.folder / 'processes.log').read_text(errors='replace')[-600:]}")

    #: A turn of the state file and what its write takes: what the last request changed is in it.
    TURN = 0.4

    def named(self, pool):
        """The row the next request would go to: its id, `?` after it when its limit was not read; `nobody`."""
        time.sleep(self.TURN)
        said = self.state()["nextRows"][pool]
        if not said["order"]:
            return "nobody"
        row = said["order"][0]
        return row + ("?" if said["reasons"][row] == "unread" else "")

    def ask(self, pool, timeout=40):
        """One request to the pool, and the row whose model answered it: `nobody` for a refusal of the pool's own."""
        # The pools whose rows borrow another's models.
        models = {"last-resort": "switch-", "came-back": "down-"}.get(pool, f"{pool}-")
        before = len(self.providers.models(models))
        path, kind = "/v1/chat/completions", "application/json"
        body = json.dumps({"model": f"pool {pool}", "messages": [{"role": "user", "content": "hi"}]}).encode()
        if pool == "picture":
            body = a_picture("pool picture", "UmVk")
        if pool == "speech":
            path, kind = "/v1/audio/transcriptions", "multipart/form-data; boundary=x"
            body = f'--x\r\nContent-Disposition: form-data; name="model"\r\n\r\npool {pool}\r\n--x\r\nContent-Disposition: form-data; name="file"; filename="a.wav"\r\n\r\nRIFF\r\n--x--\r\n'.encode()
        answer = Client.ask(self.entry, "POST", path, {"Authorization": f"Bearer {KEY}", "Content-Type": kind}, body, timeout=timeout)
        asked = self.providers.models(models)[before:]
        if answer.status != 200:
            return "nobody" if answer.status == 503 and not asked else f"status {answer.status} after {asked}"
        return f"r{asked[-1].rsplit('-', 1)[-1]}"


class Checks:
    """What is asked of the world, and what came of it."""

    #: State of the first row → the row that must take the next request.
    SURE = {"live": "r1", "on-card": "r1", "says-no-copies": "r1", "speech": "r1", "failed": "r2", "group-off": "r2", "machine-silent": "r2", "stopped": "r2",
            "no-copy": "r2",
            "model-of-hours": "r1", "switched-off": "r2", "no-cable": "r2", "model-gone": "r2", "account-gone": "r2", "key": "r1", "signed-out": "r2",
            "not-listed": "r2", "account-of-hours": "r1", "nobody": "nobody"}
    #: The same of a subscription, once its page was read.
    READ = {"plenty": "r1", "switch": "r2", "stop": "r2", "spent": "r2", "last-resort": "r1"}

    def __init__(self, world):
        self.world = world
        self.rows, self.failures, self.connected = [], [], {}

    def hold(self, what, true):
        if not true:
            self.failures.append(what)

    def compare(self, state, expected, pool=None, serve=None, note=""):
        """The row named, then the row that answered: both the expected one."""
        pool = pool or state
        named = self.world.named(pool)
        served = serve() if serve else self.world.ask(pool)
        self.rows.append((state, named, served, note))
        self.hold(f"{state}: named {named}, answered {served}, expected {expected}", named == served == expected)

    def held_back(self, state, open_):
        """A request to a model that cannot take it now waits for it: nobody is asked until `open_`, then that row answers."""
        served, before = [], len(self.world.providers.models(f"{state}-"))
        asking = threading.Thread(target=lambda: served.append(self.world.ask(state)))
        asking.start()
        asking.join(1.5)
        self.hold(f"{state}: asked while its model could not take it: {served}", not served and len(self.world.providers.models(f"{state}-")) == before)
        open_()
        asking.join(20)
        return served[0] if served else "no answer"

    def on_row(self, pool, number, phase):
        item = {}

        def found(state):
            items = [item for agent in state.get("agents", {}).values() for item in agent["active"] if item.get("cloudPoolId") == pool]
            if len(items) == 1 and items[0].get("poolStepId") == f"r{number}" and items[0]["phase"] == phase:
                item.update(items[0])
            return item

        self.world.until(found, f"{pool} on row {number}")
        admitted = phase == "upstream" and item["upstreamType"] == "machine"
        self.hold(f"{pool} row {number}: wrong slot", bool(item.get("slotAt")) == admitted)
        stale = {key: item[key] for key in ("status", "response") if item.get(key) is not None}
        self.hold(f"{pool} row {number} still carries {stale}", not stale)
        return item

    def retry(self, pool):
        """A 502 after admission. Look while the next row waits, before its own admission can hide the previous slot (#773)."""
        world = self.world
        waits = pool == "third"
        if not waits:
            world.providers.held.add(f"{pool}-2")
            world.providers.release.clear()
        answers = []
        asking = threading.Thread(target=lambda: answers.append(world.ask(pool)))
        asking.start()

        try:
            second = self.on_row(pool, 2, "queued" if waits else "upstream")
            if pool == "picture":
                reading = tuple(second.get(key) for key in ("readerName", "readerPictures", "readerKept"))
                self.hold(f"the second text model lost the reading: {reading}", reading == ("eyes", 1, 0))
            elif pool == "cloud":
                self.hold("the cloud still occupies the first machine",
                          second["routedOutputId"] == "cb:cloud" and second["providerId"] == "cloud" and second["upstreamType"] == "cloud"
                          and second["cloudAccountId"] == "key" and not any(second.get(key) for key in ("upstream", "upstreamHost", "upstreamPort")))
            else:
                # A queue yields only to a row ready when the request came. Its card goes away before the hand-off.
                world.outputs["third-3"].update(world.MACHINE["parked"])
                world.write_outputs()
                third = self.on_row(pool, 3, "queued")
                self.hold("the same request waits only at the third model after yielding",
                          second["id"] == third["id"] and second["startedAt"] == third["startedAt"]
                          and second["routedOutputId"] == "mm:third-2" and third["routedOutputId"] == "mm:third-3"
                          and second["queue"]["since"] < third["queue"]["since"])
        finally:
            if not waits:
                world.providers.release.set()
            else:
                for model in ("third-2", "third-3"):
                    world.outputs[model].update(stopped=False, copyPorts=[world.providers.port], **marked("open"))
                world.write_outputs()
            asking.join(20)
        self.hold(f"{pool}: the answer after retry: {answers}", answers == (["r3"] if waits else ["r2"]))
        events = [r for r in world.journal() if r.get("requestId") == second["id"]]
        self.hold(f"{pool}: the first model did not refuse after admission",
                  any(r["event"] == "upstream_started" and r["item"].get("slotAt") and r["item"]["routedOutputId"] == f"mm:{pool}-1" for r in events)
                  and any(r["event"] == "pool_retry" and r.get("status") == 502 for r in events))
        if pool == "picture":
            self.hold("two text models share one reading", world.providers.models("eyes") == ["eyes"])
        if waits:
            self.hold("the second row did not yield", any(r["event"] == "queue_yield" for r in events))

    def retries(self):
        world = self.world
        world.wait_for_a_busy_model = 3
        world.write_outputs()
        self.retry("third")
        self.retry("cloud")
        self.retry("picture")

    def machine_falls_silent(self):
        """A request waits for a model off its card as its machine falls silent: it goes on by itself, and the next one is told."""
        since = []
        silent = lambda: (since.append(time.monotonic()), self.world.outputs["falls-silent-1"].update(SILENT), self.world.write_outputs())
        served = self.held_back("falls-silent", silent)
        self.unheard_took = time.monotonic() - since[0]
        self.hold(f"falls silent: the request that waited went on to {served} after {self.unheard_took:.1f} s", served == "r2" and self.unheard_took < TOLD_IN)
        self.compare("its machine fell silent", "r2", pool="falls-silent")

    def says_nothing(self, state):
        """An address that takes no connection and refuses none, or takes it and says no word of the handshake: a request is held by it for as long as a
        connection may take, and not for the ten minutes an answer may be silent."""
        since = time.monotonic()
        served = self.world.ask(state)
        self.connected[state] = took = time.monotonic() - since
        self.hold(f"{state}: the request went on to {served} after {took:.1f} s", served == "r2" and CONNECTED_IN - 1 < took < CONNECTED_IN + 3)

    def provider_is_asked_last(self):
        """A provider no connection could be made to (issue #772): the request after the one that found it out goes past it and does not wait. Nobody's
        request finds out that it is back: once its address takes a connection, its row is named again."""
        since = time.monotonic()
        self.compare("no handshake a moment ago", "r2", pool="no-handshake")
        took = time.monotonic() - since
        self.hold(f"no-handshake: the next request waited too, {took:.1f} s", took < CONNECTED_IN / 2)
        self.hold("provider-gone: the first request goes on", (self.world.named("provider-gone"), self.world.ask("provider-gone")) == ("r1", "r2"))
        self.compare("its provider refused a connection", "r2", pool="provider-gone")
        with socket.create_server(("127.0.0.1", self.world.gone_port)):
            back = lambda state: state["nextRows"]["provider-gone"]["order"] == ["r1", "r2"]
            # The provider that says no word of the handshake is looked at in the same round, and holds it for as long as a connection may take.
            self.back_took = self.world.until(back, "the row of the provider that is back is named again", LOOKED_IN + CONNECTED_IN + TOLD_IN)

    def machine_goes_down(self):
        """A model whose machine refuses connections: the first request finds it out and goes on, the next one is told."""
        self.hold("down: nobody knows of it before a request", self.world.named("down") == "r1")
        since = time.monotonic()
        served = self.world.ask("down")
        self.down_took, self.down_at = time.monotonic() - since, time.monotonic()
        self.hold(f"down: the request went on to {served} after {self.down_took:.1f} s", served == "r2" and self.down_took >= GIVEN_UP)
        self.compare("its machine refused the last request", "r2", pool="down")

    def machine_comes_back(self):
        """Its probe is due half a minute after: the pool's only row is asked again, and answers."""
        time.sleep(max(0.0, self.down_at + 31 - time.monotonic()))
        self.world.outputs["down-1"].update(upstreamPort=self.world.providers.port, copyPorts=[self.world.providers.port])
        self.world.write_outputs()
        self.compare("its probe is due", "r1", pool="came-back")

    def failed_provider_is_asked_again(self):
        """A provider that failed (issue #787) is asked again half a minute after: its row takes the next request as before."""
        time.sleep(max(0.0, self.failed_at + 31 - time.monotonic()))
        self.world.providers.REFUSALS = {model: said for model, said in self.world.providers.REFUSALS.items() if model != "refused-500-1"}
        self.compare("half a minute after its provider failed", "r1", pool="refused-500")
        self.compare("its provider is well again", "r1", pool="refused-500")

    def waits(self):
        world = self.world
        opened = lambda state: (world.outputs[f"{state}-1"].update(stopped=False, copyPorts=[world.providers.port], **marked("open")), world.write_outputs())
        self.compare("parked", "r1", serve=lambda: self.held_back("parked", lambda: opened("parked")), note="waited for the card")
        for state, waits in (("busy", 60), ("busy-now", 0)):
            world.wait_for_a_busy_model = waits
            world.write_outputs()
            world.providers.held.add(f"{state}-1")
            world.providers.release.clear()
            holding = threading.Thread(target=lambda name=state: world.ask(name))
            holding.start()
            world.until(lambda said, name=state: f"{name}-1" in world.providers.models(f"{name}-"), f"{state}: the request that holds the model")
            if waits:
                self.compare(state, "r1", serve=lambda: self.held_back("busy", world.providers.release.set), note="waited for its place")
            else:
                self.compare("busy, queueYieldSec 0", "r2", pool=state)
                self.compare("parked, queueYieldSec 0", "r2", pool="parked-now")
                world.providers.release.set()
            holding.join(20)

    def limits(self):
        """Before anybody asked a page the row is unknown, and the pages say nothing of a look; after one request the row named is the row that serves."""
        for state in ("plenty", "switch", "stop", "spent"):
            self.hold(f"{state}: known before anybody read it", self.world.named(state) == "r1?")
            self.world.ask(state)
        for state, row in self.READ.items():
            self.compare(state, row)
        for state in ("refused-429", "refused-401", "refused-402", "refused-500"):
            self.hold(f"{state}: the first request goes on", (self.world.named(state), self.world.ask(state)) == ("r1", "r2"))
            self.failed_at = time.monotonic()
            self.compare(state, "r2", note="after the provider's refusal")

    def reset_by_hand(self):
        """A reset after the reading that said the limit is spent: the row is not held by it, and what is left only the provider could say."""
        self.world.ask("reset")
        self.compare("spent, before a reset by hand", "r2", pool="reset")
        self.world.write("state/subscription-resets.json", {"resets": {"reset": time.time()}})
        self.world.providers.USED = {**self.world.providers.USED, "reset": 3}
        named = self.world.named("reset")
        served = self.world.ask("reset")
        self.rows.append(("spent, after a reset by hand", named, served, "the request read the page anew"))
        self.hold(f"a reset by hand: named {named}, answered {served}", (named, served) == ("r1?", "r1"))
        self.compare("read since the reset", "r1", pool="reset")

    def new_version(self):
        """Another process knows what the one before it read; a file that does not read stops nothing."""
        self.world.stop()
        pages = self.world.providers.pages
        self.world.start()
        for state, row in self.READ.items():
            self.compare(f"{state}, after a restart", row, pool=state)
        self.hold(f"after a restart: {self.world.providers.pages - pages} pages asked", self.world.providers.pages == pages)
        self.world.stop()
        self.world.write("state/agent-proxy-state.json", '{"subscriptionUsage": {"plenty"')
        self.world.start()
        self.hold("a broken state file: the program stands and knows nothing", self.world.named("plenty") == "r1?")
        self.hold("a broken state file: and serves", self.world.ask("plenty") == "r1")

    def silent_page(self):
        """The watch of the edited pools waits for a provider's page that says nothing; a model fails meanwhile, and its pool is told in time."""
        self.world.silent_first = False
        self.world.write_cloud()
        self.world.until(lambda state: self.world.silent.asked, "the page is asked for the edited pool")
        self.world.outputs["moves-1"].update(self.world.MACHINE["failed"])
        self.world.write_outputs()
        self.silent_took = self.world.until(lambda state: state["nextRows"]["moves"]["order"] == ["r2"], "the row that failed is passed over", TOLD_IN)
        self.hold("the page answered: nothing was proved", self.world.silent.holding())
        self.compare("failed while a page is silent", "r2", pool="moves")

    #: Longer than the state file waits to be written when nothing moved, seconds.
    QUIET = 5.5

    def quiet(self):
        """Looks with no request on the way: nobody is asked, the journal does not grow, and all the program remembers stays but its clock — no choice,
        no switch in the history. Nothing moved, so its state is written by the clock alone and not at every look. The next request finds nobody in the
        queue and takes the number after the last one's."""
        world, written = self.world, set()
        world.ask("live")
        time.sleep(world.TURN)
        before, last, since = world.remembers(), world.last_number(), time.monotonic()
        while time.monotonic() - since < self.QUIET:
            written.add(world.state_file.stat().st_ino)
            time.sleep(0.05)
        after = world.remembers()
        self.hold(f"looks changed {[part for part in {**before, **after} if before.get(part) != after.get(part)]}", before == after)
        self.hold(f"the state was written {len(written) - 1} times in {self.QUIET} s", len(written) in (2, 3))
        world.ask("live")
        self.hold(f"request {last}, then request {world.last_number()}", world.last_number() == last + 1)
        self.hold(f"who waits, by the journal: {world.journal()[-1]['queue']}", world.journal()[-1]["queue"] == [])

    def run(self):
        self.hold("every pool is told, and none was decided", self.world.state()["pools"] == {"pools": {}, "events": []} and not self.world.providers.pages)
        # A request to a machine that refuses takes a quarter of a minute, and the machine's probe is due half a minute after: beside the rest.
        beside = [threading.Thread(target=self.machine_goes_down), *(threading.Thread(target=self.says_nothing, args=[state]) for state in ("machine-off", "no-handshake"))]
        for one in beside:
            one.start()
        for state, row in self.SURE.items():
            self.compare(state, row)
        self.limits()
        self.machine_falls_silent()
        self.waits()
        self.reset_by_hand()
        self.silent_page()
        for one in beside:
            one.join()
        self.compare("its machine is switched off", "r2", pool="machine-off")
        self.quiet()
        self.provider_is_asked_last()
        self.machine_comes_back()
        self.failed_provider_is_asked_again()
        self.retries()
        self.new_version()


def main():
    binary = Binary.find()
    if binary is None or not binary.exists():
        words = "rust next row: no binary (cargo build -p proxy in rust/, or CARAVAN_RUST_PROXY_BIN)"
        print(f"{words}: {'FAILED, this job must have one' if os.environ.get('CARAVAN_RUST_REQUIRED') else 'SKIPPED, nothing was asked'}")
        return 1 if os.environ.get("CARAVAN_RUST_REQUIRED") else 0
    world = World(binary)
    checks = Checks(world)
    try:
        world.start()
        checks.run()
    finally:
        if world.process and world.process.poll() is None:
            world.stop()
    for state, named, served, note in checks.rows:
        print(f"  {state:40} named {named:8} answered {served:8} {note}")
    if checks.failures:
        print(f"rust next row: FAILED, {len(checks.failures)} of {len(checks.rows)} states ({binary})")
        print("\n".join(f"  - {failure}" for failure in checks.failures))
        return 1
    shutil.rmtree(world.folder)
    print(f"rust next row: ok, {len(checks.rows)} requests went where they were said to; a machine that refuses is left after {checks.down_took:.1f} s, "
          f"a group's machine that falls silent after {checks.unheard_took:.1f} s, one switched off after {checks.connected['machine-off']:.1f} s, "
          f"a provider with no handshake after {checks.connected['no-handshake']:.1f} s, one that is back is named after {checks.back_took:.1f} s, "
          f"a change is told in {checks.silent_took:.1f} s beside a silent page")
    return 0


if __name__ == "__main__":
    sys.exit(main())
