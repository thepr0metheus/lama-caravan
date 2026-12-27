#!/usr/bin/env python3
"""Value snapshot: the machine page's disk shelves and an assembly's parts (issue #504, epic #500, pts. 1–2), on the real modules.

Pinned, each claim with its negative:
  * the rack lays the scout's shelves after the RAM — the model cache and the SSD cache, each a lane of the same Lane — and the cards keep
    their own index and the RAM stays the RAM: until #504 the RAM was «the last lane» and a card's index was its position (machine-head.js
    `laid`), so a shelf after the RAM would have been taken for the RAM. The cards here are GPU 2 and GPU 5: an index read off a position
    would say 0 and 1;
  * a shelf holds no cell: no notes, no lines, no handles, no drop mark, so the list beside the rack is the same with shelves or without;
  * a shelf is named as a shelf, not a disk; its blocks are its copies (the cache's as their sum, the SSD cache's by name), what the cells made,
    the foreign files, and the rest of the disk hatched; a shelf whose disk was not measured draws no bar and says so; a cache that is off and
    a scout that keeps no cache draw no lane;
  * the parts of an assembly (assembly-parts.js): the files of the fields its engine reads (the runner row's `modelFiles`), a split GGUF as its
    parts with each part's own size, a pack as its sections; a Basalt cell's leftover MMPROJ_FILE is no part; a part the library lacks has no
    size and the sum is not known; where a file lies: the shelves that hold a copy, the library alone only when every list was whole, else
    not known; an engine whose row names no files, or a library not read yet — no parts, not an empty list;
  * the Place node draws them: a row a part, the unknown said in words, the memory's place said once as not known.

Run: python3 scripts/test_js_machine_shelf.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

PROBE = r'''
import "./_js_globals.mjs";
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])) };
const M = await import("../static/js/machine-head.js");
const { AssemblyParts } = await import("../static/js/assembly-parts.js");
const { ModelCacheLine } = await import("../static/js/model-cache.js");
const { CellStage } = await import("../static/js/launch-cell-stage.js");
const { Lane } = await import("../static/js/ui-parts.js");
const STATE = await import("../static/js/state.js");
STATE.setState({ models: [] });
const GIB = 2 ** 30;
const out = {};

const GPUS = [{ index: 2, name: "NVIDIA GeForce RTX 3090", memoryTotalMiB: 24576, memoryUsedMiB: 0 },
              { index: 5, name: "NVIDIA GeForce RTX 5090", memoryTotalMiB: 32607, memoryUsedMiB: 0 }];
const CACHE = {
  keep: 1, managedBytes: 85 * GIB, dir: "/mnt/nvme/llama-model-cache", disk: { totalBytes: 916 * GIB, freeBytes: 205 * GIB },
  foreign: { files: 2, bytes: 3 * GIB }, off: false,
  copies: { files: ["org/qwen4-GGUF/UD-IQ4_XS"] },
  work: { dir: "/mnt/nvme/strata", chosen: true, bytes: 400 * GIB, modelsBytes: 227 * GIB, madeBytes: 173 * GIB, rotational: false,
          disk: { totalBytes: 916 * GIB, freeBytes: 205 * GIB },
          inventory: [{ name: "org/qwen38/IQ3_XXS", bytes: 113 * GIB, files: ["org/qwen38/IQ3_XXS/model.basalt"], complete: true, inUse: true },
                      { name: "org/ds41/IQ4_NL", bytes: 114 * GIB, files: ["org/ds41/IQ4_NL/engram.gguf"], complete: true, inUse: false }] },
};
const node = (more = {}) => ({ id: "sierra", name: "sierra", online: true, gpus: GPUS, cpu: { ram: { totalGb: 125.5, usedGb: 40 } }, ...more });
const view = (n) => {
  const lanes = new M.MachineMap(n).lanes();
  return lanes.map((l) => ({ label: l.label, device: l.device, ram: l.ram, shelf: l.shelf, cardIndex: l.cardIndex, attrs: l.attrs, total: l.total,
                             notes: l.notes.length, links: l.links.length, grips: l.grips.length, bar: l.rack.bar, free: l.free, side: l.side, foot: l.foot,
                             blocks: l.blocks.map((b) => [b.kind || "", b.name, Math.round(b.value * 100) / 100]) }));
};
out.withShelves = view(node({ modelCache: CACHE }));
out.withoutShelves = view(node());
out.oldScout = view(node({ modelCache: { foreign: null } }));
out.cacheOff = view(node({ modelCache: { ...CACHE, off: true } })).map((l) => l.label);
out.unmeasured = view(node({ modelCache: { ...CACHE, disk: null, work: { ...CACHE.work, disk: null } } })).filter((l) => l.shelf);
// #787. What each shelf says is free on its disk, and its warning.
const said = (first, second = first) => { const m = new M.MachineMap(node({ modelCache: { ...CACHE, disk: first, work: { ...CACHE.work, disk: second && { ...second, device: "sda" } } } }));
  return m.rackLanesHtml(m.lanes()).split('data-t="machine-map-shelf"').slice(1).map((lane) => [/rack-disk-key"><b>([^<]*)/.exec(lane)?.[1] ?? null, /rack-warning"[^>]*>([^<]*)/.exec(lane)[1]]); };
out.free = { none: said(null), second: said(CACHE.disk, null), full: said({ ...CACHE.disk, freeBytes: 0 }),
             broken: [{ totalBytes: CACHE.disk.totalBytes }, { ...CACHE.disk, freeBytes: null }, { ...CACHE.disk, freeBytes: 917 * GIB }].map((disk) => said(disk)) };
const map = new M.MachineMap(node({ modelCache: CACHE }));
const html = map.rackLanesHtml(map.lanes());
out.htmlCounts = { lanes: (html.match(/data-t="machine-map-lane"/g) || []).length, shelves: (html.match(/data-t="machine-map-shelf"/g) || []).length,
                   pictures: [...html.matchAll(/data-machine-lane-pic="(\w+)"/g)].map((m) => m[1]) };
out.legendSame = JSON.stringify(map.rack.legend(map.lanes())) === JSON.stringify(new M.MachineMap(node()).rack.legend(new M.MachineMap(node()).lanes()));
out.shape = M.MachineHeadLive.lanesOf(map.lanes()).map((lane) => lane[0] && lane[0][0]);

// --- the parts of an assembly.
const LLAMA = { id: "llama-server", modelField: "MODEL_FILE", modelFiles: ["MODEL_FILE", "MMPROJ_FILE", "SPEC_DRAFT_MODEL_FILE"] };
const BASALT = { id: "basalt", modelField: "MODEL_FILE", modelFiles: ["MODEL_FILE"] };
const STRATA_DS = { id: "strata-ds", modelField: "MODEL_FILE", modelFiles: ["MODEL_FILE", "STRATA_ENGRAM_FILE", "STRATA_META_FILE", "SPEC_DRAFT_MODEL_FILE", "MMPROJ_FILE"] };
const P1 = "org/qwen4-GGUF/UD-IQ4_XS/qwen4-UD-IQ4_XS-00001-of-00002.gguf";
const P2 = "org/qwen4-GGUF/UD-IQ4_XS/qwen4-UD-IQ4_XS-00002-of-00002.gguf";
const MMPROJ = "org/qwen4-GGUF/mmproj-F16.gguf";
const PACK = "org/qwen38/IQ3_XXS/model.basalt";
// The first part's row as the library says it (models/listing.rs): its `size` is the whole set's, and each file's own size is in `splitParts`.
const SPLIT = [{ index: 1, bytes: 22033000000, partSizes: {"expert-layers-in-ram": 15900000000, "lazy-mode": 0} }, { index: 2, bytes: 12369000000, partSizes: {"expert-layers-in-ram": 0, "lazy-mode": 11500000000} }];
const ROWS = [{ path: P1, size: 22033000000 + 12369000000, parts: 2, partsFound: 2, splitParts: SPLIT }, { path: P2, size: 12369000000 }, { path: MMPROJ, size: 900000000 },
              { path: PACK, size: 113 * GIB, sections: { gguf: 58924268544, experts: 50292326400, dense: 1485688320 } },
              { path: "org/ds41/IQ4_NL/engram.gguf", size: 111 * GIB }];
const cache = ModelCacheLine.of({ id: "sierra", modelCache: CACHE });
const parts = (config, runner, rows = ROWS, c = cache) => AssemblyParts.of({ config, runner, rows, artifacts: [], cache: c }).list();
const brief = (list) => list && list.map((p) => [p.key, p.kind, p.bytes, p.where.state, ...(p.where.shelves || [])]);
out.llama = brief(parts({ MODEL_FILE: P1, MMPROJ_FILE: MMPROJ, SPEC_DRAFT_MODEL_FILE: "" }, LLAMA));
out.basalt = brief(parts({ RUNNER: "basalt", MODEL_FILE: PACK, MMPROJ_FILE: MMPROJ }, BASALT));
out.strataDs = brief(parts({ MODEL_FILE: P1, STRATA_ENGRAM_FILE: "org/ds41/IQ4_NL/engram.gguf", STRATA_META_FILE: "/srv/meta.gguf" }, STRATA_DS));
// A part the library lacks: no row of its own and no figure in the first part's row (the listing names the files it found).
const LACKING = ROWS.filter((r) => r.path !== P2).map((r) => (r.path === P1 ? { ...r, size: 22033000000, partsFound: 1, splitParts: SPLIT.slice(0, 1) } : r));
out.missingPart = brief(parts({ MODEL_FILE: P1 }, LLAMA, LACKING));
out.missingTotal = AssemblyParts.total(parts({ MODEL_FILE: P1 }, LLAMA, LACKING));
// A first part's row with no figures: its `size` is the set's, so the part has no size of its own rather than the set's.
out.noFigures = brief(parts({ MODEL_FILE: P1 }, LLAMA, ROWS.map((r) => (r.path === P1 ? { ...r, splitParts: undefined } : r))));
out.total = AssemblyParts.total(parts({ MODEL_FILE: P1 }, LLAMA));
out.cut = brief(parts({ MMPROJ_FILE: MMPROJ, MODEL_FILE: "x/y.gguf" }, LLAMA, ROWS,
                      ModelCacheLine.of({ modelCache: { ...CACHE, copies: { files: [], more: true } } })));
out.noScout = brief(parts({ MODEL_FILE: MMPROJ }, LLAMA, ROWS, ModelCacheLine.of({})));
out.noFiles = parts({ VLLM_MODEL: "/srv/m" }, { id: "vllm", modelField: "VLLM_MODEL" });
out.unread = AssemblyParts.of({ config: { MODEL_FILE: P1 }, runner: LLAMA, rows: null, cache }).list();
out.empty = parts({}, LLAMA);

// --- the Place node.
const placed = (list) => CellStage.placePartsHtml({ facts: { parts: list } });
const known = placed(parts({ MODEL_FILE: P1, MMPROJ_FILE: MMPROJ }, LLAMA, LACKING));
out.place = { rows: (known.match(/data-t="machine-build-place-part"/g) || []).length, state: /data-t-state="known"/.test(known),
              unknownSize: known.includes(`title="${en.partSizeUnknown}"`), totalUnknown: known.includes(en.partsTotalUnknown),
              memory: known.includes(en.partsMemoryUnknown), split: known.includes("part 2 of 2"), library: known.includes(en.partWhereLibrary),
              cache: known.includes(`>${en.machineShelfCache}<`) };
out.placeNone = /data-t-state="unknown"/.test(placed(null)) && placed(null).includes(en.partsNotKnown) && !placed(null).includes("<table");
'''+ emit("out")

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    node = find_node()
    if node is None:
        print("js machine-shelf: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_machine_shelf.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js machine-shelf: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:2000])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    gib = 2 ** 30

    print("стойка: карты, ОЗУ, полки:")
    w, wo = got["withShelves"], got["withoutShelves"]
    check([lane["label"] for lane in w] == ["GPU 2", "GPU 5", "RAM", "Cache", "SSD cache"],
          "полки скаута стоят после ОЗУ: кэш моделей, потом SSD-кэш движков")
    check([[lane["device"], lane["cardIndex"], lane["ram"]] for lane in w[:3]] == [["card", "2", False], ["card", "5", False], ["ram", "", True]],
          "карты не съехали: индекс карты — её собственный (2 и 5), не позиция (0 и 1); ОЗУ — та полоса, что сказала «ram», а не последняя")
    check([{k: v for k, v in lane.items()} for lane in w[:3]] == wo,
          "negative: без полок карты и ОЗУ те же самые, поле в поле — полоса диска ничего в них не сдвинула")
    check(all(lane["notes"] == 0 and lane["links"] == 0 and lane["grips"] == 0 and lane["bar"] == 100 and lane["shelf"] and not lane["ram"]
              and lane["cardIndex"] == "" for lane in w[3:]),
          "полка не держит ячеек: ни подписей в списке, ни линий, ни ручек; своя шкала во всю ширину; negative: полка не ОЗУ и не карта")
    check(got["legendSame"], "negative: список рядом со стойкой одинаков с полками и без них — блоки полок не попали в «Работают»")
    check(w[3]["attrs"] == 'data-t="machine-map-shelf" data-t-id="cache"' and w[4]["attrs"] == 'data-t="machine-map-shelf" data-t-id="work"',
          "у полки своя метка, не machine-map-lane: перетаскивание (MachineDrag.under) не примет её за карту")
    check(got["htmlCounts"] == {"lanes": 3, "shelves": 2, "pictures": ["card", "card", "ram", "disk", "disk"]},
          "в разметке три полосы памяти и две полосы полок, у полки — картинка диска")
    cache, work = w[3], w[4]
    check(cache["side"] == "916.0\u00a0GiB · /mnt/nvme/llama-model-cache" and cache["free"] == "205.0 free" and cache["total"] == 916,
          "полка названа полкой: папка и объём её диска, свободно — с диска; negative: не «SSD nvme0n1» — связи с диском нет (#502), "
          "и SSD/HDD у кэша не сказаны, раз скаут их не сказал")
    check(cache["blocks"] == [["copy", "model copies", 85], ["other", "foreign files", 3], ["other", "other on the disk", 623]],
          f"кэш: копии одной суммой (managedBytes), чужие файлы, остальное занятое — «другое на диске» (916 − 205 − 85 − 3 = 623); получено {cache['blocks']}")
    check(work["side"] == "SSD · 916.0\u00a0GiB · /mnt/nvme/strata · assemblies in use: 1"
          and work["blocks"] == [["copy", "org/qwen38/IQ3_XXS", 113], ["copy", "org/ds41/IQ4_NL", 114], ["other", "made by engines", 173],
                                 ["other", "other on the disk", 311]],
          f"SSD-кэш: каждая копия по имени, сделанное движками, остальное; SSD сказан, раз скаут сказал rotational=false; сборок в работе — 1; получено {work}")
    check(got["oldScout"] == wo, "negative: скаут без кэша — полок нет, стойка как была")
    check(got["cacheOff"] == ["GPU 2", "GPU 5", "RAM", "SSD cache"], "выключенный кэш моделей — без полосы; SSD-кэш остаётся")
    check([[lane["label"], lane["total"], lane["blocks"], lane["free"], lane["foot"]] for lane in got["unmeasured"]]
          == [["Cache", None, [], "", "The scout did not measure the disk of this shelf."], ["SSD cache", None, [], "", "The scout did not measure the disk of this shelf."]],
          "negative: диск полки не измерен — полосы нет и подпись говорит это; не пустой и не свободный диск")
    silent = [None, "The scout did not measure the disk of this shelf."]
    check(got["free"]["none"] == [silent, silent] and got["free"]["second"] == [["Free · 205.0\u00a0GiB", ""], silent],
          f"#787: полка, чей диск не измерен, говорит об этом одними словами предупреждения: «Свободно · —» поверх него нет; у измеренной рядом — своё число; получено {got['free']}")
    check(got["free"]["full"] == [["Free · 0.0\u00a0GiB", ""]] * 2 and got["free"]["broken"] == [[silent, silent]] * 3,
          f"negative: полный диск измерен — «0.0», а не молчание; измерение без свободного места или больше самого диска — не измерение; получено {got['free']}")
    check(got["shape"][3:] == [["other"] * 4, ["other"] * 4],
          "живая правка читает блок полки как «other», как его читает страница (shapeOf): полосы не переписываются целиком каждый такт")

    print("части сборки:")
    p1, p2 = "llama-server:1", None
    check(got["llama"] == [["MODEL_FILE:1", "split", 22033000000, "shelves", "cache"], ["MODEL_FILE:2", "split", 12369000000, "shelves", "cache"],
                           ["MMPROJ_FILE", "file", 900000000, "library"]],
          f"llama.cpp: разбитый GGUF — две части, у каждой свой размер из своей строки библиотеки; проектор — своя часть; копии частей — в кэше "
          f"(кэш держит папку сборки), проектора там нет и список полный — «только в библиотеке»; negative: пустое поле черновика — не часть; получено {got['llama']}")
    check(got["basalt"] == [["MODEL_FILE:gguf", "section", 58924268544, "shelves", "work"], ["MODEL_FILE:experts", "section", 50292326400, "shelves", "work"],
                            ["MODEL_FILE:dense", "section", 1485688320, "shelves", "work"]],
          f"Basalt: пак — его разделы с байтами из его таблицы, файл лежит на SSD-кэше; negative: MMPROJ_FILE в конфиге basalt — не часть, "
          f"движок его не читает (modelFiles basalt = MODEL_FILE); получено {got['basalt']}")
    check(got["strataDs"] == [["MODEL_FILE:1", "split", 22033000000, "shelves", "cache"], ["MODEL_FILE:2", "split", 12369000000, "shelves", "cache"],
                              ["STRATA_ENGRAM_FILE", "file", 111 * gib, "shelves", "work"], ["STRATA_META_FILE", "file", None, "outside"]],
          f"Strata · DeepSeek: Engram и мета-файл — свои части; путь вне библиотеки — «вне библиотеки» без размера; получено {got['strataDs']}")
    check(got["missingPart"][1] == ["MODEL_FILE:2", "split", None, "shelves", "cache"] and got["missingTotal"] is None and got["total"] == 22033000000 + 12369000000,
          "части, которой нет в библиотеке, размер не известен — и сумма не известна; negative: сумма известна, только когда известны все")
    check(got["noFigures"][0] == ["MODEL_FILE:1", "split", None, "shelves", "cache"] and got["noFigures"][1][2] == 12369000000,
          f"у первой части без splitParts своего размера нет: размер её строки — весь набор (22.0 + 12.4 ГБ), и сумма посчитала бы вторую часть дважды; "
          f"negative: вторая часть берёт размер своей строки; получено {got['noFigures']}")
    check(got["cut"] == [["MODEL_FILE", "file", None, "unknown"], ["MMPROJ_FILE", "file", 900000000, "unknown"]],
          "список копий обрезан (more) и не называет файл — «не известно», не «только в библиотеке»; порядок частей — порядок полей движка")
    check(got["noScout"] == [["MODEL_FILE", "file", 900000000, "unknown"]], "negative: скаут не сказал о кэше — место файла не известно")
    check(got["noFiles"] is None and got["unread"] is None and got["empty"] == [],
          "движок без modelFiles (vLLM) и непрочитанная библиотека — частей не знаем (null), а не пустой список; конфиг без файлов — пустой список")

    print("узел «Место»:")
    check(got["place"] == {"rows": 3, "state": True, "unknownSize": True, "totalUnknown": True, "memory": True, "split": True, "library": True, "cache": True},
          f"таблица: строка на часть, неизвестный размер — «?» с подсказкой, сумма — «не известна», место в памяти — один раз словами; получено {got['place']}")
    check(got["placeNone"], "negative: части не известны — слова, а не пустая таблица")

    if _fail:
        print(f"\njs machine-shelf: FAILED — {len(_fail)} проверок не прошли")
        return 1
    print("\njs machine-shelf: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
