#!/usr/bin/env python3
"""The stories of test_rust_whole beside each other (issue #759, scripts/_whole_stories.py), told here by made-up stories.

The real ones need the three Rust programs and minutes. What is asked here needs neither: the log keeps the stories' order whichever ends
first, a story that fails is named with all it said and the ends of its programs' logs, nothing that broke one is lost, and the stories
that wait for the first one do not begin when it did not get as far as a running cell.

Run: python3 scripts/test_whole_stories.py
"""
import contextlib
import io
import sys
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _whole_stories import Stories, Story  # noqa: E402
from test_rust_alone import until  # noqa: E402

#: Seconds a made-up story waits for another one: only a broken run waits that long.
PATIENCE = 10


def pool_that_says(it_ends):
    """A pool of threads that says when it is told to end. A call that runs in it can hold until then: one that ended sooner would let the
    next in the queue begin, and what a run given up still begins would hang on the clock."""
    class Saying(ThreadPoolExecutor):
        def shutdown(self, wait=True, *, cancel_futures=False):
            super().shutdown(wait=False, cancel_futures=cancel_futures)
            it_ends.set()
            super().shutdown(wait=wait)

    return Saying


class Told(unittest.TestCase):
    """What a run of made-up stories says, and which of them failed."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.base = Path(folder.name)
        self.said = io.StringIO()

    def story(self, name, tell):
        return Story(name, self.base / name, lambda _folder, check: tell(check))

    def run_stories(self, first, beside=(), later=(), at_once=3):
        """The names of the stories that failed. `first` is told with the word that lets the later ones begin."""
        stories = Stories(self.story("first", lambda check: first(check, stories.begin)), beside, later, at_once)
        with contextlib.redirect_stdout(self.said):
            return stories.run()

    def lines(self):
        return self.said.getvalue().splitlines()

    def own(self, *names):
        """The lines the stories said themselves, without the ones about them."""
        return [line for line in self.lines() if line.startswith(names)]


class InTheirOrder(Told):
    def test_the_log_keeps_the_order_of_the_stories_and_not_of_their_ends(self):
        second_ended = threading.Event()

        def first(check, begin):
            check.say("first 1")
            begin()
            self.assertTrue(second_ended.wait(PATIENCE))
            check.say("first 2")

        def second(check):
            check.say("second 1")
            check.say("second 2")
            second_ended.set()

        failed = self.run_stories(first, later=[self.story("second", second), self.story("third", lambda check: check.say("third 1"))])
        self.assertEqual(failed, [])
        self.assertEqual(self.own("first ", "second ", "third "), ["first 1", "first 2", "second 1", "second 2", "third 1"])

    def test_each_story_opens_and_closes_its_lines_with_its_name(self):
        self.run_stories(lambda check, begin: begin(), beside=[self.story("second", lambda check: check.say("second 1"))])
        lines = self.lines()
        at = lines.index("second 1")
        self.assertEqual(lines[at - 1], "rust whole: second begins")
        self.assertRegex(lines[at + 1], r"^rust whole: second passed, \d+ s$")

    def test_the_story_whose_turn_it_is_says_its_lines_as_they_come(self):
        """A story that hangs has said all it had to say: the job is killed over it, and what waited to be printed would be lost."""
        heard = []

        def second(check):
            check.say("second 1")
            heard.append(until(lambda: "second 1" in self.said.getvalue(), PATIENCE))

        self.run_stories(lambda check, begin: None, beside=[self.story("second", second)])
        self.assertEqual(heard, [True])

    def test_the_next_one_is_silent_until_the_story_before_it_ends(self):
        heard = []

        def second(check):
            check.say("second 1")
            heard.append(until(lambda: "second 1" in self.said.getvalue(), PATIENCE))  # Its turn has come, and the third has long ended.
            heard.append(until(lambda: "third 1" in self.said.getvalue(), 0.3))

        self.run_stories(lambda check, begin: None, beside=[self.story("second", second), self.story("third", lambda check: check.say("third 1"))])
        self.assertEqual(heard, [True, False])


class WhenOneFails(Told):
    def test_a_failed_check_names_its_story_and_the_others_are_told_to_their_end(self):
        failed = self.run_stories(lambda check, begin: begin(), beside=[self.story("second", lambda check: check.that(False, "it is not so"))],
                                  later=[self.story("third", lambda check: check.say("third 1"))])
        self.assertEqual(failed, ["second"])
        lines = self.lines()
        self.assertIn("FAIL it is not so", lines)
        self.assertTrue(any(line.startswith("rust whole: second FAILED, 1 ") for line in lines), lines)
        self.assertIn("third 1", lines)

    def test_what_broke_a_story_is_said_whole(self):
        def second(check):
            raise AssertionError("the card is not free", {"card": 1})

        self.assertEqual(self.run_stories(lambda check, begin: None, beside=[self.story("second", second)]), ["second"])
        said = self.said.getvalue()
        self.assertIn("the card is not free", said)
        self.assertIn("in second", said)  # The place it broke at, not only its words.

    def test_a_controller_that_ended_at_its_start_is_a_failed_story_too(self):
        """`Caravan.wait` says it with SystemExit, which `except Exception` lets by: the whole run would end on it with the other stories untold."""
        def second(check):
            raise SystemExit("the controller ended at its start")

        failed = self.run_stories(lambda check, begin: begin(), beside=[self.story("second", second)],
                                  later=[self.story("third", lambda check: check.say("third 1"))])
        self.assertEqual(failed, ["second"])
        self.assertIn("the controller ended at its start", self.said.getvalue())
        self.assertIn("third 1", self.lines())

    def test_the_ends_of_its_programs_logs_stand_with_the_story_that_failed(self):
        for name in ("second", "third"):
            for log in ("controller/controller.log", "machine/scout.log"):
                (self.base / name / log).parent.mkdir(parents=True)
                (self.base / name / log).write_text(f'begin {"x" * 3000}\n"GET /api/topology"\nthe last word of {name}/{log}\n')
        self.run_stories(lambda check, begin: None, beside=[self.story("second", lambda check: check.that(False, "it is not so")),
                                                            self.story("third", lambda check: None)])
        said = self.said.getvalue()
        block = said[said.index("rust whole: second begins"):said.index("rust whole: second FAILED")]
        self.assertIn("the last word of second/controller/controller.log", block)
        self.assertIn("the last word of second/machine/scout.log", block)
        self.assertNotIn("begin x", block)
        self.assertNotIn("GET /api/topology", block)
        self.assertNotIn("the last word of third", said)


class WhenTheLaterOnesBegin(Told):
    def test_they_do_not_begin_when_the_first_one_did_not_get_that_far(self):
        begun = []
        later = [self.story(name, lambda check, name=name: begun.append(name)) for name in ("second", "third")]
        failed = self.run_stories(lambda check, begin: check.that(False, "no machine"), later=later)
        self.assertEqual((failed, begun), (["first", "second", "third"], []))
        self.assertIn("rust whole: not begun, for first failed before its cell ran: second, third", self.lines())

    def test_a_first_one_that_passes_and_never_lets_them_begin_is_no_pass(self):
        """The word that lets them begin is one name in the long list of the main story's steps. Lost in a merge, it would take three of the five
        stories out of the run, and the run would pass."""
        failed = self.run_stories(lambda check, begin: None, later=[self.story(name, lambda check: None) for name in ("second", "third")])
        self.assertEqual(failed, ["second", "third"])
        self.assertIn("rust whole: not begun, for first passed and never said that its cell runs: second, third", self.lines())

    def test_a_first_story_that_fails_after_that_does_not_silence_them(self):
        def first(check, begin):
            begin()
            check.that(False, "a late step")

        failed = self.run_stories(first, later=[self.story("second", lambda check: check.that(False, "second is broken too"))])
        self.assertEqual(failed, ["first", "second"])
        self.assertIn("FAIL second is broken too", self.lines())

    def test_as_many_of_them_run_at_once_as_asked_and_no_more(self):
        running, most, lock = [], [], threading.Lock()
        two, three = threading.Barrier(2), threading.Barrier(3)

        def tell(check, waits):
            with lock:
                running.append(1)
                most.append(len(running))
            if waits:
                two.wait(PATIENCE)  # They meet only where two run at once.
            with contextlib.suppress(threading.BrokenBarrierError):
                three.wait(0.3)  # Three never meet: each of the two goes on once it has waited for the third.
            with lock:
                running.pop()

        later = [self.story(f"later {n}", lambda check, waits=n < 2: tell(check, waits)) for n in range(3)]
        self.assertEqual(self.run_stories(lambda check, begin: begin(), later=later, at_once=2), [])
        self.assertEqual((max(most), len(most)), (2, 3))  # The one in the queue is told too.

    def test_a_run_given_up_does_not_begin_the_ones_in_the_queue(self):
        begun, given_up = [], threading.Event()

        def first(check, begin):
            begin()
            self.assertTrue(until(lambda: begun, PATIENCE))
            raise KeyboardInterrupt

        def second(check):
            begun.append("second")
            given_up.wait(PATIENCE)  # It runs when the run is given up, and the third stands behind it.

        with mock.patch("_whole_stories.ThreadPoolExecutor", pool_that_says(given_up)), self.assertRaises(KeyboardInterrupt):
            self.run_stories(first, later=[self.story("second", second), self.story("third", lambda check: begun.append("third"))], at_once=1)
        self.assertEqual(begun, ["second"])


if __name__ == "__main__":
    unittest.main()
