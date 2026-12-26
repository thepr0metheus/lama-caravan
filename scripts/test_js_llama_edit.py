#!/usr/bin/env python3
"""Snapshot of static/js/llama-edit.js — the cell editor: what it will launch.

The editor's form rules are pinned by value: effectiveRunnerId, artifact kinds,
compute-capability, device fields, runner registry, backup labels and model code
notes. The command preview itself is pinned in test_js_cell_previews.py.

The form is the globalThis.__fields dict (F({...})); fields carry the
"te-"/"tr-" prefix. Pins live as data in PINS; each runs in its own
try/catch after reset(). Time is frozen. The module is loaded FOR REAL
(_js_harness.mjs).

Run: python3 scripts/test_js_llama_edit.py
"""

import json
import os
import re
import subprocess
import sys
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def _said(key, **kw):
    """A string of the page's English table, with its placeholders filled: a pin quotes the words the operator reads, not a copy that can drift."""
    import re
    for one, raw in re.findall(r'^  (\w+): (".*"),$', (ROOT / "static/js/i18n/en.js").read_text(encoding="utf-8"), re.M):
        if one == key:
            text = json.loads(raw)
            for name, value in kw.items():
                text = text.replace("{" + name + "}", str(value))
            return text
    raise KeyError(key)


sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402
from _contract import Contract  # noqa: E402

STUBS = ("topology-render,topology-modals,cables,routers,cloud,history,dialogs,favorites,config-locator,"
         "onboarding,topology-dnd,canvas,usage-stats,dialog-llamas,models-page,system-page,onboarding-tours")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
st.setState({ config: {}, runners: [], artifacts: [], models: [], paths: {} });
st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [] });
Date.now = () => 1_700_000_100_000;
globalThis.__stubReturns = { "dialogs.appConfirm": async () => true };
const le = await import(pathToFileURL(process.env.JS_ROOT + "/llama-edit.js").href);
const rc = await import(pathToFileURL(process.env.JS_ROOT + "/remote-cells.js").href);
const cst = await import(pathToFileURL(process.env.JS_ROOT + "/constants.js").href);
const ui = st.ui;
const norm = (s) => String(s).replace(/\s+/g, " ").trim();
const toastEl = () => ({ textContent: "", classList: { add() {}, remove() {} } });
const F = (fields) => { globalThis.__fields = { toast: toastEl(), ...fields }; };
const reset = () => { st.setState({ config: {}, runners: [], artifacts: [], models: [], paths: {} });
  st.setTopology({ proxies: [], clients: [], routers: [], assignments: {}, nodes: [] });
  F({}); globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = {}; globalThis.__stubReturns = { "dialogs.appConfirm": async () => true };
  for (const c of [rc._stoppingHosts, rc._stoppingCells, rc._deletingSlots, rc._newReservedCells, rc._pendingCellActions, rc._reservingCells]) c.clear(); };
