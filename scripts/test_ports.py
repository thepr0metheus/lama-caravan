#!/usr/bin/env python3
"""Value snapshot: the tests' port pool (scripts/_ports.py, 1.3.569) — a port is given once per process, never twice.

test_proxy_forward.py asked the kernel for about 60 free ports before any of its servers bound, and the kernel may hand a port it has
just taken back to the very next asker: two servers got one number, and the second died with "Address already in use" (GitLab pipeline
30 of MR !130, once; green on the retry). The pool remembers what it gave and draws again on a repeat. Each claim has a pin that fails
if the memory is taken out.

The kernel is a stand-in here: a socket that answers from a script, so "the same port twice" is a fact of the test, not a matter of luck.

A block of ports (PortBlock) is held against other processes: two runs of test_rust_whole.py at once leased one cell port of the fleet's
range (2026-11-08). Its choice is pinned on a stand-in kernel, and what it rests on, that a held port is no other socket's and no other
process's, on the real one.

Run: python3 scripts/test_ports.py
"""
import contextlib
import socket
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from _ports import PORTS, PortBlock, PortPool, free_port

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class ScriptedKernel:
    """A socket factory whose sockets answer, in turn, the ports of a script — and count what was opened and closed."""

    def __init__(self, ports, fail_bind=False):
        self.ports = list(ports)
        self.fail_bind = fail_bind
        self.opened = 0
        self.closed = 0

    def __call__(self):
        kernel = self
        kernel.opened += 1

        class Sock:
            def bind(self, address):
                assert address == ("127.0.0.1", 0), address
                if kernel.fail_bind:
                    raise OSError("no sockets left")

            def getsockname(self):
                return ("127.0.0.1", kernel.ports.pop(0))

            def close(self):
                kernel.closed += 1
        return Sock()


class BlockKernel:
    """A socket factory for blocks: a bind to a port that is held (`held`, another process's or a block's of this one) is refused, as the
    kernel refuses it; a socket that listens holds its port until it is closed. It counts what was opened and closed."""

    def __init__(self, held=()):
        self.held = set(held)
        self.opened = 0
        self.closed = 0

    def __call__(self):
        kernel = self
        kernel.opened += 1

        class Sock:
            port = None

            def bind(self, address):
                if address[1] in kernel.held:
                    raise OSError(48, "Address already in use")
                self.port = address[1]

            def listen(self, backlog):
                kernel.held.add(self.port)

            def close(self):
                kernel.closed += 1
                kernel.held.discard(self.port)
        return Sock()


class Meeting(set):
    """What a pool gave, where two threads that ask at once meet: each has looked before either has written."""

    def __init__(self):
        super().__init__()
        self.both = threading.Barrier(2)

    def __contains__(self, port):
        there = super().__contains__(port)
        with contextlib.suppress(threading.BrokenBarrierError):
            self.both.wait(0.3)  # The other never comes where one asks after the other.
        return there


def threads():
    print("two threads ask at once:")
    pool = PortPool(ScriptedKernel([5000, 5000, 5001]))
    pool.given = Meeting()
    with ThreadPoolExecutor(max_workers=2) as askers:
        got = sorted(asker.result() for asker in [askers.submit(pool.take) for _ in range(2)])
    check(got == [5000, 5001],
          f"the kernel offers 5000 to both: one gets it, the other draws again (got {got}) — the stories of test_rust_whole.py ask so (#759)")


