#!/usr/bin/env python3
"""Guard: THIRD-PARTY-NOTICES.md says what rust/Cargo.lock holds, and the code taken from other projects is marked and noticed alike.

The defect this guard is for: the notices are written once and the lock moves on. A crate added, updated or dropped leaves the file
naming code the programs no longer carry, or not naming code they now carry, with no licence text for it; the programs then go out
without the notice their licences ask for, and nothing says so. The file is written by scripts/third_party_notices.py from cargo; this
guard needs no cargo (CI's checks job has none) and holds the file to the lock and to the script's own tables:

  1. Every crates.io package of rust/Cargo.lock, at its version, stands in exactly one table of the file: in the programs, a build tool,
     or never compiled — and the file names no package the lock does not. A git or path package is refused: its licence needs reading.
  2. The file was written for the builds the caravan ships now: the controller's programs and a scout for each row of
     contract/scout_platforms.json (third_party_notices.Builds).
  3. Every crate in the programs is carried by a licence text, and no text names a crate outside the programs.
  4. The crates the file calls never compiled are LOCKED_NOT_BUILT of scripts/check_rust_contract.py: one fact said twice, held equal.
  5. The hand-kept sections (the compiler's runtime, the adapted code) are what HandNotices renders, whole.
  6. A file with a `Third-party code: <name>` mark names an entry of HandNotices.adapted(), and every entry's file carries its mark.

What it cannot see without cargo: a crate moving between the tables with the lock unchanged (a feature turned on), or a licence text
changed by hand. `python3 scripts/third_party_notices.py --check` compares the whole file, and CI's rust job runs it.

Run: python3 scripts/check_third_party_notices.py
"""
import sys
from pathlib import Path

from check_rust_contract import LOCKED_NOT_BUILT
from third_party_notices import Builds, HandNotices, Lockfile, NoticesFile

ROOT = Path(__file__).resolve().parent.parent
#: Where a piece of other people's code may stand in this repository, and the files that name the mark without being such a piece.
CODE = ("cells", "deploy", "engines", "rust/crates", "scripts", "static")
NAMES_THE_MARK = {"scripts/third_party_notices.py", "scripts/check_third_party_notices.py", "scripts/test_guards_fail.py"}
SKIPPED = {"target", "__pycache__", "node_modules"}


def marks():
    """{name: [file]} of the `Third-party code: <name>` marks in the code, the name read up to its first punctuation."""
    found = {}
    names = sorted((entry.name for entry in HandNotices.adapted()), key=len, reverse=True)
    for folder in CODE:
        for path in sorted((ROOT / folder).rglob("*")):
            rel = str(path.relative_to(ROOT))
            if not path.is_file() or SKIPPED.intersection(path.parts) or rel in NAMES_THE_MARK:
                continue
            try:
                text = path.read_text(encoding="utf-8")
            except (UnicodeDecodeError, OSError):
                continue
            for line in text.splitlines():
                at = line.find(HandNotices.MARK)
                if at < 0:
                    continue
                said = line[at + len(HandNotices.MARK):]
                name = next((name for name in names if said.startswith(name)), said.split(".")[0].split(",")[0].strip())
                found.setdefault(name, []).append(rel)
    return found


def main():
    problems = []
    notices = ROOT / NoticesFile.PATH
    if not notices.is_file():
        print(f"third-party notices: FAILED\n  - нет {NoticesFile.PATH}: программы уходят без уведомлений о чужом коде — "
              "python3 scripts/third_party_notices.py")
        return 1
    text = notices.read_text(encoding="utf-8")
    lock = Lockfile.of(ROOT)
    for name, version, source in lock.foreign():
        problems.append(f"rust/Cargo.lock: {name} {version} из {source} — уведомления знают только пакеты crates.io, лицензию такого "
                        "пакета прочесть и вписать сначала")
    tables = {heading: NoticesFile.rows(text, heading) for heading in (NoticesFile.PROGRAMS, NoticesFile.TOOLS, NoticesFile.NEVER)}
    if not tables[NoticesFile.PROGRAMS]:
        problems.append(f"{NoticesFile.PATH}: таблица «{NoticesFile.PROGRAMS[3:]}» пуста или не читается — гвард смотрит мимо")
    said = set().union(*tables.values())
    locked = lock.third_party()
    for name, version in sorted(locked - said):
        problems.append(f"{NoticesFile.PATH} устарел: rust/Cargo.lock держит {name} {version}, а файл его не называет — "
                        "python3 scripts/third_party_notices.py")
    for name, version in sorted(said - locked):
        problems.append(f"{NoticesFile.PATH} устарел: называет {name} {version}, которого в rust/Cargo.lock нет — "
                        "python3 scripts/third_party_notices.py")
    headings = list(tables)
    for index, first in enumerate(headings):
        for second in headings[index + 1:]:
            for name, version in sorted(tables[first] & tables[second]):
                problems.append(f"{NoticesFile.PATH}: {name} {version} стоит и в «{first[3:]}», и в «{second[3:]}»")

    builds = Builds.said(Builds.of(ROOT))
    if NoticesFile.builds(text) != builds:
        problems.append(f"{NoticesFile.PATH} написан для сборок «{NoticesFile.builds(text) or 'не сказано'}», а караван собирает "
                        f"«{builds}» ({Builds.PLATFORMS}) — python3 scripts/third_party_notices.py")

    carried = NoticesFile.carried(text)
    for name, version in sorted(tables[NoticesFile.PROGRAMS] - carried):
        problems.append(f"{NoticesFile.PATH}: {name} {version} в программах, а текста его лицензии в файле нет")
    for name, version in sorted(carried - tables[NoticesFile.PROGRAMS]):
        problems.append(f"{NoticesFile.PATH}: текст лицензии назван за {name} {version}, которого нет среди крейтов программ")

    never = {name for name, _ in tables[NoticesFile.NEVER]}
    if never != LOCKED_NOT_BUILT:
        problems.append(f"{NoticesFile.PATH} и LOCKED_NOT_BUILT в scripts/check_rust_contract.py расходятся в том, что не собирается "
                        f"никогда: только в файле {sorted(never - LOCKED_NOT_BUILT)}, только в гварде {sorted(LOCKED_NOT_BUILT - never)}")

    if NoticesFile.hand_block() not in text:
        problems.append(f"{NoticesFile.PATH}: разделы «{NoticesFile.RUNTIME[3:]}» и «{NoticesFile.ADAPTED[3:]}» не те, что пишет "
                        "HandNotices — python3 scripts/third_party_notices.py")
    found = marks()
    entries = {entry.name: entry.where for entry in HandNotices.adapted()}
    for name, files in sorted(found.items()):
        for rel in files:
            if entries.get(name) != rel:
                problems.append(f"{rel}: метка «{HandNotices.MARK}{name}», а в HandNotices.adapted() такой записи за этим файлом нет — "
                                "чужой код без уведомления")
    for name, where in sorted(entries.items()):
        if where not in found.get(name, []):
            problems.append(f"HandNotices.adapted(): «{name}» за {where}, а метки «{HandNotices.MARK}{name}» в этом файле нет — "
                            "кусок ушёл или потерял пометку авторства")

    if problems:
        print("third-party notices: FAILED")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"third-party notices OK: {len(tables[NoticesFile.PROGRAMS])} крейтов в программах, {len(tables[NoticesFile.TOOLS])} для "
          f"сборки, {len(tables[NoticesFile.NEVER])} не собираются — как в rust/Cargo.lock; сборки «{builds}»; "
          f"{len(entries)} кусков чужого кода помечены и названы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