const calls = () => globalThis.__fetchCalls.map((c) => ({ path: c.path, method: c.method, body: c.body }));
const toastText = () => globalThis.__fields.toast.textContent;
const out = {};
"""

# (id, setup, expression, expected JSON string, message). Filled from the pin
# workflow; see the OOP-rewrite journal (private), phase 7, snapshot 6.
_WHISPER = "st.setState({ ...st.state, runners: " + json.dumps([next(row for row in Contract.table("controller")["runners"] if row["id"] == "whisper")]) + " });"
_TRANSLATE = "st.setState({ ...st.state, runners: " + json.dumps([next(row for row in Contract.table("controller")["runners"] if row["id"] == "translate")]) + " });"
#: Every row of the registry as the program sends it: the packages' tables of models (`table`), formats and pickers among them.
_RUNNERS = "st.setState({ ...st.state, runners: " + json.dumps(Contract.table("controller")["runners"]) + " });"
#: Two packages of no id the page knows (issue #440): one declares the ending of its file, the other a table of models in a field of its
#: own — the kinds and the fields are theirs, so a rule that read an id or a kind word of its own goes red here.
_MADE_UP = ('st.setState({ ...st.state, runners: [{ id: "zeta", formats: ["zeta"], artifacts: ["zeta-pack"], modelField: "MODEL_FILE", sharedPicker: "source" },'
            ' { id: "omega", modelField: "OMEGA_MODEL", sharedPicker: "carrier", artifacts: ["omega-word"], formats: ["*"],'
            ' table: { name: "Omega", default: "a", anyCase: false, rows: [{ word: "a", label: "A", path: "oa/omega/default" }, { word: "b", label: "B", path: "ob/omega/default" }] } },'
            ' { id: "sigma", modelField: "SIGMA_MODEL", sharedPicker: "aim", artifacts: ["*"], formats: ["*"] },'
            ' { id: "kappa", formats: ["kpk"], artifacts: ["*"], modelField: "MODEL_FILE", sharedPicker: "source" }] });')


PINS = [
    ('prism_native',
     'st.setState({runners:[{id:"prism",llamaConfig:true}]});',
     '[le.usesLlamaConfig("prism"), le.usesLlamaConfig("unknown")]',
     '[true,false]',
     'Prism использует параметры GGUF; неизвестный runner их не наследует'),

    # ── Runner selection ──
    ('er_explicit_trimmed',
     'F({ "te-RUNNER": { value: "  whisper  " } });',
     'le.effectiveRunnerId("te-")',
     '"whisper"',
     'positive: явный RUNNER берётся с обрезкой пробелов'),
    ('er_explicit_beats_kind',
     'F({ "te-RUNNER": { value: "vllm" }, "te-CELL_KIND": { value: "command" } });',
     'le.effectiveRunnerId("te-")',
     '"vllm"',
     'positive: явный RUNNER важнее CELL_KIND=command'),
    ('er_kind_command_custom',
     'F({ "te-CELL_KIND": { value: "command" } });',
     'le.effectiveRunnerId("te-")',
     '"custom"',
     'positive: без RUNNER: CELL_KIND=command → custom'),
    ('er_kind_command_runner_ws',
     'F({ "te-RUNNER": { value: "   " }, "te-CELL_KIND": { value: "command" } });',
     'le.effectiveRunnerId("te-")',
     '"custom"',
     'boundary: RUNNER из одних пробелов = пустой → решает CELL_KIND'),
    ('er_kind_other_llama',
     'F({ "te-CELL_KIND": { value: "llama" } });',
     'le.effectiveRunnerId("te-")',
     '"llama-server"',
     'negative: CELL_KIND≠command → llama-server'),
    ('er_no_fields_llama',
     'F({});',
     'le.effectiveRunnerId("te-")',
     '"llama-server"',
     'negative: полей нет вовсе → llama-server'),
    ('er_tr_prefix',
     'F({ "tr-RUNNER": { value: "moonshine" } });',
     'le.effectiveRunnerId("tr-")',
     '"moonshine"',
     'positive: префикс tr- читает поле tr-RUNNER'),
    ('er_prefix_isolation',
     'F({ "tr-RUNNER": { value: "moonshine" }, "tr-CELL_KIND": { value: "command" } });',
     'le.effectiveRunnerId("te-")',
     '"llama-server"',
     'negative: поля tr- не протекают в te-'),
    ('er_kind_command_ws_llama',
     'F({ "te-CELL_KIND": { value: " command " } });',
     'le.effectiveRunnerId("te-")',
     '"custom"',
     'positive: CELL_KIND тримится — " command " даёт custom, как и на сервере'),
    ('er_kind_command_case_llama',
     'F({ "te-CELL_KIND": { value: "Command" } });',
     'le.effectiveRunnerId("te-")',
     '"custom"',
     'positive: CELL_KIND не зависит от регистра — «Command» даёт custom, как и на сервере'),
    ('er_kind_command_exact_custom',
     'F({ "te-CELL_KIND": { value: "command" } });',
     'le.effectiveRunnerId("te-")',
     '"custom"',
     'positive: точное "command" в CELL_KIND даёт custom (контроль к двум as-is выше)'),
    # ── artifacts_devices ──
    ('ak_moonshine',
     _RUNNERS,
     '[le.artifactKind("medium-streaming-en/moonshine-ai/quantized_26_11_02"), le.artifactKind("moonshine/en")]',
     '["moonshine-lang","safetensors"]',
     'positive: папка языка Moonshine — вид, который называет его пакет (`artifacts`), по его таблице моделей (#440); '
     'negative: значение прежнего выбора «moonshine/<язык>» — не папка ни одной таблицы, вида пакета у него нет'),
    ('ak_whisper',
     _WHISPER,
     'le.artifactKind("faster-whisper-large-v3-turbo/mobiuslabsgmbh/default")',
     '"whisper-size"',
     'whisper: папка CTranslate2 использует автора репозитория turbo'),
    ('ak_whisper_other_repo',
     '',
     'le.artifactKind("whisper/models--openai--whisper-large")',
     '"safetensors"',
     'as-is: artifactKind: whisper-репо не от Systran проваливается в safetensors (префикс строгий, как есть)'),
    ('ak_nllb',
     _TRANSLATE,
     'le.artifactKind("translate/models--facebook--nllb-200-distilled-600M")',
     '"safetensors"',
     'negative: кэш прежней раскладки — не папка таблицы NLLB: с #436 его не отдаёт ни один старт, и страница не читает его моделью таблицы (#440)'),
    ('ak_nllb_library_folder',
     _TRANSLATE,
     '[le.artifactKind("nllb-200-distilled-600M/facebook/default"), le.artifactKind("translate/models--someone--nllb-finetune"), le.artifactKind("nllb-finetune/someone/default")]',
     '["nllb-repo","safetensors","safetensors"]',
     'positive: папка библиотеки модели из таблицы — nllb-repo (#228); negative: кэш прежнего любого репозитория и такая же папка репозитория не из таблицы — не угадываются'),
    ('ak_seamless_found',
     'st.setState({ ...st.state, runners: [{ id: "seamless", artifacts: ["seamless-st"], stArchs: ["seamless_m4t", "seamless_m4t_v2"] }] });'
     ' st.state.artifacts = [{ path: "st/seamless-m4t-v2", arch: "seamless_m4t_v2" }];',
     'le.artifactKind("st/seamless-m4t-v2")',
     '"safetensors"',
     'positive: artifactKind: не-gguf путь из state.artifacts с arch seamless_m4t* сохраняет носитель safetensors'),
    ('ak_st_found_other_arch',
     'st.state.artifacts = [{ path: "st/qwen", arch: "qwen2" }];',
     'le.artifactKind("st/qwen")',
     '"safetensors"',
     'negative: artifactKind: найденный не-gguf артефакт с другой arch даёт safetensors'),
    ('ak_st_not_found',
     '',
     'le.artifactKind("st/whatever-dir")',
     '"safetensors"',
     'positive: artifactKind: не-gguf путь, которого нет в state.artifacts, всё равно safetensors'),
    ('ak_st_artifacts_undefined',
     'st.state.artifacts = undefined;',
     'le.artifactKind("st/whatever-dir")',
     '"safetensors"',
     'boundary: artifactKind: state.artifacts=undefined не роняет, не-gguf → safetensors'),
    ('ak_gguf_asr',
     'st.state.models = [{ path: "m/gigaam.gguf", ggufMeta: { sttVariant: "gigaam" } }];',
     'le.artifactKind("m/gigaam.gguf")',
     '"asr-gguf"',
     'positive: artifactKind: .gguf из state.models с ggufMeta.sttVariant даёт asr-gguf'),
    ('ak_gguf_llm',
     'st.state.models = [{ path: "m/qwen.gguf", ggufMeta: {} }];',
     'le.artifactKind("m/qwen.gguf")',
     '"llm-gguf"',
     'negative: artifactKind: .gguf из state.models без sttVariant даёт llm-gguf'),
    ('ak_gguf_llm_no_meta',
     'st.state.models = [{ path: "m/qwen.gguf" }];',
     'le.artifactKind("m/qwen.gguf")',
     '"llm-gguf"',
     'boundary: artifactKind: .gguf без ggufMeta вовсе — тоже llm-gguf'),
    ('ak_gguf_unknown',
     '',
     'le.artifactKind("m/unknown.gguf")',
     '""',
     'as-is: artifactKind: .gguf, которого нет в state.models, даёт "" (неизвестное никогда не блокирует, как есть)'),
    ('ak_gguf_models_undefined',
     'st.state.models = undefined;',
     'le.artifactKind("m/unknown.gguf")',
     '""',
     'boundary: artifactKind: state.models=undefined не роняет, .gguf → ""'),
    ('ak_empty',
     '',
     'le.artifactKind("")',
     '""',
     'negative: artifactKind: пустая строка даёт ""'),
    ('ak_whitespace',
     '',
     'le.artifactKind("   ")',
     '""',
     'boundary: artifactKind: одни пробелы даёт "" (trim)'),
    ('ak_undefined',
     '',
     'le.artifactKind(undefined)',
     '""',
     'boundary: artifactKind: undefined даёт ""'),
    ('ak_upper_GGUF_found',
     'st.state.models = [{ path: "m/X.GGUF", ggufMeta: {} }];',
     'le.artifactKind("m/X.GGUF")',
     '"llm-gguf"',
     'boundary: artifactKind: суффикс .GGUF в верхнем регистре считается gguf, поиск по точному пути'),
    ('ak_trimmed_lookup',
     'st.state.models = [{ path: "m/qwen.gguf", ggufMeta: {} }];',
     'le.artifactKind("  m/qwen.gguf  ")',
     '"llm-gguf"',
     'boundary: artifactKind: пробелы вокруг пути срезаются до поиска в state.models'),
    ('ak_precedence_moonshine_gguf',
     'st.state.models = [{ path: "moonshine/x.gguf", ggufMeta: {} }];',
     'le.artifactKind("moonshine/x.gguf")',
     '"llm-gguf"',
     'boundary: GGUF в папке «moonshine» — GGUF: вид дают заявки пакетов, а не начало пути (#440)'),
    ('cap_rtx5090',
     '',
     'le.gpuComputeCap("NVIDIA GeForce RTX 5090")',
     '12',
     'positive: gpuComputeCap: RTX 5090 → 12 (Blackwell consumer)'),
    ('cap_rtx50_substring_rtx5000',
     '',
     'le.gpuComputeCap("NVIDIA RTX 5000 Ada")',
     '12',
     'as-is: gpuComputeCap: RTX 5000 Ada попадает под /RTX 50/ и даёт 12 вместо 8.9 (как есть)'),
    ('cap_b200',
     '',
     'le.gpuComputeCap("NVIDIA B200")',
     '10',
     'positive: gpuComputeCap: B200 → 10 (Blackwell datacenter)'),
    ('cap_gb10',
     '',
     'le.gpuComputeCap("NVIDIA GB10")',
     '10',
     'positive: gpuComputeCap: GB10 → 10'),
    ('cap_gb100',
     '',
     'le.gpuComputeCap("NVIDIA GB100")',
     '10',
     'boundary: gpuComputeCap: GB100 → 10 (\\bGB[12]0 без правой границы ловит и GB100)'),
    ('cap_gb300',
     '',
     'le.gpuComputeCap("NVIDIA GB300")',
     'null',
     'as-is: gpuComputeCap: GB300 (Blackwell Ultra) не в карте → null (как есть)'),
    ('cap_h100',
     '',
     'le.gpuComputeCap("NVIDIA H100 80GB HBM3")',
     '9',
     'positive: gpuComputeCap: H100 → 9 (Hopper)'),
    ('cap_gh200',
     '',
     'le.gpuComputeCap("GH200")',
     '9',
     'positive: gpuComputeCap: GH200 → 9'),
    ('cap_rtx4090',
     '',
     'le.gpuComputeCap("NVIDIA GeForce RTX 4090")',
     '8.9',
     'positive: gpuComputeCap: RTX 4090 → 8.9 (Ada)'),
    ('cap_l4',
     '',
     'le.gpuComputeCap("NVIDIA L4")',
     '8.9',
     'positive: gpuComputeCap: L4 → 8.9'),
    ('cap_l40s',
     '',
     'le.gpuComputeCap("NVIDIA L40S")',
     '8.9',
     'boundary: gpuComputeCap: L40S → 8.9 (\\bL40 без правой границы)'),
    ('cap_rtx3050',
     '',
     'le.gpuComputeCap("NVIDIA GeForce RTX 3050")',
     '8.6',
     'positive: gpuComputeCap: RTX 3050 → 8.6 (Ampere)'),
    ('cap_a2000',
     '',
     'le.gpuComputeCap("NVIDIA RTX A2000")',
     'null',
     'as-is: gpuComputeCap: RTX A2000 (Ampere) не матчится ни \\bA2\\b, ни A[45]000 → null (как есть)'),
    ('cap_a2',
     '',
     'le.gpuComputeCap("NVIDIA A2")',
     '8.6',
     'boundary: gpuComputeCap: A2 → 8.6 (граница слова держит)'),
    ('cap_a16',
     '',
     'le.gpuComputeCap("NVIDIA A16")',
     '8.6',
     'positive: gpuComputeCap: A16 → 8.6'),
    ('cap_a1600',
     '',
     'le.gpuComputeCap("NVIDIA A1600")',
     'null',
     'negative: gpuComputeCap: A1600 не проходит границу \\bA16\\b → null'),
    ('cap_a5000',
     '',
     'le.gpuComputeCap("NVIDIA RTX A5000")',
     '8.6',
     'positive: gpuComputeCap: RTX A5000 → 8.6'),
    ('cap_a6000',
     '',
     'le.gpuComputeCap("NVIDIA RTX A6000")',
     '8.6',
     'positive: gpuComputeCap: RTX A6000 → 8.6'),
    ('cap_a100',
     '',
     'le.gpuComputeCap("NVIDIA A100-SXM4-80GB")',
     '8',
     'positive: gpuComputeCap: A100 → 8 (Ampere datacenter)'),
    ('cap_a30',
     '',
     'le.gpuComputeCap("NVIDIA A30")',
     '8',
     'positive: gpuComputeCap: A30 → 8'),
    ('cap_rtx2080',
     '',
     'le.gpuComputeCap("NVIDIA GeForce RTX 2080 Ti")',
     '7.5',
     'positive: gpuComputeCap: RTX 2080 Ti → 7.5 (Turing)'),
    ('cap_titan_rtx',
     '',
     'le.gpuComputeCap("TITAN RTX")',
     '7.5',
     'positive: gpuComputeCap: TITAN RTX → 7.5'),
    ('cap_t4',
     '',
     'le.gpuComputeCap("Tesla T4")',
     '7.5',
     'positive: gpuComputeCap: T4 → 7.5'),
    ('cap_t400',
     '',
     'le.gpuComputeCap("NVIDIA T400")',
     'null',
     'negative: gpuComputeCap: T400 не проходит \\bT4\\b → null'),
    ('cap_v100',
     '',
     'le.gpuComputeCap("Tesla V100-PCIE-16GB")',
     '7',
     'positive: gpuComputeCap: V100 → 7 (Volta)'),
    ('cap_gtx1080',
     '',
     'le.gpuComputeCap("NVIDIA GeForce GTX 1080")',
     'null',
     'negative: gpuComputeCap: GTX 1080 (Pascal) → null'),
    ('cap_lowercase',
     '',
     'le.gpuComputeCap("nvidia geforce rtx 3090")',
     '8.6',
     'boundary: gpuComputeCap: строчные буквы приводятся к верхнему регистру → 8.6'),
    ('cap_empty',
     '',
     'le.gpuComputeCap("")',
     'null',
     'negative: gpuComputeCap: пустая строка → null'),
    ('cap_undefined',
     '',
     'le.gpuComputeCap(undefined)',
     'null',
     'boundary: gpuComputeCap: undefined → null'),
    ('dev_cpu_wins',
     '',
     'le._envDeviceState("TTS_DEVICE=cuda\\nTTS_DEVICE=cpu", "")',
     '"cpu"',
     'positive: _envDeviceState: при cuda и cpu в ENV побеждает cpu'),
    ('dev_cpu_wins_cmd_gpu',
     '',
     'le._envDeviceState("TTS_DEVICE=cpu", "python x.py --device cuda")',
     '"cpu"',
     'positive: _envDeviceState: cpu в ENV побеждает --device cuda в команде'),
    ('dev_cvd_empty',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES=", "")',
     '"cpu"',
     'positive: _envDeviceState: пустой CUDA_VISIBLE_DEVICES= → cpu'),
    ('dev_cvd_empty_dquotes',
     '',
     'le._envDeviceState(\'CUDA_VISIBLE_DEVICES=""\', "")',
     '"cpu"',
     'positive: _envDeviceState: CUDA_VISIBLE_DEVICES="" (двойные кавычки) → cpu'),
    ('dev_cvd_empty_squotes',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES=\'\'", "")',
     '"cpu"',
     "positive: _envDeviceState: CUDA_VISIBLE_DEVICES='' (одинарные кавычки) → cpu"),
    ('dev_cvd_empty_mid',
     '',
     'le._envDeviceState("FOO=1\\nCUDA_VISIBLE_DEVICES=\\nBAR=2", "")',
     '"cpu"',
     'boundary: _envDeviceState: пустой CUDA_VISIBLE_DEVICES= в середине строк → cpu'),
    ('dev_cvd_zero',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES=0", "")',
     '"auto"',
     'negative: _envDeviceState: CUDA_VISIBLE_DEVICES=0 не cpu → auto'),
    ('dev_cvd_in_cmd_ignored',
     '',
     'le._envDeviceState("", "CUDA_VISIBLE_DEVICES= python x.py")',
     '"auto"',
     'negative: _envDeviceState: пустой CUDA_VISIBLE_DEVICES в команде (не в ENV) не учитывается → auto'),
    ('dev_device_eq_gpu',
     '',
     'le._envDeviceState("", "python x.py --device=gpu")',
     '"gpu"',
     'positive: _envDeviceState: --device=gpu только в команде → gpu'),
    ('dev_device_space_cuda',
     '',
     'le._envDeviceState("", "python x.py --device cuda")',
     '"gpu"',
     'positive: _envDeviceState: --device cuda через пробел только в команде → gpu'),
    ('dev_device_space_cpu_cmd',
     '',
     'le._envDeviceState("", "python x.py --device cpu")',
     '"cpu"',
     'positive: _envDeviceState: --device cpu только в команде → cpu'),
    ('dev_DEVICE_cudart',
     '',
     'le._envDeviceState("DEVICE=cudart", "")',
     '"auto"',
     'negative: _envDeviceState: DEVICE=cudart не проходит границу слова → auto'),
    ('dev_MYDEVICE_cuda',
     '',
     'le._envDeviceState("MYDEVICE=cuda", "")',
     '"auto"',
     'negative: _envDeviceState: MYDEVICE=cuda не якорится на начало имени → auto'),
    ('dev_DEVICE_cuda',
     '',
     'le._envDeviceState("DEVICE=cuda", "")',
     '"gpu"',
     'positive: _envDeviceState: DEVICE=cuda в ENV → gpu'),
    ('dev_TTS_DEVICE_gpu_lower',
     '',
     'le._envDeviceState("tts_device=GPU", "")',
     '"gpu"',
     'boundary: _envDeviceState: регистр не важен, tts_device=GPU → gpu'),
    ('dev_cpu_semicolon_cmd',
     '',
     'le._envDeviceState("", "TTS_DEVICE=cpu;python x.py")',
     '"cpu"',
     'positive: _envDeviceState: TTS_DEVICE=cpu в начале команды перед ; → cpu'),
    ('dev_TTS_DEVICE_cpux',
     '',
     'le._envDeviceState("TTS_DEVICE=cpux", "")',
     '"auto"',
     'negative: _envDeviceState: TTS_DEVICE=cpux не проходит \\b после cpu → auto'),
    ('dev_auto_empty',
     '',
     'le._envDeviceState("", "")',
     '"auto"',
     'negative: _envDeviceState: пустые ENV и команда → auto'),
    ('app_seamless_gpu_after_empty_pin',
     _RUNNERS + r"""
     const memory = await import(pathToFileURL(process.env.JS_ROOT + "/memory.js").href);
     const env = { value: 'A=1, CUDA_VISIBLE_DEVICES=01, # keep\nCUDA_VISIBLE_DEVICES = "", B=2' };
     const clicks = {};
     const box = { innerHTML: "", querySelector: () => null, querySelectorAll: (selector) => {
       if (selector !== ".compute-card:not(.disabled)") return [];
       return ["cpu", "gpu"].map(compute => ({ dataset: { compute }, addEventListener(event, fn) {
         if (event === "click") clicks[compute] = fn;
       } }));
     } };
     F({ "tr-RUNNER": { value: "seamless" }, "tr-ENV": env, "tr-computeTarget": box });
     const read = () => [memory.currentComputeMode("tr-"), [...box.innerHTML.matchAll(/data-pin-card="(\d+)"/g)].map(m => m[1])];
     """,
     r"""(() => {
       const saved = rc.CELL_FORM.held.gpus;
       try {
         rc.CELL_FORM.held.gpus = [{ index: 0 }, { index: 1 }];
         memory.refreshComputeTarget("tr-");
         const before = read();
         clicks.gpu();
         const gpu = [read(), env.value];
         clicks.cpu();
         return [before, gpu, read(), env.value];
       } finally { rc.CELL_FORM.held.gpus = saved; }
     })()""",
     json.dumps([["cpu", []], [["gpu", ["0", "1"]], "A=1\n# keep\nB=2\nTTS_DEVICE=cuda"],
                 ["cpu", []], "A=1\n# keep\nB=2\nTTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES="]),
     '#656: щелчок GPU после пустого закрепления с пробелом открывает выбор карт, CPU скрывает его, соседние строки целы'),
    ('app_spaced_pin_cpu_auto',
     r'const env = "A=1, CUDA_VISIBLE_DEVICES = 00, # CUDA_VISIBLE_DEVICES=1\nCUDA_VISIBLE_DEVICES\t=01, B=2";',
     '["cpu", "auto"].map(mode => le._applyDeviceToEnv(env, mode))',
     json.dumps(["A=1\n# CUDA_VISIBLE_DEVICES=1\nB=2\nTTS_DEVICE=cpu\nCUDA_VISIBLE_DEVICES=", "A=1\n# CUDA_VISIBLE_DEVICES=1\nB=2"]),
     '#656: CPU и Auto снимают все закрепления с пробелом перед знаком равенства, комментарий остаётся'),
    ('app_cpu_strips',
     '',
     'le._applyDeviceToEnv("FOO=1\\ntts_device=cuda\\ncuda_visible_devices=0\\nBAR=2", "cpu")',
     '"FOO=1\\nBAR=2\\nTTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES="',
     'positive: _applyDeviceToEnv cpu: старые TTS_DEVICE/CUDA_VISIBLE_DEVICES (любой регистр) выкинуты, остальное сохранено, дописаны две строки'),
    ('app_gpu_strips',
     '',
     'le._applyDeviceToEnv("FOO=1\\nTTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES=\\nBAR=2", "gpu")',
     '"FOO=1\\nBAR=2\\nTTS_DEVICE=cuda"',
     'positive: _applyDeviceToEnv gpu: cpu-строки сняты, дописана одна TTS_DEVICE=cuda'),
    ('app_auto_strips',
     '',
     'le._applyDeviceToEnv("FOO=1\\nTTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES=\\nBAR=2", "auto")',
     '"FOO=1\\nBAR=2"',
     'negative: _applyDeviceToEnv auto: device-строки сняты, ничего не дописано'),
    ('app_cpu_empty',
     '',
     'le._applyDeviceToEnv("", "cpu")',
     '"TTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES="',
     'boundary: _applyDeviceToEnv: пустой ENV + cpu → ровно две строки'),
    ('app_gpu_empty',
     '',
     'le._applyDeviceToEnv("", "gpu")',
     '"TTS_DEVICE=cuda"',
     'boundary: _applyDeviceToEnv: пустой ENV + gpu → одна строка'),
    ('app_auto_empty',
     '',
     'le._applyDeviceToEnv("", "auto")',
     '""',
     'negative: _applyDeviceToEnv: пустой ENV + auto → пустая строка'),
    ('app_undefined_cpu',
     '',
     'le._applyDeviceToEnv(undefined, "cpu")',
     '"TTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES="',
     'boundary: _applyDeviceToEnv: undefined ENV не роняет, cpu → две строки'),
    ('app_comma_split',
     '',
     'le._applyDeviceToEnv("A=1, B=2,C=3", "auto")',
     '"A=1\\nB=2\\nC=3"',
     'as-is: _applyDeviceToEnv: ввод через запятую переписывается через перевод строки (разделитель не сохраняется, как есть)'),
    ('app_blank_rows_dropped',
     '',
     'le._applyDeviceToEnv("A=1\\n\\n  \\nB=2", "auto")',
     '"A=1\\nB=2"',
     'boundary: _applyDeviceToEnv: пустые и пробельные строки выбрасываются'),
    ('app_unknown_mode',
     '',
     'le._applyDeviceToEnv("A=1", "banana")',
     '"A=1"',
     'negative: _applyDeviceToEnv: неизвестный режим ведёт себя как auto — ничего не дописывает'),
    ('app_MYTTS_DEVICE_kept',
     '',
     'le._applyDeviceToEnv("MYTTS_DEVICE=cpu", "auto")',
     '"MYTTS_DEVICE=cpu"',
     'negative: _applyDeviceToEnv: строка с префиксом перед TTS_DEVICE не снимается (якорь ^)'),
    ('rr_fallback_empty',
     '',
     'le.runnerRegistry()',
     '[{"id":"llama-server","icon":"🦙","labelKey":"runnerLlama","benefitsKey":"runnerLlamaBenefits","formats":["gguf"]},{"id":"custom","icon":"🛠️","labelKey":"runnerCustom","benefitsKey":"runnerCustomBenefits","formats":["*"]}]',
     'positive: runnerRegistry: state.runners=[] → встроенная пара llama-server/custom'),
    ('rr_fallback_undefined',
     'st.state.runners = undefined;',
     'le.runnerRegistry()',
     '[{"id":"llama-server","icon":"🦙","labelKey":"runnerLlama","benefitsKey":"runnerLlamaBenefits","formats":["gguf"]},{"id":"custom","icon":"🛠️","labelKey":"runnerCustom","benefitsKey":"runnerCustomBenefits","formats":["*"]}]',
     'boundary: runnerRegistry: state.runners=undefined → та же встроенная пара'),
    ('rr_fallback_nonarray',
     'st.state.runners = { id: "x" };',
     'le.runnerRegistry()',
     '[{"id":"llama-server","icon":"🦙","labelKey":"runnerLlama","benefitsKey":"runnerLlamaBenefits","formats":["gguf"]},{"id":"custom","icon":"🛠️","labelKey":"runnerCustom","benefitsKey":"runnerCustomBenefits","formats":["*"]}]',
     'boundary: runnerRegistry: state.runners не массив → встроенная пара'),
    ('rr_provided',
     'st.state.runners = [{ id: "moonshine", icon: "🌙", artifacts: ["moonshine-lang"] }];',
     'le.runnerRegistry()',
     '[{"id":"moonshine","icon":"🌙","artifacts":["moonshine-lang"]}]',
     'negative: runnerRegistry: непустой state.runners возвращается как есть, без встроенной пары'),
    # The VRAM a start takes whatever the model files weigh, read off the registry's fixed plan (runner.py vram_plan): the
    # form's estimate bar and the stopped cell's chip both ask here. GB, not MiB; 0 where the registry has no fixed figure.
    ('fixed_vram_gb',
     'st.setState({runners:[{id:"minicpm-omni",vramPlan:{fixedMiB:12800}},{id:"personaplex",vramPlan:{fixedMiB:20480}},'
     '{id:"strata",vramPlan:{takesFree:true,floorMiB:6144}},{id:"zero",vramPlan:{fixedMiB:0}},{id:"llama-server"}]});',
     '["minicpm-omni","personaplex","strata","zero","llama-server","unknown"].map((id) => le.runnerFixedVramGb(id))',
     '[12.5,20,0,0,0,0]',
     'positive: фиксированный план реестра — в ГБ (12800 МиБ → 12.5, 20480 → 20); negative: план «берёт свободное» (Strata), нулевая цифра, '
     'раннер без плана и неизвестный id дают 0, а не догадку'),
    ('fixed_vram_gb_fallback_registry',
     'st.state.runners = undefined;',
     'le.runnerFixedVramGb("llama-server")',
     '0',
     'boundary: реестр ещё не пришёл (встроенная пара) — плана нет, ноль, без ошибки'),
    ('cp_gone',
     '',
     '[typeof le.COMMAND_PRESETS, typeof le.populateCommandPresets]',
     '["undefined","undefined"]',
     'the command tab has no presets (1.3.611): whisper and the TTS engines are runners of their own; negative: no button '
     'that pastes a command stands in for a server — what the owner turned down on 2026-10-15 and 2026-10-21'),
    ('cap_h200',
     '',
     'le.gpuComputeCap("NVIDIA H200")',
     '9',
     'positive: gpuComputeCap: H200 → 9 (Hopper, альтернатива H200)'),
    ('cap_a40',
     '',
     'le.gpuComputeCap("NVIDIA A40")',
     '8.6',
     'positive: gpuComputeCap: A40 → 8.6 (альтернатива \\bA(40)\\b)'),
    ('cap_a10',
     '',
     'le.gpuComputeCap("NVIDIA A10")',
     '8.6',
     'positive: gpuComputeCap: A10 → 8.6 (альтернатива \\bA(10)\\b)'),
    ('cap_b100',
     '',
     'le.gpuComputeCap("NVIDIA B100")',
     '10',
     'positive: gpuComputeCap: B100 → 10 (альтернатива \\bB[12]00\\b, единица)'),
    ('cap_gb200',
     '',
     'le.gpuComputeCap("NVIDIA GB200")',
     '10',
     'positive: gpuComputeCap: GB200 → 10 (\\bGB[12]0 — префикс GB20)'),
    ('cap_gb20',
     '',
     'le.gpuComputeCap("NVIDIA GB20")',
     '10',
     'positive: gpuComputeCap: GB20 → 10 (\\bGB[12]0 без правой границы)'),
    ('cap_rtx_a4000',
     '',
     'le.gpuComputeCap("NVIDIA RTX A4000")',
     '8.6',
     'positive: gpuComputeCap: RTX A4000 → 8.6 (A[45]000, четвёрка)'),
    ('cap_l40',
     '',
     'le.gpuComputeCap("NVIDIA L40")',
     '8.9',
     'positive: gpuComputeCap: голый L40 → 8.9 (\\bL40 без суффикса S)'),
    ('cap_rtx4000_ada',
     '',
     'le.gpuComputeCap("NVIDIA RTX 4000 Ada Generation")',
     '8.9',
     'as-is: gpuComputeCap: RTX 4000 Ada → 8.9 — верно только по совпадению подстроки /RTX 40/, а не по распознаванию Ada-воркстейшн карты'),
    ('cap_rtx2000_ada',
     '',
     'le.gpuComputeCap("NVIDIA RTX 2000 Ada Generation")',
     '7.5',
     'as-is: gpuComputeCap: RTX 2000 Ada (Ada, реально 8.9) → 7.5 — /RTX 20/ читает воркстейшн-Ada как Turing; НЕВЕРНЫЙ не-null ответ'),
    ('cap_rtx500_ada',
     '',
     'le.gpuComputeCap("NVIDIA RTX 500 Ada Generation Laptop GPU")',
     '12',
     'as-is: gpuComputeCap: RTX 500 Ada (Ada, реально 8.9) → 12 — /RTX 50/ ловит префикс «RTX 500»; НЕВЕРНЫЙ Blackwell-ответ'),
    ('cap_rtx4500_ada',
     '',
     'le.gpuComputeCap("NVIDIA RTX 4500 Ada Generation")',
     'null',
     'as-is: gpuComputeCap: RTX 4500 Ada → null (ни одна семья не матчит «RTX 45», хотя это Ada 8.9)'),
    ('cap_a10g',
     '',
     'le.gpuComputeCap("NVIDIA A10G")',
     'null',
     'as-is: gpuComputeCap: A10G (имя в AWS) → null — \\bA10\\b не проходит перед буквой G'),
    ('cap_rtx_pro_6000',
     '',
     'le.gpuComputeCap("NVIDIA RTX PRO 6000 Blackwell")',
     'null',
     'as-is: gpuComputeCap: RTX PRO 6000 Blackwell → null (Blackwell-воркстейшн не в карте)'),
    ('cap_titan_v',
     '',
     'le.gpuComputeCap("TITAN V")',
     'null',
     'negative: gpuComputeCap: TITAN V → null (только TITAN RTX и \\bV100\\b в карте)'),
    ('cap_rtx5090_nospace',
     '',
     'le.gpuComputeCap("RTX5090")',
     'null',
     'negative: gpuComputeCap: «RTX5090» без пробела → null (шаблон требует «RTX 50»)'),
    ('cap_number',
     '',
     'le.gpuComputeCap(3090)',
     'null',
     'negative: gpuComputeCap(3090) → null (число стрингифицируется в «3090», без «RTX » не матчит)'),
    ('dev_comma_sep_cpu',
     '',
     'le._envDeviceState("FOO=1,TTS_DEVICE=cpu", "")',
     '"cpu"',
     'positive: _envDeviceState: запятая — допустимый разделитель перед TTS_DEVICE=cpu → cpu'),
    ('dev_cvd_empty_comma_term',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES=,X=1", "")',
     '"cpu"',
     'positive: _envDeviceState: пустой CUDA_VISIBLE_DEVICES= с запятой-терминатором → cpu'),
    ('dev_cvd_lowercase_asis',
     '',
     'le._envDeviceState("cuda_visible_devices=", "")',
     '"auto"',
     'as-is: _envDeviceState: строчный cuda_visible_devices= → auto — регэксп без /i, тогда как _applyDeviceToEnv стирает эту строку без учёта регистра (асимметрия чтения и записи)'),
    ('dev_cvd_empty_beats_gpu',
     '',
     'le._envDeviceState("TTS_DEVICE=cuda\\nCUDA_VISIBLE_DEVICES=", "")',
     '"cpu"',
     'positive: _envDeviceState: пустой CUDA_VISIBLE_DEVICES= перевешивает явный TTS_DEVICE=cuda → cpu (оба в первом if)'),
    ('dev_device_eq_cpu',
     '',
     'le._envDeviceState("", "--device=cpu")',
     '"cpu"',
     'positive: _envDeviceState: --device=cpu в команде (форма с «=») → cpu'),
    ('dev_MYTTS_DEVICE_cpu',
     '',
     'le._envDeviceState("MYTTS_DEVICE=cpu", "")',
     '"auto"',
     'negative: _envDeviceState: MYTTS_DEVICE=cpu → auto (якорь начала/разделителя, cpu-сторона)'),
    ('dev_TTS_DEVICE_cuda_colon',
     '',
     'le._envDeviceState("TTS_DEVICE=cuda:0", "")',
     '"gpu"',
     'positive: _envDeviceState: TTS_DEVICE=cuda:0 → gpu (\\b перед двоеточием)'),
    ('dev_DEVICE_CPU_upper',
     '',
     'le._envDeviceState("DEVICE=CPU", "")',
     '"cpu"',
     'positive: _envDeviceState: DEVICE=CPU в верхнем регистре → cpu (флаг /i)'),
    ('dev_cvd_quoted_zero',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES=\\"0\\"", "")',
     '"auto"',
     'negative: _envDeviceState: CUDA_VISIBLE_DEVICES="0" (кавычки с содержимым) → auto'),
    ('dev_cvd_empty_trailing_space',
     '',
     'le._envDeviceState("CUDA_VISIBLE_DEVICES= ", "")',
     '"cpu"',
     'positive: _envDeviceState: CUDA_VISIBLE_DEVICES= с хвостовым пробелом → cpu (пробел — терминатор)'),
    ('dev_MYCUDA_VISIBLE_DEVICES',
     '',
     'le._envDeviceState("MYCUDA_VISIBLE_DEVICES=", "")',
     '"auto"',
     'negative: _envDeviceState: MYCUDA_VISIBLE_DEVICES= → auto (якорь начала строки на CVD-проверке)'),
    ('dev_undefined_both',
     '',
     'le._envDeviceState(undefined, undefined)',
     '"auto"',
     'negative: _envDeviceState(undefined, undefined) → auto (шаблонная строка даёт «undefined», не бросает)'),
    ('app_semicolon_row_dropped_whole',
     '',
     'le._applyDeviceToEnv("TTS_DEVICE=cpu;B=2", "auto")',
     '""',
     'as-is: _applyDeviceToEnv: строка «TTS_DEVICE=cpu;B=2» выбрасывается ЦЕЛИКОМ вместе с B=2 — split только по \\n и запятой, тогда как _envDeviceState считает «;» разделителем'),
    ('app_leading_space_trimmed',
     '',
     'le._applyDeviceToEnv("  TTS_DEVICE=cpu\\nA=1", "auto")',
     '"A=1"',
     'positive: _applyDeviceToEnv: строка с ведущими пробелами тримится до проверки и стирается → «A=1»'),
    ('app_no_equals_kept',
     '',
     'le._applyDeviceToEnv("TTS_DEVICE\\nA=1", "auto")',
     '"TTS_DEVICE\\nA=1"',
     'negative: _applyDeviceToEnv: «TTS_DEVICE» без «=» не стирается (регэксп требует =)'),
    ('app_null_gpu',
     '',
     'le._applyDeviceToEnv(null, "gpu")',
     '"TTS_DEVICE=cuda"',
     'positive: _applyDeviceToEnv(null, gpu) → «TTS_DEVICE=cuda» (null коэрсится в пустую строку)'),
    ('app_mode_upper_CPU',
     '',
     'le._applyDeviceToEnv("TTS_DEVICE=cpu\\nA=1", "CPU")',
     '"A=1"',
     'as-is: _applyDeviceToEnv: режим «CPU» в верхнем регистре сравнивается чувствительно к регистру и ведёт себя как auto — стирает, ничего не добавляет'),
    ('app_cpu_idempotent',
     '',
     'le._applyDeviceToEnv(le._applyDeviceToEnv("A=1", "cpu"), "cpu")',
     '"A=1\\nTTS_DEVICE=cpu\\nCUDA_VISIBLE_DEVICES="',
     'positive: _applyDeviceToEnv: двойное применение cpu идемпотентно — ровно две device-строки, без дублей'),
    ('ak_translate_other',
     _TRANSLATE,
     'le.artifactKind("translate/other")',
     '"safetensors"',
     'negative: artifactKind: «translate/other» без префикса models-- → safetensors, а не nllb-repo'),
    ('ak_seamless_exact_arch',
     'st.setState({ ...st.state, runners: [{ id: "seamless", artifacts: ["seamless-st"], stArchs: ["seamless_m4t", "seamless_m4t_v2"] }] });'
     ' st.state.artifacts = [{ path: "st/x", arch: "seamless_m4t" }];',
     'le.artifactKind("st/x")',
     '"safetensors"',
     'boundary: artifactKind: arch ровно «seamless_m4t» (граница startsWith) → safetensors'),
    ('ak_seamless_arch_case',
     'st.state.artifacts = [{ path: "st/x", arch: "Seamless_M4T" }];',
     'le.artifactKind("st/x")',
     '"safetensors"',
     'as-is: artifactKind: arch «Seamless_M4T» → safetensors — сравнение arch чувствительно к регистру'),
    ('ak_st_found_no_arch',
     'st.state.artifacts = [{ path: "st/x" }];',
     'le.artifactKind("st/x")',
     '"safetensors"',
     'negative: artifactKind: артефакт найден, но без поля arch → safetensors'),
    ('ak_gguf_sttVariant_empty',
     'st.state.models = [{ path: "m.gguf", ggufMeta: { sttVariant: "" } }];',
     'le.artifactKind("m.gguf")',
     '"llm-gguf"',
     'boundary: artifactKind: ggufMeta.sttVariant «» (falsy) → llm-gguf'),
    ('ak_gguf_sttVariant_empty_neg',
     'st.state.models = [{ path: "m.gguf", ggufMeta: { sttVariant: "gigaam" } }];',
     'le.artifactKind("m.gguf")',
     '"asr-gguf"',
     'positive: artifactKind: ggufMeta.sttVariant «gigaam» (truthy) → asr-gguf — пара к пустому sttVariant'),
    ('ak_moonshine_capital',
     '',
     'le.artifactKind("Moonshine/base")',
     '"safetensors"',
     'as-is: artifactKind: «Moonshine/base» → safetensors — префиксы чувствительны к регистру, тогда как суффикс .gguf — нет'),
    ('ak_number',
     '',
     'le.artifactKind(123)',
     '"safetensors"',
     'negative: artifactKind(123) → safetensors (число стрингифицируется, не .gguf, в артефактах нет)'),
    ('rr_fallback_fresh_each_call',
     '',
     'le.runnerRegistry() === le.runnerRegistry()',
     'false',
     'negative: runnerRegistry: фолбэк — новый массив на каждый вызов (=== false), пара к rr_provided_same_ref'),
]

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# The controller's machine runs its cells through its scout since step 6.8, and
# they are edited in the scout's form (tr-). For that machine the controller's
# models tree is its own, so the choices only that tree backs are offered there
# too — and still held back from any other machine (formOnControllerMachine).
_ON = ('const onMachine = (flag) => { try { rc.fillCellForm("box-c", "gpu0", [], 22031); } catch (e) {}'
       ' st.setTopology({ ...st.topology, nodes: [{ id: "box-c", role: "host", ...(flag ? { controllerMachine: true } : {}) },'
       ' { id: "box-d", role: "host", controllerMachine: !flag }] }); };'
       ' const off = () => { try { rc.fillCellForm("", "", [], ""); } catch (e) {} };')
PINS += [
    ('frcm_the_fact',
     _ON,
     '(() => { onMachine(true); const own = rc.formOnControllerMachine("tr-"); const noForm = rc.formOnControllerMachine("");'
     ' onMachine(false); const other = rc.formOnControllerMachine("tr-"); off(); return [own, noForm, other]; })()',
     '[true,false,false]',
     'форма ячейки на машине контроллера (controllerMachine её узла) — её файлы это файлы контроллера; negative: префикс, за которым нет формы ячейки, — нет (своей формы у контроллера нет с шага 6.9); другая машина — нет, даже если флаг у соседнего узла'),
    ('form_keeps_a_model_its_list_does_not_offer',
     _ON,
     '(() => { const added = []; const sel = { tagName: "SELECT", options: [{ value: "a.gguf" }], value: "", dataset: {}, appendChild(o) { added.push(o.value); this.options.push(o); } };'
     ' const made = document.createElement; document.createElement = () => ({ value: "", textContent: "" }); F({ "tr-MODEL_FILE": sel });'
     ' try { le.applyConfigToForm({ MODEL_FILE: "not/offered/here" }, "tr-"); } catch (e) {} const first = [sel.value, [...added]];'
     ' added.length = 0; try { le.applyConfigToForm({ MODEL_FILE: "a.gguf" }, "tr-"); } catch (e) {} const offered = [sel.value, [...added]];'
     ' added.length = 0; try { le.applyConfigToForm({ MODEL_FILE: "" }, "tr-"); } catch (e) {} document.createElement = made; return [first, offered, [sel.value, added]]; })()',
     '[["not/offered/here",["not/offered/here"]],["a.gguf",[]],["",[]]]',
     'значение, которого нет в списке, остаётся значением поля: select принял бы его за пустоту; negative: то, что в списке, не дублируется, и пустое ничего не добавляет'),
    ('form_keeps_a_draft_its_list_does_not_offer',
     _ON,
     '(() => { const list = () => ({ tagName: "SELECT", options: [], picked: "", dataset: {}, get value() { return this.picked; },'
     ' set value(word) { this.picked = this.options.some((one) => one.value === word) ? word : ""; }, appendChild(o) { this.options.push(o); } });'
     ' const made = document.createElement; document.createElement = () => ({ value: "", textContent: "" }); const [mmproj, draft] = [list(), list()]; F({ "tr-MMPROJ_FILE": mmproj, "tr-SPEC_DRAFT_MODEL_FILE": draft });'
     ' const open = (config) => { try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return [mmproj.value, draft.value]; };'
     ' const seen = [open({ MMPROJ_FILE: "far/p.gguf", SPEC_DRAFT_MODEL_FILE: "far/d.gguf" }), open({})]; document.createElement = made; return seen; })()',
     '[["far/p.gguf","far/d.gguf"],["",""]]',
     '#750: проектор и черновик записи стоят в своих списках сразу после заполнения, хотя списки их ещё не предлагают: перерисовка берёт слово из списка, а не из записи; negative: запись без них оставляет списки пустыми'),
    ('a_backup_is_named_by_the_model_of_the_form',
     'st.setState({ ...st.state, config: { MODEL_FILE: "m/default.gguf" } });',
     '["", "m/own.gguf"].map((value) => { F({ "tr-MODEL_FILE": { value } }); return le.suggestedSnapshotName("tr-").replace(/-\\d{8}-stable$/, ""); })',
     '["config","own"]',
     '#750, тот же приём: имя резервной копии — по модели, что стоит в форме; без модели — «config», а не имя модели контроллера'),
    ('frcm_seamless_panel',
     _ON + ' const panel = (flag) => { onMachine(flag); F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: "seamless" }, "tr-seamlessFields": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} const d = globalThis.__fields["tr-seamlessFields"].style.display; off(); return d; };',
     '[panel(true), panel(false)]',
     '["",""]',
     'defect-history: язык перевода seamless виден в форме любой машины — до 1.3.512 только на машине контроллера, '
     'а с контроллером на NAS такой формы нет вовсе; папку модели скаут приносит сам (2.30)'),
    ('env_block_belongs_to_custom_and_vllm',
     _ON + ' const shown = (runner) => { onMachine(true); F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: runner }, "tr-envFields": { style: {} }, "tr-vllmFields": { style: {} }, "tr-commandFields": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} const f = globalThis.__fields; const r = [f["tr-envFields"].style.display, f["tr-vllmFields"].style.display, f["tr-commandFields"].style.display]; off(); return r; };',
     '["vllm", "custom", "llama-server", "whisper", "strata"].map(shown)',
     '[["","","none"],["","none",""],["none","none","none"],["none","none","none"],["none","none","none"]]',
     'ENV (переменные запуска) виден у vLLM и у custom — vLLM без него не обойти сломанный FlashInfer и не задать HF_HOME; панель vLLM не показывает панель custom и наоборот; '
     'negative: у llama.cpp, whisper и Strata блока ENV нет'),
    ('frcm_seamless_tab',
     _ON + ' const tabs = (flag) => { onMachine(flag); st.setState({ ...st.state, runners: ['
     '{ id: "llama-server", labelKey: "runnerLlama", artifacts: ["llm-gguf"] }, { id: "seamless", labelKey: "runnerSeamless", artifacts: ["safetensors"] }] });'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "" } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} off(); const b = norm(wrap.innerHTML).match(/<button[^>]*data-runner="seamless"[^>]*>/)[0];'
     ' return [b.includes(" disabled"), b.includes("Controller only")]; };',
     '[tabs(true), tabs(false)]',
     '[[false,false],[false,false]]',
     'defect-history: вкладка seamless открыта в форме любой машины — до 1.3.512 серой была везде, кроме машины '
     'контроллера, хотя скаут 2.30 приносит папку модели сам'),
    ('optional_toggles_stated_by_the_config_that_fills_the_form',
     '',
     'await (async () => { const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);'
     ' const boxes = () => Object.fromEntries(cst.toggleFields.map((k) => ["tr-" + k, { type: "checkbox", checked: false }]));'
     ' cst.dirtyOptionalToggles.clear(); cst.dirtyOptionalToggles.add("WARMUP");'
     ' F(boxes()); try { le.applyConfigToForm({ KV_OFFLOAD: "0", MMAP: "1", FIT: " " }, "tr-"); } catch (e) {}'
     ' const marks = [...cst.dirtyOptionalToggles].sort(); const read = fm.readConfigForm("tr-");'
     ' const r = [marks, [read.KV_OFFLOAD, read.MMAP, read.FIT, read.WARMUP], globalThis.__fields["tr-WARMUP"].checked]; cst.dirtyOptionalToggles.clear(); return r; })()',
     '[["KV_OFFLOAD","MMAP"],["0","1",null,null],true]',
     'defect-history (1.3.625): необязательный переключатель читается заданным, только пока помечен, а метки жили от того, что '
     'страница трогала последним: ячейка с KV_OFFLOAD "0" теряла его на следующем «Применить» со свежей страницы, а тронутый для '
     'одной ячейки переключатель приходил заданным в следующую; теперь метки ставит конфиг, которым заполнена форма; negative: '
     'не заданный конфигом (WARMUP, пробелы у FIT) — не задан и без ключа (#667), хотя коробка нарисована умолчанием сервера'),
    ('model_name_loads_the_cells_own',
     '',
     '(() => { const load = (config) => { F({ "tr-MODEL_NAME": { value: "left over" } }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {}'
     ' return globalThis.__fields["tr-MODEL_NAME"].value; }; return [load({ MODEL_NAME: "gemma-chat", RUNNER: "whisper" }), load({ ALIAS: "g4" })]; })()',
     '["gemma-chat",""]',
     'MODEL_NAME (1.3.507) — имя ячейки на входе машины, у любого раннера; negative: у ячейки его нет — поле пустое, а не имя, '
     'оставшееся от другой ячейки, и не алиас'),
    # Issue #772: the form writes a value into its field past the markup, where the page says every other hidden value.
    ('a_viewer_s_form_says_hidden_in_the_reader_s_language',
     ' const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);',
     'await (async () => { const box = (id) => ({ id: "tr-" + id, tagName: "INPUT", type: "text", value: "" }), names = ["API_KEY", "COMMAND", "ENV", "EXTRA_ARGS", "MODEL_NAME"];'
     ' const open = (config) => { const boxes = Object.fromEntries(names.map((name) => ["tr-" + name, box(name)]));'
     ' F({ ...boxes, "tr-envFields": { style: {}, querySelectorAll: () => [boxes["tr-API_KEY"], boxes["tr-EXTRA_ARGS"]] } });'
     ' try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return names.map((name) => boxes["tr-" + name].value); };'
     ' const config = { API_KEY: "‹hidden›", COMMAND: "bash ‹hidden›", ENV: "HF_TOKEN=‹hidden›\\nDEVICE=cuda", EXTRA_ARGS: "‹hidden›", MODEL_NAME: "gemma-chat" }, held = { ...config };'
     ' try { await I.setLang("ru"); return [open(config), JSON.stringify(config) === JSON.stringify(held), open({ API_KEY: "k", COMMAND: "bash a.sh", ENV: "A=1" })]; }'
     ' finally { await I.setLang("en"); } })()',
     json.dumps([["скрыто\u2063", "bash скрыто\u2063", "HF_TOKEN=скрыто\u2063\nDEVICE=cuda", "скрыто\u2063", "gemma-chat"], True, ["k", "bash a.sh", "A=1", "", ""]],
                ensure_ascii=False),
     "a hidden value stands in its field by the word of the page's language with the sign nobody sees behind it (HiddenWords.SIGN), and what may be read stands as it is; "
     "the record itself is not written over; "
     "negative: a form with nothing hidden is the build's own words"),
    # The speculation switch says whether the start speculates, by the builder's rule (cell-plan.js CellDraft, 2026-11-07).
    ('spec_switch_opens_as_the_start_speculates',
     '',
     '(() => { const open = (config) => { const sw = { type: "checkbox", checked: null, closest: () => null };'
     ' F({ "tr-SPEC_ENABLED": sw }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return sw.checked; };'
     ' const file = "m/mtp-q.gguf";'
     ' return [open({ SPEC_TYPE: "draft-mtp", SPEC_DRAFT_MODEL_FILE: file }), open({ SPEC_TYPE: "", SPEC_DRAFT_MODEL_FILE: file }),'
     ' open({ SPEC_TYPE: "draft-mtp" }), open({ SPEC_TYPE: "ngram-mod" }),'
     ' open({ SPEC_TYPE: "none", SPEC_DRAFT_MODEL_FILE: file }), open({ SPEC_TYPE: "draft-eagle3" }),'
     ' open({ SPEC_TYPE: "draft-mtp", SPEC_DRAFT_MODEL_FILE: file, ENABLE_EMBEDDINGS: "1" }), open({})]; })()',
     '[true,true,true,true,false,false,false,false]',
     'переключатель спекуляции открывается так, как старт её сделает: файл с типом, файл без типа (сборщик грузит его по типу '
     'самого файла — раньше такая ячейка открывалась выключенной), своя голова MTP, ngram — включён; negative: none с файлом '
     '(так пишет выключенный), тип черновика без файла, ячейка эмбеддингов, пусто — выключен'),
    ('spec_switch_opens_as_a_build_on_values_speculates',
     _RUNNERS,
     '(() => { const open = (config) => { const sw = { type: "checkbox", checked: null, closest: () => null };'
     ' F({ "tr-SPEC_ENABLED": sw }); try { le.applyConfigToForm({ RUNNER: "llama-server", SPEC_DRAFT_MODEL_FILE: "m/mtp-q.gguf", ...config }, "tr-"); }'
     ' catch (e) {} return sw.checked; };'
     ' return [open({ SPEC_TYPE: "none", roleWords: { "draft-type": "draft-mtp" } }), open({ SPEC_TYPE: "draft-mtp", roleWords: { "draft-type": "none" } }),'
     ' open({ SPEC_TYPE: "draft-mtp", ENABLE_EMBEDDINGS: "0", roleWords: { "draft-type": "draft-mtp", "embedding-mode": "true" } }),'
     ' open({ SPEC_TYPE: "none" })]; })()',
     '[true,false,false,false]',
     '#651 шаг 5: переключатель спекуляции сборки на значениях открывается по словам её значений: тип черновика draft-mtp — включён, '
     'хотя поле переноса SPEC_TYPE=none; negative: none в значениях — выключен, хотя поле переноса draft-mtp; эмбеддинги в значениях — '
     'выключен; сборка на полях — по своему полю'),
    ('vllm_recipe_fields_load_the_cells_own',
     '',
     '(() => { const load = (config) => { const made = ["MAX_NUM_SEQS", "KV_CACHE_DTYPE", "REASONING_PARSER"].map((k) => ({ id: "tr-" + k, value: "left" }));'
     ' const box = { "tr-vllmFields": { querySelectorAll: () => made } }; made.forEach((el) => { box[el.id] = el; });'
     ' F(box); try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return made.map((el) => el.value); };'
     ' return [load({ RUNNER: "vllm", MAX_NUM_SEQS: "8", KV_CACHE_DTYPE: "fp8", REASONING_PARSER: "nano_v3" }), load({ RUNNER: "vllm" })]; })()',
     '[["8","fp8","nano_v3"],["","",""]]',
     'три поля рецепта vLLM открываются как сохранены — полем панели, как их читает форма (своего списка vLLM-полей больше нет, '
     'issue #198); negative: у ячейки их нет — поля пусты, а не значения, оставшиеся от другой ячейки'),
    ('vllm_recipe_fields_have_a_tip',
     '',
     '(() => { const made = []; const real = document.createElement; const names = ["MAX_NUM_SEQS", "KV_CACHE_DTYPE", "REASONING_PARSER", "NOT_A_FIELD"];'
     ' document.createElement = () => { const b = { className: "", type: "", innerHTML: "", attrs: {}, setAttribute(k, v) { this.attrs[k] = v; }, querySelector: () => b.tip, tip: { textContent: "" } }; made.push(b); return b; };'
     ' const labels = {}; names.forEach((f) => { labels[f] = { parentElement: { querySelector: () => null }, after(btn) { this.btn = btn; } }; });'
     ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelectorAll: () => [],'
     ' querySelector: (q) => { const m = q.match(/^label\\[for="tr-([A-Z_]+)"\\]$/); return q === ".runner-tabs" ? { innerHTML: "" } : (m ? (labels[m[1]] || null) : null); } } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} document.createElement = real;'
     ' return names.map((f) => [f, labels[f].btn ? labels[f].btn.tip.textContent.slice(0, 24) : null]); })()',
     '[["MAX_NUM_SEQS","How many requests vLLM w"],["KV_CACHE_DTYPE","Data type of the KV cach"],["REASONING_PARSER","Splits a reasoning model"],["NOT_A_FIELD",null]]',
     'три поля рецепта vLLM получают (?) с подсказкой из словаря (_STATIC_TIP_FIELDS); negative: имя без подсказки в словаре метки не получает'),
    ('trust_remote_code_loads_the_cells_own',
     '',
     '(() => { const load = (config) => { const box = { id: "tr-TRUST_REMOTE_CODE", tagName: "INPUT", type: "checkbox", checked: true, defaultChecked: false };'
     ' F({ "tr-vllmFields": { style: {}, querySelectorAll: () => [box] }, "tr-TRUST_REMOTE_CODE": box }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {}'
     ' return box.checked; };'
     ' return [load({ RUNNER: "vllm", TRUST_REMOTE_CODE: "1" }), load({ RUNNER: "vllm", TRUST_REMOTE_CODE: "true" }), load({ RUNNER: "vllm", TRUST_REMOTE_CODE: "" }), load({ RUNNER: "vllm" }), load({ RUNNER: "vllm", TRUST_REMOTE_CODE: "0" })]; })()',
     '[true,true,false,false,false]',
     'TRUST_REMOTE_CODE ячейки открывается как сохранён: «1» и «true» — отмечено; negative: пусто, нет поля и «0» — не отмечено, а не флажок, оставшийся отмеченным от другой ячейки (код авторов модели без слова оператора не запускается). Флажок — в своей панели, как на странице: без неё цикл панелей до него не доходил, и пин был зелёным по везению'),
    ('runner_tab_not_for_engines',
     ' const tabsOf = (runners) => { st.setState({ ...st.state, runners }); const wrap = { innerHTML: "" };'
     ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "" } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} return (norm(wrap.innerHTML).match(/data-runner="[^"]+"/g) || []).map((x) => x.slice(13, -1)); };',
     'tabsOf([{ id: "llama-server", labelKey: "runnerLlama", artifacts: ["llm-gguf"] }, { id: "ollama", labelKey: "runnerOllama", artifacts: ["engine-model"], editorTab: false }, { id: "custom", labelKey: "runnerCustom", artifacts: ["*"], editorTab: true }, { id: "lmstudio", labelKey: "runnerLmStudio", artifacts: ["engine-model"], editorTab: false }, { id: "whisper", labelKey: "runnerWhisper", artifacts: ["whisper-size"] }])',
     '["llama-server","custom","whisper"]',
     'negative: у раннеров движков (editorTab: false) вкладки в редакторе нет — ячейку движка делают на шаге резерва; у прочих есть, и у старого реестра без поля тоже'),
    ('frcm_vllm_field_hidden_when_derived',
     _ON + ' const field = (flag) => { onMachine(flag); st.setState({ ...st.state, runners: [{ id: "vllm", labelKey: "runnerVllm", artifacts: ["*"] }] });'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "vllm" }, "tr-MODEL_FILE": { value: "org/Qwen-ST" }, "tr-VLLM_MODEL": { style: {}, previousElementSibling: null } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} off(); return globalThis.__fields["tr-VLLM_MODEL"].style.display; };',
     '[field(true), field(false)]',
     '["none","none"]',
     'поле пути vLLM прячется, когда модель выбрана в списке, на любой машине: путь выводится из выбора (негативный случай — пустой выбор, HF-репозиторий — следующий пин)'),
    ('frcm_vllm_field_shown_with_nothing_picked',
     _ON + ' const field = (flag) => { onMachine(flag); st.setState({ ...st.state, runners: [{ id: "vllm", labelKey: "runnerVllm", artifacts: ["*"] }] });'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "vllm" }, "tr-MODEL_FILE": { value: "" }, "tr-VLLM_MODEL": { style: {}, previousElementSibling: null } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} off(); return globalThis.__fields["tr-VLLM_MODEL"].style.display; };',
     '[field(true), field(false)]',
     '["",""]',
     'negative: ничего не выбрано — поле видно: туда вписывают HF-репозиторий или путь на машине'),
    ('frcm_vllm_path_from_folder',
     _ON + ' const pick = (flag) => { onMachine(flag); st.setState({ ...st.state, config: {}, paths: { modelsDir: "/m" },'
     ' artifacts: [{ path: "org/Qwen-ST", name: "Qwen-ST", format: "safetensors", arch: "qwen2" }], runners: [{ id: "vllm", labelKey: "runnerVllm", artifacts: ["*"] }] });'
     ' let onChange = null; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-MODEL_FILE": { value: "org/Qwen-ST", addEventListener: (ev, fn) => { if (ev === "change") onChange = fn; } },'
     ' "tr-VLLM_MODEL": { value: "" }, "tr-RUNNER": { value: "vllm" } });'
     ' try { le.wireCellKindToggle("tr-"); } catch (e) {} try { onChange && onChange(); } catch (e) {}'
     ' const v = globalThis.__fields["tr-VLLM_MODEL"].value; off(); return v; };',
     '[pick(true), pick(false)]',
     '["/m/org/Qwen-ST","org/Qwen-ST"]',
     'выбрана папка safetensors — на машине контроллера это путь его дерева моделей; на другой машине — место среди моделей контроллера: скаут принесёт модель или покажет её, и строка возьмёт её оттуда. Пути на чужой машине форма не выдумывает'),
    ('vllm_cell_opens_on_its_place_or_its_path_in_the_picker',
     _RUNNERS + ' st.setState({ ...st.state, paths: { modelsDir: "/m" }, artifacts: [{ path: "org/Qwen-ST", name: "Qwen-ST" }] });'
     ' const opened = (said) => { const sel = { tagName: "SELECT", options: [{ value: "org/Qwen-ST" }], value: "", dataset: {}, appendChild() {} }; F({ "tr-MODEL_FILE": sel });'
     ' try { le.applyConfigToForm({ RUNNER: "vllm", VLLM_MODEL: said }, "tr-"); } catch (e) {} return sel.value; };',
     '[opened("org/Qwen-ST"), opened("/m/org/Qwen-ST"), opened("Qwen/Qwen2.5-7B")]',
     '["org/Qwen-ST","org/Qwen-ST",""]',
     'открытая ячейка vLLM показывает в списке свою модель, названную местом или путём; negative: HF-репозиторий не модель библиотеки — список пуст'),
]

# Issue #440: what the packages declare — a table of models, the ending of a file — is the one reading of a model the form has: its kind, the
# runners that take it, the folder a saved field shows in the picker, the field a tab aims the picker by, and the runner and the word a pick
# writes. No id and no kind word of the page's own.
_OPEN = (' const opened = (config) => { const sel = { tagName: "SELECT", options: [], value: "left over", dataset: {}, appendChild() {} };'
         ' F({ "tr-MODEL_FILE": sel }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return sel.value; };')
_PICK = (' const picked = (value, fields = {}) => { let onChange = null; const els = { "tr-RUNNER": { value: "llama-server" }, ...Object.fromEntries('
         'Object.entries(fields).map(([k, v]) => ["tr-" + k, { value: v }])) };'
         ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
         ' "tr-MODEL_FILE": { value, addEventListener: (ev, fn) => { if (ev === "change") onChange = fn; } }, ...els });'
         ' try { le.wireCellKindToggle("tr-"); } catch (e) {} try { onChange && onChange(); } catch (e) {}'
         ' return [globalThis.__fields["tr-RUNNER"].value, ...Object.keys(fields).map((k) => globalThis.__fields["tr-" + k].value)]; };')
_TAB = (' const tab = (runner, fields) => { const sel = { tagName: "SELECT", options: [], value: "left over", dataset: {}, appendChild() {} };'
        ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
        ' "tr-MODEL_FILE": sel, "tr-RUNNER": { value: "" }, ...Object.fromEntries(Object.entries(fields).map(([k, v]) => ["tr-" + k, { value: v }])) });'
        ' try { le.chooseRunner("tr-", runner); } catch (e) {} return sel.value; };')
PINS += [
    ('ak_declared_by_a_package', _MADE_UP,
     '[le.artifactKind("m/a/q/model.ZETA"), le.artifactKind("oa/omega/default"), le.artifactKind("m/a/q/model.pack"), le.artifactKind("ob/omega/default/x"),'
     ' le.artifactKind("m/a/q/model.kpk"), le.runnerAvailability(st.state.runners.find((r) => r.id === "zeta"), "tr-", "m/a/q/model.kpk").ok]',
     '["zeta-pack","omega-word","","safetensors","",true]',
     'вид файла — тот, что называет пакет, заявивший его окончание (`formats`, в любом регистре), вид папки — тот, что называет пакет, '
     'чья таблица моделей её называет (`table`): слово пакета, а не страницы (#440); negative: окончание, которого не заявил никто, и путь '
     'внутри папки таблицы — не заявка; пакет заявил окончание, но вида не назвал (`*`) — вид не известен и никого не запрещает'),
    ('declared_kind_read_only_by_its_readers', _RUNNERS,
     '(() => { const row = (id) => st.state.runners.find((r) => r.id === id); const ok = (path) => ["basalt", "whisper", "vllm", "custom", "voice-clone", "llama-server"]'
     '.map((id) => le.runnerAvailability(row(id), "tr-", path).ok); return [ok("faster-whisper-small/Systran/default"), ok("m/a/q/pack.basalt")]; })()',
     json.dumps([[False, True, False, True, True, False], [True, False, False, True, True, False]]),
     'вид, заявленный пакетом, — папку таблицы и файл окончания — берут только раннеры, что его называют: «любой» vLLM не читатель '
     'контейнера (#440: раньше так было только у слова basalt); раннер, что не читает общий выбор (команда, клон голоса), выбором не '
     'судится; negative: llama.cpp не берёт ни то, ни другое'),
    ('table_cell_opens_on_its_folder_in_the_picker', _RUNNERS + _OPEN,
     '[opened({ RUNNER: "whisper", WHISPER_MODEL: "small" }), opened({ RUNNER: "whisper" }), opened({ RUNNER: "whisper", WHISPER_MODEL: "SMALL" }),'
     ' opened({ RUNNER: "moonshine", MOONSHINE_MODEL: "ES" }), opened({ RUNNER: "moonshine" }),'
     ' opened({ RUNNER: "translate", TRANSLATE_MODEL: "someone/nllb-finetune" }), opened({ RUNNER: "translate", TRANSLATE_MODEL: "~/my nllb" }),'
     ' opened({ RUNNER: "voice-clone", TTS_ENGINE: "f5", MODEL_FILE: "" })]',
     json.dumps(["faster-whisper-small/Systran/default", "faster-whisper-large-v3/Systran/default", "",
                 "small-streaming-es/moonshine-ai/quantized_26_08_24", "medium-streaming-en/moonshine-ai/quantized_26_11_02",
                 "nllb-finetune/someone/default", "", ""]),
     'открытая сборка с таблицей моделей показывает в общем выборе папку слова своего поля — размера whisper, языка Moonshine (в любом '
     'регистре, а не «moonshine/es»), репозитория NLLB, и не из строк таблицы — по правилу библиотеки; пустое поле — слово по умолчанию '
     '(#440); negative: слово, которого таблица не берёт, и каталог оператора — список пуст; клон голоса общего выбора не читает — '
     'папку своего движка в нём не ставит'),
    ('own_field_by_the_row_not_by_the_id', _MADE_UP + ' st.setState({ ...st.state, paths: { modelsDir: "/m" }, artifacts: [{ path: "org/Qwen-ST", name: "Qwen-ST" }] });' + _OPEN,
     '[opened({ RUNNER: "sigma", SIGMA_MODEL: "/m/org/Qwen-ST" }), opened({ RUNNER: "sigma", VLLM_MODEL: "org/Qwen-ST" }), opened({ RUNNER: "omega", OMEGA_MODEL: "b" })]',
     '["org/Qwen-ST","","ob/omega/default"]',
     'поле модели сборки — то, что называет строка движка (`modelField`), а не VLLM_MODEL и не список id (#440, заметка к #551): '
     'движок с полем своего имени открывается на своей модели; negative: VLLM_MODEL у такого движка — не его модель'),
    ('tab_aims_the_picker_at_the_table_folder', _RUNNERS + _TAB,
     '[tab("whisper", { WHISPER_MODEL: "small" }), tab("moonshine", { MOONSHINE_MODEL: "" }), tab("translate", { TRANSLATE_MODEL: "facebook/nllb-200-3.3B" }), tab("vllm", { VLLM_MODEL: "org/x" })]',
     json.dumps(["faster-whisper-small/Systran/default", "medium-streaming-en/moonshine-ai/quantized_26_11_02", "nllb-200-3.3B/facebook/default", "left over"]),
     'вкладка раннера с таблицей моделей ставит общий выбор на папку слова его поля; пустое поле — слово по умолчанию, папка, а не '
     '«moonshine/en» (#440); negative: вкладка vLLM выбор не трогает — его поле идёт за выбором, а не наоборот'),
    ('table_pick_sets_runner_and_word', _RUNNERS + _PICK,
     '[picked("small-streaming-es/moonshine-ai/quantized_26_08_24", { MOONSHINE_MODEL: "" }), picked("faster-whisper-small/Systran/default", { WHISPER_MODEL: "" }),'
     ' picked("nllb-200-3.3B/facebook/default", { TRANSLATE_MODEL: "" }), picked("moonshine/es", { MOONSHINE_MODEL: "" })]',
     json.dumps([["moonshine", "es"], ["whisper", "small"], ["translate", "facebook/nllb-200-3.3B"], ["vllm", ""]]),
     'выбор строки таблицы ставит раннер и слово строки в его поле — язык, размер, репозиторий (#440); negative: прежнее значение '
     '«moonshine/es» — не папка таблицы: ни раннера Moonshine, ни слова в его поле — путь читается, как любой путь не из библиотеки '
     '(не GGUF — чекпойнт, его берёт vLLM)'),
    ('table_pick_of_a_package_of_its_own', _MADE_UP + _PICK,
     'picked("ob/omega/default", { OMEGA_MODEL: "" })',
     '["omega","b"]',
     'пакет с таблицей, которого страница не знает по id, выбирается так же: раннер и слово по его строке реестра (#440)'),
]


# Strata tabs and fields
sys.path.insert(0, str(ROOT))

_S_FIRST = "Q/I/IQ2_XS/Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf"


_S_REG = ('st.setState({ ...st.state, runners: [{ id: "llama-server", labelKey: "runnerLlama", artifacts: ["llm-gguf"] },'
          ' { id: "strata", labelKey: "runnerStrata", artifacts: ["strata-gguf"], ggufArchs: ["qwen4exp"] }] });')

PINS += [
    ('window_placeholder_is_the_models_most',
     'st.setState({ ...st.state, runners: [{ id: "llama-server", labelKey: "runnerLlama", artifacts: ["llm-gguf"], modelField: "MODEL_FILE" },'
     ' { id: "strata", labelKey: "runnerStrata", roleFields: { context: ["STRATA_CONTEXT"] }, modelField: "MODEL_FILE" },'
     ' { id: "vllm", labelKey: "runnerVllm", roleFields: { context: ["MAX_MODEL_LEN"] }, modelField: "VLLM_MODEL" }],'
     ' models: [{ path: ' + json.dumps(_S_FIRST) + ', ggufMeta: { contextLength: 262144 } }, { path: "Qwen/Qwen3-8B/BF16", contextLength: 40960 }] }); '
     'F({ "tr-RUNNER": { value: "strata" }, "tr-MODEL_FILE": { value: ' + json.dumps(_S_FIRST) + ' }, "tr-STRATA_CONTEXT": { value: "65536", placeholder: "131072" },'
     ' "tr-VLLM_MODEL": { value: "Qwen/Qwen3-8B/BF16" }, "tr-MAX_MODEL_LEN": { value: "", placeholder: "32768 — empty = model default" },'
     ' "tr-CTX_SIZE": { value: "", placeholder: "4096" } });',
     '(() => { const f = globalThis.__fields; const out = []; le.syncWindowPlaceholder("tr-"); out.push(f["tr-STRATA_CONTEXT"].placeholder);'
     ' f["tr-MODEL_FILE"].value = "elsewhere/x-00001-of-00002.gguf"; le.syncWindowPlaceholder("tr-"); out.push(f["tr-STRATA_CONTEXT"].placeholder);'
     ' f["tr-RUNNER"].value = "vllm"; le.syncWindowPlaceholder("tr-"); out.push(f["tr-MAX_MODEL_LEN"].placeholder);'
     ' f["tr-RUNNER"].value = "llama-server"; le.syncWindowPlaceholder("tr-"); out.push(f["tr-CTX_SIZE"].placeholder);'
     ' return out; })()',
     '["262144","","40960","4096"]',
     'подсказка поля окна — всегда максимум модели (владелец, 2026-10-26), даже когда в поле стоит число: Strata — окно из '
     'заголовка GGUF (было «131072» в разметке), vLLM — из конфига чекпойнта (было «32768», ничьё число); negative: модель '
     'библиотеке не известна — подсказки нет, а не выдуманное число; у CTX_SIZE своя синхронизация — её не трогают'),
    ('strata_gguf_kind',
     _S_REG,
     '[le.ggufKind({ sttVariant: "gigaam" }), le.ggufKind({ architecture: "qwen4exp" }),'
     ' le.ggufKind({ architecture: "llama" }), le.ggufKind(null)]',
     '["asr-gguf","llm-gguf","llm-gguf","llm-gguf"]',
     'вид GGUF задаёт содержимое: sttVariant сообщает о распознавании речи; qwen4exp сохраняет вид LLM GGUF'),
    ('strata_gguf_kind_old_server',
     'st.setState({ ...st.state, runners: [{ id: "llama-server", artifacts: ["llm-gguf"] }] });',
     'le.ggufKind({ architecture: "qwen4exp" })',
     '"llm-gguf"',
     'negative: реестр сервера не знает Strata (старый сервер) — файл остаётся llm, а не выдуманным видом'),
    ('strata_artifact_kind',
     _S_REG + ' st.setState({ ...st.state, models: [{ path: "' + _S_FIRST + '", ggufMeta: { architecture: "qwen4exp" } }] });',
     'le.artifactKind("' + _S_FIRST + '")',
     '"llm-gguf"',
     'qwen4exp из списка моделей сохраняет вид LLM GGUF'),
    ('strata_tabs',
     _S_REG + ' st.setState({ ...st.state, models: [{ path: "' + _S_FIRST + '", ggufMeta: { architecture: "qwen4exp", sttVariant: "" } }] });'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {},'
     ' querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "strata" }, "tr-MODEL_FILE": { value: "' + _S_FIRST + '" } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} globalThis.__wrap = wrap;',
     '(() => { const h = norm(globalThis.__wrap.innerHTML);'
     ' const b = (id) => h.match(new RegExp(`<button[^>]*data-runner="${id}"[^>]*>`))[0];'
     ' return [b("strata").includes(" disabled"), b("strata").includes("is-active"), b("llama-server").includes(" disabled")]; })()',
     '[false,true,false]',
     '#484: qwen4exp с пустым sttVariant предлагается и Strata, и llama.cpp; выбор оператора остаётся активным'),
    ('strata_panel',
     _S_REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: "strata" }, "tr-strataFields": { style: {} },'
     ' "tr-llamaFields": { style: {} }, "tr-llamaAside": { style: {} }, "tr-commandAside": { style: {} },'
     ' "tr-strataDraft": { textContent: "", dataset: {}, style: {} },'
     ' "tr-SPEC_DRAFT_MODEL_FILE": { value: "Q/I/IQ2_XS/mtp-q2_0.gguf" } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-strataFields"].style.display, f["tr-llamaFields"].style.display,'
     ' f["tr-commandAside"].style.display, f["tr-strataDraft"].dataset.state,'
     ' f["tr-strataDraft"].textContent.includes("mtp-q2_0.gguf")]; })()',
     '["","none","",\"on\",true]',
     'раннер Strata: её панель видна, флаги llama.cpp скрыты, справа — превью команды; панель называет слой черновика'),
    ('strata_ds_panel_shows_its_files_not_qwen_settings',
     ' globalThis.__panel = (runner) => { F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: runner }, "tr-strataFields": { style: {} }, "tr-strataQwenOnly": { style: {} },'
     ' "tr-strataDsFiles": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} const f = globalThis.__fields;'
     ' return ["strataFields", "strataQwenOnly", "strataDsFiles"].map((id) => f["tr-" + id].style.display); };',
     '[__panel("strata-ds"), __panel("strata"), __panel("llama-server")]',
     '[["","none",""],["","","none"],["none","","none"]]',
     'DeepSeek: панель Strata с окном и файлами набора, без настроек движка Qwen и без строки о слое черновика; '
     'negative: у Qwen — его настройки и строка черновика, файлов DeepSeek нет; у llama.cpp панели нет'),
    ('strata_keeps_its_models_by_its_folder',
     _S_REG.replace('ggufArchs: ["qwen4exp"] }', 'ggufArchs: ["qwen4exp"], workFolder: true }')
     + ' globalThis.__panel = (runner) => { F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: runner }, "tr-cacheRow": { style: {} }, "tr-cacheByFolder": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} const f = globalThis.__fields; return [f["tr-cacheRow"].style.display, f["tr-cacheByFolder"].style.display]; };',
     '[__panel("strata"), __panel("llama-server")]',
     '[["none",""],["","none"]]',
     'раннер, что держит модели в своей папке (workFolder, Strata): переключателя «хранить модель» нет, вместо него слова, где она лежит '
     '(владелец, 2026-11-03); negative: у llama.cpp переключатель на месте, слов нет'),
    ('strata_own_line_uses_the_model_cache',
     _S_REG.replace('ggufArchs: ["qwen4exp"] }', 'ggufArchs: ["qwen4exp"], workFolder: true }')
     + ' const slot = { isSlot:true, clientId:"h1", cellId:"c22031", engineId:"E49", slotConfig:{RUNNER:"strata"}, ownLine:{refusal:null,modelField:"MODEL_FILE"} };'
     ' st.setTopology({ ...st.topology, nodes: [{ id:"h1",role:"host",servers:[slot] }] });'
     ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value:"strata" }, "tr-cacheRow": {style:{}}, "tr-cacheByFolder": {style:{}} });'
     ' try { rc.fillCellForm("h1", "gpu0", [], "c22031"); } catch (e) {}'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} const f = globalThis.__fields;'
     ' const shown = [!!rc.formCell("tr-")?.ownLine, f["tr-cacheRow"].style.display, f["tr-cacheByFolder"].style.display];'
     ' const saved = st.ui.latestOnDemand; st.ui.latestOnDemand = {answer:{groups:[{hostId:"h1",cells:[{cellId:"c22031"}]}]}};'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {} finally { st.ui.latestOnDemand = saved; }'
     ' shown.push(f["tr-cacheRow"].style.display, f["tr-cacheByFolder"].style.display);'
     ' try { rc.fillCellForm("h1", "gpu0", [], ""); } catch (e) {}',
     'shown', '[true,"","none","none",""]',
     'An ID with its own command outside a group uses the ordinary model cache switch.'),
    ('cache_switch_opens_on_cell',
     'globalThis.__open = (slot) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: slot ? [slot] : [] }] });'
     ' F({ "tr-cacheModels": { checked: false, type: "checkbox" } });'
     ' try { rc.fillCellForm("h1", "gpu0", [], slot ? "c22031" : ""); } catch (e) {}'
     ' const v = globalThis.__fields["tr-cacheModels"].checked; try { rc.fillCellForm("h1", "gpu0", [], ""); } catch (e) {} return v; };',
     '[__open({ isSlot: true, clientId: "h1", cellId: "c22031", port: null, slotConfig: { MODEL_FILE: "m.gguf" }, cacheModels: false }),'
     ' __open({ isSlot: true, clientId: "h1", cellId: "c22031", port: null, slotConfig: { MODEL_FILE: "m.gguf" }, cacheModels: true }), __open(null)]',
     '[false,true,true]',
     'defect-history: галочка кэша открывается со значением ячейки — раньше всегда включённой, и Apply включал кэш '
     'ячейке, где его выключили; новая ячейка — с кэшем: модель пишется на диск один раз (владелец, 2026-10-13)'),
    ('strata_panel_no_draft',
     _S_REG + ' F({ "tr-strataDraft": { textContent: "", dataset: {} }, "tr-SPEC_DRAFT_MODEL_FILE": { value: "" } });',
     '(() => { le.syncStrataDraftNote("tr-"); const n = globalThis.__fields["tr-strataDraft"];'
     ' return [n.dataset.state, n.textContent.includes("Q2_0"), n.textContent.includes("an IQ pack does not start")]; })()',
     '["off",true,true]',
     'negative: слоя черновика в библиотеке нет — панель говорит это вслух, а не молчит, и говорит обе правды: пакет Q2_0 идёт без него вдвое '
     'медленнее, пакет IQ не стартует (defect-history 2026-10-17: строка уверяла, что Strata работает без него, а IQ1_M после копирования '
     '54 GiB падал с «native (IQ) pack needs --spec»)'),
]

# #547: the Loop switch of a Qwen4-35B-A3B build. The files of each build where the library keeps them (#529's agreement): the `.strata`
# file names a build (#546); the files beside it — the PLE table (a GGUF), the Loop file, the tokenizer — name none. A Flash-Next pack as
# the program's own line names it. The ending of a build's file as the program reads it (`StrataRunner::BUILD_ENDING`, read by
# `Qwen4Builds::named`): the page copies it, and a model of that ending must be offered the switch.
_QWEN4_SETS = json.loads((ROOT / "scripts/fixtures/strata-qwen4-places.json").read_text(encoding="utf-8"))["sets"]
_QWEN4_BUILDS = [path for files in _QWEN4_SETS.values() for path in files if path.endswith(".strata")]
_QWEN4_BESIDE = [path for path in _QWEN4_SETS["compact"] if not path.endswith(".strata")]
_FLASH_PACK = next(row["config"]["MODEL_FILE"] for row in Contract.table("runner_lines")["lines"] if row["runner"] == "strata")
_BUILD_ENDING = re.search(r'const BUILD_ENDING: &\'static str = "([^"]+)";',
                          (ROOT / "rust/crates/admin/src/domain/runner/strata.rs").read_text(encoding="utf-8")).group(1)
_LOOP_PAGE = (
    f' const BUILDS = {json.dumps(_QWEN4_BUILDS)}, BESIDE = {json.dumps(_QWEN4_BESIDE)}, PACK = {json.dumps(_FLASH_PACK)},'
    f' ENDING = {json.dumps(_BUILD_ENDING)};'
    # The box starts in a display of neither answer: a function that never touched it would read as neither shown nor hidden.
    ' globalThis.__loop = (runner, model) => { F({ "tr-RUNNER": { value: runner }, "tr-CELL_KIND": { value: "" },'
    ' "tr-MODEL_FILE": { value: model }, "tr-strataLoop": { style: { display: "unset" } } });'
    ' le.syncLoopSwitch("tr-"); return globalThis.__fields["tr-strataLoop"].style.display; };'
)
PINS += [
    ('loop_switch_offered_for_a_build_alone',
     _RUNNERS + _LOOP_PAGE,
     '[...BUILDS.map((model) => __loop("strata", model)), __loop("strata", BUILDS[0].toUpperCase()),'
     ' __loop("strata", ` ${BUILDS[0]} `), __loop("strata", "any/folder/Model" + ENDING),'
     ' __loop("strata", PACK), ...BESIDE.map((model) => __loop("strata", model)), __loop("strata", ""),'
     ' __loop("strata-ds", BUILDS[0]), __loop("llama-server", BUILDS[0])]',
     json.dumps([""] * (len(_QWEN4_BUILDS) + 3) + ["none"] * (len(_QWEN4_BESIDE) + 4)),
     '#547: переключатель Loop виден у сборки Qwen4-35B-A3B — файла `.strata` (Compact, Balanced, окончание в любом регистре и с '
     'пробелами вокруг, как читает программа: StrataRunner::BUILD_ENDING); negative: у пакета Flash-Next его нет — Strata собирает Loop '
     'только в программу Qwen4, и контроллер отказывает словами (#530); нет и у файлов рядом со сборкой (PLE — GGUF, файл Loop, '
     'токенизатор), у пустого поля, у Strata · DeepSeek и у llama.cpp: их строки реестра не несут смысла loop'),
    ('loop_switch_needs_the_rows_carrier',
     _S_REG + _LOOP_PAGE,
     '__loop("strata", BUILDS[0])',
     '"none"',
     'negative: строка реестра Strata без поля роли loop (`roleFields.loop`) — переключателя нет и у сборки: поле, которое он пишет, '
     'называет реестр, а не страница'),
    ('loop_switch_follows_the_model_on_every_edit',
     _RUNNERS + _LOOP_PAGE
     + ' F({ "tr-RUNNER": { value: "strata" }, "tr-CELL_KIND": { value: "" }, "tr-MODEL_FILE": { value: BUILDS[0] },'
     ' "tr-strataLoop": { style: { display: "unset" } }, "tr-strataDraft": { textContent: "", dataset: {}, style: {} },'
     ' "tr-SPEC_DRAFT_MODEL_FILE": { value: "" } });',
     '(() => { const f = globalThis.__fields; return [BUILDS[0], PACK, BUILDS[1]].map((model) => { f["tr-MODEL_FILE"].value = model;'
     ' try { le.renderCellPreviews("tr-"); } catch (e) {} return f["tr-strataLoop"].style.display; }); })()',
     '["","none",""]',
     '#547: смена модели — сборка, пакет, другая сборка — показывает и прячет переключатель сразу: его перерисовывает '
     '`renderCellPreviews`, который форма зовёт на каждую правку и на выбор модели'),
]


# #557: what a Qwen4 build takes none of. The program's lines of a start say it (strata/line.rs: StrataRunner::build_refusals and
# build_words for a build, pack_refusals and pack_words for a pack; a start on values meets the same refusals, #651 step 4): a build's
# start is refused with a draft layer and with a reserve of its card, and its line never says the draft's vocabulary a pack's line says.
# No answer of the controller names these, so the page copies them; the first pin holds the copy to the program's own text.
_STRATA_RS = (ROOT / "rust/crates/admin/src/domain/runner/strata/migration/line.rs").read_text(encoding="utf-8")


def _methods(*names):
    """The methods `names` of the Strata line, of any visibility, each to its closing brace, as one text."""
    return "\n".join(re.search(rf"^    (?:pub(?:\([^)]*\))? )?fn {name}\(.*?^    }}$", _STRATA_RS, re.S | re.M).group(0)
                     for name in names)


_BUILD_WORDS, _PACK_WORDS = _methods("build_refusals", "build_words"), _methods("pack_refusals", "pack_words")
# The program reads a build by role (#650 step 2): a role is `AliasRole::<Variant>`, whose ID its enum says (`AliasRole::id`).
_ROLE_IDS = dict(re.findall(r'^\s+Self::(\w+) => "([a-z-]+)",$',
                            (ROOT / "rust/crates/rules/src/alias_roles.rs").read_text(encoding="utf-8"), re.M))
_REFUSED = re.findall(r"takes no ([\w ]+?) in the caravan yet", _BUILD_WORDS)
_UNSAID = sorted(_ROLE_IDS[variant] for variant in set(re.findall(r'self\.choice\(&roles, AliasRole::(\w+)\)', _PACK_WORDS))
                 - set(re.findall(r'self\.choice\(&roles, AliasRole::(\w+)\)', _BUILD_WORDS)))
_DRAFT_FIELD = re.search(r"takes no draft layer in the caravan yet: clear (\w+)", _BUILD_WORDS).group(1)
_RESERVE_ROLE = _ROLE_IDS[re.search(r"said_as\(AliasRole::(\w+)\);\s*return Err\(AppError::new\(format!\(\"\{\} takes no VRAM reserve",
                                       _BUILD_WORDS).group(1)]
_STRATA_ROW = next(row for row in Contract.table("controller")["runners"] if row["id"] == "strata")
_BUILD_PAGE = _RUNNERS + _LOOP_PAGE + (
    ' const IDS = ["strataDraftPicker", "strataDraft", "strataVocab", "strataReserve", "strataReserveNote"];'
    # Each part starts in a display of neither answer: a draw that never touched it would read as neither shown nor hidden.
    ' globalThis.__build = (runner, model, draft = "", reserve = "") => { F({ "tr-RUNNER": { value: runner }, "tr-CELL_KIND": { value: "" },'
    ' "tr-MODEL_FILE": { value: model }, "tr-SPEC_DRAFT_MODEL_FILE": { value: draft }, "tr-STRATA_VRAM_RESERVE_MIB": { value: reserve },'
    ' ...Object.fromEntries(IDS.map((id) => ["tr-" + id, { textContent: "", dataset: {}, style: { display: "unset" } }])) });'
    ' try { le.renderCellPreviews("tr-"); } catch (e) {} return IDS.map((id) => globalThis.__fields["tr-" + id].style.display); };'
)
_CFG = 'await import(pathToFileURL(process.env.JS_ROOT + "/cell-config.js").href)'


class _Held(HTMLParser):
    """The ids around each element of the page's markup: the pins above draw on made-up fields, which no misspelt id would fail."""

    def __init__(self):
        super().__init__()
        self.open, self.around, self.said = [], {}, {}
        self.feed((ROOT / "static/index.html").read_text(encoding="utf-8"))

    def handle_starttag(self, tag, attrs):
        own = dict(attrs).get("id", "")
        if own:
            self.around[own] = [one for _, one in self.open if one]
        key = dict(attrs).get("data-i18n", "")
        if key:
            self.said[key] = [one for _, one in self.open if one] + ([own] if own else [])
        if tag not in ("input", "br", "img", "meta", "link", "hr", "source"):
            self.open.append((tag, own))

    def handle_endtag(self, tag):
        while self.open and self.open.pop()[0] != tag:
            pass


