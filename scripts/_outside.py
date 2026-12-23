"""The internet, stood in for: a test of the programs asks nothing outside its machine, and nothing in it may wait for an answer from there.

A controller asks npm for a version, LiteLLM for prices, the benchmark sites for their tables. A test that let it depended on the runner's
network (#654): with the network silent a stand did not come up (its first read of the board waited for npm, job 13028); with none, a frozen
answer that says a page is «loading» found it failed. So the controller is told to ask here in place of every https address
(`App::OUTSIDE`, rust/crates/admin/src/app.rs), and this is the hardest kind of network: it takes a connection and never answers.
"""
import socket


class SilentOutside:
    """A port that takes connections and says nothing: the system holds them in the socket's queue, and nobody takes them from it."""

    #: The controller's variable that names what it asks in place of the internet.
    VARIABLE = "CARAVAN_OUTSIDE_URL"

    def __init__(self):
        self.socket = socket.create_server(("127.0.0.1", 0), backlog=128)

    def env(self):
        """What a controller is started with."""
        return {self.VARIABLE: f"http://127.0.0.1:{self.socket.getsockname()[1]}"}

    def asked(self):
        """The hosts it was asked for: `GET /livebench.ai/data/… HTTP/1.1` is a question to livebench.ai. Read once, while the program that asked still waits."""
        hosts = set()
        self.socket.setblocking(False)
        while True:
            try:
                connection, _ = self.socket.accept()
            except BlockingIOError:
                return sorted(hosts)
            with connection:
                connection.settimeout(5)
                head = connection.recv(4096).decode("latin-1")
                if "/" in head:
                    hosts.add(head.split("/")[1].split(" ")[0])
