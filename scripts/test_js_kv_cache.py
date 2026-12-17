#!/usr/bin/env python3
"""Snapshot of static/js/kv-cache.js — the browser's copy of "a quantized V cache needs flash attention".

The rule is the program's (rust/crates/rules/src/cell_config.rs KvCache) and the browser says it at Apply, before the cell crashes
four times and gives up (2026-10-14). The two copies run ONE table of cases, contract/kv_cache.json:
which pair is refused, in which spellings, and what is not (flash attention unstated, a K cache, the types of plain numbers).
The draft model's V cache is held to the same rule (issue #202): the engine checks it in the draft context's constructor,
beside the same flash-attn switch; the draft's K cache needs no flash attention. A case the copies would answer differently
turns this red or rust/crates/admin/tests/contract.rs red. Both copies read a build by role (#650): the cases are builds on fields of
llama.cpp, read through the fields the controller's registry row names for each role (`roleFields`, contract/controller.json); a build
on values says the same roles in the words laid on it (`roleWords`), and gives the K and V halves one value.

Run: python3 scripts/test_js_kv_cache.py
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _js_pins import run  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CASES = json.loads((ROOT / "contract" / "kv_cache.json").read_text(encoding="utf-8"))["cases"]
LLAMA = next(row for row in json.loads((ROOT / "contract" / "controller.json").read_text(encoding="utf-8"))["runners"]
             if row["id"] == "llama-server")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const K = await import(pathToFileURL(process.env.JS_ROOT + "/kv-cache.js").href);
const { AliasRoles } = await import(pathToFileURL(process.env.JS_ROOT + "/alias-roles.js").href);
const CASES = """ + json.dumps(CASES) + r""";
const LLAMA = """ + json.dumps(LLAMA) + r""";
// A build of llama.cpp read by role, and the field a refusal's cache names: its V half, the last of the role's fields.
const R = (config) => AliasRoles.of(LLAMA, config);
const type = (config) => K.KvCache.refusedType(R(config));
const field = (config) => { const role = K.KvCache.refusedRole(R(config)); return role ? AliasRoles.fields(LLAMA, role).at(-1) : ""; };
const reset = () => {};
"""

PINS = [
    ("the_table_of_cases", "",
     r"""CASES.filter((c) => type(c.config) !== c.refused || field(c.config) !== c.field).map((c) => c.say)""",
     "[]",
     "таблица случаев — та же, что у программы: каждый ответ совпал, и тип, и поле (названы только расхождения)"),

    ("the_table_says_both_answers", "",
     r"""[CASES.filter((c) => c.refused).length > 3, CASES.filter((c) => !c.refused).length > 6, CASES.length]""",
     "[true,true," + str(len(CASES)) + "]",
     "в таблице есть и «нельзя», и «можно»: таблица, которая всегда говорит «можно», ничего не держит"),

    ("what_plain_numbers_are", "",
     r"""[K.KvCache.PLAIN, type({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "f32" }), type({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "q4_1" })]""",
     '[["","f32","f16","bf16"],"","q4_1"]',
     "типы из чисел без сжатия — f32, f16, bf16 и пустой (умолчание llama.cpp); q4_1 при выключенном flash attention — отказ"),

    ("no_config_is_no_refusal", "",
     r"""[type(), type(null), type({}), type({ ENABLE_FLASH_ATTN: 0, CACHE_TYPE_V: "q8_0" }), type({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "q8_0" })]""",
     '["","","","","q8_0"]',
     "нет настроек — нет отказа; число 0 в поле — «не задано», как его читает сервер (#668: Coerce::text, `str(value or \"\")`; role_words.rs:208): flash attention не сказан — "
     "llama.cpp решает сам, отказа нет; negative: строка «0» — слово, «выключено», отказ"),

    # Issue #202: the draft's V cache is held to the same rule, and the refusal names the draft's field —
    # the way out is that field's to take. The draft's K cache needs no flash attention.
    ("the_drafts_v_cache_is_refused_by_the_same_rule", "",
     r"""[type({ ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }),
         field({ ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }),
         type({ ENABLE_FLASH_ATTN: "1", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }),
         type({ ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_V: "f16" }),
         type({ SPEC_DRAFT_CACHE_TYPE_V: "q8_0" })]""",
     '["q8_0","SPEC_DRAFT_CACHE_TYPE_V","","",""]',
     "квантованный V черновика без flash attention — отказ с именем поля черновика; с включённым flash attention, с типом f16 и с несказанным flash attention — проходит"),

    ("the_drafts_k_cache_needs_no_flash_attention", "",
     r"""[type({ ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_K: "q8_0", SPEC_DRAFT_CACHE_TYPE_V: "f16" }),
         field({ ENABLE_FLASH_ATTN: "0", SPEC_DRAFT_CACHE_TYPE_K: "q8_0" })]""",
     '["",""]',
     "K черновика не требует flash attention: движок проверяет только тип V"),

    # #650: a build on values says the roles in the words laid on it, one value for both halves of a cache; a role no alias holds is
    # read as its empty field — flash attention held by no alias is unsaid, and llama.cpp decides.
    ("a_build_on_values_is_refused_as_its_build_on_fields", "",
     r"""[type({ roleWords: { "flash-attention": "0", "kv-cache": "q8_0", "draft-kv-cache": null } }),
         field({ roleWords: { "flash-attention": "0", "kv-cache": "q8_0", "draft-kv-cache": null } }),
         type({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_K: "q8_0", CACHE_TYPE_V: "q8_0" }),
         field({ roleWords: { "flash-attention": "off", "kv-cache": "f16", "draft-kv-cache": "q4_0" } }),
         type({ roleWords: { "kv-cache": "q8_0" } }),
         type({ roleWords: { "flash-attention": "1", "kv-cache": "q8_0" } })]""",
     '["q8_0","CACHE_TYPE_V","q8_0","SPEC_DRAFT_CACHE_TYPE_V","",""]',
     "сборка на значениях получает тот же отказ, что сборка на полях; кэш черновика — свой отказ; negative: flash-внимание без "
     "алиаса не сказано — отказа нет, как у пустого поля; включённое flash-внимание — отказа нет"),

    ("the_models_own_v_is_refused_first", "",
     r"""[field({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "q4_0", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }),
         type({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "q4_0", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" }),
         field({ ENABLE_FLASH_ATTN: "0", CACHE_TYPE_V: "f16", SPEC_DRAFT_CACHE_TYPE_V: "q8_0" })]""",
     '["CACHE_TYPE_V","q4_0","SPEC_DRAFT_CACHE_TYPE_V"]',
     "оба V квантованы — сначала отказ своей модели, один порядок для обеих копий; своя plain — отказ поля черновика"),
]


if __name__ == "__main__":
    sys.exit(run("js kv-cache", ".probe_js_kv_cache.tmp.mjs", PREAMBLE, PINS))