_HELD = _Held()
_AROUND = _HELD.around
_PARTS = {"tr-strataDraftPicker": "tr-strataQwenOnly", "tr-strataDraft": "tr-strataQwenOnly", "tr-STRATA_DRAFT_VOCAB": "tr-strataVocab",
          "tr-STRATA_VRAM_RESERVE_MIB": "tr-strataReserve", "tr-strataReserveNote": "tr-strataReserve"}
PINS += [
    ('build_panel_parts_stand_in_the_markup', '',
     json.dumps([holder in _AROUND.get(part, []) for part, holder in _PARTS.items()]),
     json.dumps([True] * len(_PARTS)),
     '#557: части, которые панель прячет, стоят в разметке: словарь черновика — в своём блоке, резерв и слова о нём — в своём, выбор '
     'черновика и его строка — среди настроек движка Qwen'),
    ('build_untaken_settings_are_the_programs',
     _RUNNERS,
     'await (async () => { const cfg = ' + _CFG + '; const row = st.state.runners.find((r) => r.id === "strata");'
     ' return [cfg.ModelCompanions.FIELD.draft, cfg.Qwen4Build.UNTAKEN.map((role) => [role, cfg.Qwen4Build.field(row, role)]).sort(),'
     f' {json.dumps(_REFUSED)}.length]; }})()',
     json.dumps([_DRAFT_FIELD, sorted((role, _STRATA_ROW["roleFields"][role][0]) for role in _UNSAID + [_RESERVE_ROLE]), 2]),
     '#557: что сборка не берёт, страница знает копией программы: черновик (отказ старта называет его поле), резерв карты (отказ по '
     'роли `vram-reserve`, #650) и словарь черновика (его роль говорит строка пакета и не говорит строка сборки); negative: у '
     'программы два отказа «takes no …» — третий окрасит эту проверку'),
    ('build_panel_hides_what_a_build_takes_none_of',
     _BUILD_PAGE,
     '[__build("strata", BUILDS[0]), __build("strata", BUILDS[1], "", "0"), __build("strata", PACK), __build("strata", ""),'
     ' __build("strata-ds", BUILDS[0]), __build("llama-server", BUILDS[0])]',
     json.dumps([["none"] * 5] * 2 + [["", "", "", "", "none"]] * 4),
     '#557: у сборки Qwen4 панель не показывает ни выбор черновика и его строку, ни словарь черновика, ни резерв карты (и «0» — не '
     'резерв); negative: у пакета Flash-Next, без модели, у Strata · DeepSeek и у llama.cpp всё как раньше, без слов о сборке'),
    ('build_panel_shows_a_value_the_start_refuses',
     _BUILD_PAGE,
     '[__build("strata", BUILDS[0], "Q/I/mtp-q2_0.gguf"), __build("strata", BUILDS[0], "", "2048"), __build("strata", BUILDS[0], "", " 512 "),'
     ' __build("strata", BUILDS[0], "", "2G"), __build("strata", BUILDS[0], "", "00")]',
     json.dumps([["", "", "none", "none", "none"], ["none", "none", "none", "", ""], ["none", "none", "none", "", ""],
                 ["none", "none", "none", "", ""], ["none"] * 5]),
     '#557: значение, которому старт откажет, не прячется: черновик виден со своей строкой, резерв — со словами под полем (и не число — '
     'тоже отказ, `VramReserve::mib`), чтобы отказ не говорил о поле, которого человек не видит; negative: «00» — резерва нет'),
    ('build_panel_says_the_draft_is_refused',
     _BUILD_PAGE,
     '[BUILDS[0], PACK].map((model) => { __build("strata", model, "Q/I/mtp-q2_0.gguf"); const n = globalThis.__fields["tr-strataDraft"];'
     ' return [n.dataset.state, n.textContent]; })',
     json.dumps([["refused", _said("strataBuildNoDraft")], ["on", _said("strataDraftOn", file="mtp-q2_0.gguf")]], ensure_ascii=False),
     '#557: строка у выбора черновика говорит у сборки, что старт ему откажет и что выбрать; negative: у пакета она, как раньше, '
     'называет слой черновика'),
    ('build_config_keeps_no_setting_a_build_never_reads',
     _RUNNERS + _LOOP_PAGE,
     'await (async () => { const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);'
     ' const KEPT = ["STRATA_DRAFT_VOCAB", "STRATA_VRAM_RESERVE_MIB", "SPEC_DRAFT_MODEL_FILE"];'
     ' const save = (model, vocab, reserve, draft) => { F({ "tr-RUNNER": { value: "strata" }, "tr-MODEL_FILE": { value: model },'
     ' "tr-STRATA_DRAFT_VOCAB": { value: vocab }, "tr-STRATA_VRAM_RESERVE_MIB": { value: reserve },'
     ' "tr-SPEC_DRAFT_MODEL_FILE": { value: draft } }); const read = fm.readConfigForm("tr-");'
     ' return KEPT.map((field) => Object.hasOwn(read, field) ? read[field] : null); };'
     ' return [save(BUILDS[0], "cyrillic", "", ""), save(BUILDS[0], "fr", "0", ""), save(BUILDS[0], "en", "2048", "d/mtp.gguf"),'
     ' save(PACK, "fr", "2048", "d/mtp.gguf"), save(PACK, "cyrillic", "", "")]; })()',
     json.dumps([[None, None, ""], [None, None, ""], [None, "2048", "d/mtp.gguf"], ["fr", "2048", "d/mtp.gguf"], ["cyrillic", "", ""]]),
     '#557: в конфиг сборки не идут словарь черновика (строка сборки его не говорит) и пустой резерв; значения, которым старт откажет, '
     'конфиг держит — их видно в панели, и молча выбор не пропадает; negative: у пакета Flash-Next конфиг как раньше'),
    ('a_runner_that_takes_no_companion_keeps_the_saved_one',
     _RUNNERS,
     'await (async () => { const cfg = ' + _CFG + '; const taking = await import(pathToFileURL(process.env.JS_ROOT + "/companion-taking.js").href);'
     ' const row = { compatibleMmprojs: ["M/q/mmproj.gguf"], suggestedMmproj: "M/q/mmproj.gguf",'
     ' compatibleDrafts: [], suggestedDraft: "" }; const rowOf = () => null;'
     ' const held = { values: { MMPROJ_FILE: "H/other/mmproj-h.gguf", SPEC_DRAFT_MODEL_FILE: "H/other/mtp-h.gguf" } };'
     ' return ["basalt", "llama-server", "strata", "strata-ds", "vllm"].map((id) => { const runner = st.state.runners.find((r) => r.id === id);'
     ' const take = (field) => taking.CompanionTaking.takes(runner, field); const F = cfg.ModelCompanions.FIELD;'
     ' const w = cfg.ModelPick.writes({ model: "M/q/m.gguf", row, runner, rowOf, current: held, keepDraft: true }).writes;'
     ' return [id, take(F.mmproj), take(F.draft), Object.hasOwn(w, "MMPROJ_FILE") ? w.MMPROJ_FILE : "unwritten", w.SPEC_DRAFT_MODEL_FILE]; }); })()',
     json.dumps([["basalt", False, False, "unwritten", "H/other/mtp-h.gguf"], ["llama-server", True, True, "M/q/mmproj.gguf", ""],
                 ["strata", False, True, "unwritten", "H/other/mtp-h.gguf"], ["strata-ds", True, True, "unwritten", "H/other/mtp-h.gguf"],
                 ["vllm", True, True, "M/q/mmproj.gguf", ""]]),
     'issue #712 (I6): открытие формы и выбор модели пишут проектор и черновик только там, где движок их берёт (его ряд называет файл): у Basalt '
     'сохранённые файлы остаются и ничего не пишется, у Strata — проектор не пишется (её ряд его не называет), черновик держится; negative: '
     'llama.cpp получает предложение модели, как раньше; ряд без списка файлов (vLLM) не говорит, что не берёт, — всё как раньше; набор '
     'DeepSeek держит проектор и черновик, которые назвала сама сборка'),
    ('build_takes_no_draft_the_library_pairs',
     _RUNNERS + _LOOP_PAGE,
     'await (async () => { const cfg = ' + _CFG + '; const runner = st.state.runners.find((r) => r.id === "strata");'
     ' const listed = "Q/I/mtp-q2_0.gguf", other = "Q/I/other.gguf", row = { compatibleStrataDrafts: [listed] };'
     ' const rowOf = (path) => (path === listed || path === other ? { path } : null);'
     ' return [BUILDS[0], PACK].map((model) => { const c = new cfg.ModelCompanions(row, model, runner, rowOf);'
     ' const picked = cfg.ModelPick.writes({ model, row, runner, rowOf, current: { values: { SPEC_DRAFT_MODEL_FILE: listed } } });'
     ' return [c.suggestedDraft(), picked.writes.SPEC_DRAFT_MODEL_FILE, c.keeps("draft", other)]; }); })()',
     json.dumps([["", "", True], ["Q/I/mtp-q2_0.gguf", "Q/I/mtp-q2_0.gguf", False]]),
     '#557: сборке черновик не подбирается, что бы ни парила библиотека, а названный сборкой остаётся — форма его показывает, а не '
     'стирает молча при открытии; negative: пакет получает черновик, как раньше, и чужой файл списка ему не оставляют'),
]


