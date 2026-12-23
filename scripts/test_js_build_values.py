#!/usr/bin/env python3
"""Snapshot of static/js/build-values.js — the values of a build by alias, as the build form reads, writes and shows them (#650 step 4).

A build on values keeps its values by alias ID (#651 step 5). A build still on its fields keeps the value of an alias only in the fields
of the role the alias holds on the engine ID (#651 step 5.4c, the remainder's R0: the role is the one link between a field and an
alias): the fields the engine's registry row keeps that role in (`roleFields`). The page reads no `aliasFields` (the controller's word
until 5.5, `check_front_dictionary_reads.py`). The controller translates saved fields into values the one way it does (FieldsToValues),
and for the aliases that hold a role the two must say one thing, or the form would show one build and save another:
contract/build_values.json is the controller's half — the translation of made-up builds of four engine IDs, the fields written for their
values (which it reads back as the same values), and its verdicts on values against templates (rust/crates/admin/tests/contract.rs).

Held here:
  1. The form reads the fields of each build's roles as the controller's translation reads them: the same values, and the same aliases
     refused. An alias that holds no role keeps its value in no field, whatever the controller's `aliasFields` say.
  2. The form writes for a role the fields the controller wrote for it: saving the form gives the values the translation reads.
  3. A value against a template: the controller's verdict, case by case.
  4. The model's advice goes to the one alias whose command writes its flags; an advice no alias writes, or two do, is named — the
     same answers as the controller's twin (`AdvicePlaces`) gives the cases of the table's `advice` (#651). The advice the form writes by
     itself into a build on fields (`AdviceWrites`) goes into the fields of the role its alias holds; a draft's depth and a window's YaRN,
     whose aliases hold none, are named and not written.
  5. A row says what its command writes for its value, or nothing and why; the line's words are coloured by their source.

Run: python3 scripts/test_js_build_values.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _js_pins import run  # noqa: E402

TABLE = Contract.table("build_values")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { AliasCatalog } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-catalog.js").href);
const { AdviceWrites, AliasLineWords, AliasValueCheck, BuildAliasValues, BuildDraft, BuildLineSources, BuildValueFields,
  ModelAdvicePlaces, PlannedBuild } = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
const { CellLines } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-lines.js").href);
const { AliasRoles } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-roles.js").href);
const TABLE = """ + json.dumps(TABLE) + r""";
// The roles of the table's aliases and the alias that holds each, as GET /api/aliases says them (`roles`).
const ROLES = TABLE.aliases.filter((alias) => alias.role).map((alias) => ({ id: alias.role, holder: alias.id }));
// The answer of GET /api/aliases the table stands for: its groups, its aliases with their dictionary IDs and roles, and its engine IDs
// with the `aliasFields` the controller still says until 5.5 — which the page reads no more (#651 step 5.4c, R0).
const catalogOf = (aliases = TABLE.aliases) => new AliasCatalog({ groups: TABLE.groups, aliases, roles: ROLES, unread: 0,
  engineIds: TABLE.engineIds.map((row) => ({ ...row, aliasFields: TABLE.aliasFields[row.number] })) });
const CATALOG = catalogOf();
// The registry rows of /api/state as the controller says them (contract/controller.json): the fields each engine keeps a role in.
const RUNNERS = """ + json.dumps(Contract.table("controller")["runners"]) + r""";
// The registry row of the engine of engine ID `number`; null for an ID the table does not name.
const runnerOf = (number) => RUNNERS.find((row) => row.id === TABLE.engineIds.find((one) => one.number === number)?.engine) || null;
// Whether alias `id` of the table holds a role, and an object of values by alias ID cut to the aliases that hold one.
const holdsRole = (id) => !!TABLE.aliases.find((alias) => alias.id === id)?.role;
const ofRoles = (object) => Object.fromEntries(Object.entries(object).filter(([id]) => holdsRole(id)));
// The alias IDs a refusal of the controller names: «Name (id): …».
const refusedIds = (refused) => refused.map((why) => /\(([^()]+)\): /.exec(why)?.[1]).filter(Boolean).sort();
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const sorted = (object) => Object.fromEntries(Object.entries(object).sort(([a], [b]) => a.localeCompare(b)));
const reset = () => { CellLines.WAIT = 0; };
// The macrotask after every microtask queued: an asking of CellLines, with no wait before it (`reset`), is answered by then. The harness unrefs a page's timers
// (_js_globals.mjs); this one is the probe's own wait, and keeps node alive until it fires.
const settled = () => new Promise((done) => { setTimeout(done, 0).ref?.(); });
// A plan's Start on the machine's map (#651 step 5, the coordinator's letter of 2026-12-13): a build of llama.cpp's line on engine ID E1,
// which starts from alias commands, and a build of an engine that starts by its fields on E9. The aliases hold the roles a plan of the
// map writes; none holds the primary card's.
const MAP_ALIAS = (id, template, command) => ({ id, name: id, group: "g", place: 1, template, commands: { E1: command } });
// The answer of GET /api/aliases.
const MAP_DATA = { groups: [{ id: "g", label: "G" }], unread: 0,
  aliases: [MAP_ALIAS("u-window", { type: "number", integer: true, min: 0 }, { words: ["--ctx-size", "{v}"] }),
            MAP_ALIAS("kv-on", { type: "boolean" }, { on: [], off: ["--no-kv-offload"] }),
            MAP_ALIAS("split-mode", { type: "list" }, { words: ["--split-mode", "{v}"], choices: ["layer", "row", "tensor", "none"] }),
            MAP_ALIAS("split-parts", { type: "text" }, { words: ["--tensor-split", "{v}"] }),
            MAP_ALIAS("experts", { type: "number", integer: true, min: 0 }, { words: ["--n-cpu-moe", "{v}"] }),
            MAP_ALIAS("all-experts", { type: "boolean" }, { on: ["--cpu-moe"], off: [] }),
            MAP_ALIAS("temperature", { type: "number", min: 0, max: 2 }, { words: ["--temp", "{v}"] })],
  roles: [{ id: "context", holder: "u-window" }, { id: "kv-offload", holder: "kv-on" }, { id: "gpu-split-mode", holder: "split-mode" },
          { id: "gpu-split-proportions", holder: "split-parts" }, { id: "expert-layers-in-ram", holder: "experts" },
          { id: "all-experts-in-ram", holder: "all-experts" }, { id: "primary-gpu", holder: null }],
  engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }, { number: "E9", engine: "translate", fromCommands: false }] };
const MAP_CATALOG = new AliasCatalog(MAP_DATA);
// llama.cpp's registry row, the fields it keeps the roles in as the controller names them (`roleFields`).
const MAP_ROW = { id: "llama-server", roleFields: { context: ["CTX_SIZE"], "kv-offload": ["KV_OFFLOAD"], "gpu-split-mode": ["SPLIT_MODE"],
  "gpu-split-proportions": ["TENSOR_SPLIT"], "expert-layers-in-ram": ["N_CPU_MOE"], "all-experts-in-ram": ["CPU_MOE"], "primary-gpu": ["MAIN_GPU"],
  threads: ["THREADS"] } };
// The board's row of a build on values: its fields — the window of 8192 its move left for the way back —, the role words the controller
// laid on them, and its values: a window of 16384, the split by layers, 8 expert layers in RAM.
const MAP_ON_VALUES = { cellId: "c22020", engineId: "E1",
  slotConfig: { RUNNER: "llama-server", MODEL_FILE: "m.gguf", CTX_SIZE: "8192", SPLIT_MODE: "layer", N_CPU_MOE: "8", DEVICE: "CUDA0",
                N_GPU_LAYERS: "auto", PLACE_THREADS: "1", [AliasRoles.KEY]: { context: "16384", "gpu-split-mode": "layer", "expert-layers-in-ram": "8" } },
  slotValues: { "u-window": "16384", "split-mode": "layer", experts: "8", temperature: "0.7" } };
// A move onto card 1 as LlamaMove lays one with the experts kept (machine-plan.js): the place's fields, the cache on the cards.
const MAP_MOVE = { N_GPU_LAYERS: "auto", DEVICE: "CUDA1", MAIN_GPU: "1", PLACE_THREADS: "1", KV_OFFLOAD: "1", N_CPU_MOE: "8", CPU_MOE: "0",
  FIT: "0", SPLIT_MODE: "", TENSOR_SPLIT: "", FIT_TARGET: "" };
const mapBuild = (server, extra = {}) => PlannedBuild.of({ server, row: MAP_ROW, catalog: MAP_CATALOG, cell: "gemma", ...extra });
const laidOrWhy = (build, fields) => { try { return build.laid(fields); } catch (error) { return { threw: String(error.message) }; } };
"""

