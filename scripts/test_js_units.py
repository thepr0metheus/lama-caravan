#!/usr/bin/env python3
"""The units after a measured figure are in the language of the page (issue #794).

The code of the pages wrote «4.2 GB», «8 t/s» and «3h 5m» in every language, while the dictionaries said «ГБ» beside it. Here the modules that write a figure
are the real ones and so are the dictionaries: the page is turned to each of its six languages, and the same facts are asked of the same functions. The words
expected are written here by hand. The English ones are what the pages said before, but for the space: a line parts no figure from its unit (#787).

A length of time is worded by Intl in its shortest form, and that form may change with a browser. So English and Russian are held to the word, and the other
four to what Intl says here.

Run: python3 scripts/test_js_units.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

#: The same seven sizes and speeds in each language.
SIZES = {
    "en": ["4.20 GB", "120 GB", "7.0 TB", "512 MiB", "3.1 GB/s", "5 MB/s", "8.0 t/s"],
    "ru": ["4.20 ГБ", "120 ГБ", "7.0 ТБ", "512 МиБ", "3.1 ГБ/с", "5 МБ/с", "8.0 ток/с"],
    "de": ["4.20 GB", "120 GB", "7.0 TB", "512 MiB", "3.1 GB/s", "5 MB/s", "8.0 Tok/s"],
    "es": ["4.20 GB", "120 GB", "7.0 TB", "512 MiB", "3.1 GB/s", "5 MB/s", "8.0 tok/s"],
    "zh": ["4.20 GB", "120 GB", "7.0 TB", "512 MiB", "3.1 GB/s", "5 MB/s", "8.0 token/秒"],
    "ar": ["4.20 غ.ب", "120 غ.ب", "7.0 ت.ب", "512 MiB", "3.1 غ.ب/ث", "5 م.ب/ث", "8.0 رمز/ث"],
}
#: How long a machine has been up: 45 seconds, 12 minutes, 3 hours and 5 minutes.
TIMES = {"en": ["45s", "12m", "3h 5m"], "ru": ["45 с", "12 мин", "3 ч 5 мин"]}

PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const from = (name) => import(pathToFileURL(`${process.env.JS_ROOT}/${name}.js`).href);
const [language, utils, { Pace }, { CellSpeed }, { HostWords }] = await Promise.all(["i18n", "utils", "pace", "cell-speed", "host-words"].map(from));
const intl = (code, unit, n) => new Intl.NumberFormat(code, { style: "unit", unit, unitDisplay: "narrow", numberingSystem: "latn" }).format(n);
const out = {};
for (const code of ["ru", "de", "es", "zh", "ar", "en"]) {
  await language.setLang(code);
  out[code] = {
    sizes: [utils.fmtGb(4.2 * 2 ** 30), utils.fmtGb(120 * 2 ** 30), utils.fmtSpace(7 * 2 ** 40), utils.formatMemoryMiB(512), Pace.speed(3.1 * 2 ** 30),
      Pace.speed(5 * 2 ** 20), new CellSpeed({ genTps: 8, requestsProcessing: 1 }, true).words((n) => n.toFixed(1))],
    times: [45, 12 * 60, 3 * 3600 + 5 * 60].map((seconds) => HostWords.formatUptime(seconds)),
    intl: [intl(code, "second", 45), intl(code, "minute", 12), `${intl(code, "hour", 3)} ${intl(code, "minute", 5)}`],
  };
}
process.stdout.write(JSON.stringify(out) + "\n");
"""


def main() -> int:
    node = find_node()
    if not node:
        print("FAILED: node не найден. Искали: " + ", ".join(node_search_paths()))
        return 1
    path = ROOT / "scripts" / ".probe_js_units.tmp.mjs"
    path.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout, run.stderr, f"js units FAILED: node вышел с кодом {run.returncode}", sep="\n")
        return 1
    said = json.loads(run.stdout.strip().splitlines()[-1])
    failed = []
    for code, sizes in SIZES.items():
        got = said[code]
        times = TIMES.get(code, [words.replace("\u00a0", " ") for words in got["intl"]])
        for want, have in zip(sizes + times, got["sizes"] + got["times"], strict=True):
            if have.replace("\u00a0", " ") != want:
                failed.append(f"{code}: ждали «{want}», страница говорит «{have}»")
            elif " " in have.replace(" ", "", 1 if want == times[2] else 0):
                failed.append(f"{code}: «{have}» — между числом и единицей обычный пробел, строка их разорвёт")
        print(f"  {code}: {' · '.join(got['sizes'] + got['times'])}")
    if failed:
        print(f"js units FAILED ({len(failed)}):")
        print("\n".join(f"  - {why}" for why in failed))
        return 1
    print(f"js units OK: {len(SIZES)} языков, по {len(SIZES['en']) + 3} величин, каждая с единицей языка страницы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
