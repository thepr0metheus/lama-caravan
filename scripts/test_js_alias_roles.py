#!/usr/bin/env python3
"""Snapshot of static/js/alias-roles.js — the page's one reader of what a build says for a role (#650 step 3, plan #627 F5).

The page reads a build by role, as the controller does (rust/crates/admin/src/domain/aliases/role_values.rs): a build on fields in the
fields the controller's registry row names for each role (`roleFields`, contract/controller.json), a build on values in the role words
the controller lays on its config (`roleWords`). The two must give one plan of cards and memory, and a role no alias holds is reckoned as
an empty field and named in words, never drawn as a nought.

Held here:
  1. The role IDs the page asks by are roles of contract/alias_roles.json, and llama.cpp's fields of the placement (`LLAMA_FIELDS`) are
     the fields llama.cpp's own registry row names for those roles.
  2. Three answers, said out loud: a word, unset, no holder — on fields and on values.
  3. A build on fields and the same build on values give one plan of cards and memory (CardShare), one KV refusal, one trust.
  4. A role no alias holds: the reckoning takes the empty field (the model's own window, not a window of nought) and names the role;
     the RAM plan's `rolesUnheld` is said by name; a refusal the controller names by a role ID is said by the role's name.
  5. The role words of a build on values the form lays from its values (`AliasRoles.laidOf`, #651 step 5) are the controller's
     (`AliasRoles::words_of`), case by case over contract/build_values.json «roles»: a role handed to another alias is read in the
     new holder's value.

Run: python3 scripts/test_js_alias_roles.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _contract import Contract  # noqa: E402
from _js_pins import run  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
ROWS = {row["id"]: row for row in json.loads((ROOT / "contract" / "controller.json").read_text(encoding="utf-8"))["runners"]}
ROLE_IDS = [role["id"] for role in json.loads((ROOT / "contract" / "alias_roles.json").read_text(encoding="utf-8"))["roles"]]
# The controller's half of the role words of builds on values: its aliases with their roles and commands, and its cases.
VALUES_TABLE = {key: Contract.table("build_values")[key] for key in ("groups", "aliases", "engineIds", "roles")}

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const { AliasRoles } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-roles.js").href);
const { AliasCatalog } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-catalog.js").href);
const { CardShare } = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);
const { KvCache } = await import(pathToFileURL(process.env.JS_ROOT + "/kv-cache.js").href);
const { ModelCode } = await import(pathToFileURL(process.env.JS_ROOT + "/model-code.js").href);
const { RamPlan } = await import(pathToFileURL(process.env.JS_ROOT + "/ram-plan.js").href);
const { errorWords, t } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const ROWS = """ + json.dumps(ROWS) + r""";
const ROLE_IDS = """ + json.dumps(ROLE_IDS) + r""";
const VALUES_TABLE = """ + json.dumps(VALUES_TABLE) + r""";
// The answer of GET /api/aliases the table stands for, with the case's role handed to another alias first (`hand`): the roles and their
// holders as the controller lists them (`roles_json`), one row a role.
const catalogOf = (hand = null) => {
  const aliases = VALUES_TABLE.aliases.map((alias) => ({ ...alias, role: !hand ? alias.role
    : alias.id === hand.to ? hand.role : alias.role === hand.role ? null : alias.role }));
  const roles = [...new Set(aliases.map((alias) => alias.role).filter(Boolean))].map((id) => ({ id, holder: aliases.find((alias) => alias.role === id).id }));
  return new AliasCatalog({ groups: VALUES_TABLE.groups, aliases, roles, engineIds: VALUES_TABLE.engineIds, unread: 0 });
};
const sortedJson = (object) => JSON.stringify(Object.fromEntries(Object.entries(object).sort(([a], [b]) => a.localeCompare(b))));
const VLLM = ROWS["vllm"], LLAMA = ROWS["llama-server"], PRISM = ROWS["prism"];
// The statics of the class that are no role: the key of the laid words and the three answers.
const NOT_ROLES = ["KEY", "WORD", "UNSET", "NO_HOLDER"];
// Two cards of 24 GiB and the owner's Cosmos checkpoint (memory.js CardShare.kvGbOf): what a token weighs and the window it was trained for.
const CARDS = [{ index: 0, memoryTotalMiB: 24576 }, { index: 1, memoryTotalMiB: 24576 }];
const COSMOS = { kvPerToken: 114688, contextLength: 262144 };
// The same checkpoint trained for a window of 8192: its whole window fits the share, and the line under the bar has no verdict to say.
const SHORT = { ...COSMOS, contextLength: 8192 };
const ENV = "CUDA_VISIBLE_DEVICES=0";
// The plan of cards and memory a start of vLLM makes: what CardShare reckons, its verdicts, and the cards it takes.
const plan = (config, weightsGb = 3) => {
  const p = CardShare.from(VLLM, { ENV, ...config }, CARDS, weightsGb, COSMOS);
  const r = (gb) => Math.round(gb * 1000) / 1000;
  return { tp: p.tp, util: p.util, cards: p.indexes, offload: r(p.offloadGb), kv: r(p.kvGb), total: r(p.totalGb), weightsOver: p.weightsOver,
           kvOver: p.kvOver };
};
const reset = () => {};
"""