# #563: the note under the Strata panel. A pack's and a DeepSeek set's says a draft layer, which their start brings from the library; a
# Qwen4 build's start brings none and makes no pack, so a build has a note of its own, which says what its start does.
_DRAFT_STEMS = {"en": "draft", "ru": "чернов", "es": "borrador", "de": "Entwurf", "zh": "草稿", "ar": "المسودة"}


def _words(code, key):
    found = re.search(rf'^  {key}: (".*"),$', (ROOT / f"static/js/i18n/{code}.js").read_text(encoding="utf-8"), re.M)
    return json.loads(found.group(1)) if found else ""


def _kind_of(name):
    """What a build's note calls the file `name` of the table of the builds' files; the name itself for one it has no word for."""
    kinds = {"model file": name.endswith(".strata"), "PLE": "-PLE-" in name, "Loop": "-Loop." in name, "tokenizer": name.startswith("tokenizer/")}
    return next((kind for kind, fits in kinds.items() if fits), name)


_BUILT_OF = {_kind_of(file["name"]) for row in json.loads((ROOT / "engines/strata/qwen4_files.json").read_text(encoding="utf-8"))["rows"]
             for file in row["files"]}
_BUILD_NOTE_MARKUP = re.search(r'data-i18n="strataBuildPanelNote"[^>]*>([^<]*)<', (ROOT / "static/index.html").read_text(encoding="utf-8"))
_QWEN4 = json.loads((ROOT / "engines/strata/qwen4_files.json").read_text(encoding="utf-8"))
#: The family name and the builds of the table of the builds' files: a note under the panel serves all of them, so it names none.
_BUILD_NAMES = sorted({_QWEN4["name"], *(row["build"] for row in _QWEN4["rows"])})

