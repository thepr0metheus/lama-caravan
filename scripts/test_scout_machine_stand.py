#!/usr/bin/env python3
"""The machine the scout's comparison stands on, and the memory promises that lets it make (issue #212).

`scripts/test_rust_scout_conformance.py` compares a scout with answers kept on Linux. A machine's memory is what a start is refused
by (#166 holds its promises, #189 weighs a need by its parts, #203 draws a bound from what the machine reported), and a refusal
says the machine's figures out loud. So while the comparison could not name the machine, the figures it would have promised were
whatever machine the runner happened to be — and the kept answers said `ramNeed` zero times in 206 of them. The comparison names
one now: the file `CARAVAN_SCOUT_MEMINFO` points the scout to, which is what `machine::resources` reports as the RAM and what the
ledger and the bound of a start weigh by. Pinned here, each with its red:

- the run points the scout at that file, and the file is where the pointing says: an environment that lost the name sends every
  weighing back to the runner's own `/proc/meminfo`, and the answers would then go red on some machines and agree on others;
- the stand says both figures a bound is drawn from: a machine that says one and not the other draws no bound, and the scenario
  would be promising an absence in the words of a figure;
- the RAM the machine reports is a watched promise, not one the `VOLATILE` list launders away: `Shape.clean` keeps it where the
  scenario records it and drops it under the names the fleet agrees are the machine's own;
- `Differences.walk` says so when each memory promise moves: the machine's figures, the bound a refusal names, the need a launch
  kept for its restart. A promise no one can be shown wrong is not a promise.

Run: python3 scripts/test_scout_machine_stand.py
"""
import socket
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_rust_scout_conformance import Asker, Differences, Shape, Side, StandIns  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class Stand:
    """A run's machine, without a scout in it: the wiring the comparison reads its machine from."""

    def __init__(self, folder: Path):
        self.folder = folder
        self.stand_ins = StandIns(folder / "bin")
        self.side = Side("stand", folder / "side", {"scout": 1}, self.stand_ins, ["true"])

    def version(self):
        """Both stand-ins have no real version. Neither may turn the version probe into a model server."""
        from test_rust_whole import Scout

        with mock.patch.object(Scout, "start"):
            whole = Scout(self.folder / "machine", None, two_cards=True)
        whole.log.close()
        for cell in (self.stand_ins.cell, whole.stand_ins.cell):
            try:
                said = subprocess.run([cell, "--version"], capture_output=True, text=True, timeout=2)
                check(said.returncode == 1 and "no version" in said.stderr and not said.stdout, f"{cell}: no version")
            except subprocess.TimeoutExpired:
                check(False, f"{cell} served instead of answering --version")

    def silent(self):
        """A connection without a response must fail at the request, before anyone reads its JSON."""
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen()
            try:
                Asker(listener.getsockname()[1]).ask("GET", "/api/llama-node/status", timeout=.05)
            except TimeoutError as error:
                check("GET /api/llama-node/status" in str(error) and "0.05" in str(error), str(error))
            else:
                check(False, "a silent scout gave no answer")

    def memory_said(self) -> str:
        """The file the run points the scout to, as the scout would read it. "" where it points at nothing it wrote."""
        said = self.side.environment().get("CARAVAN_SCOUT_MEMINFO") or ""
        path = Path(said)
        return path.read_text(encoding="utf-8") if path.is_file() else ""


def names_the_machine(stand: Stand) -> None:
    check(Path(stand.side.environment().get("CARAVAN_SCOUT_MEMINFO") or "") == stand.stand_ins.meminfo,
          "the run points the scout at the machine its stand wrote")
    check(stand.memory_said() == StandIns.MEMINFO, "the machine it points at is the one the stand keeps")


def says_both_figures(stand: Stand) -> None:
    said = {line.split(":", 1)[0] for line in stand.memory_said().splitlines() if ":" in line}
    for figure in ("MemTotal", "MemAvailable"):
        check(figure in said, f"the stand's machine says {figure}: without it `ScopeBound` draws no bound and `weigh` says `MachineUnsaid`")


def machine_is_watched() -> None:
    figures = {"usedGb": 8.0, "totalGb": 64.0}
    check(Shape.clean(figures) == {"usedGb": 8, "totalGb": 64}, "the RAM the machine reports goes into the record, figures and all")
    check(Shape.clean(figures, "ram") == "<some>", "…and only there: under the name `ram` it stays the machine's own, unwatched")


