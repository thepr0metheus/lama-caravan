"""A scout sample taken during an answer can reach the controller after stop (#734)."""
import time
from concurrent.futures import ThreadPoolExecutor

from _rust_source import ScoutReport
from _whole_transfer import GroupTransfer
from test_rust_alone import until


class LateReport(GroupTransfer):
    """`enabled`: the assembly has work to go on with in the destination. `answers`: whether the machine says its state when the controller asks for it
    right after the stop (#459). Where it does, that word is newer than the sample, which is not taken (#772). Where it does not, the sample is the last word of
    the machine, and nothing is stopped or started by it (#734)."""

    def run(self, enabled, answers):
        a, b = [self.group("create", hostId=self.w.host, cards=[index])["group"]["id"] for index in range(2)]
        self.group("add", groupId=a, cellId=self.cell, switchOn=True)
        if enabled:
            self.group("switch", groupId=b, on=True)
        self.require(until(self.copy.is_file, 15), self.copy)
        self.inode = self.copy.stat().st_ino
        self.original = self.held()
        self.output = self.groups()[a]["cells"][0]["output"]
        self.wait_run(a, "ready", 0)
        self.key = self.w.ask("POST", "/api/consumers/create", {"name": "Late"})[1]["key"]
        sample, taken, revision = self.capture(a, b, enabled, answers)
        self.require(until(lambda: self.commands() == ["start", "stop"], 10), self.commands())
        # A logged request is not its answer. The list now answers during the stop (#772). Wait for the scout to
        # drop the process and the switch to consume the reply, without a heartbeat that could replace our sample.
        finished = until(lambda: not self.nodes() and self.member(b)["run"]["state"] != "leaving", 10)
        after = self.member(b)["run"]
        self.require(finished and self.commands() == ["start", "stop"], (after, self.commands(), self.events()))
        self.note("stop accepted", run=after, commands=self.commands(), events=self.events())
        self.require(not self.nodes() and self.events()[-1]["event"] == "terminate", self.events())
        # Which of the two it is depends on how soon the machine's stand-in answers. A stand-in made quicker turned one into the other once.
        silent = "not read after the stop" in (self.w.caravan.base / "controller.log").read_text(errors="replace")
        self.require(silent is not answers, "the controller read the machine after the stop" if answers else "the machine answered in time")
        if answers:
            self.deliver(sample)
            self.goes_on(b, revision, taken)
        else:
            # lastSeen has whole seconds. Cross the receipt second to exercise the freshness test.
            time.sleep(1.01 - time.time() % 1)
            self.deliver(sample)
            self.observe(b, revision, taken, enabled)
            self.w.scout.slow_version.unlink()
            stopped = self.wait_run(b, "stopped", None)
            self.require(stopped["revision"] == revision and self.commands() == ["start", "stop"], stopped)
        if enabled:
            self.resume(b, revision, sample["llamaNodes"][0]["pid"])
        self.retained()

    def capture(self, a, b, enabled, answers):
        with ThreadPoolExecutor(max_workers=1) as client:
            stream = client.submit(self.chat, "stream")
            try:
                self.require(until(lambda: self.member(a)["queue"]["running"] == 1, 10), "no stream")
                self.move(a, b, "pending" if enabled else "stopping")
                self.require(until(lambda: self.mark() == ("held" if enabled else "off"), 8), self.mark())
                sample = self.w.on_scout("GET", "/api/state")[1]
                taken = time.time()
                node, = sample["llamaNodes"]
                run = self.member(b)["run"]
                self.note("report prepared", enabled=enabled, created=sample["time"], pid=node["pid"], run=run)
                self.require(node["id"] == self.cell and node["running"] and node["pid"] == self.events()[-1]["pid"], node)
                self.require(not stream.done() and self.commands() == ["start"], self.commands())
                if not answers:
                    self.w.scout.slow_version.touch()
            finally:
                (self.machine / "end-stream").touch()
            status, text = stream.result(5)
            self.require(status == 200 and text.count(b"data: ") == 4 and text.strip().endswith(b"[DONE]"), text)
            self.note("stream complete", parts=4, commands=self.commands())
        return sample, taken, run["revision"]

    def nodes(self):
        return self.w.on_scout("GET", "/api/llama-node/status")[1]["nodes"]

    def deliver(self, sample):
        # Use the same projection as the scout's heartbeat, without sending unrelated state or credentials. Its names and their count
        # are report.rs's own: a count kept here went stale when #715 took `engineInstall` out of the list.
        names = ScoutReport.kept()
        report = {k: sample[k] for k in names if k in sample}
        self.require(report["host"]["ip"] == "127.0.0.1", names)
        report["agentUrl"] = f"http://127.0.0.1:{self.w.scout.port}"
        status, _, _ = self.w.ask("POST", "/api/topology/client-heartbeat", report, port=self.w.caravan.port,
                                  headers={"X-Caravan-Autostart-Recovery": "1", "X-Caravan-Token": self.w.scout.token()})
        self.require(status == 200, status)

    def observe(self, group, revision, taken, enabled):
        run = self.member(group)["run"]
        nodes = self.nodes()
        self.note("late", elapsed=time.time() - taken, enabled=enabled, run=run, actual=nodes, commands=self.commands())
        # Do not force a heartbeat during the window in which a second stop used to appear.
        again = until(lambda: self.commands() != ["start", "stop"], 12)
        last = self.member(group)["run"]
        self.note("additional stop", observed=again, commands=self.commands(), run=last)
        self.require(not nodes and not again and self.commands() == ["start", "stop"], (run, self.commands()))
        self.require(run["revision"] == revision and run["state"] == "unknown" and run["card"] is None, run)
        self.require(last["revision"] == revision and last["state"] in ("unknown", "stopped"), last)

    def goes_on(self, group, revision, taken):
        """The assembly is still on its way after the sample, and starts in the destination by itself, with no second stop."""
        run = self.member(group)["run"]
        self.note("late", elapsed=time.time() - taken, enabled=True, run=run, actual=self.nodes(), commands=self.commands())
        self.require(run["revision"] == revision and run["state"] == "starting", run)
        self.require(until(lambda: self.commands() == ["start", "stop", "start"], 12), (self.commands(), self.member(group)["run"]))
        self.note("goes on", commands=self.commands(), run=self.member(group)["run"])

    def resume(self, group, revision, old_pid):
        (self.machine / "answer").touch()
        with ThreadPoolExecutor(max_workers=1) as client:
            request = client.submit(self.chat, "resume")
            run = self.wait_run(group, "ready", 1)
            self.require(request.result(8)[0] == 200 and run["revision"] == revision, run)
        node, = self.nodes()
        events = self.events()
        self.note("resumed", pid=node["pid"], commands=self.commands(), events=events)
        self.require(node["id"] == self.cell and node["pid"] != old_pid and node["running"], node)
        self.require(self.commands() == ["start", "stop", "start"], self.commands())
        self.require([event["event"] for event in events] == ["launch on 0", "stream", "terminate", "launch on 1", "resume"], events)