PINS += [
    ('build_panel_note_changes_with_the_model',
     _BUILD_PAGE,
     '(() => { __build("strata", BUILDS[0]); const f = globalThis.__fields; const NOTES = ["tr-strataPackNote", "tr-strataBuildNote"];'
     ' for (const id of NOTES) f[id] = { style: { display: "unset" } };'
     ' return [["strata", BUILDS[0]], ["strata", PACK], ["strata", BUILDS[1]], ["strata", ""], ["strata-ds", BUILDS[0]]].map(([runner, model]) => {'
     ' f["tr-RUNNER"].value = runner; f["tr-MODEL_FILE"].value = model; try { le.renderCellPreviews("tr-"); } catch (e) {}'
     ' return NOTES.map((id) => f[id].style.display); }); })()',
     json.dumps([["none", ""], ["", "none"], ["none", ""], ["", "none"], ["", "none"]]),
     '#563: у сборки Qwen4 под панелью своё пояснение, и смена модели в той же форме — сборка, пакет, другая сборка — меняет его вместе с '
     'полями; negative: без модели и у Strata · DeepSeek пояснение прежнее'),
    ('build_panel_notes_stand_in_the_markup', '',
     json.dumps([[holder in _HELD.said.get(key, []) for holder in ("tr-strataFields", own, "tr-strataQwenOnly")]
                 for key, own in (("strataPanelNote", "tr-strataPackNote"), ("strataBuildPanelNote", "tr-strataBuildNote"))]),
     json.dumps([[True, True, False]] * 2),
     '#563: оба пояснения стоят в разметке панели Strata, каждое под своим id; negative: не среди настроек движка Qwen — их у '
     'Strata · DeepSeek не видно'),
    ('pack_panel_requires_package', '',
     json.dumps([code for code in _DRAFT_STEMS if "~/Strata" in _words(code, "strataPanelNote")]
                + [name for name in ("static/index.html", "docs/strata-models.md")
                   if re.search(r"~/Strata(?![-/])", (ROOT / name).read_text(encoding="utf-8"))]),
     '[]', '#655: neither the pack panel nor its documentation promises a start on the old install'),
    ('build_panel_note_promises_no_draft_layer', '',
     json.dumps({code: [stem in _words(code, "strataPanelNote"), stem in _words(code, "strataBuildPanelNote"),
                        bool(_words(code, "strataBuildPanelNote"))] for code, stem in _DRAFT_STEMS.items()}),
     json.dumps({code: [True, False, True] for code in _DRAFT_STEMS}),
     '#563: пояснение сборки есть на шести языках и нигде не называет слой черновика; negative: прежнее пояснение пакета его называет'),
    ('build_panel_note_names_what_a_start_brings', '',
     json.dumps([sorted(_BUILT_OF), [kind in _words("en", "strataBuildPanelNote") for kind in sorted(_BUILT_OF)],
                 bool(re.search(r"\bpack\b", _words("en", "strataBuildPanelNote"))),
                 bool(_BUILD_NOTE_MARKUP) and _BUILD_NOTE_MARKUP.group(1) == _words("en", "strataBuildPanelNote")]),
     json.dumps([["Loop", "PLE", "model file", "tokenizer"], [True] * 4, False, True]),
     '#563: пояснение сборки называет те файлы, что старт приносит из библиотеки по таблице сборок, и не обещает собрать пак; '
     'английский текст разметки — тот же, что в словаре'),
    ('build_panel_note_of_no_language_names_a_build', '',
     json.dumps({code: [word in _words(code, "strataBuildPanelNote") for word in _BUILD_NAMES] for code in _DRAFT_STEMS}),
     json.dumps({code: [False] * len(_BUILD_NAMES) for code in _DRAFT_STEMS}),
     '#590: пояснение под панелью сборки одно для всех сборок таблицы файлов, поэтому ни один из шести словарей не называет ни сборку, '
     'ни её семейство; negative: имя из таблицы, всплывшее в одном словаре (русский называл сборку — для Balanced фраза была неверной)'),
]

#: The server's registry, as the page receives it: the folder kinds come from its stArchs.
_REG = "st.setState({ ...st.state, runners: " + json.dumps(Contract.table("controller")["runners"]) + " });"


