"""A model that hangs beside one that answers, on a machine whose scout may hold few files (#781), a story of test_rust_whole.

The model takes every request and answers none, and whoever asked it leaves and asks again: a talk, the board's page, an agent. Until 2.83.0 the
scout kept each such question open, and once its files had ended no model of the machine answered and the board's Stop was refused. A unit of
systemd gives a scout 1024 files, and that took ten minutes; the limit here is low, and it takes two seconds."""
import socket
import subprocess
import threading
import time
from pathlib import Path

from test_rust_alone import listening, until


class HungModel:
    """Two models of one machine, the first of which hangs. What the scout holds is read off the machine, what it does for others off its
    answers."""

    #: How many files the scout of this story may hold. With everybody asking it holds some forty.
    FILES = 100
    #: More than it holds with nobody waiting: a dozen.
    AT_REST = 25
    #: Who ask the hung model at the machine, and leave: how, and how long each waits before the next time, seconds.
    ASKERS = (("POST", "/api/cell/{hung}/v1/chat/completions", 0), ("POST", "/api/cell/{hung}/v1/chat/completions", 0),
              ("GET", "/api/cell/{hung}/health", 0), ("POST", "/v1/chat/completions", 1))
    #: How many times the healthy model is asked meanwhile.
    MEANWHILE = 12
    #: How long the scout is watched with no file left, seconds.
    WATCHED = 3
    HANGS, ANSWERS = "whole-hangs", "whole-answers"

    def __init__(self, whole, model):
        self.w = whole
        self.that = whole.check.that
        self.model = model
        self.machine = whole.scout.base
        self.asking = True
        self.looking = True
        #: What each look of the board's page got.
        self.looks = []

    @staticmethod
    def instrument(server, machine):
        """The stand-in for a cell's server hangs from the moment a file named by its port lies at the machine: it takes every request and never
        comes back to it, whoever asked stays or leaves. It holds as many files as it needs: the few are the scout's."""
        hangs = f'        if os.path.exists(f"{machine}/hangs-{{port}}"):\n            time.sleep(3600)\n'
        for method in ("    def do_GET(self):\n", "    def do_POST(self):\n"):
            server = server.replace(method, method + hangs)
        many = "import resource\nresource.setrlimit(resource.RLIMIT_NOFILE, (1024, resource.getrlimit(resource.RLIMIT_NOFILE)[1]))\n"
        return server.replace('print("started with "', many + 'print("started with "', 1)

    def run(self):
        self.w.pair()
        hung, port = self.started(self.HANGS, "2048")
        self.started(self.ANSWERS, "4096")
        if self.w.check.failed:
            return
        self.answers("before anything hangs")
        (self.machine / f"hangs-{port}").touch()
        page = threading.Thread(target=self.page, daemon=True)
        page.start()
        try:
            self.is_stopped_among_askers(hung, port)
            self.files_end()
        finally:
            self.looking = False
            page.join(40)
        self.that(self.looks and set(self.looks) == {200}, f"the board's page, open all the while: {self.looks}")

    def started(self, name, window):
        """An assembly of the board started from it: its cell, and the port it holds. The windows differ, for a machine keeps one copy of an
        assembly."""
        config = {"MODEL_FILE": self.model, "CTX_SIZE": window, "N_GPU_LAYERS": "99", "MODEL_NAME": name}
        self.w.cell_id = self.w.saved(config)
        answer = self.w.act("start")
        self.that(answer[0] == 200 and self.w.ran(), f"{name} did not start: {answer[1]} {self.w.scouts_cell()}")
        return self.w.cell_id, self.w.cell

    def answers(self, when):
        """The model that does not hang, asked at the machine's entry."""
        began = time.monotonic()
        try:
            status, said, _ = self.w.ask("POST", "/v1/chat/completions", {"model": self.ANSWERS, "messages": []}, port=self.w.scout.port)
        except OSError as problem:
            status, said = 0, repr(problem)
        self.that(status == 200 and time.monotonic() - began < 5, f"the healthy model {when}: {status} {str(said)[:200]}, {time.monotonic() - began:.1f} s")

    def page(self):
        """The board's page stays open: every time it looks, the controller asks each model of the machine through the scout's door."""
        while self.looking:
            try:
                self.looks.append(self.w.ask("GET", "/api/topology")[0])
            except OSError as problem:
                self.looks.append(repr(problem))
            time.sleep(1.5)

    def asks_and_leaves(self, method, target, before_the_next):
        """Somebody who asks the hung model, does not wait for it, and asks again."""
        body = f'{{"model": "{self.HANGS}", "messages": []}}' if method == "POST" else ""
        head = f"{method} {target} HTTP/1.1\r\nHost: stand\r\nX-Caravan-Token: {self.w.scout.token()}\r\nContent-Length: {len(body)}\r\n\r\n"
        while self.asking:
            try:
                with socket.create_connection(("127.0.0.1", self.w.scout.port), timeout=5) as asker:
                    asker.sendall((head + body).encode())
                    time.sleep(0.25)
            except OSError:
                pass  # Refused: a scout with no file left. What the others see of it is checked, not this.
            time.sleep(before_the_next)

    def is_stopped_among_askers(self, hung, port):
        """While they ask the hung model, the healthy one answers and the board's Stop stops the hung one; once they are gone, the scout holds
        what it held."""
        askers = [threading.Thread(target=self.asks_and_leaves, args=(method, target.format(hung=hung), rest), daemon=True) for method, target, rest in self.ASKERS]
        for asker in askers:
            asker.start()
        try:
            for number in range(1, self.MEANWHILE + 1):
                self.answers(f"while others ask the hung one and leave, question {number}")
                time.sleep(0.4)
            status, said, _ = self.w.act("stop", hung)
            self.that(status == 200 and until(lambda: not listening(port), 15), f"Stop on the hung model: {status} {said}, its port is held: {listening(port)}")
        finally:
            self.asking = False
            for asker in askers:
                asker.join(10)
        self.that(until(lambda: self.held() < self.AT_REST, 5), f"the scout holds {self.held()} files of {self.FILES} with nobody waiting for an answer")
        self.answers("after the hung one was stopped")

    def held(self):
        """How many files the scout holds now."""
        number = self.w.scout.process.pid
        kept = Path(f"/proc/{number}/fd")
        if kept.is_dir():
            return len(list(kept.iterdir()))
        rows = subprocess.run(["lsof", "-nP", "-p", str(number)], capture_output=True, text=True).stdout.splitlines()[1:]
        return sum(row.split()[3][:1].isdigit() for row in rows)  # `cwd`, `txt` and the like are no files it opened.

    def spent(self):
        """The seconds of a processor the scout has used, as `ps` says them: [hours:]minutes:seconds."""
        said = subprocess.run(["ps", "-o", "cputime=", "-p", str(self.w.scout.process.pid)], capture_output=True, text=True).stdout
        return sum(float(part) * 60 ** at for at, part in enumerate(reversed(said.strip().split(":"))))

    def files_end(self):
        """The files end for another reason: connections that say nothing and stay, a file each, to the last one. On Linux every accept fails at
        once from then on, whether anybody asks or not: the scout says so once, spends no processor on it, and answers as soon as there is a file.
        A connection that took two files left one free, and then the scout closed every other without a word in its log."""
        said = lambda: (self.machine / "scout.log").read_text(errors="replace").count("accept: ")  # noqa: E731
        before = said()
        silent = [socket.create_connection(("127.0.0.1", self.w.scout.port), timeout=5) for _ in range(self.FILES)]
        try:
            self.that(until(lambda: said() > before, 10), f"negative: the scout never ran out of files: it holds {self.held()}")
            spent = self.spent()
            time.sleep(self.WATCHED)
            spent, lines = self.spent() - spent, said() - before
        finally:
            for one in silent:
                one.close()
        self.that(lines == 1 and spent < self.WATCHED / 2, f"with no file left for {self.WATCHED} s the scout said so {lines} times and spent {spent:.1f} s of a processor")
        self.that(until(lambda: self.w.ask("GET", "/api/health", port=self.w.scout.port)[0] == 200, 10), "the scout does not answer once it has files again")
        self.answers("once the scout has files again")
