#!/usr/bin/env python3
"""Every name a module of the pages reads is there, and every name it gives has a reader in the pages (issue #787).

1. A name read and declared nowhere. A forgotten `import` is no error of syntax and none of loading: the module parses, the page
   opens, and the ReferenceError waits for the line that reads the name. Tried on 2026-12-27: with `import { TitleWords }` gone from
   topology-render.js, check_static_modules, test_js_boot, the snapshots of that very module and this guard's Python sister
   (check_undefined_names) all said OK, and a machine's page would have thrown at every drawing.
2. A name imported that its module does not give: the whole page dies while it loads.
3. A name given that nobody in the pages reads: only tests call it, or nobody does. Such code is kept, translated and moved from file
   to file for no page. An import that no line of its module uses is no reading: three functions stood behind such imports. What stood
   unread on 2026-12-27 is in UNREAD, and that list only shrinks.

The modules are taken apart by scripts/_js_names.mjs with the parser node carries inside itself: a search by words would take a name
declared in another function, or said in a comment, for a declaration. Fails too with no node, with no parser and with nothing to read.

Its own test on made-up modules: scripts/test_js_names.py. Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_js_names.py
"""
import json
import posixpath
import re
import subprocess
import sys
from functools import cached_property
from pathlib import Path

from _node import find_node, node_args

ROOT = Path(__file__).resolve().parent.parent