PINS += [
    ('conversation_cache_follows_the_runner',
     _REG + ' globalThis.__cachePanel = () => { const field = {}; let where; const runner = {}; const slot = {style:{}, append(node){if(node===field)where="slot";}};'
     ' F({cellEditor:{dataset:{}, style:{removeProperty(){}, setProperty(){}}, prepend(){}, querySelector:()=>null, querySelectorAll:()=>[]},'
     ' "tr-CELL_KIND":{value:""}, "tr-RUNNER":runner, "tr-conversationSlot":slot, "tr-CACHE_RAM":{closest:()=>field},'
     ' "tr-conversationHome":{after(node){if(node===field)where="tabs";}}});'
     ' return ["strata","strata-ds","basalt","llama-server","prism","vllm"].map(value=>{ runner.value=value; where=null;'
     ' try { le.applyCellKindUI("tr-"); } catch(e) { if(!where) throw e; } return [where,slot.style.display]; }); };',
     '__cachePanel()',
     json.dumps([["slot",""]] * 3 + [["tabs","none"]] * 3),
     'одно поле кэша переходит между панелью движка и вкладкой llama.cpp'),
    # Issue #730: the memory ceiling is one input and one value. It stands in the llama.cpp tabs for llama.cpp and its two variants, and in the
    # build's own block (the slot under «Поля сборки») for every other engine — whatever the engine's start, built-in form or package.
    ('memory_ceiling_follows_the_runner',
     _REG + ' globalThis.__ceilingPanel = () => { const field = {}; let where; const runner = {}; const grid = {append(node){if(node===field)where="slot";}};'
     ' const slot = {style:{}};'
     ' F({cellEditor:{dataset:{}, style:{removeProperty(){}, setProperty(){}}, prepend(){}, querySelector:()=>null, querySelectorAll:()=>[]},'
     ' "tr-CELL_KIND":{value:""}, "tr-RUNNER":runner, "tr-ceilingSlot":slot, "tr-ceilingGrid":grid, "tr-MEMORY_CEILING_GB":{closest:()=>field},'
     ' "tr-ceilingHome":{after(node){if(node===field)where="tabs";}}});'
     ' return ["strata","strata-ds","basalt","vllm","whisper","custom","llama-server","prism"].map(value=>{ runner.value=value; where=null;'
     ' try { le.applyCellKindUI("tr-"); } catch(e) { if(!where) throw e; } return [where,slot.style.display]; }); };',
     '__ceilingPanel()',
     json.dumps([["slot", ""]] * 6 + [["tabs", "none"]] * 2),
     'одно поле предела памяти переходит между блоком «Поля сборки» любого движка и вкладкой llama.cpp, PrismML (реестр контракта знает эти два); '
     'negative: у них оно во вкладке, а не в двух местах'),
    ('st_kind_from_the_registry',
     _REG,
     '[(le.stOwner("seamless_m4t_v2") || {}).id, (le.stOwner("seamless_m4t") || {}).id, le.stOwner(""), '
     '(le.stOwner("Gr00tN1d7") || {}).id, le.stOwner("qwen3_vl")]',
     json.dumps(["seamless", "seamless", None, "gr00t", None]),
     'для метки задачи GR00T и SeamlessM4T берут сведения из stArchs; пустой или незаявленный тип не даёт специалиста'),
    ('ak_gr00t_found',
     _REG + ' st.state.artifacts = [{ path: "GR00T-N1.7-3B/nvidia/BF16", arch: "Gr00tN1d7" }];',
     'le.artifactKind("GR00T-N1.7-3B/nvidia/BF16")',
     '"safetensors"',
     'папка GR00T сохраняет носитель safetensors'),
]

# #337: Basalt's budget of experts in RAM in its panel. The editor opens it as the cell saved it (the panel loader, PanelField) and
# empty where the cell names none — never a figure left by another cell; Save keeps it for Basalt alone, and an empty field is no value.
PINS.append(('basalt_budget_opens_and_saves_for_basalt_alone', _REG,
    'await (async () => { const fm = await import(pathToFileURL(process.env.JS_ROOT + "/form.js").href);'
    ' const field = () => ({ id: "tr-BASALT_RESIDENT_GIB", type: "number", tagName: "INPUT", value: "17", defaultValue: "" });'
    ' const open = (config) => { const input = field();'
    ' F({ "tr-basaltFields": { querySelectorAll: () => [input] }, "tr-BASALT_RESIDENT_GIB": input });'
    ' try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return input.value; };'
    ' const save = (runner, value) => { F({ "tr-RUNNER": { value: runner }, "tr-MODEL_FILE": { value: "q/o/v/m.basalt" },'
    ' "tr-BASALT_RESIDENT_GIB": { value } }); const read = fm.readConfigForm("tr-"); return Object.hasOwn(read, "BASALT_RESIDENT_GIB") ? read.BASALT_RESIDENT_GIB : null; };'
    ' return [open({ RUNNER: "basalt", BASALT_RESIDENT_GIB: "30" }), open({ RUNNER: "basalt" }),'
    ' save("basalt", " 30 "), save("basalt", ""), save("llama-server", "30")]; })()',
    '["30","","30",null,null]',
    '#337: поле бюджета экспертов открывается значением сборки и пустым у сборки без него (не цифрой, оставшейся от другой); '
    'Save хранит его у Basalt; negative: пустое поле — не значение, бюджет считает караван; сборка llama.cpp поле не хранит'))

# #730: a Basalt build that keeps a memory ceiling opens with the figure in the field, and one that keeps none opens empty — never a figure left
# by the build opened before (the field is the same input for every build).
PINS.append(('memory_ceiling_opens_as_the_build_saved_it', _REG,
    '(() => { const input = { id: "tr-MEMORY_CEILING_GB", type: "number", tagName: "INPUT", value: "17" };'
    ' const open = (config) => { F({ "tr-MEMORY_CEILING_GB": input });'
    ' try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return input.value; };'
    ' return [open({ RUNNER: "basalt", MEMORY_CEILING_GB: "44" }), open({ RUNNER: "basalt" }), open({ RUNNER: "vllm", MEMORY_CEILING_GB: "40" })]; })()',
    '["44","","40"]',
    '#730: сборка Basalt с пределом 44 открывает форму с числом 44, сборка без предела — с пустым полем; negative: число прежней сборки не остаётся'))

# #651 step 5.4c (R3): Basalt's image input on a build on fields keeps the word the build says and offers no other. The words a build may
# choose are its alias's on its engine ID — the form's values once the build stands on them —; the page reads no meaning of the dictionary
# (the registry row's `paramCarriers` still list dynamic and off, and they are not offered).
PINS.append(('basalt_vision_keeps_the_build_s_word_and_offers_no_other', _REG,
    'await (async () => {'
    ' const open = (config) => { const select = { id: "tr-BASALT_VISION", tagName: "SELECT", value: "", innerHTML: "" };'
    ' F({ "tr-basaltFields": { querySelectorAll: () => [] }, "tr-BASALT_VISION": select });'
    ' try { le.applyConfigToForm(config, "tr-"); } catch (e) {} return [...select.innerHTML.matchAll(/value="([^"]*)"/g)].map((m) => m[1]); };'
    ' return [open({ RUNNER: "basalt", BASALT_VISION: "dynamic" }), open({ RUNNER: "basalt", BASALT_VISION: "static" }), open({ RUNNER: "basalt" })]; })()',
    '[["","dynamic"],["","static"],[""]]',
    '#651, 5.4c: выбор приёма изображений Basalt у сборки на полях держит её слово, даже слово вне словаря, и других слов не предлагает; '
    'negative: смысл словаря (dynamic, off в строке реестра) страница не читает, сборка без слова видит только «по умолчанию»'))

PINS.append(('basalt_container_owner', _REG,
    '[le.artifactKind("model/author/quant/file.basalt"), le.runnerAvailability(st.state.runners.find(r => r.id === "basalt"), "tr-", "model/author/quant/file.basalt").ok, le.runnerAvailability(st.state.runners.find(r => r.id === "vllm"), "tr-", "model/author/quant/file.basalt").ok]',
    '["basalt",true,false]',
    'Basalt owns its container; a wildcard vLLM catalog does not claim that format'))

# The kind of a model of the library, by which the runner tabs offer an engine: the page's own rule, held to a table of cases
# (contract/model_artifact_kinds.json). Which engines claim the model's architecture is the program's question too, and both are held
# to the same `claimants` (rust/crates/admin/tests/contract.rs).
_MODEL_KINDS = Contract.table("model_artifact_kinds")
for _case in _MODEL_KINDS["cases"]:
    _row = json.dumps([_case["row"]])
    PINS.append((f'kind_{_case["name"]}',
                 _REG + f' st.state.models = {_row}; st.state.artifacts = {_row};',
                 f'le.artifactKind({json.dumps(_case["row"]["path"])})',
                 json.dumps(_case["kind"]),
                 _case["why"]))

    if "claimants" in _case:
        PINS.append((f'claims_{_case["name"]}',
                     _REG + f' const [file] = {_row};',
                     'st.state.runners.filter((row) => le.runnerAvailability(row, "", file.path, () => file).preferred).map((row) => row.id).sort()',
                     json.dumps(_case["claimants"]),
                     _case["why"]))

    if "wildcardRefusal" in _case:
        _key = _case["wildcardRefusal"]
        PINS.append((f'wildcard_{_case["name"]}',
                     _REG + f' const [file] = {_row}; const row = st.state.runners.find(r => r.id === "vllm");'
                     ' const take = extra => le.runnerAvailability({ ...row, ...extra }, "", file.path, () => file);',
                     '[take({}), take({ words: { needs: { en: "Package advice" } } }), take({ formats: ["gguf"] })]',
                     json.dumps([{"ok": False, "reasonKey": _key}, {"ok": False, "reason": "Package advice"}, {"ok": True}]
                                if _key else [{"ok": True}] * 3), _case["why"]))

    if "engines" in _case:
        _ids = json.dumps(_MODEL_KINDS["testEngines"])
        _draw = ('const draw = () => { le.renderRunnerTabs("tr-");'
                 ' return [...wrap.innerHTML.matchAll(/<button[^>]*data-runner="([^"]+)"[^>]*>/g)]'
                 ' .filter(([html, id]) => ids.includes(id) && !html.includes(" disabled")).map(([, id]) => id); };')
        PINS.append((f'offers_{_case["name"]}',
                     _REG + f' st.state.models = {_row}; st.state.artifacts = {_row}; const ids = {_ids};'
                     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} },'
                     ' prepend() {}, querySelector: (q) => q === ".runner-tabs" ? wrap : null, querySelectorAll: () => [] },'
                     ' "tr-MODEL_FILE": { value: ' + json.dumps(_case["row"]["path"]) + ' } }); ' + _draw,
                     '(() => { const first = draw(); st.state.runners.reverse(); return [first, draw()]; })()',
                     json.dumps([_case["engines"]] * 2), _case["why"] + " при любом порядке реестра"))

# #562: a Qwen4 build is a row of the models list by its `.strata` file (#554), which says its runner. No package declares that ending and
# no table of the registry names the path, so the row's `runner` is all there is. The row is the table's own (`strataFiles`).
_BUILD_ROW = next(case["row"] for case in _MODEL_KINDS["strataFiles"] if case["name"] == "strata_qwen4_build")
_VISION = next(case["row"]["path"] for case in _MODEL_KINDS["strataFiles"] if case["name"] == "strata_vision_file")
_BUILD_PAGE = _REG + f' st.state.models = [{json.dumps(_BUILD_ROW)}]; st.state.artifacts = []; const BUILD = {json.dumps(_BUILD_ROW["path"])};'
_PICKER_RETURN = _BUILD_PAGE + r"""
const missing = BUILD.replace("compact", "balanced").replace("Compact", "Balanced");
const field = { style: {}, classList: { remove() {} } };
const model = { value: missing, closest: () => field, addEventListener: (_, fn) => model.change = fn };
const wrap = { addEventListener: (_, fn) => wrap.click = fn }, panel = {}, runner = { value: "strata" };
const context = { value: "49152" }, edit = { value: "" };
F({ cellEditor: { dataset: {}, style: { removeProperty() {} }, querySelector: q => q === ".runner-tabs" ? wrap : null, querySelectorAll: () => [] },
    "tr-RUNNER": runner, "tr-CELL_KIND": {}, "tr-MODEL_FILE": model, "tr-runnerBenefits": panel,
    "tr-STRATA_CONTEXT": context, "tr-MODEL_NAME": edit });
le.wireCellKindToggle("tr-");
le.applyCellKindUI("tr-");
const read = () => [runner.value, field.style.display !== "none", model.value === missing, wrap.innerHTML.includes("data-picker-return"),
  ...["strata", "vllm"].map(id => wrap.innerHTML.includes(`data-runner="${id}" disabled`))];
const roundTrip = id => {
  le.chooseRunner("tr-", id);
  edit.value = "edited";
  const away = read();
  if (!away[3]) return [away];
  wrap.click({ target: { closest: q => q.includes("[data-picker-return]") ? { dataset: { pickerReturn: "" } } : null } });
  const back = read();
  model.value = BUILD;
  model.change();
  const replaced = read();
  le.chooseRunner("tr-", id);
  return [away, back, replaced, context.value, edit.value, read()];
};
"""
for _ignored in ("custom", "voice-clone"):
    PINS.append(("missing_build_return_" + _ignored.replace("-", "_"), _PICKER_RETURN, f'roundTrip("{_ignored}")',
                 json.dumps([[_ignored, False, True, True, True, True], ["strata", True, True, False, True, True],
                             ["strata", True, False, False, False, True], "49152", "edited", [_ignored, False, False, False, False, True]]),
                 f"#662: {_ignored} hides the missing model but lets the operator return and replace it without losing edits"))

# The machine redraw drops the first host with the editor inside. Only mounting the same node makes its fields
# visible to getElementById again. Exercise the real settings, form and runner tabs together.
_CHANGE_BUILD = _PICKER_RETURN + r"""
const { CellSettings } = await import(pathToFileURL(process.env.JS_ROOT + "/cell-settings.js").href);
const cells = [missing, BUILD].map((path, i) => ({ clientId: "h1", cellId: "c2200" + (i + 1), isSlot: true, phase: "stopped",
  slotConfig: { RUNNER: "strata", MODEL_FILE: path, ...(i ? { MODEL_NAME: "other", STRATA_CONTEXT: "16384" } : {}) } }));
st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: cells }] });
context.id = "tr-STRATA_CONTEXT";
const inputs = { ...globalThis.__fields, "tr-strataFields": { style: {}, querySelectorAll: () => [context] } };
class Host { appendChild(node) { node.parentElement = this; Object.assign(globalThis.__fields, inputs); } }
const form = rc.CELL_FORM, saved = { ...form }, settings = new CellSettings({ catalog: {} });
const change = async id => {
  Object.assign(form, new rc.CellForm());
  try {
    let allow = false;
    settings.bind(document, { form, confirm: async () => allow });
    F({ ...inputs, "cws-engine-c22001": new Host() });
    await settings.fields("c22001");
    if (id) le.chooseRunner("tr-", id);
    const before = read();
    F({ cellEditorHome: new Host(), "cws-engine-c22002": new Host() });
    const switched = await settings.fields("c22002");
    const compact = [settings.key, form.key(), ...read(), edit.value, context.value, settings.edit.base.config.MODEL_FILE];
    edit.value = "draft";
    settings.sync();
    F({ cellEditorHome: new Host(), "cws-engine-c22001": new Host() });
    const cancelled = [await settings.open("c22001"), form.hostId()];
    allow = true;
    delete globalThis.__fields.cellEditorHome;
    const noHome = await settings.open("c22001");
    globalThis.__fields.cellEditorHome = new Host();
    globalThis.__fields["cws-engine-c22002"] = new Host();
    const gone = await settings.open("gone");
    const kept = [settings.key, form.key(), form.hostId(), edit.value, settings.dirty()];
    const back = await settings.fields("c22001");
    return [before, switched, compact, cancelled, noHome, gone, kept, back, form.key(), ...read(), edit.value, context.value];
  } finally { Object.assign(form, saved); }
};
"""
for _tab in ("custom", "voice-clone", ""):
    PINS.append(("change_build_" + (_tab or "direct").replace("-", "_"), _CHANGE_BUILD, f'await change("{_tab}")',
                 json.dumps([[_tab or "strata", not _tab, True, bool(_tab), True, True], True,
                             ["c22002", "c22002", "strata", True, False, False, False, True, "other", "16384", _BUILD_ROW["path"]],
                             [False, "cws-engine-c22002"], False, False,
                             ["c22002", "c22002", "cws-engine-c22002", "draft", ["MODEL_NAME"]], True,
                             "c22001", "strata", True, True, False, True, True, "", ""]),
                 f"#662: {_tab or 'strata'} → Compact → Balanced with open fields, including a refused switch and a missing host or cell"))
PINS += [
    ('unlisted_file_has_no_runner',
     _BUILD_PAGE + f' const path = {json.dumps(_VISION)};',
     '[le.artifactKind(path), ...["strata", "vllm"].map(id => le.runnerAvailability(st.state.runners.find(r => r.id === id), "tr-", path).ok)]',
     '["",false,false]',
     '#662: strata_vision_file без строки сборки не открывает ни Strata, ни vLLM'),
    ('unlisted_file_tabs_on_open_and_change',
     _BUILD_PAGE + f' const model = {{ value: {json.dumps(_VISION)}, addEventListener: (_, fn) => model.change = fn }};'
     ' const wrap = { innerHTML: "", addEventListener() {} }, panel = {}, runner = { value: "strata" };'
     ' F({ cellEditor: { dataset: {}, querySelector: q => q === ".runner-tabs" ? wrap : null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": runner, "tr-MODEL_FILE": model, "tr-runnerBenefits": panel });'
     ' const tabs = () => [runner.value, panel.innerHTML.includes("missing from the model list"),'
     ' ...["strata", "vllm"].map(id => wrap.innerHTML.includes(`data-runner="${id}" disabled`))];'
     ' le.wireCellKindToggle("tr-"); le.renderRunnerTabs("tr-"); const opened = tabs();'
     ' model.change(); const changed = tabs(); model.value = BUILD; model.change();',
     '[opened, changed, tabs()]',
     '[["strata",true,true,true],["strata",true,true,true],["strata",false,false,true]]',
     '#662: explain the missing build on open and change, keep the picker and clear the warning on a complete build'),
    ('unlisted_file_or_checkpoint',
     _BUILD_PAGE + ' st.state.artifacts = [{ path: "model/v1.2", kind: "safetensors" }];',
     '["model/v1.2", "model/weights.safetensors", "a.b/folder", "model/v1.2/", "model/file.pack"].map(path =>'
     ' [le.artifactKind(path), le.runnerAvailability(st.state.runners.find(r => r.id === "vllm"), "", path).ok])',
     '[["safetensors",true],["safetensors",true],["safetensors",true],["safetensors",true],["",false]]',
     '#662: checkpoint rows, safetensors and folder paths stay available, an undeclared file does not'),
    ('qwen4_build_is_read_by_its_row',
     _BUILD_PAGE,
     '[le.artifactKind(BUILD), le.runnerNaming(BUILD)?.id, ...["strata", "llama-server", "vllm", "prism", "minicpm-omni", "strata-ds"]'
     '.map((id) => le.runnerAvailability(st.state.runners.find((r) => r.id === id), "tr-", BUILD).ok)]',
     '["strata-gguf","strata",true,false,false,false,false,false]',
     '#562: сборка Qwen4 — модель Strata по полю `runner` своей строки: вид пакета Strata, выбор переводит форму на Strata; negative: '
     'llama.cpp, vLLM, prism, MiniCPM-o и Strata · DeepSeek сборку не берут (раньше путь не `.gguf` читался чекпоинтом safetensors: '
     'Strata отказывала, vLLM брал)'),
    ('qwen4_build_opens_the_strata_tab_alone',
     _BUILD_PAGE + ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} },'
     ' prepend() {}, querySelector: (q) => q === ".runner-tabs" ? wrap : null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "strata" }, "tr-MODEL_FILE": { value: BUILD } }); le.renderRunnerTabs("tr-");'
     ' const reads = new Set(st.state.runners.filter((r) => r.sharedPicker !== "ignored").map((r) => r.id));',
     '[...wrap.innerHTML.matchAll(/<button[^>]*data-runner="([^"]+)"[^>]*>/g)].filter(([html, id]) => reads.has(id) && !html.includes(" disabled")).map(([, id]) => id)',
     '["strata"]',
     '#562: из вкладок, что читают модель из общего выбора, у сборки открыта одна Strata'),
    ('qwen4_build_by_the_pickers_own_row',
     _REG + f' st.state.models = []; st.state.artifacts = []; const ROW = {json.dumps(_BUILD_ROW)};',
     '["strata", "vllm"].map((id) => le.runnerAvailability(st.state.runners.find((r) => r.id === id), "", ROW.path, () => ROW).ok)',
     '[true,false]',
     '#562: выбор модели спрашивает по своей строке (`rowOf`) — ответ тот же, что у вкладок'),
    ('a_checkpoint_rows_runner_is_no_build',
     _REG + ' st.state.models = []; const FOLDER = { path: "nllb-finetune/someone/default", kind: "table", runner: "translate", word: "someone/nllb-finetune" };'
     ' st.state.artifacts = [FOLDER];',
     '[le.artifactKind(FOLDER.path), le.runnerAvailability(st.state.runners.find((r) => r.id === "vllm"), "", FOLDER.path, () => FOLDER).ok]',
     '["safetensors",true]',
     'negative: строка чекпоинта тоже говорит `runner` (папка таблицы, #437), но она не строка списка моделей: папка репозитория, '
     'которого таблица не называет, читается чекпоинтом, как раньше'),
]

# The launcher tabs follow the kinds the registry names.
_VOICE_ROWS = [{"path": "personaplex-7b-v1/nvidia/SAFETENSORS", "arch": "personaplex"},
               {"path": "Step-Audio-2-mini/stepfun-ai/SAFETENSORS", "arch": "step_audio_2"},
               {"path": "Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit/cyankiwi/AWQ", "arch": "qwen3_omni_moe"},
               {"path": "LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS", "arch": "Lfm2AudioForConditionalGeneration"},
               {"path": "Qwen3-TTS-12Hz-1.7B-Base/Qwen/BF16", "arch": "qwen3_tts"},
               {"path": "Qwen3-8B/Qwen/BF16", "arch": "qwen3"}]


_VOICE_MODELS = [{"path": "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf", "ggufMeta": {"architecture": "qwen3"}},
                 {"path": "DeepSeek-V4.1/DeepSeek/FP8/deepseek41.gguf", "ggufMeta": {"architecture": "deepseek41"}}]


def _tabs_expr(runner, model):
    return ('(() => { const h = norm(globalThis.__wrap.innerHTML);'
            ' const b = (id) => h.match(new RegExp(`<button[^>]*data-runner="${id}"[^>]*>`))[0];'
            ' return Object.fromEntries(["personaplex", "lfm-audio", "step-audio2", "qwen3-omni", "qwen3-tts", "minicpm-omni", "vllm", "llama-server"]'
            '.map((id) => [id, b(id).includes(" disabled")])); })()')


