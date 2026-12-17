#!/usr/bin/env python3
"""The list docs/testability.md publishes, as scripts/testability_names.py writes and reads it (issue #369).

The list keeps no count: a count in its header was a line every branch that added a name had to rewrite with the number main
would have after it, and two such branches always met on it. One name stands to a line, so:

1. Two branches that add names in different places of the list merge by themselves (a three-way `git merge-file`, as git merges a
   merge request), and the merged list is the list written from both branches' names: no hand edit of the doc.
2. Two branches that add names at the same place still conflict — said here, not hidden — and `--write` settles it from the source:
   the doc it writes over the conflicted one lists the names, and no marker is left.
3. What the guard reads is what it compares: the names between the header and the words after the list, and nothing the header
   itself says in backticks.

The guard's own red cases (a name in the source and not in the doc, a name in the doc and not in the source) are in
scripts/test_guards_fail.py.

Run: python3 scripts/test_testability_names.py
"""
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from testability_names import NamesDoc, names  # noqa: E402

AROUND = ("# Testability\n\n## The names, as they stand\n\n{block}Repeated elements carry `data-t-id`: the rest of the doc.\n")


class Cases:
    """Each rule of the list, with the case that would break it."""

    def __init__(self):
        self.base = names()
        assert len(self.base) > 1000, "the source is read, not an empty list"

    @staticmethod
    def doc(all_names):
        return AROUND.format(block=NamesDoc.render(all_names))

    @staticmethod
    def merged(base, ours, theirs):
        """`git merge-file` of three texts: the merged text and whether it conflicted."""
        with tempfile.TemporaryDirectory() as folder:
            paths = []
            for name, text in (("ours", ours), ("base", base), ("theirs", theirs)):
                path = Path(folder) / name
                path.write_text(text, encoding="utf-8")
                paths.append(str(path))
            done = subprocess.run(["git", "merge-file", "-p", *paths], capture_output=True, text=True)
        return done.stdout, done.returncode != 0

    def the_list_keeps_no_count(self):
        text = self.doc(self.base)
        assert str(len(self.base)) not in NamesDoc(text).block(), "a count in the list is a line every branch rewrites"
        assert NamesDoc(text).listed() == set(self.base), "the list reads back as the names it was written from"

    def two_branches_adding_in_different_places_merge_by_themselves(self):
        # One group, both ends of it: a list of one line to a group put both names on one line, and that line conflicted.
        ours = self.base + ["agent-aaa-ours"]
        theirs = self.base + ["agent-zz-theirs"]
        merged, conflicted = self.merged(self.doc(self.base), self.doc(ours), self.doc(theirs))
        assert not conflicted, "two names in different places of one group merge without a hand"
        assert merged == self.doc(sorted(set(ours) | set(theirs))), "and the merge is the list of both"

    def two_branches_adding_at_the_same_place_conflict_and_write_settles_it(self):
        ours = self.base + ["agent-zz-ours"]
        theirs = self.base + ["agent-zz-theirs"]
        merged, conflicted = self.merged(self.doc(self.base), self.doc(ours), self.doc(theirs))
        assert conflicted, "negative: two names at one place still meet, and this is said, not hidden"
        both = sorted(set(ours) | set(theirs))
        written = NamesDoc(merged).written(both)
        assert "<<<<<<<" not in written and ">>>>>>>" not in written, "--write leaves no marker in the list"
        assert written == self.doc(both), "--write over the conflicted doc is the list of both"

    def the_list_is_written_in_one_order(self):
        """The same names in any order write the same list: an order of the writer's own would bring the conflicts back."""
        shuffled = list(reversed(self.base[::2])) + self.base[1::2]
        assert NamesDoc.render(shuffled) == NamesDoc.render(self.base) == NamesDoc.render(set(self.base))

    def a_marker_outside_the_list_is_said_not_written_over(self):
        """A conflict that took the header line in leaves its opening marker above the list: --write refuses, naming the line."""
        doc = self.doc(self.base)
        broken = doc.replace(NamesDoc.HEAD, "<<<<<<< HEAD\n" + NamesDoc.HEAD, 1)
        try:
            NamesDoc(broken).written(self.base)
        except SystemExit as said:
            assert "conflict marker" in str(said) and "line" in str(said), said
        else:
            raise AssertionError("negative: a doc that still holds a marker is not written as settled")
        assert "<<<<<<<" not in NamesDoc(doc).written(self.base), "a doc with no marker is written as ever"

    def the_header_is_not_read_as_names(self):
        block = NamesDoc(self.doc(["agent-row"])).block()
        assert "--write" in block and "--check" in block
        assert NamesDoc(self.doc(["agent-row"])).listed() == {"agent-row"}

    def a_doc_without_its_list_is_said(self):
        assert NamesDoc("# Testability\n\nno list here\n").block() is None
        try:
            NamesDoc("# Testability\n").written(["agent-row"])
        except SystemExit as said:
            assert "header" in str(said)
        else:
            raise AssertionError("negative: a doc whose list is gone is not written over in silence")

    def a_group_is_the_first_word_but_for_two_word_prefixes(self):
        assert NamesDoc.group_of("agent-row") == "agent"
        assert NamesDoc.group_of("on-demand-cell") == "on-demand"
        assert NamesDoc.group_of("launch-quant-row") == "launch"


def main():
    cases = Cases()
    for case in (cases.the_list_keeps_no_count, cases.two_branches_adding_in_different_places_merge_by_themselves,
                 cases.two_branches_adding_at_the_same_place_conflict_and_write_settles_it, cases.the_list_is_written_in_one_order,
                 cases.a_marker_outside_the_list_is_said_not_written_over, cases.the_header_is_not_read_as_names,
                 cases.a_doc_without_its_list_is_said, cases.a_group_is_the_first_word_but_for_two_word_prefixes):
        case()
    print("testability names: a list with no count, written from the source; branches adding in different places merge by "
          "themselves, at one place --write settles it: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
