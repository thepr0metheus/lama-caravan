"""The files the board's builder is written in.

The builder was one file, static/js/topology-nodes.js, until #687 cut it into classes (the card of a cell first: ServerCard and the
parts it is made of; then the lane: its machines, GPUs, engines, launchers and incidents). topology-nodes.js keeps the names it always gave. A script that reads the builder's text for a word, a call or a shape reads all of its files through this one list,
so a file added to the builder is added here and in no other script, and a script that finds nothing in them says so (`require`).
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class BoardSource:
    #: The classes the card of a cell is made of, each in a file of its own (static/js/server-card.js says which comes after which).
    CARD = ("server-card", "cell-life", "cell-make", "cell-chips", "cell-place", "cell-label", "cell-body", "cell-controls", "cell-error",
            "server-line", "cell-name", "server-detail")
    #: The classes the lane is made of: the machines' words, the GPU, the engines and launchers of a machine, its page, the lane itself, the
    #: incidents of its statistics column and the folded machines.
    LANE = ("host-words", "node-gpu", "node-engines", "node-launchers", "machine-lane", "nodes-lane", "lane-incidents", "node-fold")
    FILES = ("static/js/topology-nodes.js", *(f"static/js/{name}.js" for name in CARD + LANE))

    @classmethod
    def paths(cls):
        return [ROOT / rel for rel in cls.FILES]

    @classmethod
    def text(cls):
        """The builder's text: its files one after the other, each after a line that names it."""
        return "\n".join(f"// ---- {rel}\n" + (ROOT / rel).read_text(encoding="utf-8") for rel in cls.FILES)

    @classmethod
    def of(cls, rel):
        """One file of the builder by its path, for a script that means one of them."""
        assert rel in cls.FILES, f"{rel} is no file of the board's builder"
        return (ROOT / rel).read_text(encoding="utf-8")

    @classmethod
    def code(cls):
        """The builder's text without its comments: a comment that only names a word is not the code reading it."""
        text = re.sub(r"/\*.*?\*/", " ", cls.text(), flags=re.S)
        return "\n".join(line for line in text.split("\n") if not re.match(r"\s*(//|\*)", line))
