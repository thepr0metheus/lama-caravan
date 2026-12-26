#!/usr/bin/env python3
"""The proxy-id namespace is a WIRE FORMAT, and it is not the controller's name.

The old controller wrote this prefix into agent assignments. Those assignments
still have to match their clients (rust/crates/admin/src/domain/client_proxy.rs).
Since 2026-11-07 new clients use their record ids. The prefix of a stored id
must stay the same wherever the program reads it.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAMESPACE = "skynet"
#: `<word>:proxy:` wherever it is built or parsed, in the program or in the browser.
PATTERN = re.compile(r'([A-Za-z][A-Za-z0-9_-]*):proxy:')
TREES = ("rust/crates", "static/js")


def main():
    found, errors = 0, []
    for tree in TREES:
        for path in sorted((ROOT / tree).rglob("*")):
            if path.suffix not in (".rs", ".js"):
                continue
            for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                for word in PATTERN.findall(line):
                    found += 1
                    if word != NAMESPACE:
                        errors.append(
                            f"{path.relative_to(ROOT)}:{lineno}: неймспейс `{word}:proxy:` "
                            f"вместо `{NAMESPACE}:proxy:` — это записанный идентификатор, "
                            f"а не имя машины; в сохранённых конфигах он уже есть, и "
                            f"переименование осиротит каждую ссылку")
    if not found:
        print(f"proxy id namespace: FAILED — ни одного `{NAMESPACE}:proxy:` не найдено; "
              f"проверка перестала что-либо проверять", file=sys.stderr)
        return 1
    if errors:
        print("proxy id namespace: FAILED", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1
    print(f"proxy id namespace OK: {found} мест строят и разбирают "
          f"`{NAMESPACE}:proxy:`, все согласованы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
