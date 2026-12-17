#!/usr/bin/env python3
"""Snapshot of static/js/model-meta.js — the frontend's first snapshot.

Phase 7 starts here because `parseModelName` is what assembles a model's
chips on the board, and this exact family produced "absence drawn as
normal": an NLLB cell that looked like a gemma. VALUES are pinned against
REAL fleet filenames, not made-up ones.

The module is loaded into node FOR REAL (scripts/_js_harness.mjs): the four
neighbors that pull in the DOM and the whole app are replaced with stubs
carrying the same export names.

Run: python3 scripts/test_js_model_meta.py
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const m = await import(pathToFileURL(process.env.JS_ROOT + "/model-meta.js").href);
const tx = (k) => "<" + k + ">";
const out = {
  parse: Object.fromEntries(JSON.parse(process.env.NAMES).map((n) => [n, m.parseModelName(n)])),
  repo: Object.fromEntries(JSON.parse(process.env.REPOS).map((n) => [n, m.repoOnlyWords(n)])),
  repoOdd: [m.repoOnlyWords(""), m.repoOnlyWords(null), m.repoOnlyWords(undefined), m.repoOnlyWords("Coder-Q4.gguf"), m.repoOnlyWords(42)],
  parseEmpty: m.parseModelName(""),
  parseNull: m.parseModelName(null),
  price: Object.fromEntries([0, 0.4567, 0.05, 1.5, 2.10, 12.34, 150, 99.999].map((v) => [String(v), m.formatPricePer1M(v)])),
  priceNull: m.formatPricePer1M(null), priceUndef: m.formatPricePer1M(undefined), priceNaN: m.formatPricePer1M(NaN),
  mods: {
    va: m.modalitiesText({ modalities: { vision: true, audio: true } }),
    none: m.modalitiesText({ modalities: {} }),
    noneTx: m.modalitiesText({ modalities: {} }, tx),
    mmproj: m.modalitiesText({ mmproj: "x.gguf" }),
    bare: m.modalitiesText({}),
    bareTx: m.modalitiesText({}, tx),
    nullish: m.modalitiesText(null),
  },
  // The controller's own server's context window (read from its monitor) went
  // with its cells in step 6.9, together with the detail modal that showed it.
  ctxGone: "topologyCtxInfo" in m,
};

// The benchmark scores asked in batches (issue #94): a fake controller and a `later` in the test's hand.
// Microtasks only: the harness's timers do not keep node alive (_js_globals.mjs), and every step here is a promise.
const tick = async () => { for (let i = 0; i < 50; i += 1) await null; };
function bench(answer) {
  const asked = [];
  const runs = [];
  const search = new m.BenchSearch({ ask: async (names) => { asked.push(names); return answer(names); }, later: (run) => runs.push(run) });
  return { search, asked, runs, go: async () => { for (const run of runs.splice(0)) await run(); await tick(); } };
}
const scored = (n) => ({ ok: true, repo: `acme/${n}`, scores: { aa_intelligence: n.length } });
const batch = {};
{
  // 45 names and a repeat in one task: one flush, two requests of 40 and 5, each name once, in the order asked.
  const b = bench((names) => ({ ok: true, found: Object.fromEntries(names.map((n) => [n, null])) }));
  const names = Array.from({ length: 45 }, (_, i) => `model-${String(i).padStart(2, "0")}`);
  batch.wantNew = names.map((n) => b.search.want(n));
  batch.wantRepeat = b.search.want("model-00");
  batch.wantEmpty = [b.search.want(""), b.search.want(null), b.search.want(undefined)];
  batch.flushesPlanned = b.runs.length;
  batch.beforeFlush = b.asked.length;
  await b.go();
  batch.requests = b.asked.map((group) => group.length);
  batch.firstNames = b.asked[0].slice(0, 3);
  batch.lastNames = b.asked[1];
  batch.allNull = names.every((n) => b.search.cache.has(n) && b.search.cache.get(n) === null);
  batch.pendingAfter = b.search.pending.size;
  batch.wantCached = b.search.want("model-07");
  batch.flushesAfterCached = b.runs.length;
}
{
  // What one answer says of each name, and the drawings it asks for: once a drawing, whatever the number of names that brought scores.
  const b = bench(() => ({ ok: true, found: { qwen3: scored("qwen3"), gemma: scored("gemma"), llama: null } }));
  let board = 0, picker = 0, nothing = 0;
  const draw = () => { board += 1; };
  b.search.want("qwen3", draw);
  b.search.want("gemma", draw);
  b.search.want("llama", () => { nothing += 1; });
  b.search.want("left-out", draw);
  b.search.want("gemma", () => { picker += 1; }, "picker:");
  b.search.want("qwen3", () => { picker += 1; }, "picker:");
  batch.whilePending = b.search.want("qwen3", draw);
  await b.go();
  batch.oneRequest = b.asked;
  batch.cacheQwen = b.search.cache.get("qwen3");
  batch.cacheLlama = b.search.cache.has("llama") ? b.search.cache.get("llama") : "absent";
  batch.leftOutKept = b.search.cache.has("left-out");
  batch.leftOutPending = b.search.pending.has("left-out");
  batch.draws = { board, picker, nothing };
  batch.leftOutAgain = b.search.want("left-out", draw);
  batch.waitingAfter = b.search.waiting.size;
}
for (const [label, answer] of [["thrown", () => { throw new Error("down"); }], ["refused", () => ({ ok: false, error: "x" })],
                               ["shapeless", () => ({ ok: true })]]) {
  // A request that failed, was refused or said nothing readable: its names are none, as the single ask kept them, and nothing is drawn.
  const b = bench(answer);
  let draws = 0;
  b.search.want("qwen3", () => { draws += 1; });
  await b.go();
  batch[label] = { cached: b.search.cache.has("qwen3") ? b.search.cache.get("qwen3") : "absent", pending: b.search.pending.size, draws };
}
{
  // The request itself: every name a `q` of its own, written as an address writes it, to the many-names door.
  const seen = [];
  globalThis.fetch = async (url) => { seen.push(String(url)); return { json: async () => ({ ok: true, found: {} }) }; };
  await m.BenchSearch.request(["qwen3 8b", "a&b", "gemma/x"]);
  batch.url = seen[0];
  // The board's cards ask through the page's one BENCH_SEARCH: two cells of one model and a cell of another, in one drawing, are one request
  // to the many-names door with the two names, and none to the old door of one.
  seen.length = 0;
  m.fetchServerBenchIfNeeded("Qwen3-8B-GGUF/unsloth/Q4_K_M/Qwen3-8B-Q4_K_M.gguf");
  m.fetchServerBenchIfNeeded("Qwen3-8B-GGUF/unsloth/Q8_0/Qwen3-8B-Q8_0.gguf");
  m.fetchServerBenchIfNeeded("gemma-3-4b-it-Q4_K_M.gguf");
  m.fetchServerBenchIfNeeded("");
  batch.boardBeforeTask = seen.length;
  await tick();
  batch.boardUrls = seen.slice();
  batch.sharedCache = m.serverBenchCache === m.BENCH_SEARCH.cache && m._serverBenchPending === m.BENCH_SEARCH.pending;
  // The picker's rows, through the same: a short name goes too — the controller says it is too short, not a copy of its rule here.
  seen.length = 0;
  m.fetchPickerBenchBatch([{ value: "Llama-3.2-1B-Q4_K_M.gguf", kind: "model" }, { value: "ab-Q4_K_M.gguf", kind: "model" },
                           { value: "mmproj-x.gguf", kind: "mmproj" }, { value: "", kind: "model" }], "tr-");
  await tick();
  batch.pickerUrls = seen.slice();
}
out.batch = batch;
""" + emit("out")

