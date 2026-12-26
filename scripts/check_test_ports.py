#!/usr/bin/env python3
"""Guard: no script picks its own free port — they draw from scripts/_ports.py, which never gives a port twice.

Thirteen scripts carried a copy of the same eight lines (bind to port 0, read the number, close the socket, return it), and
test_proxy_forward.py asked about 60 times before any server bound: the kernel handed one port out twice and the second server died with
"Address already in use" (GitLab pipeline 30 of MR !130, 2026-10-14; the pool is scripts/_ports.py, 1.3.569). A copy that is written
again brings the race back with it.

Fails three ways: a script binds port 0 itself (on any address) and is not named below with its reason; a script defines its own
`free_port`, at any indentation — written as a method of a class it is the same copy, and the first version of this rule anchored on
column zero, so the method in `check_boot_smoke.py` went unseen (issue #654, step 8); and a script named below whose exception has
stopped being true, of either kind (the list must not say what is no longer so). An exception `pool` is checked against the file: a
`free_port` that no longer imports scripts/_ports.py is not a wrapper over the pool. It does not look for scripts/_ports.py itself:
every script that imports it dies on the import without it.

Run: python3 scripts/check_test_ports.py
"""
import re
import sys
from pathlib import Path


class TestPorts:
    #: Scripts the guard must not flag, each with the kind of what it does and the reason: `bind` — it binds port 0, and
    #: that is not a free port it asks for; `pool` — its own `free_port` only hands the ask to scripts/_ports.py.
    ALLOWED = {
        "test_scout_machine_stand.py": ("bind", "silent listener held until the scout request times out"),
        "test_cell_servers.py": ("bind", "holder: another process's listener on every address, kept open on purpose"),
        "check_boot_smoke.py": ("pool", "wrapper: its `free_port` is `PORTS.take()`, so the port still comes from the one pool"),
    }
    #: What each kind in ALLOWED means the file still does; a name whose kind has gone is a list that lies.
    DOES = {"bind": "порт 0 больше не просит", "pool": "своего free_port больше не заводит"}
    #: Scripts that write the pattern down as TEXT (the guard's own regex, a breakage for the guard's self-test): they ask for no port.
    TEXT_ONLY = ("check_test_ports.py", "test_guards_fail.py")
    POOL = "_ports.py"
    #: `.bind((HOST, 0))` with any host: the copies of the eight lines said "127.0.0.1", but a test that holds a port open says "0.0.0.0".
    BIND_ZERO = re.compile(r"\.bind\(\(\s*[^,()]+,\s*0\s*\)\)")
    #: `def free_port(` at any indentation: as a method of a class it asks the kernel for a port just the same.
    OWN_DEF = re.compile(r"^[ \t]*def free_port\(", re.M)
    #: The one thing that makes a `pool` exception true: the file asks scripts/_ports.py, so its own name is only a wrapper.
    ASKS_POOL = re.compile(r"^\s*(from|import)\s+_ports\b", re.M)

    def __init__(self, root):
        self.scripts = sorted((Path(root) / "scripts").glob("*.py"))

    @staticmethod
    def allowance(name):
        """The kind `name` is excepted for, or "" when it is not excepted at all."""
        return TestPorts.ALLOWED.get(name, ("",))[0]

    def problems(self):
        found = []
        doing = {kind: set() for kind in self.DOES}
        for path in self.scripts:
            if path.name == self.POOL or path.name in self.TEXT_ONLY:
                continue
            text = path.read_text(encoding="utf-8")
            if self.BIND_ZERO.search(text):
                doing["bind"].add(path.name)
                if self.allowance(path.name) != "bind":
                    found.append(f"scripts/{path.name} просит у ядра свободный порт сам (bind на порт 0): бери free_port из scripts/_ports.py — "
                                 f"он не отдаёт один порт дважды; а если порт 0 здесь нужен не как «свободный», впиши файл в ALLOWED с причиной")
            if self.OWN_DEF.search(text):
                doing["pool"].add(path.name)
                if self.allowance(path.name) != "pool":
                    found.append(f"scripts/{path.name} заводит свой free_port: он снова отдаст один порт дважды — нужен free_port из scripts/_ports.py")
                elif not self.ASKS_POOL.search(text):
                    found.append(f"scripts/{path.name} значится в ALLOWED обёрткой над пулом, а scripts/_ports.py не зовёт: "
                                 f"без пула его free_port отдаёт один порт дважды")
        for name in sorted(self.ALLOWED):
            if name not in doing[self.allowance(name)]:
                found.append(f"ALLOWED называет scripts/{name}, который {self.DOES[self.allowance(name)]}: "
                             f"список не должен говорить того, чего уже нет")
        return found


def main():
    found = TestPorts(Path(__file__).resolve().parent.parent).problems()
    if found:
        print("test ports: FAILED")
        for line in found:
            print("  - " + line)
        return 1
    print(f"test ports OK: ни один скрипт не просит свободный порт сам; исключений с причиной — {len(TestPorts.ALLOWED)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