PINS = [
    ("the_form_reads_the_fields_of_the_roles_as_the_controller_translates_them", "",
     r"""(() => {
       const wrong = [];
       for (const build of TABLE.builds) {
         const read = new BuildValueFields(CATALOG, build.engineId, runnerOf(build.engineId)).read(build.fields);
         if (!same(sorted(read.values), sorted(ofRoles(build.values)))) wrong.push(`${build.say}: values ${JSON.stringify(read.values)}`);
         const refused = refusedIds(build.refused).filter(holdsRole);
         if (!same(Object.keys(read.refused).sort(), refused)) wrong.push(`${build.say}: refused ${Object.keys(read.refused)}`);
       }
       const said = TABLE.builds.map((build) => Object.keys(ofRoles(build.values)).length);
       const left = [...new Set(TABLE.builds.flatMap((build) => Object.keys(build.values).filter((id) => !holdsRole(id))))].sort();
       return [wrong, TABLE.builds.length, said.filter((n) => n > 0).length,
               TABLE.builds.filter((build) => refusedIds(build.refused).some(holdsRole)).length, left];
     })()""",
     '[[],7,5,2,["context-shift","prompt-cache","temperature","top-k","top-p","warmup"]]',
     "форма читает поля ролей сборки так же, как перевод контроллера: те же значения и те же алиасы с отказом (R0: роль — "
     "единственная связь поля и алиаса); negative: значения алиасов без роли (температура, top-p, warmup…) форма из полей не "
     "читает, хотя контроллер их переводит; счёт сборок (7, у 5 есть значения ролей, у 2 есть отказы ролей) ловит пустую "
     "таблицу и сравнение, которое ничего не сравнило"),

    ("saving_the_form_gives_the_values_the_translation_reads", "",
     r"""(() => {
       const wrong = [];
       for (const build of TABLE.builds) {
         const fields = new BuildValueFields(CATALOG, build.engineId, runnerOf(build.engineId));
         const values = ofRoles(build.values);
         const written = {};
         for (const [id, value] of Object.entries(values)) Object.assign(written, fields.write(id, value));
         // The controller's word for the fields of those aliases (`aliasFields`), not the page's own: the two name the same fields.
         const named = new Set(Object.keys(values).flatMap((id) => TABLE.aliasFields[build.engineId][id] || []));
         const expected = Object.fromEntries(Object.entries(build.written).filter(([field]) => named.has(field)));
         if (!same(sorted(written), sorted(expected))) wrong.push(`${build.say}: ${JSON.stringify(written)}`);
         const again = fields.read(written);
         if (!same(sorted(again.values), sorted(values)) || Object.keys(again.refused).length) wrong.push(`${build.say}: read back`);
       }
       const off = new BuildValueFields(CATALOG, "E1", runnerOf("E1"));
       return [wrong, off.write("context", ""), off.write("flash-attention", false), off.write("lora-adapter", "a.gguf"),
               off.write("temperature", "0.7")];
     })()""",
     '[[],{"CTX_SIZE":""},{"ENABLE_FLASH_ATTN":"0"},null,null]',
     "поля, которые форма пишет для значения роли, — те же, что контроллер назвал для её держателя и прочитал как то же значение: "
     "сохранение формы даёт значения перевода полей; negative: пустое значение пишет пустое поле (поле не задано), «выкл» пишет "
     "\"0\"; алиас, чьё значение не держит ни одно поле (у llama.cpp --lora), ничего не пишет; алиас без роли (температура) "
     "ничего не пишет, хотя контроллер называет ему поле TEMPERATURE (R0)"),

    ("a_value_against_a_template_is_the_controller_s_verdict", "",
     r"""(() => {
       const wrong = TABLE.checks.filter((row) => (AliasValueCheck.refusal(row.template, row.value, row.choices ?? null) === null) !== row.ok)
         .map((row) => JSON.stringify(row.value));
       return [wrong, TABLE.checks.length, TABLE.checks.filter((row) => row.ok).length];
     })()""",
     "[[],24,10]",
     "шаблон берёт значение тогда же, когда его берёт контроллер (template.rs check_value): целые, границы, «8.0» и «1e3» не целые, "
     "список, файл, текст до 160 знаков; negative: счёт случаев и принятых ловит пустую таблицу"),

    ("the_fields_an_alias_reads_are_the_fields_of_the_role_it_holds", "",
     r"""(() => {
       const e1 = new BuildValueFields(CATALOG, "E1", runnerOf("E1"));
       // The controller's `aliasFields` say another field for the window: the page reads the role's fields all the same.
       const other = new AliasCatalog({ groups: TABLE.groups, aliases: TABLE.aliases, roles: ROLES, unread: 0,
         engineIds: TABLE.engineIds.map((row) => ({ ...row, aliasFields: { ...TABLE.aliasFields[row.number], context: ["WRONG"] } })) });
       // The window's holder with no command on E1: no alias holds the role there, and its field is no alias's.
       const away = catalogOf(TABLE.aliases.map((alias) => alias.id !== "context" ? alias
         : { ...alias, commands: Object.fromEntries(Object.entries(alias.commands).filter(([id]) => id !== "E1")) }));
       return [e1.fieldsOf("kv-cache"), e1.fieldsOf("all-experts-in-ram"), e1.fieldsOf("expert-layers-in-ram"), e1.fieldsOf("lora-adapter"),
               e1.fieldsOf("temperature"), TABLE.aliasFields.E1.temperature,
               e1.carried.has("CTX_SIZE"), e1.carried.has("TEMPERATURE"), e1.carried.has("API_KEY"), e1.carried.has("EXTRA_ARGS"),
               e1.aliases.length, e1.fieldsOf("draft-device"), new BuildValueFields(CATALOG, "E9", null).aliases.length,
               new BuildValueFields(other, "E1", runnerOf("E1")).fieldsOf("context"), new BuildValueFields(CATALOG, "E1", null).fieldsOf("context"),
               new BuildValueFields(away, "E1", runnerOf("E1")).carried.has("CTX_SIZE"), new BuildValueFields(CATALOG, "E2", runnerOf("E2")).fieldsOf("context"),
               new BuildValueFields(away, "E1", runnerOf("E1")).fieldsOf("context")];
     })()""",
     '[["CACHE_TYPE_K","CACHE_TYPE_V"],["CPU_MOE"],["N_CPU_MOE"],null,null,["TEMPERATURE"],true,false,false,false,78,null,0,'
     '["CTX_SIZE"],null,false,["MAX_MODEL_LEN"],null]',
     "поля алиаса — поля роли, которую он держит на айдишнике, по строке реестра движка (roleFields, R0): пара KV, пара экспертов "
     "делит носитель, окно vLLM — его поле; у алиаса без поля полей нет (null), а не пустой список; negative: алиас без роли "
     "(температура) полей не держит, хотя контроллер называет TEMPERATURE; aliasFields контроллера страница не читает (окно — "
     "CTX_SIZE, а не WRONG); без строки реестра — ни одного поля; держатель окна без команды на E1 поля окна не держит — ни "
     "в общем списке, ни на прямой вопрос (fieldsOf null: роль держат на айдишнике, а не в каталоге); поля сборки и свои слова — "
     "не поля алиасов; у айдишника без команд алиасов нет строк"),

    ("the_advice_goes_to_the_one_alias_by_flag", "",
     r"""(() => {
       const e1 = new BuildValueFields(CATALOG, "E1");
       const advice = [["--temp", "0.7"], ["--top-p", "0.8"], ["--cache-type-k", "q8_0"], ["--cache-type-v", "q8_0"], ["--flash-attn", "on"],
                       ["--predict", "-1"], ["--made-up", "1"]];
       const placed = new ModelAdvicePlaces(advice, e1);
       const twice = catalogOf([...TABLE.aliases, { ...TABLE.aliases.find((alias) => alias.id === "temperature"), id: "temp-again", name: "Temp again" }]);
       const many = new ModelAdvicePlaces([["--temp", "0.7"]], new BuildValueFields(twice, "E1"));
       const split = new ModelAdvicePlaces([["--cache-type-k", "q8_0"], ["--cache-type-v", "f16"]], e1);
       return [sorted(placed.byAlias), placed.unplaced, many.byAlias, many.unplaced.map((one) => one.why),
               split.byAlias, split.unplaced.map((one) => one.flag), new ModelAdvicePlaces(undefined, e1).count];
     })()""",
     '[{"flash-attention":true,"kv-cache":"q8_0","response-length":"-1","temperature":"0.7","top-p":"0.8"},'
     '[{"words":["--made-up","1"],"why":"none","flag":"--made-up"}],{},["many"],{},["--cache-type-k","--cache-type-v"],0]',
     "совет модели ложится в алиас, чья команда пишет тот же флаг: число после флага, пара KV одним значением, переключатель по "
     "словам «вкл», «-1» — значение, а не флаг; совет без алиаса назван; negative: два алиаса с одним флагом — совет не записан и "
     "назван; пара KV с разными словами не ложится в один алиас; нет совета — нет советов"),

    ("the_page_places_an_advice_where_the_controller_places_it", "",
     r"""(() => {
       const wrong = [];
       for (const one of TABLE.advice) {
         let aliases = TABLE.aliases;
         if (one.twice) {
           const alias = aliases.find((row) => row.id === one.twice);
           aliases = [...aliases, { ...alias, id: `${one.twice}-again`, name: `${alias.name} again` }];
         }
         const places = new ModelAdvicePlaces(one.advice, new BuildValueFields(catalogOf(aliases), one.engineId));
         if (!same(sorted(places.byAlias), sorted(one.placed))) wrong.push(`${one.say}: placed ${JSON.stringify(places.byAlias)}`);
         if (!same(places.unplaced, one.unplaced)) wrong.push(`${one.say}: unplaced ${JSON.stringify(places.unplaced)}`);
       }
       return [wrong, TABLE.advice.length, TABLE.advice.filter((one) => one.unplaced.length).length];
     })()""",
     "[[],8,6]",
     "одно правило совета у двух близнецов (#651): страница кладёт совет в те же алиасы и называет то же непомещённое, в том же "
     "порядке, что сервер (AdvicePlaces) на случаях contract/build_values.json `advice` — модель и семейство, эмбеддинг, YaRN, "
     "выключенный переключатель, шаблон, пара KV, два алиаса на флаг, айдишник другого движка; negative: счёт случаев ловит пустую "
     "таблицу, счёт случаев с непомещённым — таблицу без отказов"),

    ("the_form_writes_an_advice_into_the_fields_of_the_role_its_alias_holds", "",
     r"""(() => {
       const e1 = new BuildValueFields(CATALOG, "E1", runnerOf("E1"));
       const kv = new AdviceWrites([["--cache-type-k", "q8_0"], ["--cache-type-v", "q8_0"]], e1);
       const held = { CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0" };
       // A draft's depth and a window's YaRN: the rule places each on its alias, and no alias of the three holds a role (R0).
       const depth = new AdviceWrites([["--spec-draft-n-max", "15"]], e1);
       const yarn = new AdviceWrites([["--rope-scaling", "yarn"], ["--rope-scale", "4"], ["--yarn-orig-ctx", "32768"]], e1);
       const unread = new AdviceWrites([["--spec-draft-n-max", "15"]], null);
       const refused = new AdviceWrites([["--cache-type-k", "q9"], ["--cache-type-v", "q9"], ["--made-up", "1"]], e1);
       return [kv.writes, kv.values, kv.unplaced, kv.heldIn(held), kv.heldIn({ ...held, CACHE_TYPE_V: "f16" }), new AdviceWrites([], e1).heldIn(held),
               depth.writes, depth.values, yarn.writes, yarn.unplaced.map((one) => [one.why, ...one.aliases]),
               yarn.heldIn({ ROPE_SCALING: "yarn", ROPE_SCALE: "4", YARN_ORIG_CTX: "32768" }), unread.writes, unread.unplaced,
               refused.unplaced.map((one) => one.why), [unread, depth, refused].flatMap((one) => one.unplaced).map((one) => AdviceWrites.said(one, "E1"))];
     })()""",
     '[{"CACHE_TYPE_K":"q8_0","CACHE_TYPE_V":"q8_0"},{"kv-cache":"q8_0"},[],true,false,false,{},{},{},'
     '[["unheld","RoPE scaling method"],["unheld","RoPE context factor"],["unheld","YaRN original context, tokens"]],false,'
     '{},[{"words":["--spec-draft-n-max","15"],"why":"unread"}],["template","none"],'
     '["--spec-draft-n-max 15 — the aliases are not read yet.",'
     '"--spec-draft-n-max 15 — no field of the assembly keeps the value of Draft tokens per step: only an assembly on values keeps it '
     '(“Put the assembly onto these values” in “Settings”).",'
     '"--cache-type-k q9 --cache-type-v q9 — the template of KV cache type does not take this value.","--made-up 1 — no alias on E1 has the flag --made-up."]]',
     "совет, который форма пишет сама в сборку на полях (#651), ложится в поля роли, которую держит его алиас (R0): пара KV — в "
     "CACHE_TYPE_K и CACHE_TYPE_V; «совет записан» форма читает тем же правилом; negative: другое значение — не записан, пустой "
     "совет — не записан; глубина черновика и YaRN — алиасы без роли: ни одно поле не записано, каждое слово названо с выходом "
     "(сборка на значениях держит их); алиасы не прочитаны — ничего не записано и названо; шаблон алиаса не берёт значение — "
     "назван; флаг без алиаса — назван"),

    ("a_number_the_launch_takes_by_itself_is_said_with_where_it_is_from", "",
     r"""(() => {
       const auto = (id, caravan) => AliasLineWords.auto(CATALOG.alias(id), caravan);
       const llama = { window: 32768, threads: "6", llama: true };
       return [auto("context", llama), auto("threads", llama), auto("context", { ...llama, llama: false }), auto("context", { ...llama, window: 0 }),
               auto("threads", { ...llama, threads: "" }), auto("temperature", llama)];
     })()""",
     '[{"word":"32768","note":"bvFromFile","zero":true},{"word":"6","note":"bvFromPlace"},null,null,null,null]',
     "никто не задал — запуск берёт число сам, и строка говорит какое и откуда: у llama.cpp — окно модели из её файла, и окно 0 значит его же; потоки — "
     "потоки места; negative: у движка, что читает своё окно, такого числа нет; окна модели или потоков места никто не знает — ничего не выдумано; у остальных "
     "настроек такого числа нет. Стоит ли оно в строке, решает она сама (test_js_settings_step.py): заданное число — не «само»"),

    ("the_line_s_words_are_coloured_by_their_source", "",
     r"""(() => {
       const carried = new BuildValueFields(CATALOG, "E1", runnerOf("E1")).owners;
       const reply = { ok: true, tokens: ["llama-server", "--port", "{{PORT}}", "--model", "/m/x.gguf", "--alias", "x", "--n-gpu-layers", "999", "--metrics",
                                          "--mmproj", "/m/mm.gguf", "--ctx-size", "8192", "--temp", "0.7", "--api-key", "k", "--no-webui", "--no-mmap"],
                       owners: [null, "PORT", "PORT", "LLAMA_MODELS_DIR", "LLAMA_MODELS_DIR", "ALIAS", "ALIAS", "N_GPU_LAYERS", "N_GPU_LAYERS",
                                "ENABLE_METRICS", "MMPROJ_FILE", "MMPROJ_FILE", "CTX_SIZE", "CTX_SIZE", "TEMPERATURE", "TEMPERATURE", "API_KEY", "API_KEY",
                                "ENABLE_WEBUI", "EXTRA_ARGS"] };
       const vllm = { ok: true, tokens: ["$VLLM_VENV/bin/vllm", "serve", "/m/ckpt", "--port", "$PORT"], owners: ["RUNNER", "RUNNER", "VLLM_MODEL", "RUNNER", "RUNNER"] };
       const kinds = (one, flags) => BuildLineSources.words(one, carried, flags).map((word) => word.kind);
       return [kinds(reply, TABLE.reservedFlags.E1), kinds(vllm, TABLE.reservedFlags.E2), kinds({ ok: true }, TABLE.reservedFlags.E1), kinds(reply, [])];
     })()""",
     '[["service","service","service","service","service","service","service","service","service","service","service","service",'
     '"alias","alias","build","build","build","build","build","own"],'
     '["service","service","service","service","service"],[],'
     '["service","service","service","service","service","service","service","build","build","build","build","build",'
     '"alias","alias","build","build","build","build","build","own"]]',
     "каждое слово строки — по источнику: служебная часть (порт, путь модели — его слово даёт LLAMA_MODELS_DIR, имя у входа, "
     "программа и порт запускателя — RUNNER, и слова за флагами, которые движок держит за собой: слои на картах, метрики, mmproj — "
     "reservedFlags контроллера), команды алиасов — поля ролей (окно), поля сборки (ключ API, свой веб-интерфейс, и температура: "
     "её алиас роли не держит, R0), свои слова сборки; negative: ответ "
     "без слов — пустая строка, а не выдумка; без списка флагов те же слова — поля сборки: цвет даёт список контроллера, а не "
     "своя копия"),

    ("a_line_of_values_is_coloured_by_the_sources_the_controller_names", "",
     r"""(() => {
       const carried = new BuildValueFields(CATALOG, "E1", runnerOf("E1")).owners;
       const tokens = ["llama-server", "--port", "{{PORT}}", "--api-key", "k", "--ctx-size", "8192", "--seed", "1"];
       const said = { ok: true, tokens, owners: tokens.map(() => null),
                      sources: ["service", "service", "service", "build", "build", "alias", "alias", "own", "own"] };
       const kinds = (one) => BuildLineSources.words(one, carried, TABLE.reservedFlags.E1).map((word) => word.kind);
       return [kinds(said), kinds({ ...said, sources: said.sources.slice(1) }), kinds({ ...said, sources: [...said.sources.slice(1), "guess"] })];
     })()""",
     '[["service","service","service","build","build","alias","alias","own","own"],'
     '["service","service","service","service","service","service","service","service","service"],'
     '["service","service","service","service","service","service","service","service","service"]]',
     "строку значений контроллер раскладывает сам: источник каждого слова приходит в ответе (#651), и блок красит по нему; "
     "negative: список источников короче слов или со словом, которого нет среди четырёх, не читается — блок красит по полям, "
     "как строку полей (здесь у слов нет полей, и всё — служебная часть)"),

    ("a_strata_line_of_fields_says_its_mark_a_service_word", "",
     r"""(() => {
       const tokens = ["bash", "run_strata.sh", "--context", "8192", "--name", "flash", "--", "--seed", "7"];
       const said = { ok: true, basis: "fields", tokens, owners: [null, null, "STRATA_CONTEXT", "STRATA_CONTEXT", "MODEL_NAME", "MODEL_NAME", null, "EXTRA_ARGS", "EXTRA_ARGS"] };
       const before = { ...said, owners: [...said.owners.slice(0, 6), "EXTRA_ARGS", "EXTRA_ARGS", "EXTRA_ARGS"] };
       const kinds = (one) => BuildLineSources.words(one, new Map(), []).map((word) => word.kind).slice(-3);
       return [kinds(said), kinds(before)];
     })()""",
     '[["service","own","own"],["own","own","own"]]',
     "M2 ревью на !1149: строка Strata и Strata DeepSeek на полях — контроллер не даёт разделителю -- поля (владелец null), "
     "и блок показывает его служебным словом, а --seed 7 — своими словами сборки; negative: прежний ответ с владельцем EXTRA_ARGS у "
     "-- блок показывал своим словом — цвет блока идёт за владельцем, которого называет контроллер"),

    ("the_line_is_asked_for_the_engine_id_its_start_runs_on_and_a_refusal_is_said", "",
     r"""await (async () => {
       globalThis.__fetchCalls = [];
       globalThis.__fetchReply = { "/api/llama-command-preview": { ok: false, error: "engine id E9 does not exist", tokens: [] } };
       const refused = await BuildLineSources.ask({ MODEL_FILE: "m.gguf" }, "h1", "E9");
       await BuildLineSources.ask({ MODEL_FILE: "m.gguf" }, "h1", "");
       globalThis.__fetchReply = {};
       const sent = globalThis.__fetchCalls.map((one) => [one.path, JSON.parse(one.body)]).map(([path, body]) => [path, body.hostId,
         body.runnerCommand, "engineId" in body ? body.engineId : "-"]);
       const none = new Map();
       return [sent, BuildLineSources.said(refused, none, []), BuildLineSources.said({ ok: true, tokens: [] }, none, []),
               BuildLineSources.said(null, none, [])];
     })()""",
     '[[["/api/llama-command-preview","h1",true,"E9"],["/api/llama-command-preview","h1",true,"-"]],'
     '{"state":"refused","words":[],"error":"engine id E9 does not exist"},{"state":"none","words":[]},{"state":"unavailable","words":[]}]',
     "строку спрашивают для айдишника, на котором сборка стартует: контроллер сверяет версию айдишника, а не машины; без "
     "айдишника (своя команда) — без поля; отказ контроллера блок говорит его словами; negative: пустой ответ — «нет строки», "
     "неотвеченный вопрос — «контроллер не ответил», а не «выберите модель»"),

    ("the_whole_command_comes_with_its_words", "",
     r"""(() => {
       const none = new Map(), of = (more) => BuildLineSources.said({ ok: true, tokens: ["serve", "--name", "a b"], ...more }, none, []);
       return [of({ command: "export A=1\nexec serve --name 'a b'" }).command, of({}).command, of({ command: " " }).command, "command" in BuildLineSources.said({ ok: true, tokens: [], command: "" }, none, [])];
     })()""",
     json.dumps(["export A=1\nexec serve --name 'a b'", "serve --name 'a b'", "serve --name 'a b'", False], separators=(",", ":")),
     "команда целиком — та, что дал контроллер, со своими переносами; не дал — его слова одной строкой, слово с пробелом в кавычках; negative: нет слов — нет и команды"),

    ("a_refusal_of_the_line_is_said_by_its_key_in_the_reader_s_language", "",
     r"""await (async () => {
       const { setLang } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
       const none = new Map();
       const keyed = { ok: false, error: "no alias holds the role context", key: "aliasRoleNoHolder", params: { role: "context" }, tokens: [] };
       const said = BuildLineSources.said(keyed, none, []);
       const unknown = BuildLineSources.said({ ok: false, error: "engine id E9 does not exist", key: "noSuchKeyOfThePage", tokens: [] }, none, []);
       const bare = BuildLineSources.said({ ok: false, tokens: [] }, none, []);
       const english = [CellLines.gap(said), BuildLineSources.refusalWords(keyed), CellLines.gap(unknown), CellLines.gap(bare)];
       await setLang("ru");
       const russian = [CellLines.gap(said), BuildLineSources.refusalWords(keyed), CellLines.gap(unknown), CellLines.gap(bare)];
       await setLang("en");
       return [said, unknown, bare, english, russian];
     })()""",
     '[{"state":"refused","words":[],"error":"no alias holds the role context","key":"aliasRoleNoHolder","params":{"role":"context"}},'
     '{"state":"refused","words":[],"error":"engine id E9 does not exist","key":"noSuchKeyOfThePage","params":{}},'
     '{"state":"refused","words":[],"error":""},'
     '["No alias holds the role “Context window”. Give the role to an alias on /params.",'
     '"No alias holds the role “Context window”. Give the role to an alias on /params.",'
     '"engine id E9 does not exist","The controller did not return a command."],'
     '["Нет алиаса с ролью «Окно контекста». Назначьте роль алиасу на странице /params.",'
     '"Нет алиаса с ролью «Окно контекста». Назначьте роль алиасу на странице /params.",'
     '"engine id E9 does not exist","Контроллер не вернул команду."]]',
     "Ревью, находка о словах отказа (!1149): отказ строки хранит ключ и параметры контроллера, и блок говорит его словами "
     "страницы на языке читателя — после смены языка на новом языке; negative: ключ, которого у страницы нет, — слова "
     "контроллера, как раньше; отказ без слов и без ключа — «контроллер не вернул команду», а не пустое место"),

    ("a_build_s_values_are_said_by_alias_and_a_refused_one_keeps_its_word", "",
     r"""(() => {
       const e1 = new BuildAliasValues(CATALOG, "E1");
       const said = e1.values({ "top-p": "0.9", context: "32768", threads: true, "flash-attention": "maybe", "kv-cache": "q5_1",
                                "all-experts-in-ram": false, "gpu-memory": "0.9", ghost: "1" });
       return [said.values, Object.entries(said.refused).map(([id, why]) => [id, why.key, why.word]), e1.values(null), e1.values({})];
     })()""",
     '[{"all-experts-in-ram":false,"context":"32768","top-p":"0.9"},'
     '[["flash-attention","bvNotSwitch","maybe"],["threads","bvNotNumber","1"],["kv-cache","bvNotChoice","q5_1"]],'
     '{"values":{},"refused":{}},{"values":{},"refused":{}}]',
     "значения сборки читаются по айди алиаса (#651 шаг 5): то, что шаблон и команда на айдишнике берут, — в порядке /params; "
     "не взятое — с причиной и словом, которое набрал оператор (переключатель — «1»/«0»); значение алиаса без команды на "
     "айдишнике и неизвестного алиаса не говорится; negative: сборка без значений — пусто, а не выдумка"),

    ("an_engine_id_starts_from_values_only_where_the_controller_says_so", "",
     r"""(() => {
       const said = { E1: true, E2: "true", E3: 1, E4: false };
       const moved = new AliasCatalog({ groups: TABLE.groups, aliases: TABLE.aliases, roles: [], unread: 0,
         engineIds: TABLE.engineIds.map((row) => ({ ...row, fromCommands: said[row.number] })) });
       return ["E1", "E2", "E3", "E4", "E9", ""].map((id) => new BuildAliasValues(moved, id).fromCommands);
     })()""",
     '[true,false,false,false,false,false]',
     "сборка стартует со значений только на айдишнике, о котором контроллер так сказал (`fromCommands` true); negative: строка "
     "«true», единица, false, айдишник не из списка и пустой — не со значений: форма не держит значений, догадка не рисуется"),

    ("an_engine_id_names_its_service_fields_only_by_a_list_of_the_controller", "",
     r"""(() => {
       const said = { E1: ["MODEL_FILE", "ENV", "ENV"], E2: [], E3: null, E4: "MODEL_FILE" };
       const named = new AliasCatalog({ groups: TABLE.groups, aliases: TABLE.aliases, roles: [], unread: 0,
         engineIds: TABLE.engineIds.map((row) => ({ ...row, serviceFields: said[row.number] })) });
       return ["E1", "E2", "E3", "E4", "E9", ""].map((id) => {
         const only = new BuildAliasValues(named, id).serviceFields;
         return only ? [...only].sort() : only;
       });
     })()""",
     '[["ENV","MODEL_FILE"],[],null,null,null,null]',
     "служебные поля айдишника (#651 шаг 5, P5) — список контроллера (`serviceFields`), каждое поле один раз; пустой список — "
     "пустой набор: такая сборка не держит полей рядом со значениями; negative: null, строка, айдишник не из списка и пустой — "
     "null: контроллер полей не назвал, и вторая половина показывает все поля (R3)"),

    ("aliases_go_in_the_order_of_the_params_page", "",
     r"""(() => {
       const pick = (ids) => ids.map((id) => TABLE.aliases.find((alias) => alias.id === id));
       const asked = pick(["top-p", "context", "threads", "flash-attention", "temperature", "kv-cache"]);
       const ordered = BuildAliasValues.inOrder(CATALOG, asked).map((alias) => alias.id);
       const ghost = { id: "ghost", group: "tabNowhere", place: 0 };
       return [ordered, BuildAliasValues.inOrder(CATALOG, [ghost, ...pick(["context"])]).map((alias) => alias.id),
               asked.map((alias) => alias.id)];
     })()""",
     '[["flash-attention","threads","kv-cache","context","temperature","top-p"],["context","ghost"],'
     '["top-p","context","threads","flash-attention","temperature","kv-cache"]]',
     "алиасы идут в порядке /params: по порядку групп, внутри группы — по месту; алиас группы, которой нет, — в конце; "
     "negative: порядок не портит список, который дали"),

    ("the_draft_of_a_build_is_read_from_its_row_of_the_check_of_lines", "",
     r"""await (async () => {
       const asked = [];
       const answer = (builds) => async (path) => { asked.push(path); return { builds }; };
       const row = { cell: "c 1/x", values: { context: "8192" }, reasons: ["MTP stays"], keptRefused: ["old"] };
       const ready = await BuildDraft.of("c 1/x", answer([{ cell: "other", values: { context: "1" } }, row]));
       const shot = JSON.parse(JSON.stringify(ready));
       ready.values.context = "changed";
       const kept = await BuildDraft.of("c 1/x", answer([{ ...row, reasons: null }]));
       const failed = await BuildDraft.of("c 1/x", answer([{ ...row, error: "the line could not be made" }]));
       const listed = await BuildDraft.of("c 1/x", answer([{ cell: "c 1/x", values: ["8192"] }]));
       const thrown = async (call) => { try { await BuildDraft.of("c 1/x", call); return ""; } catch (error) { return error.message; } };
       const missing = await thrown(answer([{ cell: "other" }]));
       const empty = await thrown(answer(null));
       const unread = await thrown(async () => { throw new Error("HTTP 500"); });
       globalThis.__fetchCalls = [];
       globalThis.__fetchReply = { "/api/aliases/lines?cell=c%201%2Fx": { builds: [{ cell: "c 1/x", values: { threads: "8" }, reasons: [] }] } };
       const plain = await BuildDraft.of("c 1/x").catch((error) => error.message);
       globalThis.__fetchReply = {};
       return [asked[0], shot, row.values.context, kept.reasons, failed, listed, missing, empty, unread, plain,
               globalThis.__fetchCalls.map((one) => [one.path, one.method])];
     })()""",
     '["/api/aliases/lines?cell=c%201%2Fx",{"values":{"context":"8192"},"reasons":["MTP stays"],"error":""},"8192",["old"],'
     '{"values":null,"reasons":["MTP stays"],"error":"the line could not be made"},{"values":null,"reasons":[],"error":""},'
     '"the check of lines said no row of c 1/x","the check of lines said no row of c 1/x","HTTP 500",'
     '{"values":{"threads":"8"},"reasons":[],"error":""},[["/api/aliases/lines?cell=c%201%2Fx","GET"]]]',
     "черновик сборки на полях читается из её строки проверки строк (`GET /api/aliases/lines?cell=`, айди в адресе — кодом): "
     "значения, которые сделал бы перенос (копией), и причины, по которым она остаётся на полях: сегодняшние, а нет их — те, что "
     "сохранили перенос или сохранение; negative: строка не проверена — значений нет (null), ошибка сказана; значения списком — "
     "не значения; нет строки сборки, нет ответа или вопрос не ушёл — отказ, а не пустой черновик"),

    ("the_line_and_the_basis_are_asked_with_the_build_s_values", "",
     r"""await (async () => {
       globalThis.__fetchCalls = [];
       globalThis.__fetchReply = { "/api/aliases/basis": { basis: "values" } };
       await BuildLineSources.ask({ MODEL_FILE: "m.gguf" }, "h1", "E1", { context: "8192" });
       await BuildLineSources.ask({ MODEL_FILE: "m.gguf" }, "h1", "E1");
       const onValues = await BuildLineSources.basis({ MODEL_FILE: "m.gguf" }, "E1", { context: "8192" });
       const onNone = await BuildLineSources.basis({ MODEL_FILE: "m.gguf" }, "E1");
       globalThis.__fetchReply = {};
       const sent = globalThis.__fetchCalls.map((one) => [one.path, JSON.parse(one.body)]);
       return [sent.map(([path, body]) => [path, body.engineId, "values" in body ? body.values : "-"]), onValues, onNone];
     })()""",
     '[[["/api/llama-command-preview","E1",{"context":"8192"}],["/api/llama-command-preview","E1","-"],'
     '["/api/aliases/basis","E1",{"context":"8192"}],["/api/aliases/basis","E1","-"]],"values","values"]',
     "строку и основу сохранения спрашивают со значениями, которые держит форма (#651 шаг 5): контроллер строит строку сборки "
     "на значениях из них, а не из полей; negative: без значений — без поля `values`, как у сборки на полях"),

    ("a_saved_build_s_line_is_asked_with_its_values_and_again_when_they_change", "",
     r"""await (async () => {
       const asked = [];
       const lines = new CellLines({ ask: async (...said) => {
         asked.push(JSON.parse(JSON.stringify(said)));
         return { ok: true, tokens: ["llama-server", "--ctx-size", said[3].context], sources: ["service", "alias", "alias"] };
       } });
       const values = { context: "8192" };
       const build = (kept) => CellLines.build({ MODEL_FILE: "m.gguf", LLAMA_MODELS_DIR: "/m", [AliasRoles.KEY]: { "context": "8192" } }, "h1", "E1", kept);
       const says = () => { const { state, words } = lines.said("c1"); return [state, words.map((one) => one.word).join(" ")]; };
       const first = build(values);
       values.context = "1";
       const told = [says(), lines.follow("c1", first, () => told.push(says())), says()];
       await settled();
       const same = lines.follow("c1", build({ context: "8192" }), () => {});
       const next = [lines.follow("c1", build({ context: "4096" }), () => next.push(says())), says()];
       await settled();
       return [first, asked, told, same, next, build(["8192"]).values, build(null).values, build(undefined).values];
     })()""",
     '[{"config":{"MODEL_FILE":"m.gguf","LLAMA_MODELS_DIR":"/m"},"hostId":"h1","engineId":"E1","values":{"context":"8192"}},'
     '[[{"MODEL_FILE":"m.gguf","LLAMA_MODELS_DIR":"/m"},"h1","E1",{"context":"8192"}],[{"MODEL_FILE":"m.gguf","LLAMA_MODELS_DIR":"/m"},"h1","E1",{"context":"4096"}]],'
     '[["asking",""],true,["asking",""],["ready","llama-server --ctx-size 8192"]],false,'
     '[true,["asking","llama-server --ctx-size 8192"],["ready","llama-server --ctx-size 4096"]],null,null,null]',
     "команду сохранённой сборки на значениях страница спрашивает с её значениями (`slotValues` доски, копией) и спрашивает "
     "снова, когда они меняются; пока ответ в пути, стоят прежние слова; те же значения — тот же ответ, без нового вопроса; negative: "
     "значения списком или их нет — сборка без значений (null)"),

    ("a_map_start_that_changes_no_role_leaves_the_values_of_a_build_as_they_are", "",
     r"""(() => {
       const server = { ...MAP_ON_VALUES, slotValues: { "u-window": "16384" } };
       const laid = mapBuild(server).laid({ DEVICE: "CUDA1", N_GPU_LAYERS: "auto", MAIN_GPU: "", PLACE_THREADS: "1" });
       return [laid.values, laid.config.CTX_SIZE, laid.config.DEVICE, laid.unwritten];
     })()""",
     '[{"u-window":"16384"},"8192","CUDA1",[]]',
     "старт с карты сборки на значениях не меняет её `values` (письмо координатора 13.12, пример fleet/launch_lines.rs:540-556): "
     "окно 16384 в значении остаётся при поле переноса 8192; поля места уходят в конфиг; negative: сохранение одного конфига "
     "снимало значения и строило их из полей — окно возвращалось к 8192"),

    ("a_map_start_places_the_roles_it_changes_in_the_values_and_the_rest_in_the_config", "",
     r"""(() => {
       const build = mapBuild(MAP_ON_VALUES);
       const laid = build.laid(MAP_MOVE);
       return [build.refusal, laid.values, laid.config, laid.unwritten];
     })()""",
     '["",{"u-window":"16384","experts":"8","temperature":"0.7"},'
     '{"RUNNER":"llama-server","MODEL_FILE":"m.gguf","CTX_SIZE":"8192","SPLIT_MODE":"layer","N_CPU_MOE":"8","DEVICE":"CUDA1",'
     '"N_GPU_LAYERS":"auto","PLACE_THREADS":"1","FIT":"0","FIT_TARGET":""},'
     '["Not written: no alias on E1 holds the role «Main GPU»."]]',
     "поле плана с ролью идёт в значение алиаса, который держит роль, по правилу формы: деление по слоям снято (SPLIT_MODE \"\"); "
     "слово, которое сборка уже говорит, — не изменение: эксперты 8, кэш на картах и «все эксперты в RAM» выключено как по "
     "умолчанию оставляют значения как есть; роль, которую не держит ни один алиас, названа; остальные поля — в конфиг, "
     "слова ролей контроллера в конфиг не идут; negative: поля ролей в конфиге не трогаются — это путь назад"),

    ("the_question_of_a_map_start_says_first_what_the_plan_leaves_unwritten", "",
     r"""(() => {
       const build = mapBuild(MAP_ON_VALUES);
       return [build.asked(MAP_MOVE, "Start gemma on GPU 1?"), build.asked({ DEVICE: "CUDA1" }, "Start gemma on GPU 1?")];
     })()""",
     '["Not written: no alias on E1 holds the role «Main GPU». Start gemma on GPU 1?","Start gemma on GPU 1?"]',
     "вопрос старта с карты сначала называет роль, которую план меняет, а записать некуда: оператор отвечает, зная это; "
     "negative: план, который пишет всё, спрашивает только вопрос"),

    ("a_box_the_plan_leaves_unsaid_reads_as_the_engine_s_default", "",
     r"""(() => {
       const laid = (values, word) => mapBuild({ ...MAP_ON_VALUES, slotValues: values }).laid({ KV_OFFLOAD: word }).values;
       return [laid({ "u-window": "16384", "kv-on": true }, ""), laid({ "u-window": "16384", "kv-on": false }, ""),
               laid({ "u-window": "16384", "kv-on": false }, "1"), laid({ "u-window": "16384" }, "0")];
     })()""",
     '[{"u-window":"16384","kv-on":true},{"u-window":"16384"},{"u-window":"16384","kv-on":true},{"u-window":"16384","kv-on":false}]',
     "переключатель, о котором план молчит, читается умолчанием движка (кэш на картах — включён), как его читают читатели роли: "
     "сборка говорит то же — значение как было; говорит другое — значение снято, план его не говорит; слово плана «1»/«0» "
     "пишется по шаблону алиаса; negative: сравнение сырого слова сняло бы `kv-on: true` у плана, который ничего не меняет"),

    ("a_build_of_an_engine_that_starts_from_commands_without_values_is_refused_aloud", "",
     r"""(() => {
       const build = mapBuild({ ...MAP_ON_VALUES, slotValues: null });
       return [build.refusal, laidOrWhy(build, MAP_MOVE)];
     })()""",
     '["gemma starts by its fields: the caravan has not put it onto alias values, and its engine starts from alias commands. Put it '
     'onto alias values in its settings (“Put the assembly onto these values”), then start it here. Nothing was stopped or started.",'
     '{"threw":"gemma starts by its fields: the caravan has not put it onto alias values, and its engine starts from alias commands. '
     'Put it onto alias values in its settings (“Put the assembly onto these values”), then start it here. Nothing was stopped or started."}]',
     "сборка движка, который стартует из команд, без значений — отказ вслух, и `laid` ничего не кладёт: страница не подставляет "
     "значений, `{}` тем более (письмо координатора 13.12, пункт 2)"),

    ("a_build_of_an_engine_that_starts_by_its_fields_keeps_its_config_alone", "",
     r"""(() => {
       const server = { cellId: "c22030", engineId: "E9", slotConfig: { RUNNER: "translate", MODEL_FILE: "nllb", ENV: "" }, slotValues: null };
       const build = PlannedBuild.of({ server, row: { id: "translate", roleFields: {} }, catalog: MAP_CATALOG, cell: "nllb" });
       return [build.refusal, build.laid({ ENV: "CUDA_VISIBLE_DEVICES=1" })];
     })()""",
     '["",{"config":{"RUNNER":"translate","MODEL_FILE":"nllb","ENV":"CUDA_VISIBLE_DEVICES=1"},"values":null,"unwritten":[],"engineId":""}]',
     "сборка движка, который стартует по полям, — только конфиг с полями плана, без `values`: так её сохранение и ждёт; "
     "negative: отказа нет"),

    ("a_map_start_refuses_while_the_aliases_or_the_engine_row_are_not_read", "",
     r"""(() => {
       const unread = mapBuild(MAP_ON_VALUES, { catalog: null });
       const onFields = mapBuild({ cellId: "c22030", engineId: "E9", slotConfig: { RUNNER: "translate" }, slotValues: null }, { catalog: null });
       const noRow = mapBuild(MAP_ON_VALUES, { row: { id: "llama-server" } });
       return [unread.refusal, onFields.refusal, noRow.refusal, laidOrWhy(noRow, MAP_MOVE).threw === noRow.refusal];
     })()""",
     '["The aliases could not be read: the plan cannot write the values of gemma. Nothing was stopped or started.",'
     '"The aliases could not be read: the plan cannot write the values of gemma. Nothing was stopped or started.",'
     '"The engine row of llama-server is not read: the plan cannot tell which fields of gemma keep a role. Nothing was stopped or started.",'
     'true]',
     "алиасы не прочитаны — отказ любой сборке: роль не положить, и не узнать, стартует ли движок из команд; строка реестра без "
     "`roleFields` (запасной реестр до /api/state) у сборки на значениях — отказ: иначе поля ролей молча ушли бы мимо значений"),

    ("the_launch_under_the_map_and_a_read_build_go_by_the_same_rule", "",
     r"""await (async () => {
       const onFields = PlannedBuild.onFields({ MODEL_FILE: "m.gguf", [AliasRoles.KEY]: { context: "1" } }).laid({ DEVICE: "CUDA1" });
       const reader = (data, fails = false) => ({ data: null, read() { if (fails) return Promise.reject(new Error("down")); this.data = data; return Promise.resolve(data); },
                                                  unreadWords: () => "unread words" });
       const ok = await PlannedBuild.read({ server: MAP_ON_VALUES, row: MAP_ROW, cell: "gemma", reader: reader(MAP_DATA) });
       const down = await PlannedBuild.read({ server: MAP_ON_VALUES, row: MAP_ROW, cell: "gemma", reader: reader(null, true) });
       return [onFields, ok.refusal, ok.laid({ DEVICE: "CUDA1" }).values, down.refusal];
     })()""",
     '[{"config":{"MODEL_FILE":"m.gguf","DEVICE":"CUDA1"},"values":null,"unwritten":[],"engineId":""},"",'
     '{"u-window":"16384","split-mode":"layer","experts":"8","temperature":"0.7"},'
     '"The aliases could not be read: the plan cannot write the values of gemma. Nothing was stopped or started."]',
     "запуск, который собирают под картой, — поля плана поверх его конфига, без значений (значения строителя — 5.4c); "
     "`read` сперва читает алиасы читателем страницы; negative: чтение не пришло — отказ вслух, ничего не положено"),
]


if __name__ == "__main__":
    sys.exit(run("js build-values", ".probe_js_build_values.tmp.mjs", PREAMBLE, PINS))