# Real fleet filenames. The values are what the board MUST read from them.
NAMES = {
    "Ternary-Bonsai-2-27B-PQ2_0.gguf":
        {"file": "Ternary-Bonsai-2-27B-PQ2_0", "label": "Ternary-Bonsai-2-27B", "quant": "PQ2_0", "size": "27B", "variant": ""},
    "Bonsai-PTQ1_0.gguf":
        {"file": "Bonsai-PTQ1_0", "label": "Bonsai", "quant": "PTQ1_0", "size": "", "variant": ""},
    "/x/models/gemma-4-12B-it-Q8_0.gguf":
        {"file": "gemma-4-12B-it-Q8_0", "label": "gemma-4-12B-it", "quant": "Q8_0", "size": "12B", "variant": "it"},
    "gemma-4-31B-it-Q4_K_S.gguf":
        {"file": "gemma-4-31B-it-Q4_K_S", "label": "gemma-4-31B-it", "quant": "Q4_K_S", "size": "31B", "variant": "it"},
    "Qwen3-Embedding-0.6B-f16.gguf":
        {"file": "Qwen3-Embedding-0.6B-f16", "label": "Qwen3-Embedding-0.6B", "quant": "F16", "size": "0.6B", "variant": ""},
    "gigaam-v3-e2e-rnnt-Q8_0.gguf":
        {"file": "gigaam-v3-e2e-rnnt-Q8_0", "label": "gigaam-v3-e2e-rnnt", "quant": "Q8_0", "size": "", "variant": ""},
    # Two names from golden with a tricky shape: the MoE suffix A3B and a dot in the version.
    "Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf":
        {"file": "Qwen3-Coder-30B-A3B-Instruct-Q4_K_M", "label": "Qwen3-Coder-30B-A3B-Instruct", "quant": "Q4_K_M", "size": "30B", "variant": "instruct"},
    # issue #217: the quant is the dictionary's rule (HfQuant.fromName), uppercase as the rule answers; the UD- prefix is part of
    # the quant, not of the label — the chip says UD-Q5_K_XL, and the name is cut before it. This file kept a third pattern that
    # lost the prefix, as the server's did: two different quants stood as one label on the board.
    "Qwen3.6-35B-A3B-UD-Q5_K_XL.gguf":
        {"file": "Qwen3.6-35B-A3B-UD-Q5_K_XL", "label": "Qwen3.6-35B-A3B", "quant": "UD-Q5_K_XL", "size": "35B", "variant": ""},
    # issue #217, the folders measured on the library: the UD- variant and the plain scheme are two labels, the parts' tail is
    # no part of either; a form the dictionary does not know is an absence, not an invention.
    "Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf":
        {"file": "Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004", "label": "Qwen3.8-Flash-Next", "quant": "UD-Q4_K_XL", "size": "", "variant": ""},
    "Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf":
        {"file": "Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004", "label": "Qwen3.8-Flash-Next", "quant": "Q4_K_XL", "size": "", "variant": ""},
    "m-Q9_K_XL.gguf":
        {"file": "m-Q9_K_XL", "label": "m-Q9 K XL", "quant": "", "size": "", "variant": ""},
    # PINNED AS-IS: a trailing dot in the label — `-_ ` get trimmed, but not `.`.
    "Mixtral-8x7B-Instruct-v0.1.Q5_K_M.gguf":
        {"file": "Mixtral-8x7B-Instruct-v0.1.Q5_K_M", "label": "Mixtral-8x7B-Instruct-v0.1.", "quant": "Q5_K_M", "size": "8x7B", "variant": "instruct"},
}

