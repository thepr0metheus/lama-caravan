"""Free ports for the tests: each handed out ONCE per process, never twice.

A test asks the kernel for a free port (bind to port 0, read the number, close the socket) and starts its server on that port a moment
later. test_proxy_forward.py asked about 60 times BEFORE any of its servers bound, and a port the kernel had just taken back is the one it
may hand out next: two servers got the same number and the second died with `OSError: [Errno 98] Address already in use` (GitLab
pipeline 30 of MR !130 failed on it once and went green on the retry; the clean clone on a Mac never showed it). Twelve other test files
carried a copy of the same eight lines.

The pool remembers what it gave and draws again on a repeat. It does not make the number safe against another PROCESS taking it between
the ask and the bind: that race is a different, rarer one, and a test that cannot live with it binds to port 0 itself and reads the port
off its own server. What it removes is the one a test makes against itself.

Import `free_port` from here; check_test_ports.py refuses a new copy of the eight lines in scripts/.

A range of ports is the other thing given here, `PortBlock`: held, not only numbered, for it is safe against other processes too.
"""
import socket
import threading


class PortPool:
    """Free TCP ports on 127.0.0.1, each given once."""

    #: Draws before giving up: the kernel hands out from a range of tens of thousands, a repeat is rare, and a run of them is a sign
    #: the machine has no free ports left — said, not looped on for ever.
    ATTEMPTS = 200

    def __init__(self, make_socket=socket.socket):
        self.make_socket = make_socket
        self.given = set()
        #: One asks at a time: the stories of test_rust_whole.py ask from threads of their own (issue #759), and two that look at once both
        #: find the port new.
        self.asking = threading.Lock()

    def take(self):
        with self.asking:
            for _ in range(self.ATTEMPTS):
                sock = self.make_socket()
                try:
                    sock.bind(("127.0.0.1", 0))
                    port = sock.getsockname()[1]
                finally:
                    sock.close()
                if port not in self.given:
                    self.given.add(port)
                    return port
        raise RuntimeError(f"no port the kernel has not already given in {self.ATTEMPTS} draws")


#: The one pool of the process: every call in every test file draws from it. Why a function and not `PORTS.take` at the call sites: the
#: name is what twelve files import and what their call sites already say (`free_port()`); it only hands over to the pool.
PORTS = PortPool()


def free_port():
    return PORTS.take()


class PortBlock:
    """A range of ports below 30000 that one process holds against every other on the machine until it lets go or ends: a test controller's
    cells' range.

    Two runs of test_rust_whole.py at once (two sessions on one Mac, 2026-11-08) leased the same port for their boards' cells, the lowest
    free one of the fleet's 22001–22999, each before the other's cell listened there, and one cell died with "Address already in use". The
    pool's free ports cannot make the range: the controller keeps its cells' range and its proxies' range below 30000 (`check_port_ranges`
    in rust/crates/admin/src/paths.rs), and the kernel's free ports lie above.

    A block is held by LISTENING on its first port: the kernel gives that port to no other socket while this one is open and takes it back
    when the process ends, however it ends; and a scout's lease sees a listener (`ss`, `lsof`), so no cell is given that port. The range is
    the ports after it. The blocks lie above the fleet's own ports (cells 22001–22999, proxies and the entry 23001–23999), where a stand on
    the same Mac leases."""

    #: The first block's held port.
    FIRST = 24001
    #: The held port and the range after it: twenty ports, of the ten at least the controller asks for.
    SIZE = 21
    #: No block's held port lies above it: the controller puts its proxies' range at the cells' base + 1000 … + 1998, below 30000 too.
    LAST = 28000

    def __init__(self, holder, first):
        self.holder = holder
        self.first = first
        #: The range: CARAVAN_CELL_BASE_PORT, and its upper end, the base + CARAVAN_CELL_PORT_SPAN.
        self.base = first + 1
        self.upper = first + self.SIZE - 1

    @classmethod
    def take(cls, make_socket=socket.socket):
        """The lowest block no process holds; refused in words when every one is held."""
        for first in range(cls.FIRST, cls.LAST + 1, cls.SIZE):
            holder = make_socket()
            try:
                holder.bind(("127.0.0.1", first))
                holder.listen(1)
            except OSError:
                holder.close()
                continue
            return cls(holder, first)
        raise RuntimeError(f"every block of {cls.SIZE} ports between {cls.FIRST} and {cls.LAST} is held by another process")

    def holds(self, port):
        """Whether `port` is of the range."""
        return self.base <= port <= self.upper

    def release(self):
        self.holder.close()