PINS = [
    ("the_page_asks_by_roles_of_the_contract", "",
     r"""(() => { const asked = Object.getOwnPropertyNames(AliasRoles)
                    .filter((name) => /^[A-Z_]+$/.test(name) && typeof AliasRoles[name] === "string" && !NOT_ROLES.includes(name));
                  return [asked.filter((name) => !ROLE_IDS.includes(AliasRoles[name])), asked.length]; })()""",
     "[[],28]",
     "каждая роль, по которой спрашивает страница, — роль из contract/alias_roles.json (с #650 и потоки, и потоки пакета: "
     "строка вкладки говорит «потоки места» за незаданные; с #651 тип черновика draft-type и его слои на картах draft-layers, их "
     "пишет форма; с #651 шаг 5 эмбеддинги embedding-mode: по ним страница называет работу ячейки; с #651 5.4c, R2, jinja, batch и "
     "ubatch: по ним караван говорит умолчания новой сборки значениями); negative: счёт 25 ловит фильтр, который ничего не находит"),

    # #668. The page reads a field of a build on fields as the controller does: `str(value or "")`, stripped (rust/crates/rules/src/coerce.rs `Coerce::text`;
    # role_words.rs `RoleWords::field`, :57-63). The cases are the ones of the Rust test `a_build_on_fields_says_each_role_by_its_field_and_names_what_has_no_place`
    # (role_words.rs:197-215): a nought is unset (:208-210), a budget's nought is a word (:210), an absent field is unset (:211); and its rule (:57-63, :37 «null,
    # `false`, a nought and blank say nothing») for `false`, null, blank and the empty list. The words «0» and «false» in a string are words: Python's `"0" or ""` is "0".
    ("a_json_nought_and_false_say_nothing_as_the_controller_reads_them", "",
     r"""(() => { const said = (config, role = "parallel") => { const v = AliasRoles.of(LLAMA, config).value(role); return [v.answer, v.word]; };
       return [[0, false, null, "", "   ", [], {}].map((one) => said({ PARALLEL: one })), said({}),
               said({ PARALLEL: "0" }), said({ PARALLEL: "false" }), said({ PARALLEL: " 4 " }), said({ PARALLEL: 4 }),
               said({ ENABLE_FLASH_ATTN: false }, "flash-attention"), said({ ENABLE_FLASH_ATTN: "0" }, "flash-attention"), said({ ENABLE_FLASH_ATTN: true }, "flash-attention")]; })()""",
     '[[["unset",""],["unset",""],["unset",""],["unset",""],["unset",""],["unset",""],["unset",""]],["unset",""],'
     '["word","0"],["word","false"],["word","4"],["word","4"],["unset",""],["word","0"],["word","true"]]',
     "#668: число 0 и false в поле сборки на полях — «не задано», как у контроллера (Coerce::text: `str(value or \"\")`); null, пустая строка, пробелы, [] и {} — тоже; "
     "negative: строки «0» и «false» — слова, как у контроллера; 4 числом и « 4 » строкой — слово «4»"),
    ("a_budget_s_nought_is_a_value_said_and_its_false_is_not", "",
     r"""(() => { const cache = (value) => { const v = AliasRoles.of(LLAMA, { CACHE_RAM: value }).value("cache-ram"); return [v.answer, v.word]; };
       const resident = (value) => { const v = AliasRoles.of(ROWS["basalt"], { BASALT_RESIDENT_GIB: value }).value("experts-in-ram-gib"); return [v.answer, v.word]; };
       return [[0, "0", 4, false, null, ""].map(cache), [0, false, null].map(resident), AliasRoles.of(LLAMA, { PARALLEL: 0, CACHE_RAM: 0 }).value("parallel")]; })()""",
     '[[["word","0"],["word","0"],["word","4"],["unset",""],["unset",""],["unset",""]],[["word","0"],["unset",""],["unset",""]],{"answer":"unset","word":""}]',
     "#668: у двух ролей-бюджетов, cache-ram и experts-in-ram-gib, число 0 — слово «0» («кэша нет», role_words.rs:33 NOUGHT_SAID, :210); false и null — «не задано»; "
     "negative: в той же сборке 0 у parallel — «не задано»"),

    ("llama_fields_are_the_rows_own", "",
     r"""[[LLAMA, PRISM].flatMap((row) => Object.entries(AliasRoles.LLAMA_FIELDS)
            .filter(([role, field]) => AliasRoles.field(row, role) !== field).map(([role]) => `${row.id}:${role}`)),
         Object.keys(AliasRoles.LLAMA_FIELDS).length]""",
     "[[],4]",
     "поля llama.cpp для раскладки и для работы ячейки (LLAMA_FIELDS) — те же, что строка реестра llama.cpp и её форка называют "
     "для этих ролей"),

    ("three_answers_on_fields_and_on_values", "",
     r"""[["context", "kv-cache", "lazy-mode"].map((role) => AliasRoles.of(VLLM, { MAX_MODEL_LEN: " 8192 " }).value(role)),
         ["context", "kv-cache", "gpu-memory"].map((role) => AliasRoles.of(VLLM, { roleWords: { context: "8192", "kv-cache": null } }).value(role))]""",
     '[[{"answer":"word","word":"8192"},{"answer":"unset","word":""},{"answer":"noHolder","word":""}],'
     '[{"answer":"word","word":"8192"},{"answer":"unset","word":""},{"answer":"noHolder","word":""}]]',
     "три ответа вслух: слово; «не задано» — у роли есть носитель, а значения нет; «нет держателя». На полях держатель — поле "
     "строки реестра (у vLLM нет поля для lazy-mode), на значениях — слово, которое контроллер положил в roleWords"),

    ("fields_and_values_give_one_plan_of_cards_and_memory", "",
     r"""(() => {
       const fields = [{ MAX_MODEL_LEN: "8192", GPU_MEMORY_UTILIZATION: "0.5", TENSOR_PARALLEL: "2", CPU_OFFLOAD_GB: "1", KV_CACHE_DTYPE: "fp8" },
                       { MAX_MODEL_LEN: "16384", GPU_MEMORY_UTILIZATION: "0.2" }, {}];
       const values = [{ roleWords: { context: "8192", "gpu-memory": "0.5", "tensor-parallel": "2", "cpu-offload": "1", "kv-cache": "fp8" } },
                       { roleWords: { context: "16384", "gpu-memory": "0.2", "tensor-parallel": null, "cpu-offload": null, "kv-cache": null } },
                       { roleWords: { context: null, "gpu-memory": null, "tensor-parallel": null, "cpu-offload": null, "kv-cache": null } }];
       return [fields.map((config, i) => JSON.stringify(plan(config)) === JSON.stringify(plan(values[i]))), plan(fields[0]), plan(values[1])];
     })()""",
     '[[true,true,true],'
     '{"tp":2,"util":0.5,"cards":[0,1],"offload":1,"kv":0.219,"total":24,"weightsOver":false,"kvOver":false},'
     '{"tp":1,"util":0.2,"cards":[0],"offload":0,"kv":1.75,"total":4.8,"weightsOver":false,"kvOver":true}]',
     "сборка на полях и та же сборка на значениях дают один план карт и памяти: карты, доля, веса в RAM, KV, вердикты. "
     "Сборка без значений на обоих путях — умолчания движка"),

    ("fields_and_values_give_one_refusal_and_one_trust", "",
     r"""[[KvCache.refusedType(AliasRoles.of(LLAMA, { ENABLE_FLASH_ATTN: "0", CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0" })),
          KvCache.refusedType(AliasRoles.of(LLAMA, { roleWords: { "flash-attention": "0", "kv-cache": "q8_0" } }))],
         [new ModelCode(true, VLLM, { TRUST_REMOTE_CODE: "1" }).refused, new ModelCode(true, VLLM, { roleWords: { "trust-model-code": "true" } }).refused,
          new ModelCode(true, VLLM, {}).refused, new ModelCode(true, VLLM, { roleWords: { "trust-model-code": null } }).refused,
          new ModelCode(true, VLLM, { roleWords: {} }).refused]]""",
     '[["q8_0","q8_0"],[false,false,true,true,true]]',
     "один отказ KV и одно доверие на обоих путях; negative: доверие не задано или роль без алиаса — старт модели со своим кодом "
     "получает отказ, как у пустого поля"),

    ("a_role_no_alias_holds_is_named_not_drawn_as_nought", "",
     r"""(() => {
       const unheld = CardShare.from(VLLM, { ENV, roleWords: { "gpu-memory": "0.9", "tensor-parallel": null, "cpu-offload": null, "kv-cache": null } },
                                     CARDS, 3, SHORT);
       const empty = CardShare.from(VLLM, { ENV, MAX_MODEL_LEN: "", GPU_MEMORY_UTILIZATION: "0.9" }, CARDS, 3, SHORT);
       const held = CardShare.from(VLLM, { ENV, roleWords: { context: null, "gpu-memory": "0.9", "tensor-parallel": null, "cpu-offload": null,
                                                             "kv-cache": null } }, CARDS, 3, SHORT);
       return [unheld.kvGb, unheld.kvGb === empty.kvGb, unheld.unheld, unheld.note(), empty.note(), held.note()];
     })()""",
     '[0.875,true,["context"],"A role with no alias was counted as an empty field: Context window.","",""]',
     "роль без алиаса: окно взято как при пустом поле — окно модели, а не ноль, — и страница называет роль по имени; "
     "negative: сборка на полях и сборка, где у роли есть алиас без значения, ничего такого не говорят"),

    ("the_words_name_a_role_as_the_operator_sees_it", "",
     # The 8-bit value it advises is the word of the alias that holds kv-cache on vLLM's first ID (#651 step 5.4c): the aliases are read.
     r"""await (async () => {
       const { AliasCatalogReader } = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
       const read = catalogOf();
       AliasCatalogReader.PAGE.data = { groups: read.groups, aliases: read.aliases, roles: read.roles, engineIds: read.engineIds, unread: 0 };
       const tight = (config) => CardShare.from(VLLM, { ENV, ...config }, CARDS, 3, COSMOS).note();
       try {
         return [tight({ MAX_MODEL_LEN: "16384", GPU_MEMORY_UTILIZATION: "0.2" }).split(": vLLM will refuse to start. ")[1],
                 tight({ roleWords: { context: "16384", "gpu-memory": "0.2", "tensor-parallel": null, "cpu-offload": null, "kv-cache": null } })
                   .split(": vLLM will refuse to start. ")[1],
                 tight({ roleWords: { "gpu-memory": "0.2", "tensor-parallel": null, "cpu-offload": null, "kv-cache": null } })
                   .split(": vLLM will refuse to start. ")[1]];
       } finally { AliasCatalogReader.PAGE.data = null; }
     })()""",
     '["Lower MAX_MODEL_LEN, raise GPU_MEMORY_UTILIZATION, or set KV_CACHE_DTYPE to fp8.",'
     '"Lower Context window, raise GPU memory fraction, or set KV cache type to fp8.",'
     '"A role with no alias was counted as an empty field: Context window."]',
     "совет называет роль так, как её видит оператор, — как отказы контроллера (`BuildRoles::said_as`): поле у сборки на полях, "
     "имя роли у сборки на значениях; negative: роль без алиаса совет не называет — только то, что она взята как пустое поле"),

    ("the_ram_plan_names_the_roles_it_weighed_unheld", "",
     r"""(() => {
       const answer = { ram: { reserveMiB: 2048 }, need: { weightsMiB: 2048, kvMiB: null, buffersMiB: 300, draftMiB: 0, totalMiB: 4096 } };
       const said = (extra) => RamPlan.from({ ...answer, ...extra }).holdsWords().title;
       return [said({ rolesUnheld: ["context", "parallel"] }).endsWith("Roles with no alias were counted as an empty field: Context window, Parallel requests."),
               said({}).includes("no alias"), RamPlan.from({ ...answer, rolesUnheld: ["context"] }).unheld,
               RamPlan.from({ ...answer, rolesUnheld: "context" }).unheld];
     })()""",
     '[true,false,["context"],[]]',
     "план RAM контроллера называет роли, взвешенные без алиаса (`rolesUnheld`), их именами; negative: ответ без них ничего "
     "не добавляет, а не список — не роли"),

    ("the_role_words_of_values_are_the_controller_s", "",
     r"""(() => {
       const wrong = VALUES_TABLE.roles.filter((one) => sortedJson(AliasRoles.laidOf(catalogOf(one.hand), one.engineId, one.values)) !== sortedJson(one.laid))
         .map((one) => one.say);
       const handed = VALUES_TABLE.roles.find((one) => one.hand);
       const laid = AliasRoles.laidOf(catalogOf(handed.hand), handed.engineId, handed.values);
       const roles = AliasRoles.of(null, { [AliasRoles.KEY]: laid });
       return [wrong, VALUES_TABLE.roles.length, VALUES_TABLE.roles.map((one) => Object.keys(one.laid).length), roles.value(AliasRoles.DRAFT_DEVICE).answer,
               roles.word(AliasRoles.CONTEXT), roles.value(AliasRoles.PARALLEL).answer, roles.value("target-language").answer,
               AliasRoles.laidOf(null, "E1", { context: "8192" }), [true, false, 4, " x ", "  ", null, undefined, [1]].map(AliasRoles.valueWord)];
     })()""",
     '[[],5,[26,26,7,26,0],"unset","4096","unset","noHolder",{},["true","false","4","x",null,null,null,null]]',
     "слова ролей сборки на значениях, которые форма кладёт из своих значений, — слова контроллера (`AliasRoles::words_of`) в каждом "
     "случае таблицы: слово без краевых пробелов, переключатель словом true или false, пустое слово — нет значения, роль, чей держатель "
     "молчит на айдишнике сборки, — не роль сборки; роль, переданная другому алиасу, читается в значении нового держателя; negative: "
     "счёт случаев и ролей ловит пустую таблицу, без алиасов ролей нет, а значение-список — не слово"),

    ("a_refusal_names_the_role_by_its_name", "",
     r"""[errorWords({ key: "aliasRoleNoHolder", params: { role: "primary-gpu" }, error: "no alias holds the role primary-gpu" }),
         errorWords({ key: "aliasRoleNoField", params: { role: "kv-cache", engine: "whisper" }, error: "whisper keeps the role kv-cache in no field" }),
         errorWords({ key: "aliasRoleNoHolder", params: { role: "role-of-a-newer-controller" }, error: "x" }),
         AliasRoles.name("context", t), AliasRoles.unheldWords([], t)]""",
     '["No alias holds the role “Main GPU”. Give the role to an alias on /params.",'
     '"whisper keeps the role “KV cache type” in no field.",'
     '"No alias holds the role “role-of-a-newer-controller”. Give the role to an alias on /params.",'
     '"Context window",""]',
     "отказ 409, который контроллер называет ID роли, страница говорит именем роли на языке читателя; negative: роль, которой "
     "страница не знает, названа своим ID, а не ключом перевода; нет ролей без алиаса — нет слов"),
]


if __name__ == "__main__":
    sys.exit(run("js alias-roles", ".probe_js_alias_roles.tmp.mjs", PREAMBLE, PINS))