# The library's real paths: <repo>/<author>/<quant>/<file>. Which word the repository's name has and the file's has not.
REPOS = {
    # ISTA-DASLab's Coder package is named after the base model: the word "Coder" is in the folder only (the owner, 2026-10-18).
    "Qwen3.8-Flash-Next-GSQ-RCO-Coder-GGUF/ISTA-DASLab/IQ1_M/Qwen3.8-Flash-Next-GSQ-RCO-IQ1_M-00001-of-00002.gguf": ["Coder"],
    # negative: the base model's packages, the Swift fine-tune's and Unsloth's say nothing the file does not say
    "Qwen3.8-Flash-Next-GSQ-RCO-GGUF/ISTA-DASLab/IQ2_XS/Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf": [],
    "Swift-1.5-Qwen3.8-Flash-Next-GSQ-RCO-GGUF/ukisai/IQ3_XXS/Swift-Qwen3.8-Flash-Next-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf": [],
    "Qwen3.8-Flash-Next-GGUF/unsloth/UD-IQ4_XS/Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf": [],
    # negative: the file says it too — no second chip for the same word
    "Qwen3-Coder-30B-A3B-Instruct-GGUF/unsloth/Q4_K_M/Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf": [],
    "Qwen3-Coder-Next-GGUF/unsloth/Q4_0/Qwen3-Coder-Next-Q4_0.gguf": [],
    "27B-TURBO-Fable-Cold-Fusion-735-882-Heretic-Uncensored-NEO-CODER-MAX-MTP-GGUF/DavidAU/Q5_K_S/Qwen3.8-27B-TurboFCFusion-735-882-Here-Uncen-NEO-CODER-MAX-Q5_K_S.gguf": [],
    # the word in lower case in the folder, and the file says "coding", which is not the word
    "gemma-4-12B-coder-fable5-composer2.5-v1-GGUF/yuxinlu1/Q8_0/gemma4-coding-Q8_0.gguf": ["Coder"],
    # a word counts whole: "Decoder" is not "Coder", and "Coderlike" is not either
    "Foo-Decoder-GGUF/a/Q4/foo-Q4.gguf": [],
    "Foo-Coderlike-GGUF/a/Q4/foo-Q4.gguf": [],
    "qwen-CODER-gguf/a/Q4/qwen-q4.gguf": ["Coder"],
}