def promises_that_can_go_red() -> None:
    """Each promise the memory scenario makes, moved by one figure: the comparison has to see every one of them."""
    moved = {
        "the machine a start is weighed by": ({"usedGb": 8, "totalGb": 64}, {"usedGb": 8, "totalGb": 63}),
        "a need the machine cannot hold": ({
            "status": 400,
            "json": {"ok": False, "error": "no room on this machine for a cell that needs 59.1 GiB: what is left of its memory "
                                           "beside residents and promises is 54.0 GiB — this start is refused (issue #203)"},
        }, {
            "status": 400,
            "json": {"ok": False, "error": "no room on this machine for a cell that needs 59.1 GiB: what is left of its memory "
                                           "beside residents and promises is 53.0 GiB — this start is refused (issue #203)"},
        }),
        "the refused start holds no port": (False, True),
        "the cell hears it too": ({"phase": "error", "error": "no room on this machine"}, {"phase": "stopped", "error": None}),
        "the second cell runs nowhere": ({"running": None, "port": None}, {"running": True, "port": "<cell port>"}),
        "an unweighed part is kept as a promise": (
            {"ramMiB": 50_000, "ramNeed": None},
            {"ramMiB": 50_000, "ramNeed": {"weightsMiB": 50_000, "kvMiB": None, "buffersMiB": 1_024, "draftMiB": 512}},
        ),
        "a weighed need is kept for a restart": (
            {"ramMiB": 1_000, "ramNeed": {"weightsMiB": 1_000, "kvMiB": 500, "buffersMiB": 100, "draftMiB": 0}},
            {"ramMiB": 1_000, "ramNeed": {"weightsMiB": 1_000, "kvMiB": 500, "buffersMiB": 100, "draftMiB": 0, "extra": 1}},
        ),
    }
    for name, (kept, said) in moved.items():
        found = list(Differences.walk(kept, said))
        check(bool(found), f"{name}: moved by one figure, and `Differences` says so ({found[:1]})")


def the_run_calls_it() -> None:
    """The part that makes these promises is called by the run, and not only defined next to it: a part nothing calls makes no
    promise, and the comparison cannot go red on a start it never makes. Its name is the one place the two say this to each other."""
    source = (Path(__file__).resolve().parent / "test_rust_scout_conformance.py").read_text(encoding="utf-8")
    parts = next((line for line in source.splitlines() if line.strip().startswith("for part in (")), "")
    check("def memory(self):" in source and "self.memory," in parts, "the run calls the memory part, and so keeps its answers")


def on_the_stand_s_machine(env: dict, stand_ins: StandIns) -> bool:
    """Whether an environment points its scout at the stand's memory file, and the file says both figures a bound is drawn from."""
    said = Path(env.get("CARAVAN_SCOUT_MEMINFO") or "")
    text = said.read_text(encoding="utf-8") if said.is_file() else ""
    return said == stand_ins.meminfo and "MemTotal:" in text and "MemAvailable:" in text


def the_whole_story_runs_on_the_stand_s_machine(folder: Path) -> None:
    """The story of `test_rust_whole.py` starts cells of no RAM promise, which a scout holds to what its machine has free and refuses
    with less than a GiB (#316): read off the runner, that is whatever the fleet's cells leave it — on 2026-11-30, 0.4 GiB, and the
    story went red on main. Its scout reads the stand's machine, and the check goes red on an environment that lost the name."""
    from test_rust_whole import Scout  # noqa: PLC0415 — the story's module, read only here

    stand_ins = StandIns(folder / "whole-bin")
    env = Scout.environment(folder / "whole", stand_ins)
    check(on_the_stand_s_machine(env, stand_ins), "the whole story points its scout at the stand's machine (#316)")
    lost = {name: value for name, value in env.items() if name != "CARAVAN_SCOUT_MEMINFO"}
    check(not on_the_stand_s_machine(lost, stand_ins), "negative: without the name the check goes red — the runner's machine is no stand")


def main() -> int:
    machine_is_watched()
    promises_that_can_go_red()
    the_run_calls_it()
    with tempfile.TemporaryDirectory(prefix="caravan-machine-") as folder:
        stand = Stand(Path(folder))
        stand.silent()
        stand.version()
        names_the_machine(stand)
        says_both_figures(stand)
        the_whole_story_runs_on_the_stand_s_machine(Path(folder))
    print(f"scout machine stand: {'FAILED: ' + str(len(_fail)) if _fail else 'ok'}")
    return 1 if _fail else 0


if __name__ == "__main__":
    sys.exit(main())
