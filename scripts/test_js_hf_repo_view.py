#!/usr/bin/env python3
"""Snapshot of static/js/hf-repo-view.js — the repository on the right of /hf.

Pinned by value. HfQuant: the rank table and its fallbacks for unlisted quants,
which quants are "low", the bit depth of a quant (NVFP4 is 4, an unreadable one
is 0), the quant read off a file name.

The shape of a repository's files: the parts of a split quant are one row with
their sizes summed; rows grouped by bit depth best first; a group is "low" — and
folded — only when EVERY quant on it loses too much (issue #274: it used to be
folded by a bit-depth number written beside the table, so a whole shelf went away
while a 3.8-bit first choice stood on it), a group of unreadable depth is not;
a companion — any file the
server's rule does not call a model (mmproj, mtp, vocab, tokenizer, vocoder) —
apart; a model file with no quant apart.

What goes with the chosen quant: nothing chosen, nothing marked; every mmproj,
and the MTP whose own quant — read off its name, since the server gives
companion files none — is nearest in rank, the better one on a tie. A copy on
disk against HF: same size and an older upload is "same", another size is a
different build, a hash result wins over the guess; a split quant takes the
worst standing of its parts.

The markup: no repository, loading, error; the header's star, the verify button
only with files on disk and its progress; the created date only when the search
gave one; the engine IDs the repository's model is marked for (issue #720): under the
comment, a chip a mark with its × and «+ Engine ID» with its picker, the chips alone for
a viewer, nothing before the table of engine IDs is read; low groups folded with their names listed, opened by state; a chosen
quant is checked and names what the companions are for; the recommended mark;
delete buttons only on files on disk; the fetch-new button beside a differing
copy's ⇪ mark (issue #266); the checkpoint row; "no GGUF files"; the
weights of a format the caravan does not read as an open section, a box on
each, with no column of what we have and the folder they land in (issue
#483); the model tree and the other files as folded cards that open by state;
the test hooks on every control.

Run: python3 scripts/test_js_hf_repo_view.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402
from _contract import Contract  # noqa: E402

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const V = await import(pathToFileURL(process.env.JS_ROOT + "/hf-repo-view.js").href);
const C = await import(pathToFileURL(process.env.JS_ROOT + "/hf-catalog.js").href);
const B = await import(pathToFileURL(process.env.JS_ROOT + "/hf-bench.js").href);
const GB = 2 ** 30;
const F = (kind, quant, size, name, date = "2026-07-27T00:00:00Z") => ({ kind, quant, size, name, path: name, date });
const FILES = () => [
  F("model", "BF16", 12 * GB, "m-BF16-00001-of-00002.gguf"), F("model", "BF16", 11 * GB, "m-BF16-00002-of-00002.gguf"),
  F("model", "Q8_0", 12669647328, "m-Q8_0.gguf"), F("model", "Q6_K", 10 * GB, "m-Q6_K.gguf"), F("model", "Q4_K_M", 7 * GB, "m-Q4_K_M.gguf"),
  F("model", "IQ4_XS", 6 * GB, "m-IQ4_XS.gguf"), F("model", "Q3_K_M", 5 * GB, "m-Q3_K_M.gguf"), F("model", "IQ2_M", 4 * GB, "m-IQ2_M.gguf"),
  F("model", "TQ1_0", 3 * GB, "m-TQ1_0.gguf"), F("model", "", 10 * 2 ** 20, "m-imatrix.gguf"),
  F("mmproj", "", 175115712, "mmproj-m-bf16.gguf", "2026-06-03T00:00:00Z"), F("mmproj", "", 120000000, "mmproj-m-f16.gguf"),
  F("mtp", "", 330000000, "mtp-m-Q4_0.gguf"), F("mtp", "", 465127968, "mtp-m-Q8_0.gguf"),
];
let bench, catalog, view, comments;
const repo = (opts = {}) => {
  const f = catalog.repo(opts.id || "bartowski/gemma-4-12B-it-GGUF").merge({ downloads: 61351, likes: 17, tags: ["gguf"], ...(opts.record || {}) });
  f.setFiles({ files: opts.files || FILES(), lastModified: "2026-07-27T06:14:10.000Z", safetensors: opts.st || null, otherFiles: opts.other || [],
    otherWeights: opts.weights || [], ...(opts.answer || {}) });
  f.setLocal(opts.local || { localNames: [], localFiles: {} });
  if (opts.tree) f.tree = opts.tree;
  return f;
};
const LOCAL = () => ({ localNames: ["m-Q8_0.gguf", "mmproj-m-bf16.gguf", "m-BF16-00001-of-00002.gguf", "m-BF16-00002-of-00002.gguf"],
  localFiles: { "m-Q8_0.gguf": { size: 12669647328, mtime: 1788790379 }, "mmproj-m-bf16.gguf": { size: 175115712, mtime: 1781109403 },
    "m-BF16-00001-of-00002.gguf": { size: 12 * GB, mtime: 1788790379 }, "m-BF16-00002-of-00002.gguf": { size: 11 * GB - 5, mtime: 1788790379 } } });
const state = (over = {}) => ({ picks: [], lowOpen: new Set(), benchOpen: false, treeOpen: false, otherOpen: false, verify: null, verified: {}, error: "", ...over });
const reset = () => { localStorage.clear();
  bench = new B.HfBench({ getJson: async () => ({ ok: false }), wait: async () => {} });
  bench.cache.set("bartowski/gemma-4-12B-it-GGUF", { ok: true, scores: { aa_intelligence: 14.2 }, inline: ["aa_intelligence"], groups: [], meta: {}, data_from: "google/gemma-4-12B-it", from_cache: true });
  bench.frontier = { source: "default", models: [{ org: "Mistral", name: "Mistral Large 2", aa: 15.1 }, { org: "Meta", name: "Llama 4 Scout", aa: 13.5 }] };
  // What the page hands the view for the owner's comment (HfComments, pinned in test_js_hf_comments.py): a stand-in that says what it was asked.
  comments = { html: (id, place) => `<div data-stand-in="comment" data-id="${id}" data-place="${place}"></div>` };
  catalog = new C.HfCatalog(bench); view = new V.HfRepoView({ bench, catalog, comments }); };
// A row from its <tr, class included, to its end.
const rowAt = (h, marker) => { const at = h.indexOf(marker); return at < 0 ? "" : h.slice(h.lastIndexOf("<tr", at), h.indexOf("</tr>", at)); };
const rowOf = (h, quant) => rowAt(h, `data-t="hf-quant" data-t-id="${quant}"`);
const fileRowOf = (h, path) => rowAt(h, `data-t="hf-file" data-t-id="${path}"`);
"""

#: The first line of the hover on a copy that may be either of two files.
NAMESAKE = "The repository has several files of this name, and nothing tells which of them this copy is: «Verify» reads the copy and tells"

WHY_FILES = "Not the files Strata lists for its folder: missing x.strata"

