#!/usr/bin/env python3
"""Fail on a new cycle of distinct Rust locks or a stale exception (#772).

Run python3 scripts/check_lock_order.py. To see every path for a pair, add
--pair Store.doc PageMessages.kept. The check still runs for all programs.

This reads source, without macro expansion or full type and lifetime inference.
It cannot see arbitrary stored callbacks, thread joins, network waits, Condvars
without a queue guard, or ambiguous calls with an unknown receiver type. It
merges instances of a field except for the two known Store documents. Store.doc
names the admin document, Store.doc@app.nominations the other one. An unknown
Store may be either. The check cannot prove that paths can run together.
See lock_graph.py for the model. A clean run does not prove freedom from deadlock.
"""
import argparse
import sys
from pathlib import Path

from lock_graph import Graph


class LockOrder:
    PROGRAMS = ("admin", "scout", "proxy")
    # Only these two-node components in this program were reviewed. A larger cycle still fails.
    REVIEWED = {
        "admin": {
            ("MovesMemory::for_cell()", "OnDemandMemory.membership"):
                "EngineMoves::step locks a build only for a committed job. advance takes membership only for an "
                "uncommitted one. The group stops with by_hand=false, so CellOps::act skips the build lock.",
            ("WritersTurn.holder", "WritersTurn.lock"):
                "Cloud and proxy changes nest turns for different files. WritersTurn::take rejects the reverse "
                "order before waiting. The holder check releases its temporary guard before taking the file lock.",
        },
    }

    def __init__(self, program, graph):
        self.program = program
        self.graph = graph

    @classmethod
    def read(cls, program, crates):
        files = {}
        for crate in sorted(crates.iterdir()):
            if crate.name in cls.PROGRAMS and crate.name != program:
                continue
            for path in sorted((crate / "src").rglob("*.rs")):
                name = path.relative_to(crates)
                if "tests" not in name.parts and path.name != "tests.rs":
                    files[name.as_posix()] = path.read_text(encoding="utf-8")
        if not any(name.startswith(program + "/") for name in files):
            raise SystemExit(f"Missing Rust sources for {program} in {crates}")
        return cls(program, Graph(files))

    def paths(self, first, second, all_paths=False):
        paths = dict.fromkeys(self.graph.edges.get((first, second), ()))
        for why, how in paths:
            yield f"  holds {first}: {why}\n  waits for {second}: {how}"
            if not all_paths:
                if len(paths) > 1:
                    yield f"  Additional paths: {len(paths) - 1}. Show all with --pair '{first}' '{second}'"
                break

    def problems(self):
        reviewed = self.REVIEWED.get(self.program, {})
        for first, second in reviewed:
            if (first, second) not in self.graph.edges or (second, first) not in self.graph.edges:
                yield f"{self.program}: stale exception for {first} and {second}. Check the paths and remove the exception."
        for component in self.graph.rings():
            if tuple(component) in reviewed:
                continue
            yield f"{self.program}: possible lock cycle involving {', '.join(component)}"
            for first, second in sorted(self.graph.edges):
                if first != second and first in component and second in component:
                    yield from self.paths(first, second)

    @classmethod
    def run(cls):
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--pair", nargs=2, metavar=("FIRST", "SECOND"), help="show all paths in both directions")
        pair = parser.parse_args().pair
        counts = []
        errors = []
        for program in cls.PROGRAMS:
            order = cls.read(program, Path(__file__).resolve().parents[1] / "rust/crates")
            counts.append(f"{program} {order.graph.missed}")
            if pair:
                first, second = pair
                for a, b in ((first, second), (second, first)):
                    print(f"{program}: {a} -> {b}")
                    print("\n".join(order.paths(a, b, all_paths=True)) or "  No path found")
            errors.extend(order.problems())
        for error in errors:
            print(error)
        print(f"Lock order: {'FAILED' if errors else 'ok'}. Calls with unresolved receiver types: {', '.join(counts)}")
        return int(bool(errors))


if __name__ == "__main__":
    sys.exit(LockOrder.run())
