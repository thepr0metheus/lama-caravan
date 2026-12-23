"""A build on an engine ID's own start line in an on-demand group (#756), a story of test_rust_whole.

The engine is of no package, as one an agent installed is: the ID starts it by a line of its own. A neighbour on llama.cpp holds the group's
card when the build is asked for, and the shortest slice of a group is a minute: most of this story is that minute."""
import http.client
import json
import shutil

from _whole_transfer import GroupTransfer
from test_rust_alone import until


class OwnLineInAGroup(GroupTransfer):
    """The build joins the group standing, takes the card from the neighbour, starts outside the group as it did before, and is taken in again
    while it runs. Which files it reads is said by the machine: the build's own log and the files of the SSD cache."""

    ENGINE, VERSION = "lineengine", "v1"
    LINE = "{home}/serve --host {host} --port {port} --model {model}"
    MODEL = "Acme/own-line-model/Q8/own-line-Q8.gguf"
    CONTENTS = b"GGUF" + b"own line" * 1024
    NAME = "whole-own-line"
    #: How long a client waits for the build, seconds: the neighbour's slice, its stop and the build's start.
    PATIENCE = 120

    def __init__(self, whole):
        super().__init__(whole, self.MODEL, self.CONTENTS, self.NAME)
        #: The board's cell, on llama.cpp.
        self.neighbour = self.cell
        self.shelf = self.machine / "work"
        self.library = self.data / "models"

    @staticmethod
    def note(event, **fields):
        print("own line " + json.dumps({"event": event, **fields}), flush=True)

    def answered(self, target, body):
        status, said, _ = self.w.ask("POST", target, body)
        self.require(status == 200, (target, status, said))
        return said

    def saved(self):
        """The engine's version in its folder on the machine, an ID of it with its own line, and a build on that ID."""
        home = self.machine / "home" / "engines" / self.ENGINE / self.VERSION
        home.mkdir(parents=True)
        shutil.copy2(self.w.scout.stand_ins.cell, home / "serve")
        (self.library / self.MODEL).parent.mkdir(parents=True)
        (self.library / self.MODEL).write_bytes(self.CONTENTS)
        engine_id = {"engine": self.ENGINE, "version": {"kind": "exact", "value": self.VERSION}, "launch": {"command": self.LINE, "health": "/health"}}
        number = self.answered("/api/engine-ids/put", engine_id)["engineId"]["number"]
        config = {"RUNNER": self.ENGINE, "MODEL_FILE": self.MODEL, "MODEL_NAME": self.NAME, "ENV": "CUDA_VISIBLE_DEVICES=0"}
        build = {"hostId": self.w.host, "engineId": number, "values": {}, "config": config, "cacheModels": True}
        return self.answered("/api/topology/server-cell/save-config", build)["cellId"]

    def started(self, cell):
        """`cell` started from the board, and running."""
        self.answered("/api/topology/server-cell/action", {"cellId": cell, "action": "start"})
        self.w.cell_id = cell
        self.require(self.w.ran(), (self.w.scouts_cell(), self.w.told()))

    def said_at_its_start(self):
        """What the build's last start says of its files, from its log: the model its line named, and the two folders the machine told it."""
        lines = self.w.on_scout("GET", f"/api/llama-node/log?cell={self.cell}&lines=40")[1].get("lines") or []
        return [line for line in lines if line.startswith(("cell on ", "env LLAMA_MODELS_DIR=", "env CARAVAN_CELL_SCRATCH="))][-3:]

    def called(self):
        """The names a client of the entry may call now; a report first, for the entry learns of a build by its machine's."""
        self.beat()
        listed = self.w.ask("GET", "/v1/models", port=self.w.caravan.entry, headers={"Authorization": f"Bearer {self.key}"})[1]
        return [row["id"] for row in listed.get("data", [])]

    def answers(self):
        """A client's request for the build through the entry, waited for as long as the group may take to give it the card: answered 200."""
        self.require(until(lambda: self.NAME in self.called(), 30), self.called())
        entry = http.client.HTTPConnection("127.0.0.1", self.w.caravan.entry, timeout=self.PATIENCE)
        try:
            entry.request("POST", "/v1/chat/completions", json.dumps({"model": self.NAME, "messages": [], "probe": "own line"}),
                          {"Content-Type": "application/json", "Authorization": f"Bearer {self.key}"})
            answer = entry.getresponse()
            said = json.loads(answer.read())
        finally:
            entry.close()
        self.require(answer.status == 200 and said["path"] == "/v1/chat/completions", (answer.status, said))

    def run(self):
        for gate in ("answer", "end-stream"):
            (self.machine / gate).touch()  # The two-card model answers at once in this story.
        self.cell = self.saved()
        self.key = self.answered("/api/consumers/create", {"name": "Own line"})["key"]
        self.started(self.neighbour)
        group = self.group("create", hostId=self.w.host, cards=[0], sliceMinutes=1, waitSeconds=0)["group"]["id"]
        self.group("add", groupId=group, cellId=self.neighbour, switchOn=True)
        self.joins(group)
        self.takes_the_card()
        self.starts_as_before_outside(group)
        self.is_taken_in_while_it_runs(group)

    def joins(self, group):
        """Standing, it joins as the group's list says it may, and its model comes to the machine's SSD cache before any start of it."""
        may = next(row for row in self.groups()[group]["admits"] if row["cellId"] == self.cell)
        self.require(may["may"] is True, may)
        copies = self.group("add", groupId=group, cellId=self.cell)["copies"]["copies"]
        self.require([copy["asked"] for copy in copies] == [True], copies)
        self.require(until(self.copy.is_file, 15) and self.copy.read_bytes() == self.CONTENTS, f"no whole copy at {self.copy}")
        self.note("joined", copies=copies)

    def takes_the_card(self):
        """Asked for, it gets the card: the neighbour leaves once its slice is over, and the build answers from its copy on the SSD cache. The
        folder its line takes the model from is that shelf's, and so is the folder of its own files."""
        before = self.commands()
        self.answers()
        self.require(self.commands() == before + ["stop", "start"], self.commands())
        nodes = self.w.on_scout("GET", "/api/llama-node/status")[1]["nodes"]
        self.require([node["id"] for node in nodes if node["running"]] == [self.cell], nodes)
        said = self.said_at_its_start()
        wanted = [f"model {self.copy}", f"env LLAMA_MODELS_DIR={self.shelf}", f"env CARAVAN_CELL_SCRATCH={self.shelf / '.cells' / self.cell}"]
        self.require(all(any(line.endswith(word) for line in said) for word in wanted), (wanted, said))
        self.note("answered from the SSD cache", said=said, commands=self.commands())

    def starts_as_before_outside(self, group):
        """Out of the group, it reads the model where it read it before: the library, which lies on this machine."""
        self.group("switch", groupId=group, on=False)
        self.group("remove", groupId=group, cellId=self.cell)
        self.w.cell_id = self.cell
        self.require(until(lambda: self.w.scouts_cell() is None, 15), self.w.scouts_cell())
        self.started(self.cell)
        said = self.said_at_its_start()
        self.require(any(line.endswith(f"model {self.library / self.MODEL}") for line in said) and str(self.shelf) not in " ".join(said), said)
        self.note("started outside the group", said=said)

    def is_taken_in_while_it_runs(self, group):
        """Running on the group's card, it is taken in with the group switched on: nobody stops it, and the same process answers. The group
        may start the neighbour beside it: both are measured by now, and the card has room for the two."""
        before, pid = self.commands(), self.w.scouts_cell()["pid"]
        answer = self.group("add", groupId=group, cellId=self.cell, switchOn=True)
        self.require(answer["group"]["on"] is True and [copy["asked"] for copy in answer["copies"]["copies"]] == [True], answer)
        self.answers()
        since = self.commands()[len(before):]
        self.require(self.w.scouts_cell()["pid"] == pid and "stop" not in since, (pid, self.w.scouts_cell(), since))
        self.note("taken in while it runs", pid=pid, commands=since)