node = find_node()
if node is None:
    print("js model-meta: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
    sys.exit(0)

probe = ROOT / "scripts" / ".probe_model_meta.tmp.mjs"
probe.write_text(PROBE, encoding="utf-8")
try:
    env = {"JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "form,cloud,topology-render,polling",
           "NAMES": json.dumps(list(NAMES)), "REPOS": json.dumps(list(REPOS)), "PATH": "/usr/bin:/bin"}
    proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, cwd=ROOT, env=env, timeout=60)
finally:
    probe.unlink(missing_ok=True)
if proc.returncode != 0:
    print("js model-meta: FAILED — харнесс не отработал"); print(proc.stderr.strip()[:800]); sys.exit(1)
got = json.loads(proc.stdout.strip().splitlines()[-1])

print("parseModelName на именах флота:")
for name, want in NAMES.items():
    have = got["parse"].get(name)
    check(have == want, f"{name.split('/')[-1]}: {json.dumps(have, ensure_ascii=False)}")
check(got["parseEmpty"] is None and got["parseNull"] is None, "пустой и null путь → null, не пустая карточка")

print("repoOnlyWords на путях библиотеки:")
for path, want in REPOS.items():
    have = got["repo"].get(path)
    check(have == want, f"{path.split('/')[0][:48]}…/{path.split('/')[-1][:44]}: {have}")
check(got["repoOdd"] == [[], [], [], [], []],
      f"negative: пустой путь, null, undefined, имя файла без папки («Coder-Q4.gguf» — слово в имени файла, а не репозитория) и число → слов нет, не исключение (получено {got['repoOdd']})")

print("formatPricePer1M:")
want_price = {"0": "$0", "0.4567": "$0.457", "0.05": "$0.05", "1.5": "$1.5", "2.1": "$2.1",
              "12.34": "$12.3", "150": "$150", "99.999": "$100"}
for k, v in want_price.items():
    check(got["price"].get(k) == v, f"{k} → {got['price'].get(k)!r} (ожидалось {v!r})")
check(got["priceNull"] == "" and got["priceUndef"] == "" and got["priceNaN"] == "",
      f"null/undefined/NaN → пустая строка, не «$NaN» (получено {got['priceNull']!r},{got['priceUndef']!r},{got['priceNaN']!r})")

print("modalitiesText:")
mods = got["mods"]
check(mods["va"] == "⟦vision⟧ vision · ⟦audio⟧ audio", f"vision+audio → {mods['va']!r}")
check(mods["none"] == "text only", f"пустой словарь → {mods['none']!r}")
check(mods["noneTx"] == "<topologyTextOnly>", f"…и через переводчик → {mods['noneTx']!r}")
check(mods["mmproj"] == "on", f"без словаря, но с mmproj → {mods['mmproj']!r} (эвристика)")
check(mods["bare"] == "off", f"без словаря и без mmproj → {mods['bare']!r}")
check(mods["bareTx"] == "<topologyOff>", f"…и через переводчик → {mods['bareTx']!r}")
check(mods["nullish"] == "off", f"null-ячейка → {mods['nullish']!r}, не исключение")