PINS += [
    ('launcher_panel_personaplex', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: "personaplex" }, "tr-llamaFields": { style: {} }, "tr-llamaAside": { style: {} },'
     ' "tr-commandAside": { style: {} }, "tr-commandFields": { style: {} }, "tr-vllmFields": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-llamaFields"].style.display, f["tr-llamaAside"].style.display,'
     ' f["tr-commandAside"].style.display, f["tr-commandFields"].style.display, f["tr-vllmFields"].style.display]; })()',
     json.dumps(["none", "none", "", "none", "none"]),
     'a voice runner: llama.cpp\'s flags and estimate are hidden, the command preview is shown, and the custom-command and vLLM panels stay shut — '
     'the registry says it has no llama flags (llamaConfig), no chain of ids was extended for it'),
    ('launcher_panel_llama_keeps_its_flags', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-CELL_KIND": { value: "" }, "tr-RUNNER": { value: "llama-server" }, "tr-llamaFields": { style: {} }, "tr-llamaAside": { style: {} },'
     ' "tr-commandAside": { style: {} } });'
     ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-llamaFields"].style.display, f["tr-llamaAside"].style.display, f["tr-commandAside"].style.display]; })()',
     json.dumps(["", "", "none"]),
     'negative: llama.cpp keeps its flags and its estimate, and has no command preview'),
    ('launcher_artifact_kinds', _REG + " st.state.artifacts = " + json.dumps(_VOICE_ROWS) + ";",
     '[' + ", ".join(f'le.artifactKind("{row["path"]}")' for row in _VOICE_ROWS) + ']',
     json.dumps(["safetensors"] * len(_VOICE_ROWS)),
     'all checkpoint folders retain the safetensors carrier, including those whose architecture a package declares'),
] + [
    (f'launcher_tabs_{rid.replace("-", "_")}',
     _REG + ' st.state.artifacts = ' + json.dumps(_VOICE_ROWS) + '; st.state.models = ' + json.dumps(_VOICE_MODELS) + ';'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {},'
     ' querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "' + rid + '" }, "tr-MODEL_FILE": { value: ' + json.dumps(path) + ' } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} globalThis.__wrap = wrap;',
     _tabs_expr(rid, path), json.dumps(want), note)
    for rid, path, want, note in (
        ("personaplex", "personaplex-7b-v1/nvidia/SAFETENSORS",
         {"personaplex": False, "lfm-audio": True, "step-audio2": True, "qwen3-omni": True, "qwen3-tts": True, "minicpm-omni": True, "vllm": False, "llama-server": True},
         "PersonaPlex and vLLM remain offered; llama.cpp requires GGUF"),
        ("qwen3-omni", "Qwen3-Omni-30B-A3B-Instruct-AWQ-4bit/cyankiwi/AWQ",
         {"personaplex": True, "lfm-audio": True, "step-audio2": True, "qwen3-omni": False, "qwen3-tts": True, "minicpm-omni": True, "vllm": False, "llama-server": True},
         "Qwen3-Omni and vLLM are offered; Step-Audio 2 requires a different checkpoint type"),
        ("lfm-audio", "LFM2.5-Audio-1.5B/LiquidAI/SAFETENSORS",
         {"personaplex": True, "lfm-audio": False, "step-audio2": True, "qwen3-omni": True, "qwen3-tts": True, "minicpm-omni": True, "vllm": False, "llama-server": True},
         "LFM2.5-Audio's folder (its config.json has no model_type: its architecture is the family): its tab and vLLM stay open"),
        ("qwen3-tts", "Qwen3-TTS-12Hz-1.7B-Base/Qwen/BF16",
         {"personaplex": True, "lfm-audio": True, "step-audio2": True, "qwen3-omni": True, "qwen3-tts": False, "minicpm-omni": True, "vllm": False, "llama-server": True},
         "Qwen3-TTS is offered first by architecture; the operator can choose vLLM"),
        ("vllm", "Qwen3-8B/Qwen/BF16",
         {"personaplex": True, "lfm-audio": True, "step-audio2": True, "qwen3-omni": True, "qwen3-tts": True, "minicpm-omni": True, "vllm": False, "llama-server": True},
         "negative: an ordinary Qwen3 folder opens vLLM and no voice engine, llama.cpp-omni included (it reads a GGUF); no claim on qwen3 — "
         "the wildcard stays open (issue #160 did not dim what the registry does not refuse)"),
        ("llama-server", "MiniCPM-o-4_5-gguf/openbmb/Q4_K_M/MiniCPM-o-4_5-Q4_K_M.gguf",
         {"personaplex": True, "lfm-audio": True, "step-audio2": True, "qwen3-omni": True, "qwen3-tts": True, "minicpm-omni": False, "vllm": False, "llama-server": False},
         "MiniCPM-o's GGUF picked: llama.cpp and llama.cpp-omni are both open (its main file is a plain qwen3 GGUF, no file claims it), the checkpoint-folder engines are grey"),
    )
] + [
    ('launcher_why_grey', _REG + ' st.state.artifacts = ' + json.dumps(_VOICE_ROWS) + ';'
     ' const { t: tr } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);'
     ' const unesc = (x) => x.replace(/&quot;/g, \'"\').replace(/&#39;/g, "\'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {},'
     ' querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "personaplex" }, "tr-MODEL_FILE": { value: "personaplex-7b-v1/nvidia/SAFETENSORS" } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} globalThis.__wrap = wrap; globalThis.__tr = tr; globalThis.__unesc = unesc;',
     '(() => { const h = globalThis.__unesc(globalThis.__wrap.innerHTML); const tr = globalThis.__tr;'
     ' const b = (id) => h.match(new RegExp(`<button[^>]*data-runner="${id}"[^>]*>`))[0];'
     ' return [b("step-audio2").includes(tr("runnerNeedsCheckpoint", { engine: tr("runnerStepAudio2"), archs: "step_audio_2" })), b("llama-server").includes(tr("runnerNeedsLlmGguf")),'
     ' b("personaplex").includes(tr("runnerNeedsCheckpoint", { engine: tr("runnerPersonaplex"), archs: "personaplex" })), b("step-audio2").includes(tr("runnerNeedsLlmGguf")),'
     ' !b("vllm").includes(" disabled")]; })()',
     json.dumps([True, True, False, False, True]),
     'a grey tab says WHY in its own words (the registry\'s needsKey, or for a checkpoint engine its name and classes, #363 — no table '
     'in the browser): Step-Audio 2 needs its folder, '
     'llama.cpp a GGUF; negative: the open tab says nothing of the kind, and a grey tab does not say another runner\'s reason; '
     'vLLM remains selectable'),
    ('tip_has_the_registrys_costs', _REG + ' const { t: tr } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);'
     ' const unesc = (x) => x.replace(/&quot;/g, \'"\').replace(/&#39;/g, "\'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");'
     ' const wrap = { innerHTML: "" }; F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {},'
     ' querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] }, "tr-RUNNER": { value: "gr00t" } });'
     ' try { le.renderRunnerTabs("tr-"); } catch (e) {} globalThis.__wrap = wrap; globalThis.__tr = tr; globalThis.__unesc = unesc;',
     '(() => { const h = globalThis.__unesc(globalThis.__wrap.innerHTML); const tr = globalThis.__tr;'
     ' const b = (id) => h.match(new RegExp(`<button[^>]*data-runner="${id}"[^>]*>`))[0];'
     ' return [b("gr00t").includes(tr("runnerGr00tMinus")), b("qwen3-omni").includes(tr("runnerQwen3OmniMinus")),'
     ' b("custom").includes(tr("runnerCustomMinus")), b("gr00t").includes(tr("runnerQwen3OmniMinus"))]; })()',
     json.dumps([True, True, True, False]),
     'every tab carries ITS costs in the tip, from the registry: an older runner (whose table moved out of the browser), a new one and custom; '
     'negative: not another runner\'s'),
]

# #447: what a package says of itself (`words.benefits`, `words.minus`, `words.needs`, #443) is read before the dictionary word its row names,
# and a row that says neither draws nothing: the page makes no text up. Rows are the program's own, changed by the pin that reads them.
_SPOKEN_ROWS = (
    ' const rows = ' + json.dumps(Contract.table("controller")["runners"]) + '; const row = (id) => rows.find((one) => one.id === id);'
    ' row("gr00t").words = { benefits: { en: "Gr00t tells its own benefits", ru: "Gr00t говорит о своих достоинствах" }, minus: { en: "Gr00t tells its own cost" } };'
    ' delete row("whisper").benefitsKey; row("whisper").words = { benefits: { en: "Whisper benefits, package only" } };'
    ' delete row("custom").benefitsKey; delete row("custom").minusKey;'
    ' st.setState({ ...st.state, artifacts: ' + json.dumps(_VOICE_ROWS) + ', runners: rows });'
    ' const { t: tr, setLang } = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);'
    ' const unesc = (x) => x.replace(/&quot;/g, \'"\').replace(/&#39;/g, "\'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");'
    ' const wrap = { innerHTML: "" }; const panel = { innerHTML: "" };'
    ' const form = (runner, model) => F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {},'
    ' querySelector: (q) => (q === ".runner-tabs" ? wrap : null), querySelectorAll: () => [] }, "tr-RUNNER": { value: runner },'
    ' "tr-MODEL_FILE": { value: model || "" }, "tr-runnerBenefits": panel });'
    ' const draw = (runner, model) => { form(runner, model); try { le.renderRunnerTabs("tr-"); } catch (e) { return "threw:" + e.message; } return ""; };'
    ' const tip = (id) => { const tag = unesc(wrap.innerHTML).match(new RegExp(`<button[^>]*data-runner="${id}"[^>]*>`))[0]; return tag.match(/ title="([^"]*)"/)[1]; };')
PINS += [
    ('tip_says_the_package_words_before_the_dictionary', _SPOKEN_ROWS,
     '(() => { const threw = draw("gr00t"); const h = tip("gr00t");'
     ' return [threw, h.includes("Gr00t tells its own benefits"), h.includes("Gr00t tells its own cost"), h.includes(tr("runnerGr00tMinus")), h.includes(tr("runnerGr00tBenefits")),'
     ' tip("qwen3-omni").includes(tr("runnerQwen3OmniMinus")), tip("qwen3-omni").includes(tr("runnerQwen3OmniBenefits")), tip("whisper").includes("Whisper benefits, package only"),'
     ' tip("whisper").includes(tr("runnerWhisperMinus")), tip("custom")]; })()',
     json.dumps(["", True, True, False, False, True, True, True, True, ""]),
     "the tab's (?) says the package's own benefits and costs, in the page's English, before the dictionary words its row names (the row names both here: "
     "the package's win, the dictionary's are not drawn beside them); a row whose package says only its benefits keeps the dictionary cost it names; "
     "negative: a row that names no word and whose package said none (custom here) has no text at all — nothing is made up"),
    ('tip_says_the_package_words_in_the_page_language', _SPOKEN_ROWS,
     'await (async () => { await setLang("ru"); const r = [draw("gr00t"), tip("gr00t").includes("Gr00t говорит о своих достоинствах"), tip("gr00t").includes("Gr00t tells its own cost")];'
     ' await setLang("en"); return r; })()',
     json.dumps(["", True, True]),
     "the package's words are read in the page's language, and a part it said only in English (its cost) is said in English: no word is drawn from the dictionary of another language"),
    ('panel_says_the_package_benefits', _SPOKEN_ROWS,
     '(() => { const out = []; for (const id of ["gr00t", "whisper", "qwen3-omni", "custom"]) { out.push(draw(id) || unesc(panel.innerHTML)); } return out; })()',
     json.dumps(["Gr00t tells its own benefits", "Whisper benefits, package only", _said("runnerQwen3OmniBenefits"), ""], ensure_ascii=False),
     "the panel under the tabs says the chosen runner's benefits: the package's words, else the dictionary's that its row names; negative: custom here says none, "
     "and the panel is empty rather than another runner's text"),
    ('runner_needs_refused_words_first',
     '', '(() => { const refused = (row, fallback) => le.RunnerNeeds.refused(row, fallback);'
     ' return [refused({ id: "x", words: { needs: { en: "needs a thing" } }, needsKey: "runnerNeedsLlmGguf" }, "fb"), refused({ id: "x", needsKey: "runnerNeedsLlmGguf" }, "fb"),'
     ' refused({ id: "x", stArchs: ["a_b"], words: { name: { en: "Xeno" } } }, "fb"), refused({ id: "x" }, "fb"), refused({ id: "x", words: { needs: { en: "" } } }, "fb")]; })()',
     json.dumps([{"ok": False, "reason": "needs a thing"}, {"ok": False, "reasonKey": "runnerNeedsLlmGguf"},
                 {"ok": False, "reason": _said("runnerNeedsCheckpoint", engine="Xeno", archs="a_b")}, {"ok": False, "reasonKey": "fb"}, {"ok": False, "reasonKey": "fb"}]),
     "a grey tab's reason: the package's words first, then the dictionary key its row names, then the sentence of its checkpoint classes, then the caller's general word; "
     "negative: words that say nothing (empty) are no words, so the next of the four answers"),
    ('grey_tab_says_the_package_needs', _SPOKEN_ROWS +
     ' row("llama-server").words = { needs: { en: "llama.cpp needs a GGUF, says the package" } }; row("step-audio2").words = { needs: { en: "Step-Audio 2 needs its folder, says the package" } };'
     ' st.setState({ ...st.state, runners: rows });',
     '(() => { const threw = draw("personaplex", "personaplex-7b-v1/nvidia/SAFETENSORS");'
     ' return [threw, tip("llama-server").includes("llama.cpp needs a GGUF, says the package"), tip("llama-server").includes(tr("runnerNeedsLlmGguf")),'
     ' tip("step-audio2").includes("Step-Audio 2 needs its folder, says the package"), tip("step-audio2").includes(tr("runnerNeedsCheckpoint", { engine: tr("runnerStepAudio2"), archs: "step_audio_2" })),'
     ' tip("step-audio2").includes("llama.cpp needs a GGUF")]; })()',
     json.dumps(["", True, False, True, False, False]),
     "a grey tab says WHY in the package's own words when it said them — the words win over the dictionary key (llama.cpp) and over the sentence made of its checkpoint classes "
     "(Step-Audio 2); negative: a tab never says another runner's reason"),
]

# The voice-clone runner opens its own engine and shows its own panel.


PINS.append(('voice_clone_engine_loads', '',
             '(() => { const load = (config) => { F({ "tr-TTS_ENGINE": { value: "cosyvoice" } }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {}'
             ' return globalThis.__fields["tr-TTS_ENGINE"].value; };'
             ' return [load({ RUNNER: "voice-clone", TTS_ENGINE: "F5" }), load({ RUNNER: "voice-clone", TTS_ENGINE: "" }), load({ RUNNER: "voice-clone" })]; })()',
             '["f5","xtts","xtts"]',
             "the engine opens as saved, in the select's own case; negative: a config that names none opens on the launcher's "
             "default, not blank and not the engine of the cell opened before"))
_VC_PANELS = ' "tr-CELL_KIND": { value: "" }, "tr-llamaFields": { style: {} }, "tr-voiceCloneFields": { style: {} }, "tr-seamlessFields": { style: {} } });'
PINS += [
    ('voice_clone_panel', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "voice-clone" },' + _VC_PANELS + ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-voiceCloneFields"].style.display, f["tr-seamlessFields"].style.display,'
     ' f["tr-llamaFields"].style.display]; })()',
     json.dumps(["", "none", "none"]),
     'the voice-clone tab shows its engine and no other runner\'s panel, and no llama.cpp flags'),
    ('voice_clone_panel_not_for_others', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "seamless" },' + _VC_PANELS + ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-voiceCloneFields"].style.display, f["tr-seamlessFields"].style.display]; })()',
     json.dumps(["none", ""]),
     'negative: another runner\'s tab keeps the engine shut'),
]

# The page a cell serves itself (1.3.613): its address is shown for a runner whose registry row says it serves one, and
# opens as the cell saved it — or empty, never as the cell opened before.
PINS.append(('page_url_loads', '',
             '(() => { const load = (config) => { F({ "tr-PAGE_URL": { value: "https://other.example.org" } }); try { le.applyConfigToForm(config, "tr-"); } catch (e) {}'
             ' return globalThis.__fields["tr-PAGE_URL"].value; };'
             ' return [load({ RUNNER: "personaplex", PAGE_URL: " https://personaplex.example.org " }), load({ RUNNER: "personaplex", PAGE_URL: "" }),'
             ' load({ RUNNER: "personaplex" })]; })()',
             '["https://personaplex.example.org","",""]',
             "the page's address opens as the cell saved it, trimmed; negative: a config that names none opens empty — not "
             "the address of the cell opened before, which the next Apply would have kept"))
_PAGE_PANELS = ' "tr-CELL_KIND": { value: "" }, "tr-llamaFields": { style: {} }, "tr-pageFields": { style: {} }, "tr-voiceCloneFields": { style: {} } });'
PINS += [
    ('page_panel', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "personaplex" },' + _PAGE_PANELS + ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-pageFields"].style.display, f["tr-voiceCloneFields"].style.display,'
     ' f["tr-llamaFields"].style.display]; })()',
     json.dumps(["", "none", "none"]),
     "PersonaPlex's tab shows where its page is reached — its registry row says it serves one — and no llama.cpp flags"),
    ('page_panel_not_for_others', _REG + ' F({ cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: () => null, querySelectorAll: () => [] },'
     ' "tr-RUNNER": { value: "minicpm-omni" },' + _PAGE_PANELS + ' try { le.applyCellKindUI("tr-"); } catch (e) {}',
     '(() => { const f = globalThis.__fields; return [f["tr-pageFields"].style.display, f["tr-voiceCloneFields"].style.display]; })()',
     json.dumps(["none", "none"]),
     "negative: a runner that serves no page keeps the address shut (MiniCPM-o is talked to in the board's own window)"),
]

# A second package's safetensors declaration keeps the same generic candidate and changes only preference.
PINS.append(('new_architecture_claim_keeps_existing_engine',
    _REG + ' st.state.artifacts = [{ path: "test/q/BF16", arch: "new_type" }];'
    ' const model = "test/q/BF16"; const vllm = st.state.runners.find(r => r.id === "vllm");'
    ' const before = le.runnerAvailability(vllm, "", model);'
    ' const specialist = { id: "new-specialist", artifacts: ["specialist-st"], stArchs: ["new_type"] };'
    ' st.state.runners = [specialist, ...st.state.runners];',
    '[before.ok, le.runnerAvailability(vllm, "", model).ok, le.runnerNaming(model)?.id]',
    '[true,true,"new-specialist"]',
    '#484: новая заявка safetensors продвигает заявителя и сохраняет доступность vLLM'))

# The runner panels as the page has them: each field inside its panel, as index.html draws it — an input with no value
# of its own (its placeholder shows the launcher's default), a list with one option marked selected, a box unticked. The
# fields are made once and live across opens, as the page's own do: a form opened on one cell and then on another.
_PANEL_DOM = (
    'const input = (id) => ({ id, tagName: "INPUT", type: "text", value: "", defaultValue: "" });'
    ' const box = (id) => ({ id, tagName: "INPUT", type: "checkbox", checked: false, defaultChecked: false });'
    ' const select = (id, values, d) => { const el = { id, tagName: "SELECT", type: "select-one",'
    ' options: values.map((v) => ({ value: v, defaultSelected: v === d })), _v: d };'
    ' Object.defineProperty(el, "value", { get() { return this._v; }, set(v) { this._v = this.options.some((o) => o.value === String(v)) ? String(v) : ""; } });'
    ' return el; };'
    ' const panel = (...els) => ({ style: {}, querySelectorAll: () => els });'
    ' const G = { backbone: input("tr-GR00T_BACKBONE"), steps: input("tr-GR00T_DENOISING_STEPS"),'
    ' kv: select("tr-STRATA_KV", ["int8", "q4_0", "k8v4"], "int8"), lang: select("tr-SEAMLESS_TGT_LANG", ["rus", "eng", "deu"], "rus"),'
    ' trust: box("tr-TRUST_REMOTE_CODE") };'
    ' F({ "tr-gr00tFields": panel(G.backbone, G.steps), "tr-strataFields": panel(G.kv), "tr-seamlessFields": panel(G.lang),'
    ' "tr-vllmFields": panel(G.trust), "tr-GR00T_BACKBONE": G.backbone, "tr-GR00T_DENOISING_STEPS": G.steps, "tr-STRATA_KV": G.kv,'
    ' "tr-SEAMLESS_TGT_LANG": G.lang, "tr-TRUST_REMOTE_CODE": G.trust });'
    ' const open = (config) => { try { le.applyConfigToForm(config, "tr-"); } catch (e) {}'
    ' return [G.backbone.value, G.steps.value, G.kv.value, G.lang.value, G.trust.checked]; };'
)
_SAVED = '{ RUNNER: "gr00t", GR00T_BACKBONE: "Cosmos-Reason2-2B/nvidia/BF16", GR00T_DENOISING_STEPS: "8", STRATA_KV: "q4_0", SEAMLESS_TGT_LANG: "eng", TRUST_REMOTE_CODE: "1" }'
PINS += [
    ('panel_fields_open_as_saved', _PANEL_DOM,
     'open(' + _SAVED + ')',
     json.dumps(["Cosmos-Reason2-2B/nvidia/BF16", "8", "q4_0", "eng", True]),
     'positive: a cell opens on its own panel fields, as saved — text, number, a list, a box'),
    ('panel_fields_not_left_from_the_cell_before', _PANEL_DOM,
     '[open(' + _SAVED + '), open({ RUNNER: "gr00t" }), open({ RUNNER: "strata", STRATA_KV: "k8v4" })]',
     json.dumps([["Cosmos-Reason2-2B/nvidia/BF16", "8", "q4_0", "eng", True], ["", "", "int8", "rus", False], ["", "", "k8v4", "rus", False]]),
     "negative: a cell whose config does not name a panel field opens on the field's own default — an input empty (its "
     "placeholder shows the launcher's), a list on its option marked selected, a box unticked — not on what the cell "
     "opened before left in it, which the next Apply saved as its own (a new cell names none of them)"),
    ('panel_box_reads_words', _PANEL_DOM,
     '["1", "true", " Yes ", "ON", "0", "", "no", "false"].map((v) => open({ RUNNER: "vllm", TRUST_REMOTE_CODE: v })[4])',
     json.dumps([True, True, True, True, False, False, False, False]),
     'a box reads "1", "true", "yes", "on" (any case, any spaces) as ticked; negative: "0", "", "no", "false" are not — '
     'a box saved as "0" opened ticked, and the next Apply ran the model\'s own code unasked'),
    ('panel_field_restores_the_markup', '',
     '(() => { const sel = (opts) => { const el = { tagName: "SELECT", type: "select-one", options: opts, _v: "zz" };'
     ' Object.defineProperty(el, "value", { get() { return this._v; }, set(v) { this._v = String(v); } }); return el; };'
     ' const a = sel([{ value: "x", defaultSelected: false }, { value: "y", defaultSelected: true }]);'
     ' const b = sel([{ value: "x", defaultSelected: false }, { value: "y", defaultSelected: false }]);'
     ' const c = sel([]);'
     ' const t = { tagName: "INPUT", type: "text", value: "left", defaultValue: "drawn" };'
     ' const u = { tagName: "TEXTAREA", type: "textarea", value: "left", defaultValue: "" };'
     ' const k = { tagName: "INPUT", type: "checkbox", checked: false, defaultChecked: true };'
     ' for (const el of [a, b, c, t, u, k]) new le.PanelField(el).restore();'
     ' return [a.value, b.value, c.value, t.value, u.value, k.checked]; })()',
     json.dumps(["y", "x", "", "drawn", "", True]),
     "the markup's own default: the option marked selected, else the first, none for a list with none; an input's value "
     "attribute, a textarea's text; a box as drawn"),
]

