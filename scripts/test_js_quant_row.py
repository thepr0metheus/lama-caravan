#!/usr/bin/env python3
"""The whole row of a model's quants on the machine page, by value (issue #263, the owner: «все кванты в ряд от худшего к лучшему»;
issue #268 drew that row as a carousel).

quant-row.js owns the reading of the model's Hugging Face repositories (through the controller's existing /api/hf/files) and the merge of
the files that are here with the quants the machine lacks; the merge is pure and static, checked here apart from any page. The launch's
«Квант» step draws this row as a carousel (quant-carousel.js, pinned in test_js_quant_carousel.py); fetching a missing quant is /hf's own —
the step's «download» opens /hf with the files ticked, no download is made here (issue #268). Pinned here, each claim with its negative:
  * the merge: the library's files that are here and the hub's quants the machine lacks, one row, worst first by the one table of bits; a quant
    the library holds is never also drawn as missing (the match is the uppercased name, so the hub's «q4_k_m» is the library's «Q4_K_M»); a
    quant two repositories offer is one greyed card, the first repository's files and weight, not two copies summed; a name the table does not
    weigh stands among its own by nominal bits (issue #268: UD-Q2_0 among the 2-bit quants, not after the reference), still shown with a «?»;
    a name with neither average nor bits goes last; only the hub's model files carry a quant;
  * the weight: bytes to gigabytes by the library's own rule (bytes / 2^30, two places), the same measure a here card's weight is read by;
  * the reading: a repository asked once (being read, read, or failed — never asked again), the state across the model's repositories (none /
    asking / failed / read), a failed read said and not hammered; the files of the repositories that answered, an unanswered one contributing nothing.

The module is loaded FOR REAL; i18n (the English words) is a stand-in; the controller (ask) is injected, so the reading is checked without a network.

Run: python3 scripts/test_js_quant_row.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

from _node import find_node, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])) };
const { QuantRow, PAIR } = await import("../static/js/quant-row.js");
const pause = (await import("node:timers/promises")).setTimeout;
const flush = () => pause(0);
const out = {};

// ── the merge: here and absent, worst first, one place per quant ──
{
  const cards = [{ name: "Q8_0", key: "k8", ok: true }, { name: "Q4_K_M", key: "k4", ok: true }];
  const hf = { "acme/model": [
    { kind: "model", quant: "IQ2_XS", path: "IQ2_XS/a.gguf", name: "a.gguf", size: 1073741824 },
    { kind: "model", quant: "Q6_K", path: "Q6_K/b.gguf", name: "b.gguf", size: 2147483648 },
    { kind: "model", quant: "q4_k_m", path: "Q4_K_M/c.gguf", name: "c.gguf", size: 5 },
    { kind: "companion", quant: "Q8_0", path: "x", name: "x", size: 9 },
    { kind: "model", quant: "", path: "y", name: "y", size: 9 },
    { kind: "engram", quant: "IQ4_NL", path: "IQ4_NL/e.gguf", name: "DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf", size: 9 },
  ] };
  out.merge = QuantRow.merge(cards, hf).map((e) => [e.name, e.here, e.avg]);
  // Issue #272: the n-gram table a set reads beside its parts is no quant of the row, even with a quant in its name — the carousel offered
  // IQ4_NL for download while the Engram lay on the disk, because the hub's rule called it a model.
  out.engram = QuantRow.merge([], { "acme/model": [{ kind: "engram", quant: "IQ4_NL", path: "e", name: "e", size: 9 }] });
  // A quant two repositories offer: one card, the first repository's weight, not the sum of two copies.
  const two = QuantRow.merge([], { "acme/model": [{ kind: "model", quant: "Q6_K", path: "b.gguf", name: "b.gguf", size: 100 }],
                                   "other/model": [{ kind: "model", quant: "Q6_K", path: "b.gguf", name: "b.gguf", size: 200 },
                                                   { kind: "model", quant: "IQ2_XS", path: "a.gguf", name: "a.gguf", size: 50 }] });
  out.twoRepos = two.map((e) => [e.name, e.repo, e.sizeGb, e.files.length]);
  // A name with neither average nor bits goes last, still shown; equals keep the order they were given in (stable).
  const unknown = QuantRow.merge([{ name: "Q8_0", key: "k8" }, { name: "WEIRD", key: "kw" }],
                                 { "acme/model": [{ kind: "model", quant: "ZZZ", path: "z", name: "z", size: 1 },
                                                  { kind: "model", quant: "Q4_K_M", path: "q", name: "q", size: 1 }] });
  out.unknownLast = unknown.map((e) => [e.name, e.here, e.avg]);
  // A name the table does not weigh but whose nominal bits are known stands among its own by those bits (issue #268): UD-Q2_0 (2 bits,
  // unweighed) between IQ2_XS (1.2) and Q4_K_M (4.5), not after the reference. Its average is null, its bits are 2.
  const among = QuantRow.merge([{ name: "Q4_K_M", key: "k4" }],
                               { "acme/model": [{ kind: "model", quant: "IQ2_XS", path: "a", name: "a", size: 1 },
                                                { kind: "model", quant: "UD-Q2_0", path: "b", name: "b", size: 1 }] });
  out.unweighedAmong = among.map((e) => [e.name, e.avg, e.bits]);
  // Shards of one quant in one repository: one card, their weight summed.
  const shards = QuantRow.merge([], { "acme/model": [{ kind: "model", quant: "Q6_K", path: "b-1.gguf", name: "b-1.gguf", size: 1073741824 },
                                                     { kind: "model", quant: "Q6_K", path: "b-2.gguf", name: "b-2.gguf", size: 1073741824 }] });
  out.shards = shards.map((e) => [e.name, e.sizeGb, e.files.length]);
  out.empty = QuantRow.merge([], {});
  out.pair = PAIR;
}

// ── the weight: the library's own rule ──
out.gb = [QuantRow.gb(1073741824), QuantRow.gb(1610612736), QuantRow.gb(0), QuantRow.gb(null), QuantRow.gb(536870912)];

// ── the reading: asked once, the state across repositories, a failed read said ──
{
  const answers = { "/api/hf/files?repo=acme%2Fmodel": { ok: true, files: [{ kind: "model", quant: "Q6_K", path: "b.gguf", name: "b.gguf", size: 10 }] } };
  const asked = [];
  let redraws = 0;
  const row = new QuantRow({ ask: async (p) => { asked.push(p); if (p in answers) return answers[p]; throw new Error("no hub"); },
                             redraw: () => { redraws += 1; } });
  out.stateNone = row.stateOf([]);
  row.ensure(["acme/model"]);
  out.stateAsking = row.stateOf(["acme/model"]);
  await flush();
  out.stateRead = row.stateOf(["acme/model"]);
  out.readFiles = row.readFiles(["acme/model"]);
  row.ensure(["acme/model"]);
  await flush();
  out.askedOnce = asked.filter((p) => p.includes("acme")).length;
  // A repository that did not answer: failed, contributes nothing, not asked again.
  row.ensure(["bad/repo"]);
  await flush();
  out.stateFailed = row.stateOf(["acme/model", "bad/repo"]);
  out.failedFiles = row.readFiles(["bad/repo"]);
  row.ensure(["bad/repo"]);
  await flush();
  out.badAskedOnce = asked.filter((p) => p.includes("bad")).length;
  out.redraws = redraws;
  // A model that names no repository: no hub to ask, the row is its downloaded files.
  out.noneFiles = row.readFiles([]);
  // No download machinery remains: the step's «download» opens /hf, it does not POST here (issue #268).
  out.noFetch = [typeof row.download, typeof row.poll, typeof QuantRow.absentHtml, typeof QuantRow.downloadWords, row.jobs === undefined];
}
''' + emit("out")


def section_merge(got):
    print("слияние ряда (issue #263, #268):")
    check(got["merge"] == [["IQ2_XS", False, 1.2], ["Q4_K_M", True, 4.5], ["Q6_K", False, 6], ["Q8_0", True, 8]],
          f"ряд — от худшего к лучшему по одной таблице бит: скачанные и отсутствующие вперемешку, худший первый; negative: квант, который "
          f"библиотека держит (Q4_K_M), не рисуют ещё и отсутствующим, хотя хаб его предлагает («q4_k_m» — тот же квант), а файл-компаньон, "
          f"файл без кванта и Engram — не кванты ряда (получено {got['merge']})")
    check(got["engram"] == [],
          f"negative (#272): Engram — таблица n-грамм рядом с набором, не квант ряда: и с квантом в имени (IQ4_NL) он не становится серой "
          f"карточкой «скачать» (получено {got['engram']})")
    check(got["twoRepos"] == [["IQ2_XS", "other/model", 0.0, 1], ["Q6_K", "acme/model", 0.0, 1]],
          f"квант, который предлагают два репозитория, — одна серая карточка первого репозитория, его вес, а не сумма двух копий (получено {got['twoRepos']})")
    check(got["unknownLast"] == [["Q4_K_M", False, 4.5], ["Q8_0", True, 8], ["WEIRD", True, None], ["ZZZ", False, None]],
          f"имя без среднего и без битов без ранга и стоит последним, но показано — отсутствие ранга, не выброшенный файл; равные по "
          f"глубине держат порядок, в котором даны (получено {got['unknownLast']})")
    check(got["unweighedAmong"] == [["IQ2_XS", 1.2, 2], ["UD-Q2_0", None, 2], ["Q4_K_M", 4.5, 4]],
          f"невзвешенный квант с известными номинальными битами стоит среди своих по битам (issue #268): UD-Q2_0 (2 бита, без оценки) между "
          f"IQ2_XS (1.2) и Q4_K_M (4.5), а не после эталона; negative: его среднее — null, не догадка (получено {got['unweighedAmong']})")
    check(got["shards"] == [["Q6_K", 2.0, 2]],
          f"части одного кванта в одном репозитории — одна карточка, их вес сложен (получено {got['shards']})")
    check(got["empty"] == [], "negative: ни файлов, ни хаба — пустой ряд, а не ряд с пустыми карточками")
    check(got["pair"] == "|", f"пара репозиторий|квант разделена меткой, которую ни один не несёт (получено {got['pair']})")


def section_gb(got):
    print("вес серой карточки:")
    check(got["gb"] == [1, 1.5, 0, 0, 0.5],
          f"байты в гигабайты по правилу библиотеки (bytes / 2^30, два знака) — той же мерой, что вес скачанной карточки; negative: ноль и "
          f"неизвестный вес — ноль, не догадка (получено {got['gb']})")


def section_reading(got):
    print("чтение репозиториев модели:")
    check(got["stateNone"] == "none" and got["stateAsking"] == "asking" and got["stateRead"] == "read",
          f"состояние чтения: нет репозитория — none, ответ в пути — asking, ответил — read (получено {got['stateNone']}, {got['stateAsking']}, {got['stateRead']})")
    check(got["readFiles"] == {"acme/model": [{"kind": "model", "quant": "Q6_K", "path": "b.gguf", "name": "b.gguf", "size": 10}]},
          f"файлы ответившего репозитория (получено {got['readFiles']})")
    check(got["askedOnce"] == 1 and got["badAskedOnce"] == 1,
          f"репозиторий спрошен один раз — читаемый, прочитанный и сорвавшийся больше не спрашивают; negative: сорвавшийся не долбят (получено "
          f"acme {got['askedOnce']}, bad {got['badAskedOnce']})")
    check(got["stateFailed"] == "failed" and got["failedFiles"] == {} and got["noneFiles"] == {},
          f"сорвавшийся репозиторий — failed, файлов не даёт; модель без репозитория — ряд из скачанных файлов, пустой список хаба (получено "
          f"{got['stateFailed']}, {got['failedFiles']}, {got['noneFiles']})")
    check(got["redraws"] >= 2, f"каждый ответ перерисовывает страницу (получено {got['redraws']})")
    check(got["noFetch"] == ["undefined", "undefined", "undefined", "undefined", True],
          f"negative: автоскачки здесь больше нет — ни download, ни poll, ни серой карточки с кнопкой POST; «скачать» шага ведёт на /hf "
          f"(issue #268), качает кнопка самого /hf (получено {got['noFetch']})")


def main():
    node = find_node()
    if node is None:
        print("js quant-row: SKIPPED — node не найден")
        return 0
    probe = ROOT / "scripts" / ".probe_quant_row.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js quant-row: FAILED — харнесс не отработал")
        print(proc.stdout[-2000:])
        print(proc.stderr[-2000:])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    section_merge(got)
    section_gb(got)
    section_reading(got)
    if _fail:
        print(f"\njs quant-row FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js quant-row OK: ряд от худшего к лучшему, скачанные и серые отсутствующие, одна карточка на квант, невзвешенный среди своих, "
          "вес по правилу библиотеки, чтение репозиториев — значениями; автоскачки нет")
    return 0


if __name__ == "__main__":
    sys.exit(main())
