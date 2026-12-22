"""A drawn piece of a page as a person meets it, for the tests that read what a module drew (issue #748).

A module of the page returns HTML. A test that compares it with a string holds every attribute and says nothing of what is read there; a test
that looks for a piece of it passes on words that are hidden, or stand in the hover alone. Here the HTML is a tree: a test takes an element by
its hook (`data-t`, `data-t-id`), reads the words on it (`says`) and what a screen reader calls it (`name`), and asks whether it can be pressed.
Icons are read by their names («⟦done⟧»), when the probe asked for them (scripts/_icon_snapshot.mjs `useNames`).
"""
import re
from html.parser import HTMLParser


class Node:
    """An element: its tag, its attributes (one with no value is ""), its children — elements and texts — and the element it stands in."""

    def __init__(self, tag, attrs, parent=None):
        self.tag, self.attrs, self.parent, self.children = tag, {name: value or "" for name, value in attrs}, parent, []

    def __repr__(self):
        return f"<{self.tag} {self.attrs.get('data-t', '')} {self.attrs.get('data-t-id', '')}: {self.says}>"

    def __getitem__(self, attr):
        return self.attrs.get(attr, "")

    def walk(self):
        """The element and all under it, as they stand on the page."""
        yield self
        for child in self.children:
            if isinstance(child, Node):
                yield from child.walk()

    def all(self, hook=None, key=None, **attrs):
        """The elements under this one with that hook and that `data-t-id`, and with the attributes given (`aria_pressed="true"`; None: has it)."""
        wanted = {**({"data-t": hook} if hook else {}), **({"data-t-id": key} if key is not None else {}), **{name.replace("_", "-"): value for name, value in attrs.items()}}
        return [one for one in self.walk() if one is not self and all(name in one.attrs and (value is None or one.attrs[name] == value) for name, value in wanted.items())]

    def one(self, hook=None, key=None, **attrs):
        """The only such element: none, or two of them, is a failure that says what was found."""
        found = self.all(hook, key, **attrs)
        if len(found) != 1:
            raise AssertionError(f"{hook or ''} {key if key is not None else ''} {attrs or ''}: {len(found)} of them in {self!r}")
        return found[0]

    def tags(self, tag):
        return [one for one in self.walk() if one is not self and one.tag == tag]

    @property
    def hidden(self):
        return "hidden" in self.attrs

    @property
    def shut(self):
        """Whether it cannot be pressed: a shut button, or one that says so to a screen reader and is not acted on."""
        return "disabled" in self.attrs or self.attrs.get("aria-disabled") == "true"

    def _text(self, skip):
        """The words under it. Two elements side by side are two words — the page lays them apart by a gap —, an element and the text beside it
        are what the page wrote."""
        if skip(self):
            return ""
        out, last = "", None
        for child in self.children:
            gap = " " if isinstance(child, Node) and isinstance(last, Node) else ""
            out, last = out + gap + (child._text(skip) if isinstance(child, Node) else child), child
        return out if self.tag in Tree.INLINE else f" {out} "

    def _words(self, skip):
        return " ".join(re.sub(r"(?<=⟧)(?=\w)", " ", self._text(skip)).split())

    @property
    def says(self):
        """The words a person sees on it: nothing hidden, each space once."""
        return self._words(lambda node: node.hidden)

    @property
    def name(self):
        """What a screen reader calls it: its own label, else the words on it that are not kept from it, else its hover."""
        return self["aria-label"] or self._words(lambda node: node.hidden or node["aria-hidden"] == "true") or self["title"]


class Tree(HTMLParser):
    VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}
    #: These stand in the line of the text beside them; any other element is a line, or a box, of its own.
    INLINE = {"b", "i", "em", "strong", "small", "span", "code", "a", "svg", "path", "use", "bdi"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = self.at = Node("root", [])

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs, self.at)
        self.at.children.append(node)
        if tag not in self.VOID:
            self.at = node

    def handle_startendtag(self, tag, attrs):
        self.at.children.append(Node(tag, attrs, self.at))

    def handle_endtag(self, tag):
        if tag != self.at.tag:
            raise AssertionError(f"</{tag}> closes <{self.at.tag}>: {self.at!r}")
        self.at = self.at.parent

    def handle_data(self, data):
        self.at.children.append(data)

    @classmethod
    def of(cls, html):
        tree = cls()
        tree.feed(html)
        tree.close()
        if tree.at is not tree.root:
            raise AssertionError(f"<{tree.at.tag}> is never closed")
        return tree.root