# What the model a vLLM assembly names says of its own Python code (issue #167): the cell's form asks the board's rule (`ModelCode.ofConfig`)
# and says the Settings step's words above the box of the trust. `_CODE_DOM` is the form's own parts: the runner, the model field it writes,
# the box, and the note.
_VLLM_RUNNERS = [{"id": "vllm", "labelKey": "runnerVllm", "sharedPicker": "aim", "modelField": "VLLM_MODEL",
                  "paramCarriers": {"trust-model-code": {"fields": ["TRUST_REMOTE_CODE"]}},
                  "roleFields": {"trust-model-code": ["TRUST_REMOTE_CODE"]}},
                 {"id": "llama-server", "labelKey": "runnerLlama", "sharedPicker": "source", "modelField": "MODEL_FILE"}]
_CODE_ROWS = [{"path": "M/o/AWQ", "customCode": True}, {"path": "M/o/BF16", "customCode": False}, {"path": "M/o/PLAIN"}]
_CODE_DOM = (
    ' st.setState({ runners: ' + json.dumps(_VLLM_RUNNERS) + ', artifacts: ' + json.dumps(_CODE_ROWS) + ','
    ' models: [], paths: {} });'
    ' const note = { textContent: "clean" };'
    ' const F2 = (over = {}) => F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "M/o/AWQ", style: {} },'
    ' "tr-MODEL_FILE": { value: "" }, "tr-TRUST_REMOTE_CODE": { checked: false }, "tr-ownCodeNote": note, ...over });'
    ' const said = (over = {}) => { F2(over); le.renderOwnCodeNote("tr-"); return note.innerHTML; };'
)
_CODE_NEEDS = "⟦warn⟧ " + _said("launchCodeNeeds", engine=_said("runnerVllm")).replace("'","&#39;")
PINS += [
    ('own_code_note_says_the_model_needs_the_trust', _CODE_DOM,
     'said()',
     json.dumps(_CODE_NEEDS, ensure_ascii=False),
     'issue #167: сборка vLLM, чья модель грузится своим кодом на Python (`auto_map` в config.json), и доверие не включено — форма говорит это '
     'до пуска, словами шага «Настройки» (`launchCodeNeeds`), а не молча сохраняет сборку, которой контроллер откажет'),
    ('own_code_note_is_said_once_the_box_is_ticked_or_the_model_names_none', _CODE_DOM,
     '[said({ "tr-TRUST_REMOTE_CODE": { checked: true } }), said({ "tr-VLLM_MODEL": { value: "M/o/BF16" } }),'
     ' said({ "tr-VLLM_MODEL": { value: "M/o/AWQ/" } }), said({ "tr-VLLM_MODEL": { value: "  M/o/AWQ  " } })]',
     json.dumps(["", "", _CODE_NEEDS, _CODE_NEEDS], ensure_ascii=False),
     'positive again: the box ticked says nothing, and a model that names no code of its own says nothing; the field is read trimmed and with '
     'its trailing slash left off, as the start reads it'),
    ('own_code_note_says_nothing_it_does_not_know', _CODE_DOM,
     '[said({ "tr-VLLM_MODEL": { value: "nvidia/Qwen3.6-27B-NVFP4" } }), said({ "tr-VLLM_MODEL": { value: "" } }),'
     ' said({ "tr-VLLM_MODEL": { value: "M/o/PLAIN" } }), said({ "tr-VLLM_MODEL": { value: "M/o/NOPE" } })]',
     '["","","",""]',
     "negative: HF repo id (не файл библиотеки — config.json не читан, и ничего не запрещено, ровно как у контроллера), модель не выбрана, "
     "строка без `customCode` (неизвестно — не «не нужен»), и папка, которой в библиотеке нет: форма молчит, а не выдумывает догадку"),
    ('own_code_note_only_for_a_runner_that_carries_the_trust', _CODE_DOM,
     '(() => { F2({ "tr-RUNNER": { value: "llama-server" }, "tr-MODEL_FILE": { value: "M/o/AWQ" } });'
     ' le.renderOwnCodeNote("tr-"); return note.innerHTML; })()',
     '""',
     "negative: llama.cpp не носит значения `trust-model-code` и чужой Python не запускает — раннер без доверия ничего не спрашивает "
     "у библиотеки"),
    ('own_code_note_survives_a_panel_without_the_note', _CODE_DOM,
     '(() => { F2({ "tr-ownCodeNote": undefined }); le.renderOwnCodeNote("tr-"); return "no throw"; })()',
     '"no throw"',
     "negative: панель без узла заметки (другая форма, другой префикс) — функция ничего не пишет и не бросает"),
    ('own_code_note_is_drawn_by_the_panel_redraws', _CODE_DOM +
     ' const wrap = { innerHTML: "" };'
     ' F({ "tr-RUNNER": { value: "vllm" }, "tr-VLLM_MODEL": { value: "M/o/AWQ", style: {} }, "tr-CELL_KIND": { value: "" },'
     ' "tr-TRUST_REMOTE_CODE": { checked: false }, "tr-ownCodeNote": note,'
     ' cellEditor: { dataset: {}, style: { removeProperty() {}, setProperty() {} }, prepend() {}, querySelector: (q) => (q === ".runner-tabs" ? wrap : null),'
     ' querySelectorAll: () => [] }, "tr-runnerBenefits": { innerHTML: "" },'
     ' "tr-llamaFields": { style: {} }, "tr-llamaAside": { style: {} }, "tr-commandAside": { style: {} },'
     ' "tr-commandFields": { style: {} }, "tr-vllmFields": { style: {} } });',
     '(() => { const out = []; try { le.renderRunnerTabs("tr-"); } catch (e) { out.push("tabs:" + e.message); }'
     ' out.push(note.innerHTML); note.innerHTML = "";'
     ' try { le.renderCellPreviews("tr-"); } catch (e) { out.push("previews:" + e.message); }'
     ' out.push(note.innerHTML); return out; })()',
     json.dumps([_CODE_NEEDS, _CODE_NEEDS], ensure_ascii=False),
     "то же сказанное обоими путами, которыми форма перечитывается: сменой модели, языка и раннера (`renderRunnerTabs`, который панель "
     "рисует на открытии) и любой правкой поля, в том числе отметкой доверия (`renderCellPreviews`, который слушает весь форме);"
     " ни один из двух путей не бросает"),
]

# The command aside's panels that say what the cell has SAVED — «Current command» and the history of its commands (issue #377): the form's own preview
# draws them, and so does every reading of the board (CellForm.followBoard, scripts/test_js_remote_cells.py), from the one reader — what the
# controller says of the cell's row. The form holds the cell by its id, as fill() leaves it, and lets it go at the end of each pin.
_SAVED_PAGE = (
    'const line = { textContent: "—", dataset: {} }, hist = { innerHTML: "", dataset: {}, querySelectorAll: () => [] };'
    ' F({ "tr-RUNNER": { value: "custom" }, "tr-CELL_KIND": { value: "command" }, "tr-COMMAND": { value: "bash typed.sh" },'
    ' "tr-cmdCurrent": line, "tr-cmdHistory": hist });'
    ' const holds = (row) => { st.setTopology({ ...st.topology, nodes: [{ id: "h1", role: "host", servers: row'
    ' ? [{ isSlot: true, clientId: "h1", cellId: "c22013", port: null, phase: "stopped", ...row }] : [] }] });'
    ' rc.CELL_FORM.held.cellId = "c22013"; };'
    ' const letGo = () => { rc.CELL_FORM.held.cellId = ""; };')
PINS += [
    ('saved_command_is_the_controllers_line_trimmed',
     _SAVED_PAGE + ' holds({ savedCommand: "  bash run.sh --flag 1\\n", slotConfig: { COMMAND: "bash other.sh" } });',
     '(() => { try { le.renderCommandCellPreview("tr-"); return line.textContent; } finally { letGo(); } })()',
     '"bash run.sh --flag 1"',
     "positive: «Current command» is the line the controller renders from the saved config, trimmed — over the custom cell's own copy of the "
     "command, which only stands in for a payload that has no such line"),
    ('saved_command_falls_back_to_the_custom_cells_copy',
     _SAVED_PAGE + ' holds({ savedCommand: "", slotConfig: { COMMAND: " bash other.sh " } });',
     '(() => { try { le.renderCommandCellPreview("tr-"); return line.textContent; } finally { letGo(); } })()',
     '"bash other.sh"',
     "positive: an older payload names no saved line, and the custom cell's COMMAND is what «Current command» says"),
    ('saved_command_says_not_saved_yet_where_the_board_names_none',
     _SAVED_PAGE + ' holds({ savedCommand: "", slotConfig: {} });',
     '(() => { try { le.renderCommandCellPreview("tr-"); const none = line.textContent; holds(null); line.textContent = "—"; le.renderCommandCellPreview("tr-");'
     ' return [none, line.textContent]; } finally { letGo(); } })()',
     json.dumps([_said("cmdNotSavedYet"), _said("cmdNotSavedYet")], ensure_ascii=False),
     "negative: a cell saved with no command, and a form of a cell the board shows no row of, say «not saved yet» — never a blank box"),
    ('saved_history_rows_with_their_revert_buttons_escaped',
     _SAVED_PAGE + ' holds({ savedCommand: "x", commandHistory: [{ command: "bash a.sh && echo <b>", shown: "bash a.sh && echo <b>", ts: 1700000000 },'
     ' { command: "bash b.sh", shown: "bash b.sh" }] });',
     '(() => { try { le.renderCommandCellPreview("tr-"); return [hist.innerHTML.includes("bash a.sh &amp;&amp; echo &lt;b&gt;"),'
     ' hist.innerHTML.includes("<b>"), (hist.innerHTML.match(/data-cmd-revert=/g) || []).length]; } finally { letGo(); } })()',
     json.dumps([True, False, 2]),
     "positive: every command of the history is a row with its own ⟦undo⟧ button (no date for a record that has none); negative: a command is "
     "escaped — its markup is text, not the page's"),
    # Issue #772: a command of the history may hold a key. The row shows the line as the controller shows it, and ↺ puts the whole command back.
    ('saved_history_shows_a_line_without_its_key_and_gives_the_command_back_whole',
     _SAVED_PAGE + ' const press = []; hist.querySelectorAll = () => [{ dataset: { cmdRevert: "0" }, addEventListener: (_, go) => press.push(go) }];'
     ' holds({ savedCommand: "x", commandHistory: [{ command: "run --api-key made-up", shown: "run --api-key ••••", env: "A=1", ts: 1700000000 }] });'
     ' const typed = document.getElementById("tr-COMMAND");',
     '(() => { try { le.renderCommandCellPreview("tr-"); const html = hist.innerHTML; press[0]();'
     ' return [html.includes("run --api-key ••••"), html.includes("made-up"), typed.value]; } finally { letGo(); } })()',
     json.dumps([True, False, "run --api-key made-up"], ensure_ascii=False),
     "positive: the row shows the line with the dots in the key's place; negative: the key is not on the page; ↺ gives the form the command it was"),
    ('saved_command_of_a_viewer_says_hidden_in_the_reader_s_language',
     _SAVED_PAGE + ' holds({ savedCommand: "bash ‹hidden›", commandHistory: [{ command: "‹hidden›", shown: "‹hidden›", ts: 1700000000 }] });'
     ' const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);',
     'await (async () => { try { await I.setLang("ru"); le.renderCommandCellPreview("tr-"); return [line.textContent, hist.innerHTML.includes(">скрыто\\u2063<"),'
     ' hist.innerHTML.includes("hidden")]; } finally { await I.setLang("en"); letGo(); } })()',
     json.dumps(["bash скрыто\u2063", True, False], ensure_ascii=False),
     "a viewer's page says the hidden part of the saved command, and a row of the history, by a word of its language; negative: the mark itself is on "
     "neither"),
    # A panel that is drawn only when what it says has changed must count the words among what it says: a history whose draw is known by its records alone would
    # keep «revert» in English on a page that went to Russian (the page redraws the aside on a language change).
    ('saved_history_is_drawn_again_in_the_language_the_page_changes_to',
     _SAVED_PAGE + ' holds({ savedCommand: "x", commandHistory: [{ command: "bash a.sh", shown: "bash a.sh", ts: 1700000000 }] });'
     ' const I = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);',
     'await (async () => { try { le.renderCommandCellPreview("tr-"); const en = hist.innerHTML; await I.setLang("ru"); le.renderCommandCellPreview("tr-");'
     ' const ru = hist.innerHTML; return [en.includes("⟦undo⟧ " + ' + json.dumps(_said("cmdHistoryRevert")) + '), ru.includes("⟦undo⟧ " + I.t("cmdHistoryRevert")),'
     ' ru.includes("⟦undo⟧ " + ' + json.dumps(_said("cmdHistoryRevert")) + ')]; } finally { await I.setLang("en"); letGo(); } })()',
     json.dumps([True, True, False]),
     "positive: «revert» is drawn in the language the page changed to; negative: the English word does not stay on the button — the draw is known by its "
     "words as well as by its records"),
    ('saved_history_says_it_is_empty',
     _SAVED_PAGE + ' holds({ savedCommand: "x", commandHistory: [] });',
     '(() => { try { le.renderCommandCellPreview("tr-"); return [hist.innerHTML.includes("cmd-history-empty"), hist.innerHTML.includes(' + json.dumps(_said("cmdHistoryEmpty"), ensure_ascii=False) + ')]; } finally { letGo(); } })()',
     json.dumps([True, True]),
     "positive: a history with no record says so in words, not with an empty box"),
]

# Which fields the form shows (FormFields, form-fields.js, #760): the window of /engines tells a person that a field is not in the form, so the class must
# answer what the form does. Asked of every engine of the catalog: the form puts its panels away by the program's own code, and a field stands there while
# nothing around it in the markup of static/index.html is put away. Only the fields a path can be typed in: the window names no other.
_HIDDEN = set(re.findall(r'<input\b(?=[^>]*type="hidden")[^>]*\bid="tr-([A-Z_]+)"', (ROOT / "static/index.html").read_text(encoding="utf-8")))
_TYPED = ["COMMAND", "WORKDIR", "HEALTH_PATH", "ENV", "EXTRA_ARGS", "SSL_KEY_FILE", "MODEL_NAME", "MODEL_FILE", "MMPROJ_FILE", "CHAT_TEMPLATE_FILE",
          "SPEC_DRAFT_MODEL_FILE", "VLLM_MODEL", "STRATA_ENGRAM_FILE", "STRATA_META_FILE", "GR00T_BACKBONE", "LLAMA_MODELS_DIR"]
#: The tabs of llama.cpp are drawn by the page: their fields stand in one box of the markup.
_AROUND_TYPED = {field: _AROUND.get("tr-" + field) or _AROUND["tr-dynamicFields"] + ["tr-dynamicFields"] for field in _TYPED if field not in _HIDDEN}
_SHOWN_PAGE = (
    _RUNNERS + ' const { FormFields } = await import(pathToFileURL(process.env.JS_ROOT + "/form-fields.js").href);'
    f' const around = {json.dumps(_AROUND_TYPED)}, drafts = {json.dumps({box: _AROUND[box] + [box] for box in ("tr-strataDraftPicker", "tr-draftPicker")})}, typed = {json.dumps(_TYPED)};'
    ' globalThis.__shown = (runner) => { const box = () => ({ value: "", dataset: {}, style: { display: "", removeProperty() {}, setProperty() {} }, prepend() {}, append() {}, after() {}, before() {},'
    ' querySelector: () => null, querySelectorAll: () => [], closest: () => null });'
    ' const boxes = Object.fromEntries([...new Set(Object.values(around).concat(Object.values(drafts)).flat())].map((id) => [id, box()])), picker = box(), draft = box();'
    ' boxes["tr-strataDraftPicker"].append = (node) => { node.parentElement = boxes["tr-strataDraftPicker"]; }; boxes["tr-chatTemplatePanel"].before = (node) => { node.parentElement = null; };'
    ' F({ ...boxes, cellEditor: box(), "tr-CELL_KIND": box(), "tr-RUNNER": { ...box(), value: runner }, "tr-draftPicker": draft, "tr-MODEL_FILE": { ...box(), closest: () => ({ ...picker, classList: { remove() {} } }) } });'
    ' try { le.applyCellKindUI("tr-"); } catch (e) {}'
    ' const stands = (ids) => ids.every((id) => boxes[id].style.display !== "none"), row = st.state.runners.find((one) => one.id === runner);'
    ' const inForm = (field) => field === "MODEL_FILE" ? picker.style.display !== "none" && !["aim", "carrier"].includes(row?.sharedPicker)'
    ' : field === "SPEC_DRAFT_MODEL_FILE" ? stands(drafts[draft.parentElement ? "tr-strataDraftPicker" : "tr-draftPicker"].filter((id) => id !== "tr-draftPicker")) : !!around[field] && stands(around[field]);'
    ' const form = FormFields.of(runner); return typed.map((field) => [field, inForm(field), form.shows(field)]); };'
    ' const all = Object.fromEntries([...st.state.runners.map((row) => row.id), "nobody-knows"].map((id) => [id, __shown(id)]));')
_LLAMA_SHOWN = ["EXTRA_ARGS", "SSL_KEY_FILE", "MODEL_NAME", "MODEL_FILE", "MMPROJ_FILE", "CHAT_TEMPLATE_FILE", "SPEC_DRAFT_MODEL_FILE"]
PINS += [
    ('fields_the_form_shows_by_its_markup', _SHOWN_PAGE,
     '[Object.entries(all).flatMap(([id, fields]) => fields.filter(([, there, said]) => there !== said).map(([field, there]) => [id, field, there])), Object.keys(all).length,'
     ' Object.fromEntries(["llama-server", "custom", "vllm", "strata", "strata-ds", "basalt", "gr00t", "whisper", "nobody-knows"].map((id) => [id, all[id].filter(([, there]) => there).map(([field]) => field)]))]',
     json.dumps([[], len(Contract.table("controller")["runners"]) + 1,
                 {"llama-server": _LLAMA_SHOWN, "custom": ["COMMAND", "WORKDIR", "HEALTH_PATH", "ENV", "MODEL_NAME"], "vllm": ["ENV", "MODEL_NAME", "VLLM_MODEL"],
                  "strata": ["MODEL_NAME", "MODEL_FILE", "SPEC_DRAFT_MODEL_FILE"], "strata-ds": ["MODEL_NAME", "MODEL_FILE", "STRATA_ENGRAM_FILE", "STRATA_META_FILE"],
                  "basalt": ["MODEL_NAME", "MODEL_FILE"], "gr00t": ["MODEL_NAME", "MODEL_FILE", "GR00T_BACKBONE"], "whisper": ["MODEL_NAME"], "nobody-knows": ["MODEL_NAME", "MODEL_FILE"]}]),
     '#760: у каждого движка каталога и у движка вне реестра FormFields говорит о поле то же, что форма: поле стоит, пока ничто вокруг него в разметке не спрятано. '
     'negative: папка моделей, спрятанная от человека, не поле формы; у DeepSeek в Strata нет выбора черновика, у llama.cpp нет переменных'),
]


def main():
    if len(PINS) < 40:
        print(f"js llama-edit FAILED: всего {len(PINS)} пинов — снимок пуст или урезан")
        return 1
    node = find_node()
    if node is None:
        print("js llama-edit: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    ids = [p[0] for p in PINS]
    dup = {i for i in ids if ids.count(i) > 1}
    if dup:
        print(f"js llama-edit FAILED: повторяющиеся id пинов: {sorted(dup)}")
        return 1
    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]
    # Every pin must be independent of its neighbors: that's exactly why
    # reset() sits in front of it. This is proven right here — the whole set
    # is run a SECOND time in reverse order, and the values must match.
    # Without this check a pin can pass because of state left behind by the
    # previous one (this actually happened: two "port not set" pins stayed
    # green only because they ran before the cell was opened).
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev")).replace("out[", "rev[")
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    probe_path = ROOT / "scripts" / ".probe_js_llama_edit.tmp.mjs"
    probe_path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, probe_path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        probe_path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print("js llama-edit FAILED: node вышел с кодом %d" % run.returncode)
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    for pid, _s, _e, _x, _m in PINS:
        if got.get(pid, "\0missing") != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка: прямой прогон {json.dumps(got.get(pid), ensure_ascii=False)[:120]}, "
                         f"обратный {json.dumps(rev.get(pid), ensure_ascii=False)[:120]}")
    section = ""
    for pid, _setup, _expr, expected, msg in PINS:
        head = pid.split("_", 1)[0]
        if head != section:
            section = head
            print(f"{section}:")
        want = json.loads(expected)
        have = got.get(pid, {"__missing": True})
        ok = have == want
        check(ok, msg if ok else f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:300]}\n        получено  {json.dumps(have, ensure_ascii=False)[:300]}")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for f in _fail:
            print("  - " + f.splitlines()[0])
        return 1
    print(f"js llama-edit OK: настоящий модуль в node, {len(PINS)} пинов редактора ячейки значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