def blocks():
    print("a block of ports:")
    kernel = BlockKernel(held={PortBlock.FIRST})
    block = PortBlock.take(kernel)
    check(block.first == PortBlock.FIRST + PortBlock.SIZE and (block.base, block.upper) == (block.first + 1, block.first + PortBlock.SIZE - 1),
          f"another process holds the first block: the next one is taken, its range the ports after the held one (got {block.first}: {block.base}–{block.upper})")
    check(kernel.opened == 2 and kernel.closed == 1, "the refused socket is closed, the held one stays open")
    check(not block.holds(block.first) and block.holds(block.base) and block.holds(block.upper) and not block.holds(block.upper + 1),
          "the held port is not of the range: no cell is leased the port that holds the block")
    other = PortBlock.take(kernel)
    check(other.first == block.first + PortBlock.SIZE and not any(block.holds(port) for port in range(other.first, other.upper + 1)),
          "a second block of the same process is the next one: two ranges never share a port")
    block.release()
    check(PortBlock.take(kernel).first == block.first, "a block let go of is taken again")

    print("every block held:")
    full = BlockKernel(held=range(PortBlock.FIRST, PortBlock.LAST + 1))
    try:
        PortBlock.take(full)
        said = None
    except RuntimeError as exc:
        said = str(exc)
    check(said is not None and "held by another process" in said, f"negative: no free block is said, not guessed (got {said!r})")
    check(full.opened == full.closed, f"and every refused socket is closed (opened {full.opened}, closed {full.closed})")

    print("the controller's rule:")
    last = list(range(PortBlock.FIRST, PortBlock.LAST + 1, PortBlock.SIZE))[-1]
    check(PortBlock.SIZE - 2 >= 10 and last + PortBlock.SIZE - 1 < 30000 and last + 1 + 1998 < 30000 and PortBlock.FIRST > 23999,
          "every block's range is one the controller takes (check_port_ranges: ten ports at least, the cells and the proxies at the cells' "
          "base + 1000 … + 1998 below 30000), above the fleet's own 22001–23999")

    print("the real kernel's blocks:")
    one, two = PortBlock.take(), PortBlock.take()
    probe = socket.socket()
    try:
        probe.bind(("127.0.0.1", one.first))
        bound = True
    except OSError:
        bound = False
    finally:
        probe.close()
    check(one.first != two.first and not bound, "two blocks of one process differ, and a held port is no other socket's")
    with socket.socket() as knock:
        knock.settimeout(2)
        answered = knock.connect_ex(("127.0.0.1", one.first)) == 0
    check(answered, "a held port listens: a scout's lease, which goes by what listens (ss, lsof), passes it by")
    child = subprocess.run([sys.executable, "-c", "import sys; sys.path.insert(0, sys.argv[1]); from _ports import PortBlock; print(PortBlock.take().first)",
                            str(Path(__file__).resolve().parent)], capture_output=True, text=True, timeout=30)
    said = child.stdout.strip()
    check(child.returncode == 0 and said.isdigit() and int(said) not in (one.first, two.first),
          f"another process, asking while this one holds two blocks, is given a third (got {said or child.stderr[-300:]!r})")
    one.release()
    two.release()


def main():
    print("a port is given once:")
    kernel = ScriptedKernel([5000, 5000, 5001, 5001, 5000, 5002])
    pool = PortPool(kernel)
    got = [pool.take(), pool.take(), pool.take()]
    check(got == [5000, 5001, 5002],
          f"the kernel offers 5000 twice in a row: the second ask gets 5001, the repeats are drawn again (got {got})")
    check(kernel.opened == 6 and kernel.closed == 6,
          f"every draw's socket is closed — the ones whose port was a repeat too (opened {kernel.opened}, closed {kernel.closed})")
    check(pool.given == {5000, 5001, 5002}, "the pool remembers what it gave, and only that")

    print("many asks, few ports:")
    cycling = ScriptedKernel([6000 + n % 150 for n in range(100 * 150)])
    pool = PortPool(cycling)
    many = [pool.take() for _ in range(100)]
    check(len(set(many)) == 100, "a hundred asks of a kernel that offers 150 numbers over and over: a hundred different ports")

    threads()

    print("a kernel with no new port:")
    stuck = ScriptedKernel([7000] * 500)
    pool = PortPool(stuck)
    first = pool.take()
    try:
        pool.take()
        raised = None
    except RuntimeError as exc:
        raised = str(exc)
    check(first == 7000 and raised is not None and "200 draws" in raised,
          f"negative: the same port for ever is said after {PortPool.ATTEMPTS} draws, not looped on (got {raised!r})")
    check(stuck.opened == stuck.closed, f"and no draw leaves its socket open (opened {stuck.opened}, closed {stuck.closed})")

    print("a bind that fails:")
    broken = ScriptedKernel([8000], fail_bind=True)
    pool = PortPool(broken)
    try:
        pool.take()
        error = None
    except OSError as exc:
        error = str(exc)
    check(error == "no sockets left" and broken.closed == broken.opened == 1 and pool.given == set(),
          "negative: a failed bind is the kernel's answer, passed on as it is — the socket closed, nothing remembered as given")

    print("the pools:")
    one, other = PortPool(ScriptedKernel([9000])), PortPool(ScriptedKernel([9000]))
    check(one.take() == other.take() == 9000 and one.given is not other.given,
          "negative: two pools do not share a memory — only the process's own (PORTS) is the one every test draws from")
    port = free_port()
    check(port in PORTS.given and free_port() != port,
          "free_port() draws from the process's pool: what it gave is remembered, the next ask is another port")

    print("the real kernel:")
    real = [free_port() for _ in range(300)]
    check(len(set(real)) == 300, "three hundred asks of the real kernel: three hundred different ports")
    probe = socket.socket()
    try:
        probe.bind(("127.0.0.1", real[0]))
        free_now = True
    except OSError:
        free_now = False
    finally:
        probe.close()
    check(free_now, "and a port the pool gave is free to bind (the pool hands out numbers, it does not hold them)")

    blocks()

    if _fail:
        print(f"\nFAILED ({len(_fail)}):")
        for msg in _fail:
            print("  -", msg)
        return 1
    print("\nports OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
