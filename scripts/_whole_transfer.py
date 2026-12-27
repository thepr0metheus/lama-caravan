"""The two-card story of test_rust_whole. All paths and processes belong to that test's temporary machine."""
import http.client
import json
import time
from concurrent.futures import ThreadPoolExecutor

from test_rust_alone import until


class GroupTransfer:
    """A client of the public routes and an observer of the scout and proxy. One assembly throughout."""

    POST = "/api/on-demand/group/transfer"
    #: What its lines begin with.
    SAYS = "transfer"

    def __init__(self, whole, model, contents, name):
        self.w = whole
        self.copy = whole.scout.base / "work" / model
        self.contents = contents
        self.name = name
        self.cell = whole.board_id
        self.list_path = f"/api/on-demand/groups?hostId={whole.host}&transfers=1"
        self.data = whole.caravan.base / "data"
        self.machine = whole.scout.base
        self.trace = self.machine / "model.jsonl"

    def note(self, event, **fields):
        self.w.check.say(f"{self.SAYS} " + json.dumps({"at": time.time(), "event": event, **fields}))

    @staticmethod
    def require(condition, detail):
        if not condition:
            raise AssertionError(detail)

    def commands(self):
        lines = (self.machine / "scout.log").read_text(errors="replace").splitlines()
        # The scout in this stand advertises checksHostId. A bare order would still work here and be unsafe at a reused address.
        orders = ("stop", "start")
        for line in lines:
            self.require(not any(f'"POST /api/llama-node/{op}"' in line for op in orders), line)
        return [op for line in lines for op in orders if f'"POST /api/llama-node/{op}?addressed"' in line]

    def group(self, op, **params):
        status, response, _ = self.w.ask("POST", "/api/on-demand/group/" + op, params)
        self.require(status == 200, (op, status, response))
        return response

    def groups(self, **auth):
        status, body, _ = self.w.ask("GET", self.list_path, **auth)
        self.require(status == 200 and body["transferVersion"] == 1, (status, body))
        return {g["id"]: g for g in body["groups"]}

    def member(self, group):
        groups = self.groups()
        members = [(g["id"], c) for g in groups.values() for c in g["cells"]]
        self.require(len(members) == 1 and members[0][0] == group, members)
        row = members[0][1]
        self.require(row["cellId"] == self.cell and row["output"] == self.output, row)
        return row

    def held(self):
        facts = self.w.on_scout("GET", "/api/llama-node/cache")[1]["work"]["held"]
        self.require(self.copy.read_bytes() == self.contents, "the model changed")
        return facts

    def retained(self):
        facts = self.held()
        self.require(facts == self.original and self.copy.stat().st_ino == self.inode, facts)

    def request(self, source, dest):
        def available():
            self.verdict = next(v for v in self.groups()[dest]["transfers"]
                                if v["cellId"] == self.cell and v["fromGroupId"] == source)
            return self.verdict["may"]

        if not until(available, 15):
            raise AssertionError(self.verdict)
        self.note("preview", destination=dest, verdict=self.verdict)
        return {"cellId": self.cell, "fromGroupId": source, "toGroupId": dest, "expected": self.verdict["expected"]}

    def post(self, body, expected, **auth):
        status, result, _ = self.w.ask("POST", self.POST, body, **auth)
        self.note("POST", request=body, status=status, response=result)
        self.require(status == expected, (status, result))
        if status in (401, 403):
            self.require("committed" not in result, result)
        else:
            self.require(result["committed"] is (status == 200) and result["ok"] is (status == 200), result)
        return result

    def move(self, source, dest, intent):
        body = self.request(source, dest)
        answer = self.post(body, 200)
        self.require(answer["from"] == {"groupId": source, "cellIds": [], "on": body["expected"]["from"]["on"]}
                     and answer["to"] == {"groupId": dest, "cellIds": [self.cell], "on": body["expected"]["to"]["on"]}
                     and answer["transition"] == intent and answer["revision"] != body["expected"]["revision"], answer)
        row = self.member(dest)
        self.require(row["run"]["revision"] == answer["revision"], row)
        self.note("saved", output=self.output, group=dest, run=row["run"])
        self.retained()
        return body

    def rejected(self, a, b):
        before = self.commands()
        body = self.request(a, b)
        old = self.member(a)["run"]
        self.require(self.w.ask("GET", self.list_path, port=self.w.caravan.port)[0] == 401, "anonymous list")
        self.post(body, 401, port=self.w.caravan.port)
        account = {"username": "reader", "password": "test-only-reader"}
        self.require(self.w.ask("POST", "/api/auth/users", {**account, "role": "viewer"})[0] == 200, "viewer")
        cookie = self.w.ask("POST", "/api/auth/login", account, port=self.w.caravan.port)[2]["set-cookie"].split(";")[0]
        viewer = {"port": self.w.caravan.port, "headers": {"Cookie": cookie}}
        self.require(self.groups(**viewer)[b]["transfers"] == [self.verdict], "viewer preview")
        self.post(body, 403, **viewer)
        self.post({**body, "switchOn": True}, 400)
        self.post({**body, "toGroupId": "gone"}, 404)
        status, refusal, _ = self.w.ask("POST", "/api/on-demand/group/add", {"cellId": self.cell, "groupId": b})
        self.require(status == 409 and refusal["key"] == "onDemandJoinOtherGroup", refusal)
        self.group("switch", groupId=b, on=True)
        self.require(self.post(body, 409)["key"] == "onDemandTransferChanged", "changed target")
        self.require(self.groups()[b]["on"] and self.member(a)["run"] == old and self.commands() == before, self.commands())
        self.retained()
        self.group("switch", groupId=b, on=False)
        self.note("refusals", commands=self.commands()[len(before):], run=old, add=refusal)

    def write_failure(self, source, dest):
        """A directory cannot be replaced with a file, even for root. Only the temporary controller is affected."""
        body = self.request(source, dest)
        before = self.commands()
        old = self.member(source)["run"]
        target = self.data / "state" / "admin.json"
        saved = target.with_suffix(".saved")
        target.rename(saved)
        try:
            target.mkdir()
            result = self.post(body, 500)
            self.require(result["key"] == "onDemandTransferSave", result)
        finally:
            if target.is_dir():
                target.rmdir()
            saved.replace(target)
        self.require(self.commands() == before and self.member(source)["run"] == old, self.commands())
        self.require(self.request(source, dest) == body, "a refused transfer changed the snapshot")
        self.retained()
        self.note("write failure", commands=self.commands()[len(before):], run=old)

    def lost(self, a, b):
        body = self.request(a, b)
        before = self.commands()
        conn = http.client.HTTPConnection("127.0.0.1", self.w.caravan.port, timeout=15)
        try:
            conn.request("POST", self.POST, json.dumps(body),
                         {"Content-Type": "application/json", "Cookie": self.w.caravan.cookie})
            # Wait for the first byte of the response (the handler has committed), discard even the status.
            self.require(conn.sock.recv(1) == b"H", "no response began")
        finally:
            conn.close()
        recovered = self.member(b)["run"]
        self.require(recovered["revision"] and recovered["state"] == "stopped", recovered)
        self.note("recovered-by-GET", request=body, group=b, run=recovered)
        # Independent replay check. Recovery above only read the list.
        self.post(body, 409)
        self.require(self.member(b)["run"] == recovered and before == self.commands(), self.commands())
        self.retained()

    def beat(self):
        status, _, _ = self.w.on_scout("POST", "/api/heartbeat", {})
        self.require(status == 200, status)

    def wait_run(self, group, state, card, *, places=None):
        limit = time.monotonic() + 40
        while True:
            self.beat()
            row = self.member(group)
            run = row["run"]
            ready = run["state"] == state and run["card"] == card and (state != "ready" or row["mark"] == "open")
            # A fast first report can cache an empty /props for 30 s. Establish capacity before timing the queue.
            if ready and places is not None:
                status, model, _ = self.w.on_scout("GET", f"/v1/models/{self.name}")
                ready = status == 200 and model["caravan"]["slots"] == places
            if ready:
                if state == "ready":
                    device = (self.machine / "device").read_text().split()
                    self.require(int(device[1]) == card, (run, device))
                self.note(state, group=group, run=run, commands=self.commands())
                self.retained()
                return run
            if time.monotonic() >= limit:
                raise AssertionError((state, row, self.commands(), self.w.told(5)))
            time.sleep(0.4)

    def complete_stream(self, stream):
        status, text = stream.result(5)
        self.require(status == 200 and text.count(b"data: ") == 4 and text.strip().endswith(b"[DONE]"), text)
        self.note("stream complete", parts=4, commands=self.commands())

    def remove_during_answer(self, group):
        """The assembly leaves the list now. Its process leaves the card only after the client has its answer (#772)."""
        gate = self.machine / "end-stream"
        with ThreadPoolExecutor(max_workers=1) as client:
            stream = client.submit(self.chat, "stream")
            try:
                active = until(lambda: self.member(group)["queue"]["running"] == 1 and self.events()[-1]["event"] == "stream", 10)
                self.require(active and not stream.done(), self.events())
                removed = self.group("remove", groupId=group, cellId=self.cell)
                stopped = removed["stopped"]
                self.require(removed["ok"] is True and stopped["sent"] is False
                             and stopped == {"sent": False, "why": f"{self.cell} will stop after its last answer"}, removed)
                self.require(not self.groups()[group]["cells"] and self.held()["assemblies"] == 0, removed)
                # Leave the stream open through fresh proxy readings and switch passes. Catch a stop even if the HTTP status was 200.
                early = until(lambda: stream.done() or self.commands() != ["start"], 6)
                node = self.w.scouts_cell()
                self.require(not early and node and node["running"] and node["pid"] == self.events()[-1]["pid"],
                             (node, self.commands(), self.events()))
                self.note("remove", stopped=stopped, commands=self.commands())
            finally:
                gate.touch()
            self.complete_stream(stream)
        gate.unlink()

        def stopped_once():
            commands = self.commands()
            self.require(commands in (["start"], ["start", "stop"]), commands)
            if commands == ["start"]:
                return False
            status, body, _ = self.w.on_scout("GET", "/api/llama-node/status")
            self.require(status == 200, (status, body))
            return body["nodes"] == [] and self.events()[-1]["event"] == "terminate"

        self.require(until(stopped_once, 40), (self.commands(), self.events()))
        self.note("stopped after answer", commands=self.commands(), events=self.events())

    def run(self):
        a, b = [self.group("create", hostId=self.w.host, cards=[index])["group"]["id"] for index in range(2)]
        self.group("add", groupId=a, cellId=self.cell)
        self.require(until(self.copy.is_file, 15), "copy missing")
        self.inode = self.copy.stat().st_ino
        self.original = self.held()
        self.require(self.original["assemblies"] == 1 and self.original["cells"][0]["cell"] == self.cell, self.original)
        self.output = self.groups()[a]["cells"][0]["output"]
        self.note("initial", output=self.output, held=self.original, path=self.list_path)
        self.rejected(a, b)
        self.lost(a, b)
        self.move(b, a, "none")
        self.require(self.commands() == [], self.commands())
        self.group("switch", groupId=a, on=True)
        self.wait_run(a, "ready", 0)
        self.key = self.w.ask("POST", "/api/consumers/create", {"name": "Transfer"})[1]["key"]
        self.remove_during_answer(a)
        self.group("switch", groupId=a, on=False)
        self.beat()
        self.group("add", groupId=a, cellId=self.cell, switchOn=True)
        self.group("switch", groupId=b, on=True)
        self.wait_run(a, "ready", 0, places=2)
        self.require(self.commands() == ["start", "stop", "start"], self.commands())
        self.write_failure(a, b)
        with ThreadPoolExecutor(max_workers=3) as clients:
            try:
                self.overlap(clients, a, b)
            finally:
                for gate in ("end-stream", "answer"):
                    (self.machine / gate).touch()
        before = self.commands()
        self.move(b, a, "pending")
        self.wait_run(a, "ready", 0)
        self.require(self.commands() == before + ["stop", "start"], self.commands())
        self.group("switch", groupId=b, on=False)
        before = self.commands()
        self.move(a, b, "stopping")
        self.require(until(lambda: self.mark() == "off", 6), "off not published")
        status, result = self.chat("off")
        self.require(status == 503 and result["error"]["code"] == "on_demand_off", (status, result))
        self.require(all(item["event"] != "off" for item in self.events()), self.events())
        self.note("off", status=status, response=result)
        self.wait_run(b, "stopped", None)
        self.require(self.commands() == before + ["stop"] and not self.groups()[b]["on"], self.commands())
        self.move(b, a, "none")
        self.wait_run(a, "ready", 0)
        self.group("switch", groupId=b, on=True)
        before = self.commands()
        (self.machine / "fail").touch()
        body = self.move(a, b, "pending")
        failed = self.wait_run(b, "failed", None)
        self.require(failed["error"] and self.commands() == before + ["stop", "start"], failed)
        self.post(body, 409)
        self.require(self.member(b)["run"] == failed and self.commands() == before + ["stop", "start"], failed)
        self.note("complete", output=self.output, commands=self.commands(), held=self.held(), events=self.events())

    @staticmethod
    def instrument(server, machine):
        """Only the two-card model waits for the test to release the stream and the two later answers."""
        hooks = r'''
from pathlib import Path
import signal
machine = Path(MACHINE_PATH)
def note(action):
    with (machine / "model.jsonl").open("a") as log:
        print(json.dumps({"at": time.time(), "event": action, "pid": os.getpid()}), file=log)
def gate(name):
    end = time.monotonic() + 22
    while not (machine / name).exists() and time.monotonic() < end:
        time.sleep(.02)
def finish(*_):
    (machine / "device").unlink(missing_ok=True)
    note("terminate")
    if (machine / "slow").exists():
        time.sleep(1.5)
    sys.exit(0)
signal.signal(signal.SIGTERM, finish)
if port:
    if (machine / "fail").exists():
        mode = "die"
    else:
        gpu = os.environ["CUDA_VISIBLE_DEVICES"]
        (machine / "new-device").write_text(f"{os.getpid()} {gpu}")
        (machine / "new-device").replace(machine / "device")
        note("launch on " + gpu)
'''.replace("MACHINE_PATH", repr(str(machine)))
        server = server.replace('if mode == "die":', hooks + '\nif mode == "die":')
        server = server.replace('        if body.get("stream"):',
                                '        note(body["probe"])\n        if not body.get("stream"):\n            gate("answer")\n        if body.get("stream"):')
        return server.replace('                self.wfile.flush()', '                self.wfile.flush()\n                gate("end-stream")')

    def proxy(self):
        path = self.data / "state" / "agent-proxy-state.json"
        state = json.loads(path.read_text())
        active = [item for agent in state["agents"].values() for item in agent["active"] if item.get("routedOutputId") == self.output]
        return state, active

    def mark(self):
        cfg = json.loads((self.data / "config" / "agent-proxies.json").read_text())
        return next(out["onDemand"]["state"] for router in cfg["routers"] for out in router["outputs"] if out["id"] == self.output)

    def events(self):
        return [json.loads(line) for line in self.trace.read_text().splitlines()]

    def chat(self, probe):
        body = {"model": self.name, "messages": [], "probe": probe, "stream": probe == "stream"}
        status, result, _ = self.w.ask("POST", "/v1/chat/completions", body, port=self.w.caravan.entry,
                                       headers={"Authorization": f"Bearer {self.key}"})
        self.note("answer", probe=probe, status=status)
        return status, result

    def queue(self, count):
        def waiting():
            state, entries = self.proxy()
            self.rows = sorted([row for row in entries if row["phase"] == "queued"], key=lambda r: r["queue"]["position"])
            return len(self.rows) == count and len(entries) == count + 1 and list(state["slotTotals"].values()) == [2]

        if not until(waiting, 6):
            raise AssertionError((self.proxy()[0].get("slotTotals"), self.proxy()[1]))
        self.require(self.mark() == "held", "not held")
        self.require([r["queue"]["position"] for r in self.rows] == list(range(count))
                     and all(r.get("slotAt") is None for r in self.rows), self.rows)
        self.note("held", output=self.output, totals=self.proxy()[0]["slotTotals"],
                  queue=[{"id": r["id"], "slotAt": r.get("slotAt"), **r["queue"]} for r in self.rows])
        return [r["id"] for r in self.rows]

    def overlap(self, clients, a, b):
        before = self.commands()
        stream = clients.submit(self.chat, "stream")
        self.require(until(lambda: self.member(a)["queue"]["running"] == 1, 10), "stream not running")
        self.note("stream", output=self.output)
        self.require(self.commands() == before, self.commands())
        body = self.move(a, b, "pending")
        self.require(until(lambda: self.mark() == "held", 6), "no hold for the old card")
        first = clients.submit(self.chat, "first")
        one = self.queue(1)
        second = clients.submit(self.chat, "second")
        both = self.queue(2)
        row = self.member(b)
        self.require(both[:1] == one and row["queue"]["waiting"] == 2 and row["queue"]["running"] == 1, row)
        self.require(not stream.done() and before == self.commands() and self.events()[-1]["event"] == "stream", self.events())
        self.note("queued", output=self.output, **row["queue"])
        (self.machine / "slow").touch()
        (self.machine / "end-stream").touch()
        self.complete_stream(stream)
        self.require(until(lambda: self.commands() != before, 10), "no stop")
        began = time.monotonic()
        self.note("stop", commands=self.commands())
        self.member(b)
        self.note("GET during slow stop", seconds=time.monotonic() - began)
        (self.machine / "slow").unlink()
        self.require(self.commands() == before + ["stop"], self.commands())
        report = clients.submit(self.beat)
        self.require(until(lambda: self.commands() == before + ["stop", "start"], 18), self.commands())
        self.note("start", commands=self.commands())
        report.result(15)
        self.require(until(lambda: len([r for r in self.proxy()[1] if r.get("slotAt")]) == 2, 10), self.proxy()[1])
        node = self.w.scouts_cell()
        self.require(node and node["running"] and node["ready"], node)
        self.note("scout ready", ready=node["ready"])
        self.require(until(lambda: len([e for e in self.events() if e["event"] in ("first", "second")]) == 2, 3), self.events())
        times = {r["id"]: r["slotAt"] for r in self.proxy()[1]}
        self.require(self.mark() == "open" and times[both[0]] <= times[both[1]], times)
        events = self.events()
        arrived = [item for item in events if item["event"] in ("first", "second")]
        launched = [item["pid"] for item in events if item["event"] == "launch on 1"]
        self.require(sorted(item["event"] for item in arrived) == ["first", "second"]
                     and len(launched) == 1 and all(item["pid"] == launched[0] for item in arrived), events)
        self.note("open", slots=times, events=events)
        (self.machine / "answer").touch()
        for client in (first, second):
            status, result = client.result(5)
            self.require(status == 200 and result["path"] == "/v1/chat/completions", (status, result))
        self.wait_run(b, "ready", 1)
        self.post(body, 409)
        self.require(self.commands() == before + ["stop", "start"], self.commands())
        self.member(b)
