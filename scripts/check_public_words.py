#!/usr/bin/env python3
"""The words a merged change goes to GitHub with, asked while its author is still at them (issue #791).

A release sends every merged change to GitHub as a commit of its own, and the English words of that commit are a section of
docs/public-records/*.md. scripts/public_records.py refuses the words that must not go out, all at once and on the day of the release. This
asks its very rules of every section of the tree in CI's `checks` job. A merge request must bring the section of its own branch: GitLab names
the branch there, and by hand `--branch` does. The last line says which branch was asked for, or that none was.

The public copy has no such words, for there they are the commits themselves: the guard says so and ends. It knows the copy by the private
list of words, which stays at home too, and not by the folder: one that somebody emptied after a release would pass for the copy, and no
merge request would be asked for its words again. A tree with no git, as scripts/test_guards_fail.py makes, cannot tell the number of a
private commit from any other word: that one rule is not asked there, and the last line says so.

Negative self-test: scripts/test_guards_fail.py gives a section a Russian subject, two sections one name, and a branch no section; each must
turn this red.

Run: python3 scripts/check_public_words.py [--branch NAME]
"""
import argparse
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import ROOT, SYNC, MirrorRules  # noqa: E402  (the rules live in the sync script, once)
from public_records import WORDS, Git, Words  # noqa: E402  (what may stand in the words, once)


def main():
    parser = argparse.ArgumentParser(description="The words of the records for GitHub.")
    parser.add_argument("--branch", metavar="NAME", default=os.environ.get("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME"),
                        help="the branch whose words must be here; in the pipeline of a merge request, its own")
    branch = parser.parse_args().branch
    rules = MirrorRules(SYNC.read_text(encoding="utf-8"))
    if rules.words.absent:
        print("public words SKIPPED: частного списка слов в этом дереве нет — это открытая копия, её слова стоят в самих записях")
        return 0
    words, in_git = Words(), (ROOT / ".git").exists()
    known = Git(ROOT).known if in_git else lambda numbers: []
    bad = words.twice() + [why for section in words.sections for why in section.troubles(rules, known)]
    if branch and branch not in {section.name for section in words.sections}:
        bad.append(f"{branch}: слов этой ветки нет. Положите рядом с записью журнала файл {WORDS}<имя записи журнала>.md с разделом "
                   f"«## {branch}». Как писать — docs/operations.md, «Слова записи»")
    if bad:
        print(f"public words: слова записей для GitHub не готовы ({WORDS}):", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"public words OK: разделов {len(words.sections)}, " + (f"слова ветки {branch} на месте" if branch else "ветка не названа")
          + ("" if in_git else "; номера коммитов не проверены: у дерева нет git"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