PINS = [
    ("quant_ranks_low_and_bits", "",
     r"""[["Q8_0", "Q4_K_M", "IQ4_XS", "Q5_K_XL", "IQ3_WEIRD", "Q3_NEW", "IQ4_NEW", "", "TQ1_0", "UD-Q4_K_XL", "UD-IQ4_XS", "UD-Q2_K_XL"].map((q) => V.HfQuant.rank(q)),
        ["IQ2_M", "Q3_K_S", "IQ1_S", "IQ4_XS", "Q4_K_M", "", "Q6_K", "UD-Q2_K_XL", "UD-IQ4_XS"].map((q) => V.HfQuant.isLow(q)),
        ["F32", "BF16", "F16", "Q8_K_XL", "IQ4_XS", "NVFP4", "Q2_K", "TQ1_0", "", "UD-IQ4_XS", "UD-Q4_K_XL"].map((q) => V.HfQuant.bits(q))]""",
     '[[8,4.5,3.8,5.8,2.8,3.5,3.9,5,5,4.9,3.8,2.2],[true,true,true,false,false,false,false,true,false],[32,16,16,8,4,4,2,0,0,4,4]]',
     "кванты: ранги из таблицы, запасные для незнакомых (IQ3_*, Q3_*, IQ4_*), пустой и нечитаемый — 5; низкие — IQ1–3 и Q2–3; битность, нечитаемая — 0; "
     "UD-вариант взвешен как его основа (issue #217: метка своя, вес — основы, #73)"),

    ("quant_read_off_a_file_name", "",
     r"""["mtp-gemma-4-12B-it-Q8_0.gguf", "mmproj-BF16.gguf", "mtp-gemma-4-31B-it.gguf", "x-UD-Q4_K_XL.gguf", "x-UD-IQ4_XS.gguf", "x-nvfp4.gguf", "m-Q9_K_XL.gguf", "m-UD-Q9_K_XL.gguf"].map((n) => V.HfQuant.fromName(n))""",
     '["Q8_0","BF16","","UD-Q4_K_XL","UD-IQ4_XS","NVFP4","",""]',
     "квант из имени файла: Q8_0, BF16, в имени нет — пусто, NVFP4 в любом регистре; UD- сохраняется (issue #217: UD-Q4_K_XL и Q4_K_XL — разные кванты, "
     "владелец хочет видеть их отдельными); квант, которого словарь не знает, — отсутствие, а не выдумка"),

    ("quant_read_off_the_shared_table", "",
     json.dumps([row["name"] for row in Contract.table("hf_quant")["cases"]]) + ".map((n) => V.HfQuant.fromName(n))",
     json.dumps([row["quant"] for row in Contract.table("hf_quant")["cases"]], ensure_ascii=False, separators=(",", ":")),
     "квант из имени — по общей таблице contract/hf_quant.json, которую читает и программа (HubMemory::quant_of): хвост «-00003-of-00006» не квант "
     "(до 1.3.565 у всех Q… частей он входил в квант: «Q8_0-00003-OF-00006»), PQ2_0 и PTQ1_0 страница знает так же, как сервер"),

    ("shape_folds_the_parts_of_a_q_quant", "",
     r"""(() => { const s = V.HfRepoView.shape(repo({ files: [
          F("model", "Q8_0", 50 * GB, "m-Q8_0-00001-of-00003.gguf"), F("model", "Q8_0", 50 * GB, "m-Q8_0-00002-of-00003.gguf"),
          F("model", "Q8_0", 30 * GB, "m-Q8_0-00003-of-00003.gguf"), F("model", "Q4_K_M", 60 * GB, "m-Q4_K_M.gguf")] }));
        return s.groups.map((g) => [g.bits, g.rows.map((r) => [r.quant, r.files.map((f) => f.name), Math.round(r.size / GB)])]); })()""",
     '[[8,[["Q8_0",["m-Q8_0-00001-of-00003.gguf","m-Q8_0-00002-of-00003.gguf","m-Q8_0-00003-of-00003.gguf"],130]]],'
     '[4,[["Q4_K_M",["m-Q4_K_M.gguf"],60]]]]',
     "части Q-кванта (Q8_0 из трёх) — одна строка с суммой 130; целый Q4_K_M — своя; части, у которых квант разный, были бы тремя строками "
     "(так было, пока сервер вписывал «-00003-of-00006» в квант)"),

    ("a_q_quant_of_parts_is_one_row_that_takes_every_part", "",
     r"""(() => { const f = repo({ files: [
          F("model", "Q8_0", 50 * GB, "m-Q8_0-00001-of-00003.gguf"), F("model", "Q8_0", 50 * GB, "m-Q8_0-00002-of-00003.gguf"),
          F("model", "Q8_0", 30 * GB, "m-Q8_0-00003-of-00003.gguf")] });
        const row = rowOf(view.html(f, state({ picks: f.files.map((x) => x.path) })), "Q8_0");
        const rows = (view.html(f, state()).match(/data-t="hf-quant"/g) || []).length;
        return [rows, row.includes("×3"), row.includes(" checked"),
                row.includes('data-paths="[&quot;m-Q8_0-00001-of-00003.gguf&quot;,&quot;m-Q8_0-00002-of-00003.gguf&quot;,&quot;m-Q8_0-00003-of-00003.gguf&quot;]"')]; })()""",
     '[1,true,true,true]',
     "в разметке Q8_0 из трёх частей — одна строка «×3»: отмечена, когда выбраны все части, и один щелчок берёт все три пути"),

    # A quant says how the weights are packed, not which model they are (issue #772): a repository holds a 26B and a 31B, each as a Q4_K_M,
    # and one row for both ticked both with one box and said of both what was true of the one on the disk.
    ("two_models_of_one_quant_are_two_rows", "",
     r"""(() => { const small = "gem-26B-A4B-Q4_K_M.gguf", big = "gem-31B-Q4_K_M.gguf";
        const files = [F("model", "Q8_0", 9 * GB, "gem-31B-Q8_0.gguf"), F("model", "Q4_K_M", 4 * GB, small), F("model", "Q4_K_M", 5 * GB, big)];
        const f = repo({ files, local: { localNames: [small], localFiles: { [small]: { size: 4 * GB, mtime: 1788790379 } } } });
        const rows = (h) => [...h.matchAll(/<tr class="([^"]*)" data-t="hf-quant" data-t-id="([^"]*)">([^]*?)<\/tr>/g)].map(([, cls, id, row]) => ({ id, cls,
          quant: row.match(/<td class="q">([^<]*)/)[1], twin: (row.match(/class="hfp-twin"[^>]*>([^<]*)</) || [])[1] ?? null, file: row.match(/<td class="fn"[^>]*>([^<]*)</)[1],
          size: row.match(/<td class="r">([^<]*)</)[1], paths: row.match(/data-paths="([^"]*)"/)[1].replaceAll("&quot;", '"'), parts: row.includes("hfp-parts"),
          box: [row.includes(" checked"), row.includes(" disabled")], says: (row.match(/⟧ ([^<]*)<\/span>/) || [])[1] ?? null, bin: row.includes('data-t="hf-file-delete"'),
          label: row.match(/aria-label="([^"]*)"/)[1] }));
        const h = view.html(f, state({ picks: [big] })); const [q8, ...q4] = rows(h);
        return { q8: [q8.id, q8.twin, q8.label], q4, note: h.match(/for the selected [^<]*/)?.[0] ?? null,
          groups: V.HfRepoView.shape(f).groups.map((g) => [g.bits, g.rows.map((r) => r.files.map((x) => x.name))]) }; })()""",
     json.dumps({"q8": ["Q8_0", None, "Select for download: Q8_0"],
                 "q4": [{"id": "gem-31B-Q4_K_M.gguf", "cls": "hfp-q is-picked", "quant": "Q4_K_M", "twin": "31B", "file": "gem-31B-Q4_K_M.gguf", "size": "5.0\u00a0GB",
                         "paths": '["gem-31B-Q4_K_M.gguf"]', "parts": False, "box": [True, False], "says": None, "bin": False, "label": "Select for download: Q4_K_M · 31B"},
                        {"id": "gem-26B-A4B-Q4_K_M.gguf", "cls": "hfp-q is-local", "quant": "Q4_K_M", "twin": "26B-A4B", "file": "gem-26B-A4B-Q4_K_M.gguf", "size": "4.0\u00a0GB",
                         "paths": "[]", "parts": False, "box": [False, True], "says": "matches", "bin": True, "label": "Select for download: Q4_K_M · 26B-A4B"}],
                 "note": None, "groups": [[8, [["gem-31B-Q8_0.gguf"]]], [4, [["gem-31B-Q4_K_M.gguf"], ["gem-26B-A4B-Q4_K_M.gguf"]]]]}, ensure_ascii=False),
     "две модели одного кванта (26B и 31B, обе Q4_K_M) — две строки: у каждой своё имя, свой размер, своя галочка и то, чем она отличается («31B», «26B-A4B»); "
     "26B на диске — «совпадает» и корзина только у неё, у 31B отметки нет и её галочка открыта; id строки — путь файла, а у единственной строки кванта — квант"),

    ("a_split_file_beside_another_model_of_its_quant", "",
     r"""(() => { const f = repo({ files: [F("model", "Q8_0", 50 * GB, "a/m-Q8_0-00001-of-00002.gguf"), F("model", "Q8_0", 30 * GB, "a/m-Q8_0-00002-of-00002.gguf"),
          F("model", "Q8_0", 9 * GB, "b/m-Q8_0.gguf"), F("model", "IQ2_M", 3 * GB, "m-IQ2_M.gguf"), F("model", "IQ2_M", 2 * GB, "n-IQ2_M.gguf")].map((x) => ({ ...x, name: x.path.split("/").pop() })) });
        const h = view.html(f, state({ picks: ["a/m-Q8_0-00001-of-00002.gguf", "a/m-Q8_0-00002-of-00002.gguf", "b/m-Q8_0.gguf"] }));
        const s = V.HfRepoView.shape(f).groups;
        return [s.map((g) => g.rows.map((r) => [r.id, r.twin, r.files.length])), (h.match(/data-t="hf-low-toggle" data-t-id="2"[^>]*>(.*?)<\/button>/) || [])[1]?.replace(/<[^>]*>/g, ""),
                [...h.matchAll(/class="hfp-parts">([^<]*)</g)].map((m) => m[1])]; })()""",
     json.dumps([[[["a/m-Q8_0-00001-of-00002.gguf", "a", 2], ["b/m-Q8_0.gguf", "b", 1]], [["m-IQ2_M.gguf", "m", 1], ["n-IQ2_M.gguf", "n", 1]]],
                 "⟦right⟧ 2-bit · low · 2 IQ2_M", ["×2"]]),
     "части одного файла — одна строка «×2», файл того же имени в другой папке — своя, их отличают папки «a» и «b»; в свёрнутой группе две строки, а имя кванта названо один раз"),

    ("a_row_of_parts_that_are_not_all_here_is_not_the_file", "",
     r"""(() => { const part = (n) => `m-Q8_0-0000${n}-of-00003.gguf`, NEW = 1788790379, A = { id: "lib-a", name: "lama-caravan-models" };
        const files = [F("model", "Q8_0", 50 * GB, part(1)), F("model", "Q8_0", 50 * GB, part(2)), F("model", "Q8_0", 30 * GB, part(3))];
        const at = (sizes, lib = {}) => repo({ files, local: { localNames: Object.keys(sizes), localFiles: Object.fromEntries(Object.entries(sizes).map(([n, size]) => [n, { size, mtime: NEW }])), libraryFiles: lib } });
        const cell = (facts) => { const row = rowOf(view.html(facts, state()), "Q8_0"); return [...row.matchAll(/<span class="(hfp-fresh[^"]*)"[^>]*title="([^"]*)">(.*?)<\/span>/g)].map(([, cls, title, words]) => [cls, title.split("\n"), words]); };
        return { one: cell(at({ [part(1)]: 50 * GB })), all: cell(at({ [part(1)]: 50 * GB, [part(2)]: 50 * GB, [part(3)]: 30 * GB })).map(([cls, , words]) => [cls, words]),
          differs: cell(at({ [part(1)]: 50 * GB, [part(2)]: 7 * GB })).map(([cls, , words]) => [cls, words]),
          library: cell(at({}, { [part(1)]: [{ store: A, size: 50 * GB, mtime: NEW }], [part(3)]: [{ store: A, size: 30 * GB, mtime: NEW }] })) }; })()""",
     json.dumps({"one": [["hfp-fresh is-differs", ["1 of 3 parts", "ours: 50.0\u00a0GB · 2026-09-07", "on HF: 130.0\u00a0GB · 2026-07-27"], "1 of 3 parts"]],
                 "all": [["hfp-fresh is-same", "⟦installed⟧ matches"]], "differs": [["hfp-fresh is-differs", "⟦newer⟧ other build"]],
                 "library": [["hfp-fresh hfp-in-lib is-differs", ["In a library: lama-caravan-models", "2 of 3 parts", "ours: 80.0\u00a0GB · 2026-09-07", "on HF: 130.0\u00a0GB · 2026-07-27"], "⟦library⟧ 2 of 3 parts"]]}),
     "из трёх частей файла на диске одна — «1 из 3 частей», не «совпадает», в подсказке наши и общие размеры; все три — «совпадает»; есть часть другой сборки — «другая сборка»; "
     "две части в библиотеке — так же, «2 из 3 частей»"),

    ("two_files_of_one_name_never_share_a_copy", "",
     r"""(() => { const NEW = 1788790379, A = { id: "lib-a", name: "lama-caravan-models" };
        const row = (variant, size, oid) => ({ kind: "model", quant: "", size, oid, variant, name: "unet.gguf", path: `${variant}/unet.gguf`, date: "2026-07-27T00:00:00Z" });
        const weights = [{ name: "te.bin", path: "te.bin", size: GB }, { name: "vae.bin", path: "one/vae.bin", variant: "one", size: GB }, { name: "vae.bin", path: "two/vae.bin", variant: "two", size: GB }];
        const copy = (folder, size, sha256 = null) => ({ path: `kx-GGUF/acme/${folder}/unet.gguf`, sizeBytes: 57, size, mtime: NEW, sha256, referencedBy: [], readBy: [] });
        const at = (sizes, copies, over = {}, lib = {}) => { const f = repo({ id: "acme/kx-GGUF", weights, files: [row("full", sizes[0], "a"), row("small", sizes[1], "b")],
            local: { localNames: copies.length ? ["unet.gguf"] : [], localFiles: copies.length ? { "unet.gguf": { size: copies[0].size, mtime: NEW, copies } } : {}, libraryFiles: lib } });
          const h = view.html(f, state(over)); return { h, rows: ["full/unet.gguf", "small/unet.gguf"].map((path) => { const r = fileRowOf(h, path);
            const [, title, words] = r.match(/<span class="hfp-fresh[^"]*"[^>]*title="([^"\n]*)[^>]*>(.*?)<\/span>/) || [, null, null];
            return [r.match(/<td class="fn"[^>]*>([^<]*)</)[1], words, r.includes(" disabled aria-label="), (r.match(/data-names="([^"]*)"/) || [])[1]?.replaceAll("&quot;", '"') ?? null, title]; }) }; };
        const says = (rows) => rows.map((one) => one.slice(0, 4));
        const own = at([4 * GB, 4 * GB], [copy("full", 4 * GB)]), either = at([4 * GB, 4 * GB], [copy("default", 4 * GB)]);
        return { own: says(own.rows), bySize: says(at([4 * GB, 3 * GB], [copy("default", 3 * GB)]).rows), either: either.rows, read: at([4 * GB, 4 * GB], [copy("default", 4 * GB, "b")]).rows,
          checked: says(at([4 * GB, 4 * GB], [copy("default", 4 * GB)], { verified: { "small/unet.gguf": { state: "same" } } }).rows),
          older: says(at([4 * GB, 4 * GB], [copy("full", 5 * GB)]).rows), library: says(at([4 * GB, 4 * GB], [], {}, { "unet.gguf": [{ store: A, path: "kx-GGUF/acme/small/unet.gguf", size: 4 * GB, mtime: NEW }] }).rows),
          weights: [...own.h.matchAll(/data-t="hf-other-weight"[^]*?<td class="fn"[^>]*>([^<]*)</g)].map((m) => m[1]), note: own.h.match(/<p class="hfp-note">(.*?) The caravan/)[1] }; })()""",
     json.dumps({"own": [["full/unet.gguf", "⟦installed⟧ matches", True, '["full/unet.gguf"]'], ["small/unet.gguf", None, False, None]],
                 "bySize": [["full/unet.gguf", None, False, None], ["small/unet.gguf", "⟦installed⟧ matches", True, '["small/unet.gguf"]']],
                 "either": [["full/unet.gguf", "⟦unknown⟧ can&#39;t compare", False, None, NAMESAKE], ["small/unet.gguf", "⟦unknown⟧ can&#39;t compare", False, None, NAMESAKE]],
                 "read": [["full/unet.gguf", None, False, None, None],
                          ["small/unet.gguf", "⟦installed⟧ matches", True, '["small/unet.gguf"]', "Verified: the same bytes as on HF"]],
                 "checked": [["full/unet.gguf", "⟦unknown⟧ can&#39;t compare", False, None], ["small/unet.gguf", "⟦installed⟧ matches", True, None]],
                 "older": [["full/unet.gguf", "⟦newer⟧ other build", False, '["full/unet.gguf"]'], ["small/unet.gguf", None, False, None]],
                 "library": [["full/unet.gguf", None, False, None], ["small/unet.gguf", "⟦library⟧ ⟦installed⟧ matches", True, None]],
                 "weights": ["te.bin", "one/vae.bin", "two/vae.bin"],
                 "note": "Downloaded as they are into kx-GGUF/acme/default/, kx-GGUF/acme/one/, kx-GGUF/acme/two/."}, ensure_ascii=False),
     "два файла с одним именем (issue #772): строка называет файл с папкой; копия в папке первого — «совпадает», корзина и закрытая галочка только у него; "
     "старая копия в default: размер подошёл одному — его; размер обоих — «не сравнить» у обоих, галочки открыты, корзин нет, подсказка говорит, что делать; "
     "проверка прочла сумму — это второй; другая сборка в своей папке — «другая сборка» у своего; копия в библиотеке — так же; у весов другого формата названы все папки"),

    ("ud_and_plain_quants_are_separate_rows_issue_217", "",
     r"""(() => { const names = ["Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf", "Qwen3.8-Flash-Next-Q4_K_XL-00001-of-00004.gguf",
          "Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf", "Qwen3.8-Flash-Next-IQ4_XS-00001-of-00004.gguf"];
        const f = repo({ id: "unsloth/Qwen3.8-Flash-Next-GGUF", files: names.map((n) => F("model", V.HfQuant.fromName(n), 5 * GB, n)) });
        const s = V.HfRepoView.shape(f); const h = view.html(f, state());
        const ud = rowOf(h, "UD-Q4_K_XL");
        return [s.groups.map((g) => [g.bits, g.rows.map((r) => r.quant)]),
                ["UD-Q4_K_XL", "Q4_K_XL", "UD-IQ4_XS", "IQ4_XS"].map((q) => !!rowOf(h, q)),
                ud.includes("Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf"), !ud.includes("Next-Q4_K_XL-"),
                (h.match(/data-t="hf-quant"/g) || []).length]; })()""",
     '[[[4,["Q4_K_XL","UD-Q4_K_XL","IQ4_XS","UD-IQ4_XS"]]],[true,true,true,true],true,true,4]',
     "issue #217: обе папки замера — UD-Q4_K_XL и Q4_K_XL (и UD-IQ4_XS / IQ4_XS) — четыре разные строки выбора в одной группе 4 бит, "
     "у каждой свой файл и свой ярлык (порядок — сортировка каталога по кванту); раньше регулярка теряла UD-, и два разных кванта стояли одной меткой — оператор не мог их различить"),

    ("shape_folds_parts_groups_by_bits", "",
     r"""(() => { const s = V.HfRepoView.shape(repo());
        return [s.groups.map((g) => [g.bits, g.low, g.rows.map((r) => [r.quant, r.files.length, Math.round(r.size / GB)])]),
                s.companions.map((f) => f.name), s.loose.map((f) => f.name)]; })()""",
     '[[[16,false,[["BF16",2,23]]],[8,false,[["Q8_0",1,12]]],[6,false,[["Q6_K",1,10]]],[4,false,[["Q4_K_M",1,7],["IQ4_XS",1,6]]],[3,true,[["Q3_K_M",1,5]]],[2,true,[["IQ2_M",1,4]]],[0,false,[["TQ1_0",1,3]]]],["mmproj-m-bf16.gguf","mmproj-m-f16.gguf","mtp-m-Q4_0.gguf","mtp-m-Q8_0.gguf"],["m-imatrix.gguf"]]',
     "форма: части BF16 — одна строка с суммой; группы по битности от лучшей; 3 и 2 бит — низкие, нечитаемая битность — нет; спутники и файл без кванта отдельно"),

    # A shelf of bit depth is folded away as «not a first choice» only when EVERY quant on it loses too much
    # (issue #274: the fold used to ask a bit-depth number of its own, LOW_BITS, written beside the table, so the
    # whole 3-bit shelf went away while Q3_K_XL stood on it at 3.8 average bits — a first choice by the very
    # numbers the shelf is sorted by). A row that loses is dimmed on its own; a shelf with an honest row is shown.
    ("a_shelf_folds_only_when_every_quant_on_it_loses", "",
     r"""(() => { const f = repo({ files: [F("model", "Q3_K_M", 5 * GB, "m-Q3_K_M.gguf"), F("model", "Q3_K_XL", 8 * GB, "m-Q3_K_XL.gguf"), F("model", "IQ2_M", 4 * GB, "m-IQ2_M.gguf")] });
        const s = V.HfRepoView.shape(f); const h = view.html(f, state());
        return [s.groups.map((g) => [g.bits, g.low, g.rows.map((r) => [r.quant, r.low])]),
                h.includes('data-t="hf-low-toggle" data-t-id="3"'), h.includes('data-t="hf-low-toggle" data-t-id="2"'),
                !!rowOf(h, "Q3_K_XL"), rowOf(h, "Q3_K_M").includes("is-low"), rowOf(h, "Q3_K_XL").includes("is-low")]; })()""",
     '[[[3,false,[["Q3_K_XL",false],["Q3_K_M",true]]],[2,true,[["IQ2_M",true]]]],false,true,true,true,false]',
     "полка 3 бит с одной честной строкой (Q3_K_XL — 3,8 средних бита) не свёрнута, и обе её строки на месте; теряет одна Q3_K_M — она и приглушена; "
     "полка 2 бит, где теряют все, свёрнута (issue #274: раньше полку сворачивало число бит, написанное рядом с таблицей)"),

    ("a_tokenizer_and_a_vocoder_are_companions_never_a_quant", "",
     r"""(() => { const f = repo({ id: "acme/LFM2.5-Audio-1.5B-GGUF", files: [
          F("model", "Q8_0", 1, "LFM2.5-Audio-1.5B-Q8_0.gguf"), F("tokenizer", "", 1, "tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf"),
          F("vocoder", "", 1, "vocoder-LFM2.5-Audio-1.5B-Q8_0.gguf")] });
        const s = V.HfRepoView.shape(f); const h = view.html(f, state());
        const token = fileRowOf(h, "tokenizer-LFM2.5-Audio-1.5B-Q8_0.gguf");
        return [s.groups.map((g) => g.rows.map((r) => r.quant)), s.companions.map((x) => x.kind),
                token.includes('<td class="q"><span class="hfp-badge is-tokenizer">tokenizer</span>'),
                (h.match(/data-t="hf-quant"/g) || []).length]; })()""",
     '[[["Q8_0"]],["tokenizer","vocoder"],true,1]',
     "positive (#169): у файла tokenizer-…-Q8_0.gguf, у которого квант в имени, своей строки кванта нет — он спутник, и бирка его называет по "
     "имени, а не квантом; вокодер с ним заодно; строка кванта одна, у самой модели (до правки токенитайзер стоял вторым Q8_0 — так его видел "
     "/hf, который держал своё правило против того, что библиотека прячет с #146)"),

    ("the_engram_is_a_companion_never_a_quant", "",
     r"""(() => { const f = repo({ id: "ISTA-DASLab/DeepSeek-V4.1-Flash-1017-GSQ-RCO-GGUF", files: [
          F("model", "Q4_K_M", 5, "DeepSeek-V4.1-Flash-1017-GSQ-RCO-Q4_K_M.gguf"),
          F("engram", "", 6, "DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf")] });
        const s = V.HfRepoView.shape(f); const h = view.html(f, state());
        const row = fileRowOf(h, "DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf");
        return [s.groups.map((g) => g.rows.map((r) => r.quant)), s.companions.map((x) => x.kind),
                row.includes('<td class="q"><span class="hfp-badge is-engram">engram</span>'),
                row.includes("IQ4_NL</td>"), (h.match(/data-t="hf-quant"/g) || []).length]; })()""",
     '[[["Q4_K_M"]],["engram"],true,false,1]',
     "positive (#272): Engram с IQ4_NL в имени — спутник со своей биркой engram, не строка кванта: карусель квантов брала его у хаба за "
     "IQ4_NL и звала «скачать», пока файл лежал на диске; строка кванта одна, у самого набора, и бирка Engram квантом не называет"),

    ("companions_for_the_chosen_quant", "",
     r"""(() => { const f = repo(); const rec = (qs) => [...V.HfRepoView.recommended(f, qs)].sort();
        const odd = repo({ id: "acme/odd-GGUF", files: [F("model", "Q4_K_M", 1, "a.gguf"), F("mtp", "", 1, "mtp-a-Q8_0.gguf"), F("mtp", "", 1, "mtp-a.gguf")] });
        return [rec([]), rec(["Q8_0"]), rec(["Q6_K"]), rec(["Q4_K_M", "Q8_0"]), [...V.HfRepoView.recommended(odd, ["Q4_K_M"])]]; })()""",
     '[[],["mmproj-m-bf16.gguf","mmproj-m-f16.gguf","mtp-m-Q8_0.gguf"],["mmproj-m-bf16.gguf","mmproj-m-f16.gguf","mtp-m-Q8_0.gguf"],["mmproj-m-bf16.gguf","mmproj-m-f16.gguf","mtp-m-Q8_0.gguf"],["mtp-a.gguf"]]',
     "спутники: без выбора — ничего; к Q8_0 — все mmproj и mtp-Q8_0 (не первый в списке Q4_0); Q6_K на равном расстоянии — лучший Q8_0; несколько — по лучшему; MTP без кванта в имени — ранг 5, ближе к Q4_K_M"),

    ("our_copy_against_hf", "",
     r"""(() => { const f = repo({ local: LOCAL() }); const files = f.files; const by = (n) => files.find((x) => x.name === n);
        const plain = V.HfRepoView.fresh(f, by("m-Q8_0.gguf"), {}).state;
        const part2 = V.HfRepoView.fresh(f, by("m-BF16-00002-of-00002.gguf"), {}).state;
        const hashed = V.HfRepoView.fresh(f, by("m-Q8_0.gguf"), { "m-Q8_0.gguf": { state: "differs" } });
        const shape = V.HfRepoView.shape(f); const bf16 = shape.groups[0].rows[0];
        const worst = V.HfRepoView.rowFresh(f, bf16, {}).state;
        const q6 = V.HfRepoView.rowFresh(f, shape.groups[2].rows[0], {});
        return [plain, part2, [hashed.state, hashed.verified], worst, q6]; })()""",
     '["same","size",["size","differs"],"size",null]',
     "копия на диске: тот же размер и загрузка старше — совпадает; другой размер — другая сборка; хэш побеждает догадку; у квант-строки — худшая из частей; не на диске — null"),

    ("nothing_loading_and_error", "",
     r"""(() => { const none = view.html(null, {}); const f = catalog.repo("a/b"); const loading = view.html(f, state()); const failed = view.html(f, state({ error: "404 Not Found" }));
        return [none.includes("Select a repository on the left"), loading.includes('class="hfp-empty">Loading…'), failed.includes('hfp-error">404 Not Found'), failed.includes("hfp-files")]; })()""",
     '[true,true,true,false]',
     "без репозитория — «выберите слева»; файлы ещё не пришли — «загрузка»; ошибка — текст ошибки и никакой таблицы"),

    ("header_star_verify_and_dates", "",
     r"""(() => { const bare = view.html(repo(), state());
        catalog.setFavorites([{ id: "bartowski/gemma-4-12B-it-GGUF" }]);
        const f = repo({ local: LOCAL(), record: { createdAt: "2026-04-01T00:00:00Z" } });
        const withLocal = view.html(f, state());
        const running = view.html(f, state({ verify: { running: true, pct: 37 } }));
        const dates = (h) => (h.slice(0, h.indexOf("</header>")).match(/<span title="[^"]*">/g) || []);
        return [dates(bare), dates(withLocal), bare.includes('data-t="hf-verify"'), bare.includes('aria-pressed="false"'), bare.includes("mo ago</span><span class=\"hfp-dot\">·</span><span title=\"2026-07-27"),
                withLocal.includes('data-t="hf-verify"'), withLocal.includes('aria-pressed="true"') && withLocal.includes(">⟦favorite⟧</button>"),
                withLocal.includes('title="2026-04-01T00:00:00Z"'), running.includes("Verifying… 37%") && running.includes(" disabled>")]; })()""",
     '[["<span title=\\"2026-07-27T06:14:10.000Z\\">"],["<span title=\\"2026-04-01T00:00:00Z\\">","<span title=\\"2026-07-27T06:14:10.000Z\\">"],false,true,false,true,true,true,true]',
     "шапка: без файлов на диске кнопки проверки нет, звезда пустая; с файлами — кнопка, звезда полная; дата создания — только если поиск её дал (иначе одна дата — обновления); проверка идёт — процент и кнопка неактивна"),

    ("header_carries_the_comment_of_its_model", "",
     r"""(() => { const asked = []; comments.html = (id, place) => { asked.push([id, place]); return `<div data-stand-in="comment" data-id="${id}" data-place="${place}"></div>`; };
        const f = repo(); const h = view.html(f, state()); const head = h.slice(0, h.indexOf("</header>"));
        const box = '<div data-stand-in="comment" data-id="bartowski/gemma-4-12B-it-GGUF" data-place="repo"></div>';
        const at = head.indexOf(box);
        const under = at > head.indexOf('data-t="hf-repo-star"') && head.indexOf('<div class="hfp-repo-sub">') === at + box.length;
        const loading = view.html(catalog.repo("a/b"), state()); const failed = view.html(catalog.repo("a/b"), state({ error: "404 Not Found" }));
        const none = view.html(null, {}); const body = h.slice(h.indexOf("</header>"));
        return [under, asked[0], loading.includes('data-id="a/b"'), failed.includes('data-id="a/b"'), none.includes("data-stand-in"), body.includes("data-stand-in")]; })()""",
     '[true,["bartowski/gemma-4-12B-it-GGUF","repo"],true,true,false,false]',
     "шапка: комментарий владельца к модели репозитория — сразу под строкой имени и ☆, до строки с загрузками; он есть и пока файлы грузятся, и при ошибке файлов "
     "(комментарий о модели, не о списке файлов); negative: без репозитория его нет, и в теле под шапкой второго нет"),

    ("header_offers_the_engine_id_marks_of_its_model", "",
     r"""(() => { const M = "gemma-4-12B-it-GGUF", picker = { model: "", query: "" };
        const runners = [{ id: "llama-server", icon: "🦙", labelKey: "runnerLlama" }, { id: "vllm", icon: "⚡", labelKey: "runnerVllm" }];
        const ids = [{ number: "E1", engine: "llama-server", name: "" }, { number: "E2", engine: "vllm", name: "" }, { number: "E6", engine: "", name: "" }];
        const read = { fits: { [M]: { E2: { source: "manual", at: null }, E6: { source: "manual", at: null } } }, ids, runners, picker, editable: true };
        const marked = new V.HfRepoView({ bench, catalog, comments, fits: () => read });
        const chips = (h) => [...h.matchAll(/data-t="model-fit" data-t-id="[^"]*:([^"]+)" data-t-state="([a-z]+)"/g)].map((m) => `${m[1]} ${m[2]}`);
        const count = (h, hook) => (h.match(new RegExp(`data-t="${hook}"`, "g")) || []).length;
        const head = marked.html(repo(), state()), box = head.indexOf(`data-t="hf-fits" data-t-id="${M}"`);
        const placed = [head.includes('<div class="hfp-engine-row"><div class="fit-chips" data-t="hf-fits"'), box > head.indexOf("data-stand-in"), box < head.indexOf('class="hfp-repo-sub"')];
        read.fits[M].E1 = { source: "auto", at: 1766102400 }; const live = chips(marked.html(repo(), state()));
        picker.model = M; const opened = [...marked.html(repo(), state()).matchAll(/data-t="model-fit-pick" data-t-id="[^"]*:([^"]+)"/g)].map((m) => m[1]); picker.model = "";
        read.editable = false; const seen = marked.html(repo(), state()); const viewer = [chips(seen), /data-fit-(?:set|add)=/.test(seen)];
        read.fits = {}; const nothing = marked.html(repo(), state()).includes("hf-fits");
        read.editable = true; const bare = marked.html(repo(), state());
        return [placed, chips(head), count(head, "model-fit-off"), count(head, "model-fit-add"), live, opened, viewer, nothing,
                [count(bare, "model-fit"), count(bare, "model-fit-add")], view.html(repo(), state()).includes("hf-fits")]; })()""",
     '[[true,true,true],["E2 manual"],1,1,["E1 auto","E2 manual"],["E1","E2"],[["E1 auto","E2 manual"],false],false,[0,1],false]',
     "шапка: айдишники движков модели репозитория (issue #720) — под комментарием, до строки с загрузками: фишка на пометку с ×, «+ Айдишник движка», "
     "выбор предлагает айдишники с движком; чтение живое: пометка, поставленная после создания вида, — та, что он рисует; зритель видит фишки без кнопок; "
     "negative: айдишник без движка не показан и не предложен, у зрителя без пометок рамки нет, без прочитанной таблицы айдишников — ничего"),

    ("header_counts_known_or_dash", "",
     r"""(() => { const known = view.html(repo(), state());
        const bare = catalog.repo("x/uncounted-GGUF"); bare.setFiles({ files: FILES(), lastModified: "" }); bare.setLocal({ localNames: [], localFiles: {} });
        const unknown = view.html(bare, state());
        const meta = (h) => (h.match(/<span class="hfp-meta">(⟦downloads⟧ [^<]*)<span class="hfp-dot">·<\/span>(⟦like-count⟧ [^<]*)</) || []).slice(1);
        return [meta(known), meta(unknown)]; })()""",
     '[["⟦downloads⟧ 61.4k","⟦like-count⟧ 17"],["⟦downloads⟧ —","⟦like-count⟧ —"]]',
     "шапка: известные загрузки и лайки — числами, неизвестные — «—», а не нулём"),

    ("library_copies_on_the_rows", "",
     r"""(() => { const day = 1785153600; const A = { id: "lib-a", name: "lama-caravan-models" }, B = { id: "lib-b", name: "second-shelf" };
        const f = repo({ local: { ...LOCAL(), libraryFiles: { "m-Q6_K.gguf": [{ store: A, size: 10 * GB, mtime: day }], "m-Q8_0.gguf": [{ store: A, size: 12669647328 - 100, mtime: day }],
          "mtp-m-Q8_0.gguf": [{ store: A, size: 465127968, mtime: 0 }, { store: B, size: 465127968, mtime: day }],
          "m-BF16-00001-of-00002.gguf": [{ store: A, size: 12 * GB, mtime: day }], "m-BF16-00002-of-00002.gguf": [{ store: B, size: 11 * GB, mtime: day }] } } });
        const h = view.html(f, state()); const q6 = rowOf(h, "Q6_K"), q8 = rowOf(h, "Q8_0"), q4 = rowOf(h, "Q4_K_M"), mtp = fileRowOf(h, "mtp-m-Q8_0.gguf");
        const title = (row) => (row.match(/data-t="hf-file-in-library" title="([^"]*)"/) || [])[1];
        return [q6.startsWith('<tr class="hfp-q is-library" data-t="hf-quant" data-t-id="Q6_K">'), q6.includes('>⟦library⟧ ⟦installed⟧ matches</span>'), title(q6), q6.includes('data-t="hf-file-delete"'),
                q8.startsWith('<tr class="hfp-q is-local"'), q8.includes('⟦installed⟧ matches</span> <span class="hfp-fresh hfp-in-lib is-differs" data-t="hf-file-in-library"'), q8.includes('>⟦library⟧ ⟦newer⟧</span>'),
                mtp.startsWith('<tr class="hfp-q is-library"'), mtp.includes(">⟦library⟧ ⟦unknown⟧ can't compare</span>") || mtp.includes(">⟦library⟧ ⟦unknown⟧ can&#39;t compare</span>"), (title(mtp) || "").split("\n")[0],
                q4.includes("hf-file-in-library"), q4.startsWith('<tr class="hfp-q" '), (title(rowOf(h, "BF16")) || "").split("\n")[0]]; })()""",
     '[true,true,"In a library: lama-caravan-models\\nMatches what is on HF\\nours: 10.0\u00a0GB · 2026-07-27\\non HF: 10.0\u00a0GB · 2026-07-27",false,true,true,true,true,true,"In a library: lama-caravan-models, second-shelf",false,true,"In a library: lama-caravan-models, second-shelf"]',
     "копии в библиотеках на строках: только в библиотеке — сиреневая строка и «📚 ✓ совпадает» с названием библиотеки и сверкой в подсказке, без 🗑; здесь и в библиотеке — метка диска и короткая «📚 ⇪», если сборка другая; спутник в двух библиотеках — обе названы, сверяется первая копия; квант, чьи части в разных библиотеках, называет обе; нигде нет — метки нет"),

    ("have_it_by_standing", "",
     r"""(() => { const A = { id: "lib-a", name: "lama-caravan-models" }, NEW = 1788790379, OLD = 1780000000;
        let n = 0; const at = (local, lib = {}) => repo({ id: `a/have-${n++}`, local: { localNames: Object.keys(local), localFiles: local, libraryFiles: lib } });
        const file = (facts) => facts.files.find((x) => x.name === "m-Q6_K.gguf"); const have = (facts, verified) => V.HfRepoView.haveIt(facts, file(facts), verified);
        const same = at({ "m-Q6_K.gguf": { size: 10 * GB, mtime: NEW } });
        const bySize = at({ "m-Q6_K.gguf": { size: 10 * GB - 5, mtime: NEW } });
        const notLoaded = catalog.repo("a/not-loaded"); notLoaded.setFiles({ files: FILES() });
        return { disk: have(same), unknown: have(at({ "m-Q6_K.gguf": { size: 10 * GB } })), noMeta: have(at({ "m-Q6_K.gguf": null })),
          bySize: have(bySize), byDate: have(at({ "m-Q6_K.gguf": { size: 10 * GB, mtime: OLD } })),
          library: have(at({}, { "m-Q6_K.gguf": [{ store: A, size: 10 * GB, mtime: NEW }] })), libraryDiffers: have(at({}, { "m-Q6_K.gguf": [{ store: A, size: 10 * GB - 5, mtime: NEW }] })),
          diskDiffersLibrarySame: have(at({ "m-Q6_K.gguf": { size: 10 * GB - 5, mtime: NEW } }, { "m-Q6_K.gguf": [{ store: A, size: 10 * GB, mtime: NEW }] })),
          nowhere: have(at({})), notLoaded: have(notLoaded),
          verifiedDiffers: have(same, { "m-Q6_K.gguf": { state: "differs" } }), verifiedSame: have(bySize, { "m-Q6_K.gguf": { state: "same" } }) }; })()""",
     '{"disk":"disk","unknown":"disk","noMeta":"disk","bySize":null,"byDate":null,"library":"library","libraryDiffers":null,"diskDiffersLibrarySame":"library",'
     '"nowhere":null,"notLoaded":null,"verifiedDiffers":null,"verifiedSame":"disk"}',
     "что у нас уже есть: копия на диске, такая же, как на HF («✓»), или та, что не с чем сверить («?»; без даты, без сведений о файле), — «disk»; "
     "другого размера или раньше по дню (⇪) — нет; то же для копии в библиотеке; на диске другая, а в библиотеке такая же — «library»; нигде, и сведения о диске "
     "ещё не пришли — нет (не знаем — не «есть»); проверка по хэшу «отличается» открывает файл такого же размера, «совпадает» закрывает файл другого размера"),

    ("shut_box_on_what_we_have", "",
     r"""(() => { const A = { id: "lib-a", name: "lama-caravan-models" };
        const f = repo({ local: { ...LOCAL(), libraryFiles: { "m-Q6_K.gguf": [{ store: A, size: 10 * GB, mtime: 1788790379 }], "m-Q8_0.gguf": [{ store: A, size: 12669647328, mtime: 1788790379 }] } } });
        const h = view.html(f, state({ picks: f.files.map((x) => x.path) }));
        const box = (row) => (row.match(/<input[^>]*>/) || [""])[0];
        const info = (row) => [box(row).includes(" disabled"), box(row).includes(" checked"), (row.match(/<td title="([^"]*)">/) || [])[1] || null];
        const bf = rowOf(h, "BF16"), pick = (path) => rowOf(view.html(f, state({ picks: [path] })), "BF16");
        return { q8: info(rowOf(h, "Q8_0")), q6: info(rowOf(h, "Q6_K")), q4: info(rowOf(h, "Q4_K_M")), bf: info(bf), bfPaths: (box(bf).match(/data-paths="([^"]*)"/) || [])[1],
          part1: info(pick("m-BF16-00001-of-00002.gguf"))[1], part2: info(pick("m-BF16-00002-of-00002.gguf"))[1],
          mm: info(fileRowOf(h, "mmproj-m-bf16.gguf")), mm2: info(fileRowOf(h, "mmproj-m-f16.gguf")),
          chosen: view.html(f, state({ picks: ["m-Q8_0.gguf"] })).includes("select a quant, and what goes with it is marked") }; })()""",
     '{"q8":[true,false,"Already on disk — delete the copy first to download it again"],"q6":[true,false,"Already in a library: lama-caravan-models — no need to download it again"],'
     '"q4":[false,true,null],"bf":[false,true,null],"bfPaths":"[&quot;m-BF16-00002-of-00002.gguf&quot;]","part1":false,"part2":true,'
     '"mm":[true,false,"Already on disk — delete the copy first to download it again"],"mm2":[false,true,null],"chosen":true}',
     "ящик закрыт (disabled), пуст и с подсказкой там, где файл уже есть: Q8_0 и mmproj на диске (у Q8_0 есть и копия в библиотеке, подсказка называет диск первым), Q6_K в библиотеке — даже если их пути лежат в выборе; открыт у Q4_K_M и второго mmproj, "
     "которых нет; у BF16 из двух частей (первая у нас такая же, вторая другого размера) он открыт, берёт только вторую и отмечен только когда выбрана она; "
     "выбранный, но уже имеющийся квант не считается выбранным (подпись «выберите квант» остаётся)"),

    ("low_groups_fold_and_open", "",
     r"""(() => { const f = repo(); const folded = view.html(f, state()); const opened = view.html(f, state({ lowOpen: new Set([3]) }));
        return [folded.includes('data-t="hf-low-toggle" data-t-id="3" aria-expanded="false"'), folded.includes("Q3_K_M</span>"), !!rowOf(folded, "Q3_K_M"),
                !!rowOf(opened, "Q3_K_M"), !!rowOf(opened, "IQ2_M"), opened.includes('data-t-id="3" aria-expanded="true"'), !!rowOf(folded, "TQ1_0")]; })()""",
     '[true,true,false,true,false,true,true]',
     "низкие группы свёрнуты и перечисляют кванты; раскрытая группа 3 бит показывает строки, 2 бит остаётся свёрнутой; группа нечитаемой битности не прячется"),

    ("a_chosen_quant_and_its_companions", "",
     r"""(() => { const f = repo({ local: LOCAL() }); const q6 = ["m-Q6_K.gguf"];
        const none = view.html(f, state()); const picked = view.html(f, state({ picks: q6 }));
        const mm = fileRowOf(picked, "mmproj-m-bf16.gguf"); const q4 = fileRowOf(picked, "mtp-m-Q4_0.gguf");
        return [rowOf(picked, "Q6_K").includes(" checked"), rowOf(none, "Q6_K").includes(" checked"), none.includes("select a quant, and what goes with it is marked"),
                picked.includes("for the selected Q6_K"), mm.includes("hfp-rec"), mm.includes("is-local"), q4.includes("hfp-rec"),
                rowOf(picked, "BF16").includes('data-paths="[&quot;m-BF16-00002-of-00002.gguf&quot;]"')]; })()""",
     '[true,false,true,true,true,true,false,true]',
     "выбранный квант (Q6_K, которого у нас нет) отмечен; без выбора — «выберите квант»; с выбором — «к выбранному Q6_K», метка на mmproj (он же на диске), не на mtp-Q4_0; "
     "у BF16 из частей, где первая часть у нас такая же, а вторая другого размера, щелчок берёт только вторую"),
    ("delete_only_what_is_on_disk", "",
     r"""(() => { const h = view.html(repo({ local: LOCAL() }), state());
        const bf = rowOf(h, "BF16"); const q6 = rowOf(h, "Q6_K"); const mm = fileRowOf(h, "mmproj-m-f16.gguf");
        return [bf.includes('data-names="[&quot;m-BF16-00001-of-00002.gguf&quot;,&quot;m-BF16-00002-of-00002.gguf&quot;]"'), bf.includes("hfp-fresh is-differs"),
                rowOf(h, "Q8_0").includes('data-t="hf-file-delete" data-t-id="m-Q8_0.gguf"'), rowOf(h, "Q8_0").includes("⟦installed⟧ matches"),
                q6.includes("hf-file-delete"), mm.includes("hf-file-delete")]; })()""",
     '[true,true,true,true,false,false]',
     "🗑 — только у файлов на диске (у квант-строки — все её части, и она «другая сборка» из-за части); у того, чего нет на диске, — ни кнопки, ни отметки"),

    ("fetch_new_beside_the_other_build_mark", "",
     r"""(() => { const L = LOCAL();
         const f = repo({ local: { localNames: [...L.localNames, "m-Q6_K.gguf"], localFiles: { ...L.localFiles,
           "mmproj-m-bf16.gguf": { size: 175115712 - 7, mtime: 1781109403 }, "m-Q6_K.gguf": { size: 10 * GB } } } });
         const h = view.html(f, state());
         const btn = (row) => (row.match(/<button[^>]*data-act="fetch-new"[^>]*>[^<]*<\/button>/) || [""])[0];
         const bf = rowOf(h, "BF16"), q8 = rowOf(h, "Q8_0"), q6 = rowOf(h, "Q6_K"), mm = fileRowOf(h, "mmproj-m-bf16.gguf"), mm2 = fileRowOf(h, "mmproj-m-f16.gguf");
         return [btn(bf).includes('data-paths="[&quot;m-BF16-00002-of-00002.gguf&quot;]"'), btn(bf).includes('data-t="hf-fetch-new"'), btn(bf).endsWith(">fetch new</button>"),
                 btn(q8), btn(q6), btn(mm).includes('data-paths="[&quot;mmproj-m-bf16.gguf&quot;]"'), btn(mm2), bf.includes("⟦newer⟧ other build")]; })()""",
     '[true,true,true,"","",true,"",true]',
     "«fetch new» рядом с «⇪ other build» (issue #266): у квант-строки кнопка берёт только её отличающиеся части (первая часть BF16 совпадает — не в списке), у файла-спутника — свой путь; совпадающая копия (Q8_0), несравнимая (Q6_K без даты) и отсутствующая на диске (второй mmproj) кнопки не дают — обновлять нечего или нечем сравнить"),

    ("checkpoint_and_no_gguf", "",
     r"""(() => { const st = { format: "BF16", totalSize: 62578656585, files: [{ name: "model-00001.safetensors", path: "model-00001.safetensors", size: 1 }] };
        const withSt = view.html(repo({ files: [], st }), state()); const empty = view.html(repo({ files: [] }), state());
        return [withSt.includes('data-t="hf-checkpoint-download"'), withSt.includes("safetensors · files: 1"), withSt.includes("58.3\u00a0GB"), withSt.includes("No GGUF files found"),
                empty.includes("No GGUF files found"), empty.includes("hf-checkpoint")]; })()""",
     '[true,true,true,false,true,false]',
     "safetensors — одна строка с форматом, числом файлов, размером и кнопкой; при нём «GGUF нет» не пишется; нет ничего — «GGUF-файлов не найдено»"),

    # Issue #441: a repository a package's table of models lists (#437) — or the table Strata's runner carries, the Qwen4 builds (#529) —
    # stands as the rows of /hf's key `table`, a row a folder: its files, their size and a button that names the folder. The format's
    # badge is the answer's (`format`); a table of listed files names none, and the row is then called by the word of its runner's field.
    # The keys of before (`ctranslate2`, `translate`), which the server sent until #438, are not read: a row stands once.
    ("a_repository_a_table_lists_stands_as_its_rows", "",
     r"""(() => { const named = (names) => names.map((name) => ({ path: name, name: name.split("/").pop(), size: 10 }));
        const parts = ["Qwen4-35B-A3B-PLE-Q4.gguf", "Qwen4-35B-A3B-Loop.safetensors", "tokenizer/tokenizer.json", "tokenizer/tokenizer_config.json",
          "tokenizer/chat_template.jinja", "tokenizer/generation_config.json"];
        const build = (word, file, size) => ({ runner: "strata", word, folder: `Qwen4-35B-A3B-Strata/strata-engine/${word}`, format: null,
          files: named([file, ...parts]), totalSize: size });
        const qwen = repo({ id: "strata-engine/Qwen4-35B-A3B-Strata", files: [], answer: { table: [
          build("compact", "Qwen4-35B-A3B-Compact.strata", 24600000000), build("balanced", "Qwen4-35B-A3B-Balanced.strata", 32400000000)] } });
        const whisperRow = { format: "CTranslate2", folder: "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default", totalSize: 1617000000,
          files: named(["model.bin", "config.json", "tokenizer.json", "vocabulary.json"]) };
        const whisper = repo({ id: "mobiuslabsgmbh/faster-whisper-large-v3-turbo", files: [],
          answer: { table: [{ runner: "whisper", word: "large-v3-turbo", ...whisperRow }], ctranslate2: whisperRow } });
        const short = repo({ id: "facebook/nllb-200-1.3B", files: [], answer: { table: [{ runner: "translate", word: "facebook/nllb-200-1.3B",
          folder: "nllb-200-1.3B/facebook/default", error: "Not one whole NLLB checkpoint: missing tokenizer_config.json" }] } });
        const before = repo({ id: "facebook/nllb-200-3.3B", files: [], answer: { translate: { format: "PyTorch", folder: "nllb-200-3.3B/facebook/default",
          totalSize: 60, files: named(["config.json", "pytorch_model.bin"]) } } });
        const rows = (h) => [...h.matchAll(/<div class="hfp-checkpoint" data-t="hf-checkpoint" data-t-id="([^"]*)">(.*?)<\/div>/g)]
          .map((m) => [m[1], m[2].replace(/<[^>]*>/g, "|").split("|").filter((x) => x.trim()),
                       (m[2].match(/data-act="checkpoint" data-kind="(\w+)" data-folder="([^"]*)"/) || []).slice(1)]);
        const q = view.html(qwen, state()), w = view.html(whisper, state()), s = view.html(short, state()), b = view.html(before, state());
        const badges = (h) => [...h.matchAll(/data-t="hf-checkpoint" data-t-id="[^"]*">(.*?)<\/div>/g)].filter((m) => m[1].includes("is-fmt")).length;
        return [rows(q), q.includes("No GGUF files found"), q.includes("null"), badges(q),
                rows(w), (w.match(/data-t="hf-checkpoint"/g) || []).length,
                s.includes('<p class="hfp-note">Not one whole NLLB checkpoint: missing tokenizer_config.json</p>'), s.includes('data-act="checkpoint"'),
                s.includes("No GGUF files found"), b.includes('data-t="hf-checkpoint"'), b.includes("No GGUF files found")]; })()""",
     json.dumps([
         [["Qwen4-35B-A3B-Strata/strata-engine/compact", ["compact · files: 7", "22.9\u00a0GB", "⟦download⟧ Download"],
           ["table", "Qwen4-35B-A3B-Strata/strata-engine/compact"]],
          ["Qwen4-35B-A3B-Strata/strata-engine/balanced", ["balanced · files: 7", "30.2\u00a0GB", "⟦download⟧ Download"],
           ["table", "Qwen4-35B-A3B-Strata/strata-engine/balanced"]]],
         False, False, 0,
         [["faster-whisper-large-v3-turbo/mobiuslabsgmbh/default", ["CTranslate2", "CTranslate2 · files: 4", "1.5\u00a0GB", "⟦download⟧ Download"],
           ["table", "faster-whisper-large-v3-turbo/mobiuslabsgmbh/default"]]], 1,
         True, False, False, False, True,
     ], ensure_ascii=False),
     "репозиторий из таблицы моделей пакета — строки ключа table (#441): у сборок Qwen4 (#529) — по строке на папку, с числом файлов, размером и "
     "кнопкой, что называет папку; формата ответ не назвал — значка нет и «null» нет, строку называет слово поля; «GGUF нет» не пишется. Строка whisper — "
     "значок формата из ответа; прежний ключ ctranslate2 рядом не рисует вторую строку. Неполный репозиторий говорит почему, без кнопки. "
     "negative: ответ только с прежним ключом translate страница больше не читает"),

    # A model that is a folder had a row with one button, «Download», wherever it lay: nothing said that it was here, and it could be deleted from
    # /models alone (issue #772).
    ("a_folder_that_is_on_the_disk_has_a_bin", "",
     r"""(() => { const files = (...names) => names.map((name) => ({ path: name, name, size: 10 })), at = (word) => `tiny-build/acme/${word}`;
        const build = (word) => ({ runner: "strata", word, folder: at(word), format: null, files: files(`${word}.strata`), totalSize: 10 });
        const there = (path, kind) => ({ path, kind, sizeBytes: 10, referencedBy: [], readBy: [] }), disk = (...folders) => ({ localNames: [], localFiles: {}, folders });
        const bins = (f, over) => [...view.html(f, state(over)).matchAll(/data-t="hf-checkpoint" data-t-id="([^"]*)">(.*?)<\/div>/g)].map(([, id, row]) => {
          const bin = row.match(/<button[^>]*data-act="delete"[^>]*>/)?.[0]; return [id, bin ? JSON.parse(bin.match(/data-names="([^"]*)"/)[1].replaceAll("&quot;", '"')) : null, !!bin?.includes(" disabled")]; });
        const tables = (local, over) => bins(repo({ id: "acme/tiny-build", files: [], answer: { table: [build("compact"), build("balanced")] }, local }), over);
        const st = { format: "BF16", totalSize: 10, files: files("model.safetensors") }, whole = (local) => bins(repo({ id: "acme/tiny", files: [], st, local }));
        return { table: tables(disk(there(at("balanced"), "table"))), going: tables(disk(there(at("balanced"), "table")), { deleting: new Set([at("balanced")]) }), nowhere: tables(disk()), before: tables({ localNames: [], localFiles: {} }),
          st: whole(disk(there("tiny/acme/BF16", "safetensors"), there("tiny/acme/F32", "safetensors"), there("tiny/acme/default", "table"))), none: whole(disk()) }; })()""",
     json.dumps({"table": [["tiny-build/acme/compact", None, False], ["tiny-build/acme/balanced", ["tiny-build/acme/balanced"], False]],
                 "going": [["tiny-build/acme/compact", None, False], ["tiny-build/acme/balanced", ["tiny-build/acme/balanced"], True]],
                 "nowhere": [["tiny-build/acme/compact", None, False], ["tiny-build/acme/balanced", None, False]],
                 "before": [["tiny-build/acme/compact", None, False], ["tiny-build/acme/balanced", None, False]],
                 "st": [["safetensors", ["tiny/acme/BF16", "tiny/acme/F32"], False]], "none": [["safetensors", None, False]]}, ensure_ascii=False),
     "модель, которая лежит папкой (issue #772): корзина стоит в строке той папки, что есть на диске, и называет её путь; у соседней сборки, которой нет, — нет; пока папку удаляют, корзина закрыта; "
     "у чекпойнта safetensors корзина называет каждую его папку и не берёт чужую; папок нет или контроллер их не назвал — корзин нет"),
    # Issue #787: a folder on the disk had a bin only in the row that downloads it. No such row, no bin: the repository no whole model by its table's rule, or its list unread.
    ("a_folder_on_the_disk_has_a_bin_where_no_row_downloads_it", "",
     r"""(() => { const at = (word) => `tiny-build/acme/${word}`, WHY = "Not the files Strata lists for its folder: missing x.strata", WAIT = "A download is writing into this folder: wait for it to end or cancel it";
        const whole = (word) => ({ runner: "strata", word, folder: at(word), format: null, files: [{ path: "a", name: "a", size: 10 }], totalSize: 10 }), broken = (word) => ({ runner: "strata", word, folder: at(word), error: WHY });
        const there = (word, more = {}) => ({ path: at(word), kind: "table", sizeBytes: 3 * GB, referencedBy: [], readBy: [], ...more }), disk = (...folders) => ({ localNames: [], localFiles: {}, folders });
        const text = (html) => html.replace(/<button[^>]*data-act="delete"[^>]*data-names="([^"]*)"[^>]*title="([^"]*)"[^>]*?( disabled)?>[^<]*<\/button>/g, (_, names, title, off) => `[bin ${JSON.parse(names.replaceAll("&quot;", '"'))}${off ? " off" : ""}${title === WAIT ? " waits" : ""}]`)
          .replace(/<[^>]*>/g, "|").split("|").map((word) => word.trim()).filter(Boolean);
        const body = (local, table, over) => { const html = view.html(repo({ id: "acme/tiny-build", files: [], answer: { table }, local }), state(over)); return text(html.slice(html.indexOf('<div class="hfp-repo-body">'))); };
        const unread = (local) => { const facts = repo({ id: "acme/tiny-build", files: [], local }); facts.files = facts.meta = null; const html = view.html(facts, state({ error: "HTTP Error 503" })); return text(html.slice(html.indexOf('<div class="hfp-error">'))); };
        return { broken: body(disk(there("compact")), [broken("compact")]), second: body(disk(there("balanced")), [whole("compact"), broken("balanced")]), away: body(disk(), [broken("compact")]),
          linked: body(disk(there("compact", { linkedFrom: ["other/acme/x"] })), [broken("compact")]), before: body({ localNames: [], localFiles: {} }, [broken("compact")]),
          going: body(disk(there("compact")), [broken("compact")], { deleting: new Set([at("compact")]) }), landing: body(disk(there("compact")), [broken("compact")], { landing: (path) => path === at("compact") }),
          whole: body(disk(there("compact")), [whole("compact")]), unread: unread(disk(there("compact"), there("balanced"))), unreadAway: unread(disk()) }; })()""",
     json.dumps({"broken": [WHY_FILES, "On disk: tiny-build/acme/compact", "3.0\u00a0GB", "[bin tiny-build/acme/compact]"],
                 "second": ["compact · files: 1", "1\u00a0MB", "⟦download⟧ Download", WHY_FILES, "On disk: tiny-build/acme/balanced", "3.0\u00a0GB", "[bin tiny-build/acme/balanced]"],
                 "away": [WHY_FILES], "linked": [WHY_FILES], "before": [WHY_FILES],
                 "going": [WHY_FILES, "On disk: tiny-build/acme/compact", "3.0\u00a0GB", "[bin tiny-build/acme/compact off]"],
                 "landing": [WHY_FILES, "On disk: tiny-build/acme/compact", "3.0\u00a0GB", "[bin tiny-build/acme/compact waits]"],
                 "whole": ["compact · files: 1", "1\u00a0MB", "[bin tiny-build/acme/compact]", "⟦download⟧ Download"],
                 "unread": ["HTTP Error 503", "On disk: tiny-build/acme/compact", "3.0\u00a0GB", "[bin tiny-build/acme/compact]", "On disk: tiny-build/acme/balanced", "3.0\u00a0GB", "[bin tiny-build/acme/balanced]"],
                 "unreadAway": ["HTTP Error 503"]}, ensure_ascii=False),
     "Б18 (#787): папка модели лежит на диске, а строки, которая её качает, нет — у папки своя строка с путём, размером и корзиной. Репозиторий не цел по правилу таблицы — под словами отказа; цел один ряд из двух — "
     "у второй папки; список файлов не прочитан вовсе — под ошибкой, у каждой папки. Negative: папки на диске нет, в неё ведёт ссылка другой модели или контроллер папок не назвал — строки нет; строка, которая качает папку, "
     "держит корзину сама, и второй строки у папки нет; идёт удаление или загрузка в папку — корзина закрыта, как у остальных"),
    ("the_bin_of_a_folder_a_download_writes_into_is_off_and_says_why", "",
     r"""(() => { const at = (word) => `tiny/acme/${word}`, there = (word) => ({ path: at(word), kind: "safetensors", sizeBytes: 10, referencedBy: [], readBy: [] });
        const st = { format: "BF16", totalSize: 10, files: [{ path: "model.safetensors", name: "model.safetensors", size: 10 }] };
        const f = repo({ id: "acme/tiny", files: [], st, local: { localNames: [], localFiles: {}, folders: [there("BF16"), there("F32")] } });
        const bin = (over) => { const [tag] = view.html(f, state(over)).match(/<button[^>]*data-act="delete"[^>]*>/); const says = (name) => tag.match(new RegExp(` ${name}="([^"]*)"`))?.[1] ?? null;
          return [says("title"), says("aria-label"), says("aria-disabled"), / disabled/.test(tag)]; };
        return { free: bin({ landing: () => false }), landing: bin({ landing: (path) => path === at("F32") }), going: bin({ landing: () => true, deleting: new Set([at("BF16")]) })[3], unsaid: bin()[2] }; })()""",
     json.dumps({"free": ["Delete: tiny/acme/BF16, tiny/acme/F32", "Delete: tiny/acme/BF16, tiny/acme/F32", None, False],
                 "landing": ["A download is writing into this folder: wait for it to end or cancel it",
                             "Delete: tiny/acme/BF16, tiny/acme/F32. A download is writing into this folder: wait for it to end or cancel it", "true", False],
                 "going": True, "unsaid": None}, ensure_ascii=False),
     "корзина папки называет путь папки (issue #772); в одну из папок строки идёт загрузка — корзина закрыта, подсказка говорит почему, а слышно и папку, и причину; она остаётся под клавишей Tab "
     "(`aria-disabled`, а не `disabled`), чтобы причину можно было узнать и без мыши; идёт удаление — закрыта совсем"),

    ("verify_button_for_a_checkpoint_on_disk", "",
     r"""(() => { const st = { format: "BF16", totalSize: 100, files: [{ name: "m.safetensors", path: "m.safetensors", size: 100 }] };
        const html = (local, over = {}) => view.html(repo({ files: [], st, local: { localNames: [], localFiles: {}, ...local } }), state(over));
        return [html({ checkpointFolders: [] }).includes('data-t="hf-verify"'), html({ checkpointFolders: ["BF16"] }).includes('data-t="hf-verify"'),
                html({}).includes('data-t="hf-verify"'), html({ checkpointFolders: ["BF16"] }, { verify: { running: true, pct: 5 } }).includes("Verifying… 5%")]; })()""",
     '[false,true,false,true]',
     "кнопка проверки у репозитория с одним чекпойнтом: без папки на диске её нет, с папкой есть (раньше была только при GGUF-файлах), ответ без поля — как без папок; идёт проверка — процент"),

    ("a_checkpoint_copy_after_a_verify", "",
     r"""(() => { const copy = (summary, files = {}) => ({ folder: "Cosmos-Reason2-2B/nvidia/BF16", files,
          summary: { files: 10, pending: 0, same: 0, differs: 0, "wrong-size": 0, missing: 0, "size-only": 0, unreadable: 0, ...summary } });
        const show = (c) => { const k = V.HfRepoView.copyCheck(c); return k && [k.label, k.state, k.parts.map((p) => p.text)]; };
        return [show(copy({ same: 10 })), show(copy({ same: 9, "size-only": 1 })), show(copy({ same: 7, missing: 2, "wrong-size": 1 })),
                show(copy({ same: 8, unreadable: 2 })), show(copy({ same: 9, differs: 1 })), show(copy({ same: 3, pending: 7 })), show(copy({ files: 0 })), show(null),
                show(copy({ same: 9, "size-only": 1, missing: 0 }, {})), show(copy({ same: 9, missing: 1 })), show(copy({ same: 9, "wrong-size": 1 }))]; })()""",
     json.dumps([
         ["BF16", "same", ["files verified by hash: 10 of 10"]],
         ["BF16", "unknown", ["files verified by hash: 9 of 10", "1 by size only — HF gives no hash"]],
         ["BF16", "size", ["files verified by hash: 7 of 10", "1 of the wrong size", "2 missing"]],
         ["BF16", "unknown", ["files verified by hash: 8 of 10", "2 unreadable"]],
         ["BF16", "size", ["files verified by hash: 9 of 10", "differ from HF: 1"]],
         None, None, None,
         ["BF16", "unknown", ["files verified by hash: 9 of 10", "1 by size only — HF gives no hash"]],
         ["BF16", "size", ["files verified by hash: 9 of 10", "1 missing"]],
         ["BF16", "size", ["files verified by hash: 9 of 10", "1 of the wrong size"]],
     ], ensure_ascii=False),
     "итог по копии чекпойнта: всё сошлось по хешу — ✓; не то, что у HF (другие байты, размер, нет файла) — ⇪ и счёт каждого; сверка только по размеру или нечитаемое — «?», а не ✓ (размер совпал — это не совпадение); копия ещё читается, ничего не запланировано или нет ответа — ничего не говорим"),

    ("a_checkpoint_line_after_a_verify", "",
     r"""(() => { const st = { format: "SAFETENSORS", totalSize: 100, files: [{ name: "m.safetensors", path: "m.safetensors", size: 100 }] };
        const sum = (over) => ({ files: 10, pending: 0, same: 0, differs: 0, "wrong-size": 0, missing: 0, "size-only": 0, unreadable: 0, ...over });
        const gated = { folder: "Cosmos-Reason2-2B/nvidia/BF16", files: { "model.safetensors": { state: "size-only", hash: "hidden" } }, summary: sum({ same: 9, "size-only": 1 }) };
        const shards = {}; for (let i = 0; i < 30; i++) shards[`shard-${String(i).padStart(2, "0")}.safetensors`] = { state: "missing" };
        const broken = { folder: "Big-70B/acme/FP8", files: shards, summary: sum({ files: 40, same: 10, missing: 30 }) };
        const half = { folder: "Half-1B/acme/BF16", files: {}, summary: sum({ same: 3, pending: 7 }) };
        const f = repo({ files: [], st });
        const line = (copies) => { const h = view.html(f, state({ verifiedCheckpoints: copies })); return (h.match(/<p class="hfp-note" data-t="hf-checkpoint-verified"[^>]*>.*?<\/p>/g) || []); };
        const one = line([gated]); const big = line([broken]); const title = (big[0].match(/title="([^"]*)"/) || [])[1];
        return [one, big.length, big[0].length < 700, title.split("\n").length, (title.match(/shard-/g) || []).length, title.endsWith(", …"),
                line([gated, broken]).length, line([half]), line([]), view.html(f, state()).includes("hf-checkpoint-verified"), view.html(f, state()).includes('data-t="hf-checkpoint"'),
                view.html(f, state({ verifiedCheckpoints: [gated] })).includes('data-act="checkpoint"')]; })()""",
     json.dumps([
         ['<p class="hfp-note" data-t="hf-checkpoint-verified" data-t-id="Cosmos-Reason2-2B/nvidia/BF16" '
          'title="Cosmos-Reason2-2B/nvidia/BF16\n1 by size only — HF gives no hash: model.safetensors">'
          '<span class="hfp-fresh is-unknown is-verified">⟦unknown⟧</span> BF16 · files verified by hash: 9 of 10 · 1 by size only — HF gives no hash</p>'],
         1, True, 2, 8, True, 2, [], [], False, True, True,
     ], ensure_ascii=False),
     "строка после проверки: одна на копию, не строка на файл — метка, название папки, счёты через «·»; имена файлов в подсказке (до восьми и «…»), а не на странице; копия, которая ещё читается, строки не даёт; без проверки строки нет, а сама строка чекпойнта и её кнопка остаются"),

    ("tree_and_other_files_cards", "",
     r"""(() => { const tree = { base: "google/gemma-4-12B-it", quantizations: [{ id: "x/q1", format: "GGUF", downloads: 73, likes: 0 }], siblings: [{ id: "y/s1", format: "NVFP4", downloads: 1635415, likes: 566 }] };
        const other = [{ name: "README.md", size: 13722 }, { name: ".gitattributes", size: 3410 }];
        const f = repo({ tree, other }); const closed = view.html(f, state()); const open = view.html(f, state({ treeOpen: true, otherOpen: true }));
        return [closed.includes('data-t="hf-tree-toggle" aria-expanded="false"'), closed.includes("hf-tree-repo"), closed.includes("README.md"),
                open.includes('data-act="open-repo" data-repo="y/s1"'), open.includes("Other quants of google/gemma-4-12B-it · 1"), open.includes("⟦downloads⟧ 1.6M · ⟦like-count⟧ 566"),
                open.includes("README.md"), closed.includes("Other files <span class=\"hfp-muted\">· 2 · 1\u00a0MB")]; })()""",
     '[true,false,false,true,true,true,true,true]',
     "дерево модели и прочие файлы — свёрнутые карточки; раскрытые показывают версии, кванты базы (клик открывает репозиторий) и файлы; в заголовке — счёт и размер"),

    ("weights_of_another_format_stand_open_with_a_box_each", "",
     r"""(() => { const weights = [{ name: "imatrix_unsloth.gguf_file", path: "imatrix_unsloth.gguf_file", size: 389173984 },
                                  { name: "Qwen4-35B-A3B-engram-BF16.gguf_file", path: "engram/Qwen4-35B-A3B-engram-BF16.gguf_file", size: 40960917696 }];
        const f = repo({ weights, other: [{ name: "LICENSE", size: 11544 }] });
        const h = view.html(f, state({ picks: ["engram/Qwen4-35B-A3B-engram-BF16.gguf_file"] }));
        const row = (path) => rowAt(h, `data-t="hf-other-weight" data-t-id="${path}"`);
        const bf = row("engram/Qwen4-35B-A3B-engram-BF16.gguf_file"), im = row("imatrix_unsloth.gguf_file");
        return [h.includes('<div class="hfp-sect" data-t="hf-other-weights"><span>Weights the caravan does not read</span><em>· 2 · 38.5\u00a0GB</em></div>'),
                bf.startsWith('<tr class="hfp-q is-picked"'), bf.includes('data-act="pick" data-paths="[&quot;engram/Qwen4-35B-A3B-engram-BF16.gguf_file&quot;]"'),
                bf.includes(" checked"), bf.includes('title="engram/Qwen4-35B-A3B-engram-BF16.gguf_file">Qwen4-35B-A3B-engram-BF16.gguf_file</td>'), bf.includes(">38.1\u00a0GB<"),
                im.startsWith('<tr class="hfp-q"'), im.includes(" checked"), im.includes(">371\u00a0MB<"), h.indexOf(im) < h.indexOf(bf),
                h.includes("Downloaded as they are into gemma-4-12B-it-GGUF/bartowski/default/."),
                (bf + im).includes("hfp-fresh"), (bf + im).includes('data-act="delete"'),
                h.indexOf('data-t="hf-other-weights"') < h.indexOf('data-t="hf-other-toggle"'), h.includes('Other files <span class="hfp-muted">· 1 · 1\u00a0MB'),
                view.html(repo({ id: "a/b" }), state()).includes("hf-other-weights")]; })()""",
     '[true,true,true,true,true,true,true,false,true,true,true,false,false,true,true,false]',
     "issue #483: веса другого формата (здесь .gguf_file из живого репозитория) — открытый раздел, не свёрнутая серая карточка: у каждого галочка, "
     "выбранный отмечен, порядок — серверный, в заголовке счёт и размер; под таблицей — куда они лягут (папка самой загрузки) и что караван их "
     "не читает; столбца «что у нас» нет — страница их на диске не ищет, пустой столбец читался бы как «нет»; прочие файлы — по-прежнему "
     "в своей карточке ниже; нет весов — нет и раздела"),
]


if __name__ == "__main__":
    sys.exit(run("js hf-repo-view", ".probe_js_hf_repo_view.tmp.mjs", PREAMBLE, PINS))
