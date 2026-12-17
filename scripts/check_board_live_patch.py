#!/usr/bin/env python3
"""The board's live patcher must not retell what the card builder already says.

The board is drawn twice: the builder assembles a client's card, and the
patcher rewrites its live pieces on every poll tick, without touching the
rest. As long as both of them compute the same fact, they drift apart — and
they drift silently.

That's exactly what happened with response age. The builder was taught to
say "never answered" to a client that NEVER answered (it used to print "?s
ago", claiming an answer had happened, just at an unknown time). The patcher
kept its own template — and the fix held for exactly one frame: the very
next tick brought back "?s ago". Snapshots never saw it, because the pins sit
on the builder, and the patcher isn't loaded by them.

The fact moved with the host card (2026-09-24): a client is the operator's
record and never answers; the silence the board tells about is the scout's,
on the machine's node, and its age is written by the node builder and the
patcher alike.

The guard fails TWO ways: when a fact gets computed somewhere else again, and
when the sole source stops computing it — then there's nothing left to guard.

Run: python3 scripts/check_board_live_patch.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _board_source import BoardSource  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

#: Fact → (what it looks like in code, its sole source file, the function's name).
#: The COMPUTATION PATTERN is searched for, not words: reading the same fact
#: elsewhere is not forbidden.
SHARED_FACTS = {
    "возраст отчёта скаута": (
        re.compile(r't\("nodeScoutLastReport"'),
        "static/js/host-words.js",
        "HostWords",
    ),
    # 1.3.588: whether a cell's line breathes or holds a speed. The builder and the patch both ask the class; a copy of the rule in either
    # would let the ring and the word `last` disagree after one poll tick.
    "число запросов ячейки (дыхание строки)": (
        re.compile(r"\.requestsProcessing\b"),
        "static/js/cell-speed.js",
        "CellSpeed",
    ),
    # 2026-11-07: what a cell's processes hold on each card. The builder summed it for the badges and the patch did not write them at
    # all — a voice cell's badge said "GPU 0.3G" for minutes while it held 2.4. Both read the report through the class now
    # (CellMemory.cards / measured); a second reading could sum the cards another way, and the badge would change its figure on a tick.
    "память процессов ячейки по картам (значки RAM/GPU)": (
        re.compile(r"\.gpuMem\b"),
        "static/js/cell-memory.js",
        "CellMemory",
    ),
    # Issue #82 (2026-11-14): a machine's RAM in its processor's row — the figures, the bar's share, the line's hover word. The builder and
    # the patch each read the report (`RAM ${ram.usedGb}/${ram.totalGb} GB` in both) and both drew a RAM nobody measured as an empty bar;
    # both ask the class now (MachineCpu.rowHtml and .patch).
    "RAM машины в строке процессора (цифры, полоса, подсказка)": (
        re.compile(r"\bram\.usedGb\b"),
        "static/js/machine-cpu.js",
        "MachineCpu",
    ),
    # Issue #341: a machine's sensors in the head of its card — the hottest one, its words, its colour (held between readings), its dimness.
    # The builder and the patch both ask the class; a second reading of `temperatures` would let the head change its word on a tick, and the
    # colour it keeps at a limit (80 → 79 → 80) lives in the class's memory alone.
    "датчики температуры машины в заголовке карточки (самый горячий, цвет, тусклость)": (
        re.compile(r"\b(?:n|node)\.temperatures\b"),
        "static/js/machine-heat.js",
        "MachineHeat",
    ),
}

#: Files that draw the board: the builder, the patcher, and everything in between.
BOARD_FILES = ("static/js/topology-render.js", "static/js/topology-activity.js",
               "static/js/topology-proxies.js", "static/js/remote-cells.js",
               *BoardSource.FILES, "static/js/charts.js")


def main():
    problems = []
    for fact, (pattern, source_rel, func) in SHARED_FACTS.items():
        source = ROOT / source_rel
        if not source.exists():
            problems.append(f"{fact}: источник {source_rel} исчез — охранять нечего")
            continue
        text = source.read_text(encoding="utf-8")
        if not re.search(rf"\b(?:function|class) {re.escape(func)}\b", text):
            problems.append(f"{fact}: в {source_rel} нет функции или класса «{func}» — источник переехал "
                            f"или переименован, и правило больше ничего не проверяет")
            continue
        if not pattern.search(text):
            problems.append(f"{fact}: «{func}» больше не собирает этот факт — либо он собирается "
                            f"теперь где-то ещё, либо проверять нечего")
            continue
        for rel in BOARD_FILES:
            if rel == source_rel:
                continue
            path = ROOT / rel
            if not path.exists():
                continue
            for num, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if pattern.search(line):
                    problems.append(f"{rel}:{num}: {fact} собирается второй раз — зови «{func}» "
                                    f"из {source_rel}, иначе починка одного места держится один кадр")
    if problems:
        print("board live patch FAILED:")
        for p in problems:
            print("  - " + p)
        print("\nПатчер и строитель, говорящие один факт порознь, расходятся молча (docs/why.md).")
        return 1
    print(f"board live patch OK: {len(SHARED_FACTS)} общих фактов — каждый собирается в одном месте")
    return 0


if __name__ == "__main__":
    sys.exit(main())