class JsNames:
    """The names of the pages' modules under `root`, and which of them lead nowhere."""

    DIRS = ("static/js", "static/js/i18n")
    #: What a browser gives every module. A name of its `window` that reads like a word of ours (name, status, event, open, close, top,
    #: parent, length …) is left out on purpose: a forgotten declaration would read the window's, and nothing would throw. Write
    #: `window.name` for the browser's own.
    BROWSER = frozenset("""
        undefined NaN Infinity globalThis window document navigator location localStorage console crypto performance
        Object Array String Number Boolean Symbol Math Date JSON RegExp Map Set WeakMap WeakSet Promise Intl Error TypeError
        ArrayBuffer DataView Float32Array Uint8Array isNaN parseFloat parseInt encodeURIComponent decodeURIComponent atob btoa structuredClone
        setTimeout clearTimeout setInterval clearInterval requestAnimationFrame cancelAnimationFrame queueMicrotask
        fetch URL URLSearchParams AbortController AbortSignal DOMException FileReader Audio
        Event CustomEvent MutationObserver ResizeObserver CSS getComputedStyle matchMedia
    """.split())
    #: Given and read by nobody in the pages, by module, as counted on 2026-12-27: most are the snapshots' doors into a class. A name
    #: that is gone or has a reader goes from here, and a new one does not come.
    UNREAD = {
        "alias-catalog.js": "AliasCatalog.TYPES",
        "alias-command-text.js": "AliasCommandText.placed",
        "board-engines.js": "BoardEngines.isPrism",
        "cable-flow.js": "CableFlow.reset",
        "cables.js": "topologyAccentColor topologySvgText",
        "card-fold.js": "CardFold.LANES",
        "cell-config.js": "CellConfig.FIELDS YarnAdvice.of",
        "cell-details.js": "CellDetails.PANELS",
        "cell-plan.js": "LlamaMemory.buffersMiB LlamaMemory.draftMiB LlamaMemory.kvCacheMiB",
        "charts.js": "latestSample",
        "constants.js": "memoryEstimateFields",
        "dialogs.js": "appConfirmChecks",
        "hf-format.js": "HfFormat.gib",
        "limit-window.js": "CreditWindow.short LimitWindow.short",
        "machine-build.js": "MachineBuild.TITLES MachineBuild.fieldsOfSet",
        "machine-head.js": "MachineMap.GIB MachineMap.number",
        "machine-heat.js": "HEAT_REASONS",
        "machine-size.js": "MachineSize.pageSpace",
        "memory.js":
            "AUTO_SLOTS RECURRENT_BY_INTERVAL cacheBytesPerElement estimateBatchBuffersGb estimateKvCacheGb formatSizeGb kvCells kvLayout "
            "recurrentLayers",
        "model-fits.js": "ModelFits.ofPath",
        "model-freshness.js": "repoSummary",
        "model-meta.js": "_serverBenchPending aaBadgeHtml requestAaScores topologyProjectorIcon",
        "model-state.js": "ModelState.DOWN ModelState.UNKNOWN",
        "onboarding-tours.js": "TOURS",
        "onboarding.js": "markTourSeen",
        "params-list.js": "ParamsList.FILTERS",
        "system-dots.js": "SystemDots.KINDS",
        "token-counters-page.js": "TokenCountersPage.SORTS",
        "topology-modals.js": "stopTopologyProxy",
        "topology-nodes.js":
            "caravanModelsWithoutCell classifyLlamaError closeIncidentsModal firewallBadge formatUptime gpuCellsOn gpuNameHtml gpuOutsideOwners "
            "hostSilenceHtml llamaBuildChipHtml machineMissingHtml machineSideHtml nodeCaravanGroupHtml nodeCellFilter nodeComputeHtml "
            "nodeDriverWarningsHtml nodeEngineShelfHtml nodeEngineStripHtml nodeGpuRowHtml nodeGroupName nodeLaunchersHtml nodeMemorySqueezeHtml "
            "nodeRoleWord nodeServerCardHtml parseLlamaBuildVersion scoutDisconnectBtnHtml scoutOldChipHtml serverLifecycleBar",
        "topology-proxies.js": "proxyGroupCloudProviderId sortedTopologyRoutes",
        "ui-parts.js": "Icon.PATHS Lane.KINDS Lane.heads",
        "voice-live.js": "MiniCpmOmniTalk.MODES",   # read of the talk's class in a variable (`Protocol.MODES`), which the parser cannot follow
    }

    def __init__(self, root: Path = ROOT, node: str = None):
        self.root = Path(root)
        self.node = node or find_node()

    @cached_property
    def facts(self) -> dict:
        """What scripts/_js_names.mjs says of each module, by its path from the root. SystemExit with the reason where it says nothing."""
        if not self.node:
            raise SystemExit("node не найден — разобрать модули нечем, а «не проверено» не то же самое, что «в порядке»")
        files = []
        for folder in self.DIRS:
            found = sorted((self.root / folder).glob("*.js"))
            if not found:
                raise SystemExit(f"в {folder} нет ни одного модуля — проверка смотрит не туда")
            files += [path.relative_to(self.root).as_posix() for path in found]
        done = subprocess.run(node_args(self.node, "--expose-internals", ROOT / "scripts/_js_names.mjs"), cwd=self.root,
                              input=json.dumps(files), capture_output=True, text=True)
        if done.returncode:
            raise SystemExit("node не разобрал модули — " + next((line for line in done.stderr.splitlines() if re.match(r"\w*Error\b", line)), done.stderr))
        return json.loads(done.stdout)

    @cached_property
    def taken(self) -> list:
        """Every import as (the module that takes, the line, the module it takes from, the name, whether anything there uses it)."""
        return [(path, line, posixpath.normpath(posixpath.join(posixpath.dirname(path), source)), name, here is None or here in said["inside"])
                for path, said in self.facts.items() for source, name, line, here in said["takes"]]

    def undeclared(self) -> list:
        """(module, line, name) of every name read that neither the module nor a browser declares."""
        return [(path, line, name) for path, said in self.facts.items() for name, line in said["free"].items() if name not in self.BROWSER]

    def not_given(self) -> list:
        """(module, line, name, the module it is taken from) of every import that leads nowhere."""
        return [(path, line, name, source) for path, line, source, name, _used in self.taken
                if source not in self.facts or (name != "*" and name not in self.facts[source]["gives"])]

    def unread(self) -> list:
        """(module, line, name) of every export and every static member of a class that no module reads. An import that no line uses is no reading."""
        taken = {(source, name) for _path, _line, source, name, used in self.taken if used}
        whole = {source for source, name in taken if name == "*"}
        out = []
        for path, said in self.facts.items():
            # A dictionary's `default` is taken by the name of its language, computed (i18n-data.js).
            out += [(path, line, name) for name, line in said["gives"].items()
                    if name != "default" and path not in whole and (path, name) not in taken and name not in said["inside"]]
            out += [(path, line, f"{owner}.{member}") for owner, member, line in said["statics"] if not self._read_through(owner, member)]
        return out

    @cached_property
    def _members(self) -> set:
        return {(owner, member) for said in self.facts.values() for owner, member in said["members"]}

    @cached_property
    def _kin(self) -> dict:
        """The class each class extends, by name."""
        return {name: parent for said in self.facts.values() for name, parent in said["parents"].items()}

    def _above(self, name) -> list:
        line = [name]
        while (parent := self._kin.get(line[-1])) and parent not in line:
            line.append(parent)
        return line

    def _read_through(self, owner, member) -> bool:
        """Whether `member` of `owner` is read through it, through a class it extends or one that extends it, or through one nobody names."""
        kin = {"", *self._above(owner), *(name for name in self._kin if owner in self._above(name))}
        return any((name, what) in self._members for name in kin for what in ((member,) if name == "" else (member, "*")))

    def wrong(self) -> list:
        """What is wrong, a line for each."""
        gives = {}
        for path, said in self.facts.items():
            for name in said["gives"]:
                gives.setdefault(name, []).append(path)
        out = [f"{path}:{line} — имя `{name}` нигде не объявлено и не подключено; "
               + (f"его отдаёт {' и '.join(gives[name])}" if name in gives else "ни один модуль его не отдаёт")
               for path, line, name in self.undeclared()]
        out += [f"{path}:{line} — подключено имя `{name}`, а {source} его не отдаёт" for path, line, name, source in self.not_given()]
        listed = {(f"{self.DIRS[0]}/{module}", name) for module, names in self.UNREAD.items() for name in names.split()}
        unread = {(path, name): line for path, line, name in self.unread()}
        out += [f"{path}:{line} — `{name}` не читает ни одна страница: его зовут только тесты или никто; уберите его вместе с его тестом"
                for (path, name), line in unread.items() if (path, name) not in listed]
        out += [f"{path} — `{name}` стоит в списке UNREAD, а его уже читают или его больше нет: уберите из списка"
                for path, name in sorted(listed - set(unread))]
        return out


def main():
    names = JsNames()
    try:
        errors = names.wrong()
    except SystemExit as why:
        errors = [str(why)]
    if errors:
        print("js names: FAILED", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        print("\n  Имя другого модуля подключают строкой `import`. Имя самого браузера вписывают в BROWSER этой проверки.", file=sys.stderr)
        return 1
    print(f"js names OK: {len(names.facts)} модулей, каждое имя объявлено или подключено, {len(names.unread())} имён без читателя стоят в списке")
    return 0


if __name__ == "__main__":
    sys.exit(main())
