"""The stories of test_rust_whole beside each other (issue #759).

One after another they took about 400 s of the `rust-admin-conformance` job, and nearly all of it was waiting: a machine's beat, a group's
minute, a report that comes late. Each story has a caravan of its own in a folder of its own, its programs on ports of their own, so they
can wait at the same time. What they would share is the log: here the lines of one story stand together, in the stories' order.
"""
import threading
import time
import traceback
from concurrent.futures import ThreadPoolExecutor

from test_rust_alone import Check


class StoryLog:
    """The lines of one story. They are kept until the story's turn in the log comes and go out as they are said from then on: a story that
    hangs has said all it had to say."""

    def __init__(self):
        self.lock = threading.Lock()
        self.kept = []
        self.its_turn = False

    def say(self, line):
        with self.lock:
            if self.its_turn:
                print(line, flush=True)
            else:
                self.kept.append(line)

    def turn(self):
        with self.lock:
            self.its_turn = True
            for line in self.kept:
                print(line, flush=True)


class Story:
    """One story: its name in the log, the folder its caravan lives in, and what it tells: `tell(folder, check)`. Its checks and its lines
    are its own."""

    #: The logs of its programs, in its folder.
    LOGS = ("machine/scout.log", "machine-two/scout.log", "controller/controller.log")
    #: How much of each is said when the story fails, characters.
    TAIL = 1500

    def __init__(self, name, folder, tell):
        self.name = name
        self.folder = folder
        self.tell = tell
        self.log = StoryLog()
        self.check = Check(self.log.say)

    def run(self):
        began = time.monotonic()
        self.log.say(f"rust whole: {self.name} begins")
        try:
            self.tell(self.folder, self.check)
        except (Exception, SystemExit) as problem:  # SystemExit: a controller that ended at its start (Caravan.wait).
            self.check.that(False, "".join(traceback.format_exception(problem)))
        if self.check.failed:
            self.ends_of_its_logs()
        came = f"FAILED, {len(self.check.failed)} of its checks" if self.check.failed else "passed"
        self.log.say(f"rust whole: {self.name} {came}, {time.monotonic() - began:.0f} s")

    def ends_of_its_logs(self):
        """What its programs said last, the requests left out: said now, for the folder goes with the run."""
        for name in self.LOGS:
            log = self.folder / name
            if log.exists():
                lines = [line for line in log.read_text(errors="replace").splitlines() if '"GET /' not in line and '"POST /' not in line]
                self.log.say(f"the end of {name}:\n" + "\n".join(lines)[-self.TAIL:])


class Stories:
    """The first story, the ones that start with it (`beside`), and the ones that start once it has a machine, a model and a running cell
    (`later`): without those none of them could pass, and its own words say what is broken."""

    def __init__(self, first, beside, later, beside_at_once):
        self.first = first
        self.beside = beside
        self.later = later
        self.pool = ThreadPoolExecutor(max_workers=beside_at_once)
        #: The stories that began, each with its end.
        self.ends = {}

    def begin(self):
        """The later stories start. The first one says it."""
        self.start(self.later)

    def start(self, stories):
        self.ends.update({story: self.pool.submit(story.run) for story in stories})

    def run(self):
        """Every story told, the lines in their order; the names of those that did not pass. A story that never began is one of them, whatever
        the first one came to: the word that lets it begin can be lost, and the run would pass without it."""
        try:
            self.start(self.beside)
            self.first.log.turn()
            self.first.run()
            for story, end in self.ends.items():
                story.log.turn()
                end.result()
        finally:
            self.pool.shutdown(cancel_futures=True)  # A run given up by ^C waits for the stories that run, not for the ones in the queue.
        silent = [story.name for story in self.later if story not in self.ends]
        if silent:
            why = "failed before its cell ran" if self.first.check.failed else "passed and never said that its cell runs"
            print(f"rust whole: not begun, for {self.first.name} {why}: {', '.join(silent)}", flush=True)
        return [story.name for story in (self.first, *self.ends) if story.check.failed] + silent
