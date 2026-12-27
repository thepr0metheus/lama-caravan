#!/usr/bin/env python3
"""Every rule in docs/why.md still points at real code.

The file exists because a rewrite loses reasons before it loses behaviour: the
function becomes a method, the method moves, and the comment explaining why the
thing was done that way is left behind. docs/why.md carries the reasons and a
reference to where each one lives — and a reference is only worth something
while it resolves.

So this checks them. During the rewrite it is the thing that says, file by file,
which rules have not been rehoused yet: move the code, this goes red, and the
red line names the rule you are about to strand.

A reference may name what to look for in its file, in brackets right after it:
`host_power.rs` (`HostPower::look`). That name is checked too (#787). Six of
sixteen were names of the Python gone since 2026-11-02: the file was there, the
guard said "resolves", and a search for `power_schedule_tick` found nothing.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class WhyRefs:
    """The references of docs/why.md, and which of them lead nowhere."""

    DOC = "docs/why.md"
    #: What the public mirror leaves out (scripts/sync-public.sh). A rule that lives there is checked where the folder stands; in the
    #: mirror its name is only words.
    NOT_MIRRORED = "deploy/nas/"
    #: `path/to/file.rs:123` or `path/to/file.rs` in backticks, and the brackets right after it, if there are any.
    REF = re.compile(r"`([a-z][a-zA-Z0-9_/.*-]+\.(?:py|rs|js|md|sh))(?::(\d+))?`(?:\s*\(([^)]*)\))?")
    #: A name of code in those brackets: `Class::method`, `Class.method`, `name`. An issue's number or a word of prose is none.
    NAME = re.compile(r"`([A-Za-z_]\w*(?:(?:::|\.)\w+)*)`")
    #: A line that is a comment. What it names may be long gone from the code: a name is looked for on the other lines.
    SAID = re.compile(r"^\s*(?://|/?\*|#[\s:!]).*$", re.M)

    def __init__(self, root: Path = ROOT):
        self.root = root
        self.refs = self.names = 0

    def wrong(self) -> list:
        """What does not resolve, a line for each."""
        doc = self.root / self.DOC
        if not doc.is_file():
            return [f"{self.DOC} отсутствует"]
        errors = []
        for path, line, inside in self.REF.findall(doc.read_text(encoding="utf-8")):
            self.refs += 1
            if path.startswith(self.NOT_MIRRORED) and not (self.root / self.NOT_MIRRORED).is_dir():
                continue
            files = [file for file in sorted(self.root.glob(path)) if file.is_file()]
            if not files:                    # a path is a glob of one file; cells/*_server.py is one of several
                errors.append(f"{path} — " + ("ни одного файла по этому образцу" if "*" in path else "файла нет; правило осиротело"))
                continue
            text = "\n".join(file.read_text(encoding="utf-8", errors="replace") for file in files)
            if line and int(line) > len(text.splitlines()):
                errors.append(f"{path}:{line} — в файле {len(text.splitlines())} строк; ссылка уехала")
            code = self.SAID.sub("", text)
            for name in self.NAME.findall(inside):
                self.names += 1
                gone = [part for part in re.split(r"::|\.", name) if not re.search(rf"\b{part}\b", code)]
                if gone:
                    errors.append(f"{path} (`{name}`) — в файле нет имени {', '.join(gone)}; правило указывает в пустоту")
        if not self.names:                   # the brackets are written another way now: nothing is looked at, and that is said
            errors.append(f"{self.DOC} — ни одного имени в скобках после файла: проверка имён ни на что не смотрит")
        return errors


def main():
    why = WhyRefs()
    errors = why.wrong()
    if errors:
        print("why refs: FAILED", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        print("\n  Код переехал — перенесите правило в docstring нового места\n"
              "  и обновите ссылку здесь. Осиротевшее правило и есть\n"
              "  потерянный инцидент.", file=sys.stderr)
        return 1
    print(f"why refs OK: {why.refs} ссылок разрешаются, имён в скобках на месте: {why.names}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