print("окно одиночного сервера контроллера:")
check(got["ctxGone"] is False, "negative: topologyCtxInfo больше нет — окно одиночного сервера контроллера ушло с его ячейками (шаг 6.9)")

print("оценки бенчмарков пачкой (issue #94: страница машины слала 29 запросов /api/hf/bench-search разом):")
b = got["batch"]
check(b["wantNew"] == [True] * 45 and b["wantRepeat"] is False, f"45 новых имён уходят в запрос, повтор того же имени — нет (повтор: {b['wantRepeat']})")
check(b["wantEmpty"] == [False, False, False], f"negative: пустое имя, null и undefined не спрашиваются (получено {b['wantEmpty']})")
check(b["flushesPlanned"] == 1 and b["beforeFlush"] == 0, f"одна отправка на задачу, и до её конца не ушло ни одного запроса (отправок {b['flushesPlanned']}, запросов {b['beforeFlush']})")
check(b["requests"] == [40, 5], f"45 имён — два запроса по 40 и 5, а не 45 (получено {b['requests']})")
check(b["firstNames"] == ["model-00", "model-01", "model-02"] and b["lastNames"] == [f"model-{n}" for n in range(40, 45)],
      f"имена в порядке просьб, каждое один раз (первые {b['firstNames']}, последний запрос {b['lastNames']})")
check(b["allNull"] is True and b["pendingAfter"] == 0, f"null в ответе — «оценок нет», и ни одно имя не остаётся «в пути» (в пути: {b['pendingAfter']})")
check(b["wantCached"] is False and b["flushesAfterCached"] == 0, "negative: имя с ответом не спрашивается снова")
check(b["oneRequest"] == [["qwen3", "gemma", "llama", "left-out"]], f"имя в пути не спрашивается второй раз: один запрос (получено {b['oneRequest']})")
check(b["whilePending"] is False, "negative: просьба об имени, которое уже в пути, нового запроса не делает")
check(b["cacheQwen"] == {"ok": True, "repo": "acme/qwen3", "scores": {"aa_intelligence": 5}}, f"найденное хранится, как его отдаёт контроллер (получено {b['cacheQwen']})")
check(b["cacheLlama"] is None, f"null в ответе хранится как «нет оценок» (получено {b['cacheLlama']!r})")
check(b["leftOutKept"] is False and b["leftOutPending"] is False,
      "negative: имя, которого нет в ответе (за пределом контроллера), не записано «без оценок» и не висит «в пути»")
check(b["leftOutAgain"] is True and b["waitingAfter"] == 1, f"…и следующая перерисовка спрашивает его снова (повтор: {b['leftOutAgain']})")
check(b["draws"] == {"board": 1, "picker": 1, "nothing": 0},
      f"перерисовка одна на ответ, сколько бы имён ни принесло оценки, а у имени без оценок — ни одной (получено {b['draws']})")
for label in ("thrown", "refused", "shapeless"):
    check(b[label] == {"cached": None, "pending": 0, "draws": 0},
          f"negative: запрос {label} — имя «без оценок», как было у одиночного запроса, не висит «в пути» и ничего не рисует (получено {b[label]})")
check(b["url"] == "/api/hf/bench-search-many?q=qwen3%208b&q=a%26b&q=gemma%2Fx", f"каждое имя — свой q, записанный как в адресе (получено {b['url']})")
check(b["boardBeforeTask"] == 0, "карточки ячеек не шлют запрос, пока рисуется доска")
check(b["boardUrls"] == ["/api/hf/bench-search-many?q=qwen3-8b&q=gemma-3-4b-it"],
      f"две ячейки одной модели и ячейка другой — один запрос с двумя именами, к старой двери ни одного (получено {b['boardUrls']})")
check(b["sharedCache"] is True, "кэш, который читают карточки и выбор модели, — тот же, что у BENCH_SEARCH: один факт в одном месте")
check(b["pickerUrls"] == ["/api/hf/bench-search-many?q=llama-3.2-1b&q=ab"],
      f"выбор модели — тем же запросом; короткое имя отдаётся контроллеру, проектор не спрашивается (получено {b['pickerUrls']})")

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail: print("  - " + m)
    sys.exit(1)
print("js model-meta OK: настоящий модуль в node, значения на именах флота")
