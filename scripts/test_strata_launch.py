#!/usr/bin/env python3
"""Value snapshot: engines/strata/strata_launch.py — what a Strata cell makes and runs at its start.

The launcher reads Strata's own setup.py and runs Strata's own tools, so here it meets a
stand-in Strata: a setup.py with the tables and rules the launcher reads (the real ones of the
version StrataLaunch.KNOWS names, v0.2.19, the same as v0.2.18's — its RAM budget leaves 17 GiB, its Unsloth settings
turn the route tail skip off, its engine's libraries come by its own rule — and DeepSeek's of
v0.2.13.1, the same as v0.2.11's; trimmed to the rows these pins use), tools that write what the
real ones write, and an engine that is a file. A second stand-in has only v0.1.42's rules: a
Strata put back has to keep starting. The engine arguments are pinned against the config Strata's
own setup wrote on the GPU machine for IQ2_XS at 131072 tokens (2026-10-13): the launcher
reproduced them there byte for byte, and these pins hold that shape. The machine's RAM is the
stand-in's ram_gb where no MemTotal is given (the launcher reads /proc/meminfo first): a test
never reads the memory of the machine it runs on.

Qwen4-35B-A3B meets a Strata of v0.2.28's layout: its Terminal in terminal/ with Strata's Qwen4
family, fit rule and tokenizer step (qwen4_family, qwen4_fit, setup's qwen4_tokenizer_dir, trimmed
to what a start reads, the files' pins made the stand-in's), and the package of strata-q4-lite in
the version's components/, where the package strata's last step installs it (#544). Its config is
pinned against what Strata's setup.py writes for a .strata build (install_qwen4, step 7).

Each refusal is a negative pin: a start that cannot work says why in one line of the cell's
log, before the engine is asked.

Run: python3 scripts/test_strata_launch.py
"""
import argparse
import contextlib
import hashlib
import io
import json
import os
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# The wrapper lives in its package's folder (engines/strata, [assets]), which holds no Python cache of a test's.
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "engines" / "strata"))

import strata_launch  # noqa: E402
from strata_launch import StrataLaunch  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


TMP = Path(tempfile.mkdtemp(prefix="caravan-strata-launch-"))
FIRST = "Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf"
SECOND = "Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00002-of-00002.gguf"

SETUP = '''
import os
from strata_control import acquisition
EXE = "strata"
import math
MODELS = {"IQ2_XS": {"ram_gb": 48, "arena_gb": 35.5},
          "UD-Q4_K_XL": {"ram_gb": 48, "arena_gb": 77.0, "budget": True},
          "UD-IQ4_XS": {"ram_gb": 48, "arena_gb": 59.5, "budget": True}}
KV_CELL_BYTES = {"q4_0": 576, "k8v4": 816}
UNSLOTH_RAM_LEFT_GB = 24
FAMILIES = {"qwen": {"name": "qwen3.8-flash-next"},
            "coder": {"name": "qwen3.8-flash-next-coder", "profile": "expert-profile-coder.bin"},
            "unsloth": {"name": "qwen3.8-flash-next-unsloth", "pack_args": ["--compat-bf16"]}}
DRAFT_VOCABS = {"cjk": "draft_vocab.bin", "en": "draft_vocab_en.bin",
                "cyrillic": "draft_vocab_cyrillic.bin", "fr": "draft_vocab_fr.bin", "latin": "draft_vocab_latin.bin"}
NAMES = {"Qwen3.8-Flash-Next-GSQ-RCO-IQ2_XS-00001-of-00002.gguf": ("qwen", "IQ2_XS"),
         "Qwen3.8-Flash-Next-UD-Q4_K_XL-00001-of-00004.gguf": ("unsloth", "UD-Q4_K_XL"),
         "Qwen3.8-Flash-Next-UD-IQ4_XS-00001-of-00003.gguf": ("unsloth", "UD-IQ4_XS")}
def ram_gb():
    return float(os.environ.get("FAKE_RAM_GB", "60"))
def gguf_choice(name):
    return NAMES.get(name)
def low_ram_wanted(model, ram, choice="auto"):
    return not MODELS[model].get("budget") and ram < MODELS[model]["arena_gb"] + 10
def kv_streaming_wanted(model, ctx, kv, ram, choice="auto"):
    return ctx >= 65536 and ram >= MODELS[model]["ram_gb"] + ctx * 13 * 1056 / 1e9 + 1
def kv_streaming_ram_gb(ctx, kv):
    return ctx * (13 * KV_CELL_BYTES.get(kv, 1056)) / 1e9
def resident_budget_gib(model, ram, kv_ram_gb=0.0):
    gib = round(ram) - UNSLOTH_RAM_LEFT_GB - math.ceil(kv_ram_gb)
    return max(8, min(gib, int(MODELS[model]["arena_gb"] / 1.073741824)))
UNSLOTH_RESIDENT_BESIDE_GB = 16
def unsloth_budget(model, ram, gpu=None, asked=None):
    return asked is not None or bool((gpu or {}).get("uma")) or \\
        ram < MODELS[model]["arena_gb"] / 1.073741824 + UNSLOTH_RESIDENT_BESIDE_GB
UNSLOTH_BUDGET_LEFT_GB = 17
NOMINAL_RAM_GB = (16, 24, 32, 48, 64, 96, 128, 192, 256)
def nominal_ram_gb(ram):
    ram = float(ram)
    size = next((s for s in NOMINAL_RAM_GB if ram <= s), None)
    if size is None:
        size = math.ceil(ram / 8) * 8
    return float(size) if size * (1 - 0.03) <= ram <= size else ram
def resident_budget_gib(model, ram, kv_ram_gb=0.0, uma=False, work=False):
    left = UNSLOTH_RAM_LEFT_GB if (uma or work) else UNSLOTH_BUDGET_LEFT_GB
    gib = round(nominal_ram_gb(ram)) - left - math.ceil(kv_ram_gb)
    return max(8, min(gib, int(MODELS[model]["arena_gb"] / 1.073741824)))
def unsloth_default_env(family, model, hip, in_budget, arch=""):
    env = {}
    if family != "unsloth":
        return env
    if model in ("UD-Q5_K_XL", "UD-Q6_K_XL"):
        env["STRATA_MMQ_KQ"] = "1"
    env["STRATA_ROUTE_TAIL_SKIP"] = "0"
    return env
def cuda_lib_dirs(toolkit=13):
    return ["/wheels/nvidia/cu13/lib"]
def engine_lib_dirs(eng, toolkit=13):
    meta = _json.loads((_Path(eng) / "BUILD.json").read_text(encoding="utf-8"))
    return meta.get("lib_dirs") or meta.get("cuda_dirs") or cuda_lib_dirs(toolkit)
def arch_numbers(value):
    if isinstance(value, str):
        return [int(x) for x in value.replace(",", ";").split(";") if x.strip()]
    return [int(x) for x in value or []]
import json as _json
from pathlib import Path as _Path
_ROOT = _Path(__file__).resolve().parent
DSV41_CONTEXT = 8192
DSV41_PROFILES = _ROOT / "data" / "dsv41"
_DS4 = [f"DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-{i:05d}-of-00004.gguf" for i in range(1, 5)]
_DS6 = [f"DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-{i:05d}-of-00006.gguf" for i in range(1, 6)]
MULTI_FILE_FAMILIES = {"deepseek41": {"name": "deepseek-v4.1-flash", "arch": "deepseek41", "models": {
    "IST-DAS-1.75bpw": {"recipe": "ista", "profile": "profile-2.00.bin", "shards": _DS4, "shards6": _DS6},
    "UD-IQ1_M": {"recipe": "udlow", "profile": "profile-2.00.bin", "shards": ["DeepSeek-V4.1-Flash-1017-UD-IQ1_M-00001-of-00005.gguf"]}}}}
def _note(word):
    with open(_ROOT / "runs.txt", "a") as runs:
        runs.write(word + "\\n")
def dsv41_exe(eng):
    exe = _Path(eng).parent / "engine-dsv41" / "bin" / "strata-dsv41"
    return exe if exe.is_file() else None
def get_dsv41_engine(eng, hip, package=None, feed=None, archs=None):
    if os.environ.get("FAKE_NO_FEED"):
        return None
    exe = _Path(eng).parent / "engine-dsv41" / "bin" / "strata-dsv41"
    exe.parent.mkdir(parents=True, exist_ok=True)
    exe.write_text("dsv41")
    _note("engine")
    return exe
def dsv41_layout_of(md, present):
    four = [bool(present(n)) for n in md["shards"]]
    six = [bool(present(n)) for n in md.get("shards6") or []]
    return "six" if six and any(six) and (not any(four) or (all(six) and not all(four))) else "four"
def dsv41_pack_cmd(folder, shards, engram, meta, dspark, pack, mmproj=None):
    import sys as _sys
    return [_sys.executable, str(_ROOT / "tools" / "dsv41" / "pack_gguf.py"), "--model", str(folder), "--shards", *shards,
            "--engram", str(engram), "--engram-meta", str(meta), "--dspark-gguf", str(dspark),
            *(["--mmproj", str(mmproj)] if mmproj else []), "--out", str(pack)]
def dsv41_pack_info(exe, pack, lib_dirs):
    whole = (_Path(pack) / "tensors.txt").is_file()
    return whole, "" if whole else "MISSING tensors.txt"
def dsv41_pack_has_tower(pack):
    return "image_token_id" in (_Path(pack) / "ds4.txt").read_text()
def dsv41_prefill_chunk_args(cards, ram):
    return ["--prefill-chunk", "8192"] if any(c.get("uma") for c in cards) else []
def dsv41_config_env(cards):
    return {"DS4_ASYNC_T": "4"} if any(c.get("uma") for c in cards) else {}
DSV41_VISION_RESERVE_MIB = 900
def dsv41_vision_reserve_args(ds_vision, mac, plan):
    if ds_vision != "on" or mac or plan.get("uma"):
        return []
    return ["--reserve-mib", str(DSV41_VISION_RESERVE_MIB)]
def gpus():
    return _json.loads(os.environ.get("FAKE_GPUS", '[{"index": 0, "name": "RTX 3090", "vram_gb": 24.0, "arch": "86"}, '
                                                    '{"index": 1, "name": "RTX 5090", "vram_gb": 31.8, "arch": "120"}]'))
def gpu_problem(card):
    return card.get("problem")
'''
#: What v0.1.42 had: no package of its own, none of the rules v0.2 added.
SETUP_V0142 = SETUP.replace("from strata_control import acquisition\n", "")
SETUP_V0142 = SETUP_V0142[:SETUP_V0142.index("UNSLOTH_RESIDENT_BESIDE_GB = 16")]
IQ_PACK = '''
import json, os, sys
from pathlib import Path
out = Path(sys.argv[sys.argv.index("--out") + 1])
(out / "tokenizer").mkdir(parents=True, exist_ok=True)
(out / "tokenizer" / "vocab.json").write_text("{}")
(out / "native_experts.txt").write_text("e")
(out / "argv.json").write_text(json.dumps(sys.argv[1:]))
(out / "gguf_py.json").write_text(json.dumps(os.environ.get("STRATA_GGUF_PY")))
with open(Path(__file__).resolve().parent.parent / "runs.txt", "a") as runs:
    runs.write("pack\\n")
'''
#: The tensors Strata's tools/mtp_rt.py reads by name, in its order (v0.2.11 to v0.2.19): the routed experts of Strata's packed layer.
#: Written as Strata names them, not read from the launcher: a wrong name in the launcher turns the draft layer's pins red.
MTP_RT_READS = ("mtp.layers.0.mlp.experts.gate_up_proj", "mtp.layers.0.mlp.experts.down_proj")
#: Strata's own packed draft layer (mtp-q2_0.gguf): those two beside its dense tensors.
STRATA_MTP = ("mtp.fc_embedding.weight", "mtp.layers.0.self_attn.q_proj.weight", *MTP_RT_READS)
#: A llama.cpp MTP file, as the cell of issue #250 named one (Unsloth's mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf, 34 tensors): the same layer
#: under llama.cpp's own names (an MTP block's blk.<n>.nextn.…, its experts as ffn_…_exps), none of them a tensor mtp_rt.py reads.
LLAMA_MTP = ("blk.48.nextn.eh_proj.weight", "blk.48.nextn.enorm.weight", "blk.48.attn_q.weight", "blk.48.ffn_gate_exps.weight",
             "blk.48.ffn_down_exps.weight")
MTP_RT = f'''
import sys
from pathlib import Path
gguf = Path(sys.argv[sys.argv.index("--gguf") + 1])
tensors = dict.fromkeys(gguf.read_text().split()[1:])
for name in {MTP_RT_READS!r}:
    tensors[name]  # what Strata's tool does first: a file without them ends it in a bare KeyError (issue #250)
out = Path(sys.argv[sys.argv.index("--out") + 1])
out.mkdir(parents=True, exist_ok=True)
(out / "experts.bin").write_bytes(b"x")
'''
DS_PACK = '''
import json, os, sys
from pathlib import Path
out = Path(sys.argv[sys.argv.index("--out") + 1])
(out / "tokenizer").mkdir(parents=True, exist_ok=True)
(out / "tokenizer" / "vocab.json").write_text("{}")
if not os.environ.get("FAKE_PACK_BROKEN"):
    (out / "tensors.txt").write_text("file 0 x")
(out / "ds4.txt").write_text("image_token_id 1\\n" if "--mmproj" in sys.argv else "text only\\n")
(out / "argv.json").write_text(json.dumps(sys.argv[1:]))
with open(Path(__file__).resolve().parent.parent.parent / "runs.txt", "a") as runs:
    runs.write("dspack\\n")
'''
DS_FIT = '''
def plan(cards, ram_gb, disk_free_gb=None, context=8192, model=None, named=False):
    keep = [c for c in cards if c["vram_gb"] >= 7.5]
    tp = 2 if len(keep) > 1 else 1
    return {"args": ["--tp", str(tp)] if len(keep) > 1 else [], "tp": tp, "cards": keep,
            "lines": [f"{model}: {', '.join(c['name'] for c in keep)}, {ram_gb:g} GB of RAM"],
            "warnings": [], "verdict": "fits"}
'''
DS_CONTEXT = '''
def read_limit(pack):
    return None
def problem(context, limit=None):
    return "" if 8192 <= context <= (limit or 1048576) else f"context {context} is outside 8K to 1M"
'''
DS_ENGINE = '''
from pathlib import Path
def lib_dirs(exe):
    return [str(Path(exe).parent.parent / "lib")]
'''
READER = '''
class T:
    def __init__(self, name):
        self.name = name
class GGUFFile:
    """Strata's header reader, stood in for: a file's text is its magic and its tensors' names, PLE standing for the n-gram table's.
    What is no GGUF ends in the real one's ValueError, the file's name first."""
    def __init__(self, path):
        words = open(path, "rb").read().decode().split()
        if words[:1] != ["GGUF"]:
            raise ValueError(f"{path.name}: not a GGUF file")
        names = ["per_layer_token_embd.weight" if word == "PLE" else word for word in words[1:]]
        self.tensors = [T(name) for name in names or ["blk.0.ffn"]]
'''


def strata_home(name="home", setup=SETUP, engine=True, build=None, record=True, dsv41=False):
    """A Strata as its package installs it: Qwen's engine compiled with its record (engines/strata), or none of it and DeepSeek's engine
    package in engine-dsv41/ (engines/strata-ds)."""
    home = TMP / name
    files = {"setup.py": setup, "tools/iq_pack.py": IQ_PACK, "tools/mtp_rt.py": MTP_RT,
             "tools/gguf_reader.py": READER, "serve/server.py": "", "data/expert-profile.bin": "p",
             "data/expert-profile-coder.bin": "c", "data/draft_vocab_cyrillic.bin": "cyr",
             "data/draft_vocab_en.bin": "en", "strata_control/__init__.py": "", "strata_control/acquisition.py": "",
             "tools/dsv41/pack_gguf.py": DS_PACK, "strata_control/dsv41_fit.py": DS_FIT,
             "strata_control/dsv41_context.py": DS_CONTEXT, "strata_control/dsv41_engine.py": DS_ENGINE,
             "data/dsv41/profile-2.00.bin": "hot"}
    if record:
        files["engine/BUILD.json"] = json.dumps(build or {"cuda_dirs": ["/cuda/bin"]})
    if engine:
        files["engine/strata"] = "engine"
    if dsv41:
        files["engine-dsv41/bin/strata-dsv41"] = "dsv41"
    for rel, text in files.items():
        (home / rel).parent.mkdir(parents=True, exist_ok=True)
        (home / rel).write_text(text)
    return home


def model(folder="model", first_text="GGUF", second_text="GGUF PLE", mtp=True):
    root = TMP / folder
    root.mkdir(parents=True, exist_ok=True)
    (root / FIRST).write_text(first_text)
    if second_text is not None:
        (root / SECOND).write_text(second_text)
    if mtp:
        (root / "mtp-q2_0.gguf").write_text("GGUF " + " ".join(STRATA_MTP))
    return root


class RamOf:
    """The machine's RAM as the stand-in setup.py reads it (os.environ, as the real one reads
    /proc/meminfo) — for one call."""

    def __init__(self, gb):
        self.gb = gb

    def __call__(self, fn):
        keep = os.environ.get("FAKE_RAM_GB")
        os.environ["FAKE_RAM_GB"] = str(self.gb)
        try:
            return fn()
        finally:
            if keep is None:
                os.environ.pop("FAKE_RAM_GB", None)
            else:
                os.environ["FAKE_RAM_GB"] = keep


#: No MemTotal to read: the machine's RAM is then the stand-in's ram_gb (FAKE_RAM_GB), never the memory of the machine a test runs on.
NO_MEMINFO = TMP / "no-meminfo"


def meminfo(gib, name="meminfo"):
    """A /proc/meminfo that says a machine of `gib` GiB."""
    path = TMP / name
    path.write_text(f"MemTotal:       {int(gib * 2**30 / 1024)} kB\nMemFree:         1024 kB\n")
    return path


def launch(home, root, *extra, env=None, first=FIRST, mem=NO_MEMINFO):
    args = StrataLaunch.parser().parse_args(
        ["--strata-home", str(home), "22009", str(root / first), *extra])
    return StrataLaunch(args, env={"PATH": os.environ.get("PATH", ""), **(env or {})}, meminfo=mem)


def refused(fn):
    try:
        fn()
    except StrataLaunch.Refusal as exc:
        return str(exc)
    return None


HOME = strata_home()
ROOT_M = model()
WORK = TMP / "scratch"


def section_the_config():
    print("конфиг Strata:")
    L = launch(HOME, ROOT_M, "--mtp", str(ROOT_M / "mtp-q2_0.gguf"), "--name", "qwen3.8-flash-next", "--context", "131072",
               env={"CARAVAN_CELL_SCRATCH": str(WORK)})
    path = L.config()
    cfg = json.loads(path.read_text())
    check(path == WORK / "strata.json" and L.work == WORK,
          "всё, что делает запуск, лежит в рабочей папке ячейки от скаута (CARAVAN_CELL_SCRATCH)")
    check(cfg["args"] == ["--pack", str(WORK / "pack"), "--native", str(ROOT_M / FIRST),
                          "--ple-gguf", str(ROOT_M / SECOND), "--expert-profile", str(HOME / "data/expert-profile.bin"),
                          "--expert-cache", "auto", "--prefill", "auto", "--spec", "4", "--spec-min-p", "0.5",
                          "--mtp", str(WORK / "mtp/rt"), "--max-context", "131072", "--kv", "int8",
                          "--kv-resident", "32768"],
          "аргументы движка — как их пишет установщик Strata (сверено побайтно на машине с картой): пак, первая часть, "
          "часть с таблицей n-грамм, профиль, черновик MTP, окно 131072, KV int8, KV в ОЗУ")
    check((cfg["exe"], cfg["cwd"], cfg["tokenizer"], cfg["model_name"], cfg["port"], cfg["gpu"], cfg["lib_dirs"],
           cfg["draft_vocab"], cfg["log"])
          == (str(HOME / "engine/strata"), str(HOME), str(WORK / "pack/tokenizer"), "qwen3.8-flash-next", 22009, 0,
              ["/cuda/bin"], "cyrillic", str(WORK / "engine.log")),
          "движок, его библиотеки CUDA из BUILD.json, токенизатор пака, имя, порт, карта 0, лог в рабочей папке")
    check(cfg.get("drafting") == "mtp",
          "выбор черновика записан словами, а не оставлен: с v0.2.10 сервер решает черновик по этому ключу, и его Auto — DFlash2; "
          "оставленный ключ запустил бы не тот черновик, который назвала ячейка")
    check((WORK / "mtp/rt/draft_vocab.bin").read_text() == "cyr",
          "слою черновика положен словарь кириллицы из data/ Strata")
    check(json.loads((WORK / "pack/argv.json").read_text())
          == ["--gguf", str(ROOT_M / FIRST), "--out", str(WORK / "pack")],
          "пак собран из первой части инструментом Strata (iq_pack.py)")
    check(json.loads((WORK / "pack/gguf_py.json").read_text()) is None,
          "инструменты Strata находят свою библиотеку GGUF сами: STRATA_GGUF_PY не задан — с 0.2.16 он подменил бы читатель Strata "
          "на llama.cpp, а папки llama.cpp у этой Strata нет, и инструмент кончился бы на первой строке")
    check(L.server_argv(path) == [sys.executable, str(HOME / "serve/server.py"), "--engine", "strata", "--config",
                                  str(path), "--host", "127.0.0.1", "--port", "22009"],
          "сервер Strata слушает петлю своей машины (2026-11-08, шаг 7): вход машины и дверь скаута достают его там, сеть — нет")

    cached = launch(HOME, ROOT_M, "--work", str(TMP / "cache"), "--conversation-cache-mib", "0")
    check(json.loads(cached.config().read_text())["args"][-2:] == ["--conversation-cache-mib", "0"],
          "явный ноль отключает кэш разговоров в движке")
    cfg = json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "trained")).config().read_text())
    check(cfg["args"][cfg["args"].index("--max-context") + 1] == "262144" and "--rope-scaling" not in cfg["args"],
          "без --context — окно, на котором модель обучена, 262144, без YaRN (владелец, 2026-10-26: было 131072)")

    L = launch(HOME, ROOT_M, "--work", str(TMP / "plain"), "--context", "16384")
    cfg = json.loads(L.config().read_text())
    check("--mtp" not in cfg["args"] and "--spec" not in cfg["args"] and cfg["model_name"] == "qwen3.8-flash-next",
          "negative: без слоя черновика — без --spec и --mtp; имя по умолчанию — семейства из setup.py")
    check(cfg.get("drafting") == "off",
          "слоя черновика нет — отсутствие названо словом «off», а не молчанием: оставленный ключ означал бы Auto, то есть DFlash2")
    check("--kv-resident" not in cfg["args"] and cfg["args"][cfg["args"].index("--kv") + 1] == "int8",
          "negative: окно 16384 (меньше 64K) — KV не уходит в ОЗУ")
    cfg = json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "w8"), "--context", "8192").config().read_text())
    check("--kv" not in cfg["args"], "boundary: окно 8192 — тип KV не передаётся, как у установщика")
    cfg = json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "big"), "--context", "393216",
                            "--vram-reserve-mib", "4096").config().read_text())
    check(cfg["args"][cfg["args"].index("--rope-scaling"):cfg["args"].index("--rope-scaling") + 4]
          == ["--rope-scaling", "yarn", "--rope-scale", "1.5"] and cfg["args"][-2:] == ["--vram-reserve-mib", "4096"],
          "окно дальше 262144 — YaRN с множителем окно/262144; запас VRAM — последним аргументом")
    cfg = json.loads(RamOf(48)(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "ram")).config()).read_text())
    check("--kv-resident" not in cfg["args"],
          "negative: ОЗУ не хватает на KV рядом с экспертами — KV остаётся в видеопамяти, как решает setup.py")
    check("--resident-budget-gib" not in cfg["args"],
          "negative: у IQ2_XS бюджета нет и на 48 ГБ ОЗУ, где правило Unsloth сказало бы «тесно»: оно не про эту модель")
    cfg = json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "g1"), env={"CUDA_VISIBLE_DEVICES": "1"})
                     .config().read_text())
    check(cfg["gpu"] == 1, "карта, закреплённая в окружении ячейки, — карта Strata")


def unsloth_pack(folder, quant="UD-Q4_K_XL", parts=4):
    root = TMP / folder
    root.mkdir(parents=True, exist_ok=True)
    for i in range(1, parts + 1):
        (root / f"Qwen3.8-Flash-Next-{quant}-0000{i}-of-0000{parts}.gguf").write_text("GGUF")
    return root, f"Qwen3.8-Flash-Next-{quant}-00001-of-0000{parts}.gguf"


def section_budget_packs():
    print("~4-битные модели Unsloth — с бюджетом ОЗУ по правилу самой Strata:")
    root, first = unsloth_pack("unsloth-q4")
    cfg = json.loads(RamOf(60)(lambda: launch(HOME, root, "--work", str(TMP / "b1"), "--vram-reserve-mib", "4096",
                                              "--context", "131072", first=first).config()).read_text())
    args = cfg["args"]
    check(args[-6:] == ["--kv-resident", "32768", "--resident-budget-gib", "41", "--vram-reserve-mib", "4096"],
          f"UD-Q4_K_XL на 60 ГБ ОЗУ: после --kv-resident — --resident-budget-gib 41 (60 − 17 на систему, правило 0.2.17, − 2 на KV "
          f"в ОЗУ), до запаса видеопамяти, как пишет установщик (получено {args[-6:]})")
    check("--ple-gguf" not in args and args[args.index("--native") + 1] == str(root / first),
          "часть с таблицей n-грамм не названа движку, когда частей больше двух: он находит её сам с первой (так пишет установщик)")
    check(json.loads((TMP / "b1/pack/argv.json").read_text())
          == ["--gguf", str(root / first), "--out", str(TMP / "b1/pack"), "--compat-bf16"],
          "пак для Unsloth собран с --compat-bf16 (pack_args семейства из setup.py)")
    check(cfg["model_name"] == "qwen3.8-flash-next-unsloth", "имя по умолчанию — семейства Unsloth")
    whole = json.loads(RamOf(60)(lambda: launch(HOME, root, "--work", str(TMP / "b7"), first=first).config()).read_text())
    check(whole["args"][-4:] == ["--kv-resident", "32768", "--resident-budget-gib", "39"],
          "без --context — окно обучения 262144: KV в ОЗУ вдвое больше, бюджет 39 (60 − 17 − 4)")
    one = json.loads(RamOf(60)(lambda: launch(HOME, root, "--work", str(TMP / "b2"), "--context", "16384", first=first).config()).read_text())
    check(one["args"][-2:] == ["--resident-budget-gib", "43"] and "--kv-resident" not in one["args"],
          "окно 16384: KV в ОЗУ не уходит и из бюджета не вычитается — 60 − 17 = 43")
    check(one["env"] == {"STRATA_ROUTE_TAIL_SKIP": "0"},
          "у модели Unsloth — настройка движка, которую пишет установщик 0.2.17 и новее: route tail skip выключен "
          "(STRATA_HC_Q8 движок включает сам, установщик его больше не пишет)")
    edge = json.loads(RamOf(87)(lambda: launch(HOME, root, "--work", str(TMP / "b3"), "--context", "16384", first=first).config()).read_text())
    check(edge["args"][-2:] == ["--resident-budget-gib", "70"] and edge["env"] == {"STRATA_ROUTE_TAIL_SKIP": "0"},
          "boundary: 87 ГБ ОЗУ — экспертам (71,7) и запасу 16 ещё тесно: бюджет 87 − 17 = 70")
    big = json.loads(RamOf(88)(lambda: launch(HOME, root, "--work", str(TMP / "b9"), "--context", "16384", first=first).config()).read_text())
    check("--resident-budget-gib" not in big["args"] and big["env"] == {"STRATA_ROUTE_TAIL_SKIP": "0"},
          "boundary: 88 ГБ ОЗУ — эксперты с запасом влезают: бюджета нет, все в ОЗУ; route tail skip выключен и здесь")
    tiny = json.loads(RamOf(24)(lambda: launch(HOME, root, "--work", str(TMP / "b4"), "--context", "16384", first=first).config()).read_text())
    check(tiny["args"][-2:] == ["--resident-budget-gib", "8"], "boundary: ОЗУ мало (24 − 17 = 7) — бюджет не меньше 8 (правило Strata)")
    nominal = json.loads(RamOf(62.5)(lambda: launch(HOME, root, "--work", str(TMP / "b10"), "--context", "16384",
                                                    first=first).config()).read_text())
    check(nominal["args"][-2:] == ["--resident-budget-gib", "47"],
          "62,5 ГиБ, которые Linux видит у машины на 64 ГБ, правило бюджета Strata считает за 64: 64 − 17 = 47 (0.2.17)")
    three, first3 = unsloth_pack("unsloth-iq4", "UD-IQ4_XS", 3)
    cfg3 = json.loads(RamOf(60)(lambda: launch(HOME, three, "--work", str(TMP / "b5"), "--context", "131072",
                                               first=first3).config()).read_text())
    check("--ple-gguf" not in cfg3["args"] and cfg3["args"][cfg3["args"].index("--resident-budget-gib") + 1] == "41",
          "UD-IQ4_XS в три части — так же: бюджет 41, таблицу n-грамм движок находит сам")
    plain = json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "b6")).config().read_text())
    check("--resident-budget-gib" not in plain["args"] and "env" not in plain,
          "negative: IQ2_XS бюджета не знает — все эксперты в ОЗУ, флага нет; настроек движка нет и ключа env нет")
    old = strata_home("no-budget", setup=SETUP.replace("def resident_budget_gib", "def resident_budget_was"))
    check(refused(lambda: launch(old, ROOT_M, "--work", str(TMP / "b7")).config())
          == f"this Strata has no setup.resident_budget_gib — the caravan's launcher knows {StrataLaunch.KNOWS}",
          "negative: в setup.py нет правила бюджета — отказ с его именем, а не догадка о числе")
    check(StrataLaunch.KNOWS == "v0.2.19",
          "отказ называет ту версию, откуда взяты правила этого стенда: иначе слова говорят про одну версию, а правила читались с другой")
    old = strata_home("no-kv-ram", setup=SETUP.replace("def kv_streaming_ram_gb", "def kv_streaming_ram_was"))
    check(refused(lambda: launch(old, ROOT_M, "--work", str(TMP / "b8")).config())
          == f"this Strata has no setup.kv_streaming_ram_gb — the caravan's launcher knows {StrataLaunch.KNOWS}",
          "negative: нет правила, сколько ОЗУ берёт KV, — отказ с его именем: бюджет без него был бы неверен")


def section_a_strata_put_back():
    print("Strata v0.1.42, поставленная обратно, запускается как раньше:")
    back = strata_home("v0142", setup=SETUP_V0142)
    root, first = unsloth_pack("unsloth-back")
    cfg = json.loads(RamOf(100)(lambda: launch(back, root, "--work", str(TMP / "p1"), first=first).config()).read_text())
    check("env" not in cfg and cfg["args"][cfg["args"].index("--resident-budget-gib") + 1] == "71",
          "у неё нет правил unsloth_budget и unsloth_default_env: бюджет всегда, не больше самих экспертов (77 ГБ / 1.0737 = 71), настроек движка нет")
    built = strata_home("v0142-archs", setup=SETUP_V0142, build={"cuda_dirs": ["/cuda/bin"], "archs": [86, 120]})
    L = launch(built, ROOT_M, "--work", str(TMP / "p2"))
    L.card_arch = lambda gpu: 75
    check("sm_86, sm_120" in (refused(L.config) or ""), "BUILD.json со списком архитектур она читает без своего правила")
    print("запись сборки строкой (готовый движок):")
    joined = strata_home("archs-joined", build={"cuda_dirs": ["/cuda/bin"], "archs": "86;120"})
    L = launch(joined, ROOT_M, "--work", str(TMP / "p3"))
    L.card_arch = lambda gpu: 75
    check("sm_86, sm_120" in (refused(L.config) or ""), "«86;120» читается правилом самой Strata, а не падает на «;»")


def section_the_machine_s_ram():
    print("правила Strata спрашиваются ОЗУ машины, а не потолком области ячейки:")
    machine = meminfo(62.5)
    scoped = RamOf(48)(lambda: json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "m1"), mem=machine).config().read_text()))
    check("--kv-resident" in scoped["args"],
          "Strata 0.2.17 читает ОЗУ из cgroup (здесь — 48 ГиБ потолка области ячейки), а запуск спрашивает её правила MemTotal "
          "машины (62,5): KV-кэш окна 262144 уходит в ОЗУ, как решает установщик на этой машине")
    alone = RamOf(48)(lambda: json.loads(launch(HOME, ROOT_M, "--work", str(TMP / "m2")).config().read_text()))
    check("--kv-resident" not in alone["args"],
          "negative: без MemTotal (Linux его не сказал) стоит чтение самой Strata — 48, и KV остаётся в видеопамяти")
    check(RamOf(40)(lambda: refused(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "m3"), mem=machine).config())) is None,
          "IQ2_XS на машине 62,5 ГиБ не уходит в режим «мало ОЗУ», что бы ни сказал потолок области (40)")
    blank = TMP / "meminfo-blank"
    blank.write_text("MemFree: 1 kB\n")
    check(RamOf(40)(lambda: refused(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "m4"), mem=blank).config())) is not None,
          "negative: файл без строки MemTotal — машина своё ОЗУ не сказала, и стоит чтение Strata (40: отказ, как прежде)")
    print("библиотеки движка — по правилу Strata:")
    ready = strata_home("ready-made", build={"version": "0.1.64", "source": "prebuilt", "archs": "75;86;89;120"})
    cfg = json.loads(launch(ready, ROOT_M, "--work", str(TMP / "m5")).config().read_text())
    check(cfg["lib_dirs"] == ["/wheels/nvidia/cu13/lib"],
          "готовый движок (в записи сборки нет папок библиотек) находит CUDA в колёсах NVIDIA её Python — engine_lib_dirs самой "
          "Strata, а не пустой список")
    back = strata_home("lib-v0142", setup=SETUP_V0142, build={"lib_dirs": ["/own/lib"]})
    check(json.loads(launch(back, ROOT_M, "--work", str(TMP / "m6")).config().read_text())["lib_dirs"] == ["/own/lib"],
          "negative: у Strata без этого правила — папки из записи сборки, как раньше")


def section_the_wrapper_finds_the_terminal():
    print("обёртка находит Терминал Strata в обеих раскладках:")
    import shutil
    import subprocess
    here = TMP / "wrapper"
    (here / "bin").mkdir(parents=True, exist_ok=True)
    for source in (ROOT / "engines/strata/run_strata.sh", ROOT / "cells/engine_home.sh", ROOT / "engines/strata/strata_launch.py"):
        shutil.copy(source, here / "bin" / source.name)

    def start(version, terminal, python=True):
        terminal.mkdir(parents=True, exist_ok=True)
        (terminal / "setup.py").write_text("")
        if python:
            stub = terminal / ".venv/bin/python"
            stub.parent.mkdir(parents=True, exist_ok=True)
            stub.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$ASKED"\n')
            stub.chmod(0o755)
        asked = here / "asked.txt"
        asked.unlink(missing_ok=True)
        env = {"HOME": str(here / "home"), "PATH": "/usr/bin:/bin", "CARAVAN_ENGINE_HOME": str(version), "ASKED": str(asked)}
        ran = subprocess.run(["bash", str(here / "bin/run_strata.sh"), "22009", "m.gguf"], env=env, capture_output=True, text=True,
                             timeout=30)
        return ran, asked.read_text().splitlines() if asked.exists() else []

    new = here / "engines/strata/v0.2.19"
    ran, words = start(new, new / "terminal")
    check(ran.returncode == 0 and words == [str(here / "bin/strata_launch.py"), "--strata-home", str(new / "terminal"), "22009", "m.gguf"],
          f"раскладка 0.2.16 и новее: Терминал — terminal/ версии, его .venv и его setup.py (получено {words}, {ran.stderr.strip()})")
    old = here / "engines/strata-ds/v0.2.13.1"
    ran, words = start(old, old)
    check(ran.returncode == 0 and words[1:3] == ["--strata-home", str(old)],
          f"раскладка до 0.2.16 (у DeepSeek, v0.2.13.1): Терминал — сама папка версии (получено {words}, {ran.stderr.strip()})")
    bare = here / "engines/strata/v9"
    ran, words = start(bare, bare / "terminal", python=False)
    check(ran.returncode == 1 and words == [] and str(bare / "terminal/.venv/bin/python") in ran.stderr,
          "negative: у Терминала нет своего Python — отказ с его путём, ничего не запущено")

    for terminal, flag in ((new / "terminal", "--new-server-flag"), (old, "--old-server-flag")):
        python = terminal / ".venv/bin/python"
        python.unlink()
        python.symlink_to(sys.executable)
        server = terminal / "serve/server.py"
        server.parent.mkdir()
        server.write_text(f"import sys\nassert sys.argv[1:] == ['--help']\nprint({flag!r})\n")

    for override, expected in (({}, "--new-server-flag"), ({"STRATA_HOME": str(old)}, "--old-server-flag")):
        env = {"HOME": str(here / "home"), "PATH": "/usr/bin:/bin", "CARAVAN_ENGINE_HOME": str(new), **override}
        ran = subprocess.run(["bash", str(here / "bin/run_strata.sh"), "--engine-help"],
                             cwd=here, env=env, capture_output=True, text=True, timeout=30)
        check(ran.returncode == 0 and expected in ran.stdout.splitlines(),
              f"справка сервера без модели: {expected} (код {ran.returncode}, {ran.stderr.strip()})")


def section_the_engine_knows_the_card():
    print("движок собран под карту ячейки:")
    def start(build, arch, name, env=None):
        home = strata_home(name, build=build)
        L = launch(home, ROOT_M, "--work", str(TMP / name), env=env)
        L.card_arch = lambda gpu: arch
        return refused(L.config)
    sm120 = {"cuda_dirs": ["/cuda/bin"], "archs": [120]}
    both = {"cuda_dirs": ["/cuda/bin"], "archs": [86, 120]}
    msg = start(sm120, 86, "arch1")
    check(msg == "Strata's engine has code for sm_120 and GPU 0 is sm_86: pin the cell to a card the engine has code for, "
                 "or install the package strata again: its install compiles the engine for every card of the machine",
          f"engine для RTX 5090 (120) и ячейка на RTX 3090 (86): отказ до запуска, с картой, архитектурами и тем, что сделать (получено {msg})")
    check(start(sm120, 120, "arch2") is None, "negative: карта той же архитектуры, что движок, — запуск идёт")
    check(start(both, 86, "arch3") is None and start(both, 120, "arch4") is None,
          "negative: движок собран под обе архитектуры — запуск идёт на любой из карт")
    check(start({**sm120, "ptx": True}, 130, "arch5") is None and start({**sm120, "ptx": True}, 86, "arch6") is not None,
          "boundary: с PTX движок идёт и на карте новее самой новой из собранных, а на старше — нет")
    check(start({"cuda_dirs": ["/cuda/bin"]}, 86, "arch7") is None, "negative: сборка не назвала архитектуры (BUILD.json без archs) — не отказываем")
    check(start(sm120, None, "arch8") is None, "negative: nvidia-smi карту не назвал — не отказываем: догадка хуже отказа")
    msg = start(both, 75, "arch9", env={"CUDA_VISIBLE_DEVICES": "2"})
    check(msg is not None and "GPU 2 is sm_75" in msg and "sm_86, sm_120" in msg, f"номер карты — закреплённая в окружении ячейки (получено {msg})")
    print("как читается compute_cap:")
    keep = strata_launch.subprocess.run
    def smi(out, rc=0):
        return lambda *a, **k: strata_launch.subprocess.CompletedProcess(a[0], rc, stdout=out, stderr="")
    L = launch(HOME, ROOT_M)
    try:
        strata_launch.subprocess.run = smi("0, 8.6\n1, 12.0\n")
        got = [L.card_arch(0), L.card_arch(1), L.card_arch(2)]
        strata_launch.subprocess.run = smi("0, [N/A]\ngarbage\n")
        junk = L.card_arch(0)
        strata_launch.subprocess.run = smi("0, 8\n")
        no_dot = L.card_arch(0)
        def missing(*a, **k):
            raise FileNotFoundError("nvidia-smi")
        strata_launch.subprocess.run = missing
        gone = L.card_arch(0)
    finally:
        strata_launch.subprocess.run = keep
    check(got == [86, 120, None] and junk is None and no_dot is None and gone is None,
          f"8.6 → 86, 12.0 → 120; карты нет, ответ не число, число без точки («8»), nvidia-smi нет — None (получено {got}, {junk}, {no_dot}, {gone})")


def section_refusals():
    print("отказы:")
    check(refused(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "r1"), env={"CUDA_VISIBLE_DEVICES": "0,1"})
                  .config()) == "Strata runs on one card; CUDA_VISIBLE_DEVICES is '0,1'",
          "negative: две карты — отказ: слой карт Strata здесь не настраивается")
    check(refused(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "r2"), env={"CUDA_VISIBLE_DEVICES": ""})
                  .config()) == "Strata runs on one card; CUDA_VISIBLE_DEVICES is ''",
          "negative: ячейка закреплена на ЦП — отказ: Strata без видеокарты не работает")
    lonely = model("lonely", second_text=None)
    check(refused(lambda: launch(HOME, lonely, "--work", str(TMP / "r3")).config())
          == f"the model's file is not here: {lonely / SECOND}",
          "negative: второй части рядом нет — отказ с её путём")
    odd = TMP / "odd"
    odd.mkdir(exist_ok=True)
    (odd / "my-model.gguf").write_text("GGUF")
    check(refused(lambda: launch(HOME, odd, "--work", str(TMP / "r4"), first="my-model.gguf").config())
          == "Strata does not know the file my-model.gguf: it runs the published Qwen3.8-Flash-Next GGUFs, by their names",
          "negative: файл с чужим именем — отказ: Strata знает модели по опубликованным именам")
    check(refused(lambda: RamOf(40)(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "r6")).config()))
          == "IQ2_XS needs Strata's low-RAM mode on this machine (40 GB of RAM), which the caravan's Strata cell "
             "does not set up yet",
          "negative: ОЗУ меньше, чем экспертам нужно, — отказ: режим «мало ОЗУ» здесь не собирается")
    no_ple = model("nople", second_text="GGUF")
    check(refused(lambda: launch(HOME, no_ple, "--work", str(TMP / "r7")).config())
          == "the model has no per_layer_token_embd tensor — is it a Qwen3.8-Flash-Next GGUF?",
          "negative: ни в одной части нет таблицы n-грамм — это не модель Strata")
    torn = model("torn", second_text="<html> 429 </html>")
    check(refused(lambda: launch(HOME, torn, "--work", str(TMP / "r7b")).config())
          == f"Strata's reader cannot read {torn / SECOND}: {SECOND}: not a GGUF file",
          "negative: часть модели — не GGUF (вместо неё скачалась страница) — отказ словами читателя Strata, а не его ValueError "
          "трассировкой: тот же читатель, что спрашивает слой черновика")
    install = "install its package on the machine (engines/strata, or engines/strata-ds for DeepSeek)"
    bare = strata_home("bare", engine=False)
    check(refused(lambda: launch(bare, ROOT_M, "--work", str(TMP / "r8")).config())
          == f"Strata's engine is not built: {bare / 'engine/strata'} — {install}",
          "negative: движок не собран — отказ с путём и тем, что сделать: поставить пакет")
    unrecorded = strata_home("unrecorded", engine=False, record=False)
    check(refused(lambda: launch(unrecorded, ROOT_M, "--work", str(TMP / "r8b")).config())
          == f"Strata's engine is not built at {unrecorded}: no engine/BUILD.json — {install}",
          "negative: у Strata нет записи сборки движка (её ставил пакет DeepSeek) — запуск Qwen отказывает словами, а не падает")
    check(refused(lambda: launch(TMP / "nowhere", ROOT_M, "--work", str(TMP / "r9")).config())
          == f"no Strata installed at {TMP / 'nowhere'} (no setup.py) — {install}",
          "negative: Strata не установлена — отказ с подсказкой: какой пакет поставить")
    old = strata_home("old", setup=SETUP.replace("def kv_streaming_wanted", "def kv_streaming_was"))
    check(refused(lambda: launch(old, ROOT_M, "--work", str(TMP / "r10")).config())
          == f"this Strata has no setup.kv_streaming_wanted — the caravan's launcher knows {StrataLaunch.KNOWS}",
          "negative: в setup.py нет нужного правила — отказ с его именем, а не догадка")
    check(refused(lambda: launch(HOME, ROOT_M, "--work", str(TMP / "r11"), "--mtp", str(TMP / "none.gguf")).config())
          == f"the draft layer's file is not here: {TMP / 'none.gguf'}",
          "negative: файла черновика нет — отказ")
    code = strata_launch.main(["--strata-home", str(TMP / "nowhere"), "22009", str(ROOT_M / FIRST)])
    check(code == 1, "отказ — код выхода 1 и одна строка в логе ячейки")
    check(strata_launch.main(["--strata-home", str(HOME), "22009", str(ROOT_M / FIRST), "--context", "0"]) == 2,
          "negative: окно 0 — код 2, до чтения Strata")


class Exec(Exception):
    """A start that went past its refusals to the exec of Strata's server: a test catches it instead of becoming that server."""


def section_the_draft_layer():
    print("слой черновика — только упакованный слой самой Strata (issue #250):")
    # The controller and package ship independently. Keep their local header checks on the same tensor names.
    reader = (ROOT / "rust/crates/admin/src/models/gguf_header.rs").read_text(encoding="utf-8")
    names = re.search(r"const STRATA_MTP_EXPERTS: .*?= \[(.*?)\];", reader, re.S)
    catalog_experts = tuple(re.findall(r'"([^"]+)"', names[1])) if names else ()
    check(catalog_experts == StrataLaunch.DRAFT_EXPERTS == MTP_RT_READS,
          "controller catalog and Strata launcher require the same packed MTP tensors")
    root = model("draft-kinds")
    llama = root / "mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf"
    llama.write_text("GGUF " + " ".join(LLAMA_MTP))
    work = TMP / "d1"
    said = (f"the draft layer mtp-Qwen3.8-Flash-Next-Q4_K_M.gguf is not Strata's packed MTP layer (mtp-q2_0.gguf): a llama.cpp MTP "
            f"file does not fit Strata. {llama} has no tensor mtp.layers.0.mlp.experts.gate_up_proj, which Strata's mtp_rt.py reads")
    msg = refused(lambda: launch(HOME, root, "--mtp", str(llama), "--work", str(work)).config())
    check(msg == said,
          f"negative: файл MTP для llama.cpp (так ячейка стартовала 2026-11-22) — отказ словами: имя файла, «не упакованный слой Strata "
          f"(mtp-q2_0.gguf)», «файл MTP llama.cpp Strata не подходит» и тензор, которого нет (получено {msg})")
    check(not (work / "pack").exists() and not (work / "mtp").exists(),
          "negative: отказ — до пака и до mtp_rt.py: ничего не сделано, и голого KeyError из инструмента Strata нет")

    def no_exec(path, argv, env):
        raise Exec(path)

    keep, cwd = os.execve, os.getcwd()
    os.execve = no_exec
    err = io.StringIO()
    try:
        with contextlib.redirect_stderr(err):
            code = strata_launch.main(["--strata-home", str(HOME), "22009", str(root / FIRST), "--mtp", str(llama),
                                       "--work", str(TMP / "d2")])
    except Exec:
        code = "exec"
    finally:
        os.execve = keep
        os.chdir(cwd)
    check(code == 1 and err.getvalue().splitlines() == [f"strata: {said}"],
          f"в журнал ячейки — одна строка отказа и код 1, без трассировки Python: эту строку доска и покажет причиной "
          f"(получено {code}, {err.getvalue()!r})")

    other = root / "draft.gguf"
    other.write_text("GGUF " + " ".join(STRATA_MTP))
    cfg = json.loads(launch(HOME, root, "--mtp", str(other), "--work", str(TMP / "d3")).config().read_text())
    check(cfg["drafting"] == "mtp" and cfg["args"][cfg["args"].index("--mtp") + 1] == str(TMP / "d3/mtp/rt")
          and (TMP / "d3/mtp/rt/experts.bin").is_file(),
          "упакованный слой Strata под другим именем принят и собран: правило — по тензорам, которые читает mtp_rt.py, а не по имени")
    half = root / "mtp-half.gguf"
    half.write_text("GGUF " + " ".join(STRATA_MTP[:-1]))
    msg = refused(lambda: launch(HOME, root, "--mtp", str(half), "--work", str(TMP / "d4")).config())
    check((msg or "").endswith(f"{half} has no tensor mtp.layers.0.mlp.experts.down_proj, which Strata's mtp_rt.py reads"),
          f"boundary: gate_up_proj есть, down_proj нет — отказ с тем тензором, которого нет: mtp_rt.py читает оба (получено {msg})")
    page = root / "mtp-page.gguf"
    page.write_text("<html> 429 </html>")
    msg = refused(lambda: launch(HOME, root, "--mtp", str(page), "--work", str(TMP / "d5")).config())
    check(msg == f"Strata's reader cannot read {page}: mtp-page.gguf: not a GGUF file",
          f"negative: файл черновика — не GGUF — отказ словами читателя Strata, а не его ValueError трассировкой (получено {msg})")


def section_kept_with_the_cache():
    print("с кэшем — пак прошлого запуска:")
    home = strata_home("kept")
    root = model("kept-model")
    work = TMP / "kept-work"
    runs = lambda: (home / "runs.txt").read_text().count("pack") if (home / "runs.txt").exists() else 0  # noqa: E731
    mtp = ["--mtp", str(root / "mtp-q2_0.gguf")]
    first = launch(home, root, *mtp, "--work", str(work)).config()
    again = json.loads(launch(home, root, *mtp, "--work", str(work)).config().read_text())
    check(runs() == 1 and again["args"][again["args"].index("--pack") + 1] == str(work / "pack")
          and (work / "made.json").is_file() and first == work / "strata.json",
          "второй запуск той же модели берёт пак и черновик прошлого: 2,3 ГБ не пишутся на диск снова "
          "(ячейка с кэшем держит рабочую папку, 2026-10-13)")
    launch(home, root, *mtp, "--work", str(work), "--draft-vocab", "en").config()
    check(runs() == 2 and (work / "mtp/rt/draft_vocab.bin").read_text() == "en",
          "negative: другой словарь черновика — пак и черновик собраны заново")
    os.utime(root / FIRST, ns=(1, 1))
    launch(home, root, *mtp, "--work", str(work), "--draft-vocab", "en").config()
    check(runs() == 3, "negative: файл модели другой (время изменилось) — собрано заново")
    (work / "pack/native_experts.txt").unlink()
    launch(home, root, *mtp, "--work", str(work), "--draft-vocab", "en").config()
    check(runs() == 4, "negative: пак неполон — собран заново, а не взят наполовину")
    launch(home, root, "--work", str(work), "--draft-vocab", "en").config()
    check(runs() == 5, "negative: черновик убрали — заново: прошлый запуск делал другое")


def section_becomes_the_server():
    print("запуск становится сервером:")
    seen = {}
    keep = os.execve
    os.execve = lambda path, argv, env: seen.update(path=path, argv=argv, env=env)
    cwd = os.getcwd()
    try:
        launch(HOME, ROOT_M, env={"CARAVAN_CELL_SCRATCH": str(TMP / "exec"), "MARK": "1"}).start()
    finally:
        os.execve = keep
        os.chdir(cwd)
    check(seen.get("path") == sys.executable and seen.get("argv", [])[1:3] == [str(HOME / "serve/server.py"),
                                                                                 "--engine"]
          and seen.get("env", {}).get("MARK") == "1",
          "процесс ячейки сам становится сервером Strata (exec), с окружением ячейки: скаут следит за ним, "
          "а не за родителем, который ждал бы сервер")


DS6 = [f"DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-{i:05d}-of-00006.gguf" for i in range(1, 6)]
DS4 = [f"DeepSeek-V4.1-Flash-1017-GSQ-RCO-IQ1_M-{i:05d}-of-00004.gguf" for i in range(1, 5)]


def ds_set(folder, parts=DS6):
    """A set as the scout brings it: its parts in one folder, what it reads beside them in others."""
    root = TMP / folder
    for rel in [*(f"set/{name}" for name in parts), "e/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf",
                "u/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf", "u/dspark.gguf", "d/mmproj.gguf"]:
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_text("GGUF")
    return root


def ds_launch(home, root, *extra, env=None, first=DS6[0], mmproj=True, work=None):
    files = ["--engram", str(root / "e/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf"),
             "--meta", str(root / "u/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf"), "--dspark", str(root / "u/dspark.gguf")]
    if mmproj:
        files += ["--mmproj", str(root / "d/mmproj.gguf")]
    args = StrataLaunch.parser().parse_args(["--strata-home", str(home), "22030", str(root / "set" / first), "--family", "deepseek41",
                                             *files, "--work", str(work or TMP / f"{root.name}-work"), *extra])
    return strata_launch.DeepSeekLaunch(args, env={"PATH": os.environ.get("PATH", ""), **(env or {})}, meminfo=NO_MEMINFO)


class EnvOf:
    """The process environment the stand-in setup.py reads (as the real one reads nvidia-smi and the feed), for one call."""

    def __init__(self, **values):
        self.values = values

    def __call__(self, fn):
        kept = {key: os.environ.get(key) for key in self.values}
        os.environ.update(self.values)
        try:
            return fn()
        finally:
            for key, value in kept.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value


def section_deepseek():
    import subprocess

    print("DeepSeek-V4.1-Flash на strata-dsv41:")
    home = strata_home("ds-home", engine=False, record=False, dsv41=True)
    root = ds_set("ds")
    work = TMP / "ds-work"
    runs = lambda word: (home / "runs.txt").read_text().split().count(word) if (home / "runs.txt").exists() else 0  # noqa: E731
    cached = ds_launch(home, root, "--conversation-cache-mib", "0", work=work)
    check(json.loads(cached.config().read_text())["args"][-2:] == ["--conversation-cache-mib", "0"],
          "явный ноль отключает кэш разговоров в движке")
    path = ds_launch(home, root, "--name", "deepseek flash", work=work).config()
    cfg = json.loads(path.read_text())
    pack = work / "pack"
    check(cfg["exe"] == str(home / "engine-dsv41/bin/strata-dsv41") and runs("engine") == 0,
          "движок DeepSeek — тот, что поставил пакет strata-ds: в engine-dsv41/; запуск ничего не скачивает, а движка Qwen и его записи "
          "сборки у этой Strata нет вовсе")
    check(cfg["args"] == ["--pack", str(pack), "--max-context", "8192", "--eos", "1", "--vision", "on", "--dspark", "auto",
                          "--dspark-conf", "0.65", "--tp", "2", "--reserve-mib", "900"],
          "аргументы движка — как их пишет setup.py Strata: окно по умолчанию — проверенное движком (8192), картинки включены "
          "(читатель картинок есть), DSpark auto, обе карты делят слои (--tp 2 из её плана), и последним — запас видеопамяти "
          "для картинок на карте со своей памятью (--reserve-mib 900, правило самой Strata)")
    check(cfg["gpu"] == [0, 1] and cfg["gpus_asked"] is True and cfg["engine_ready_s"] == 3600 and cfg["arch"] == "deepseek41"
          and cfg["model_name"] == "deepseek flash" and cfg["lib_dirs"] == [str(home / "engine-dsv41/lib")]
          and cfg["log"] == str(work / "engine.log") and cfg["tokenizer"] == str(pack / "tokenizer"),
          "конфиг сервера: все карты, час на первую загрузку, имя ячейки, библиотеки движка DeepSeek, журнал в рабочей папке")
    check("drafting" not in cfg,
          "negative: у DeepSeek ключа выбора черновика нет — её драфтер DSpark, и drafting.py не трогает модель, для которой он не сделан; "
          "ключ здесь был бы словом о драфтере, которого этот запуск не использует")
    argv = json.loads((pack / "argv.json").read_text())
    check(argv == ["--model", str(root / "set"), "--shards", *DS6, "--engram", str(root / "e/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf"),
                   "--engram-meta", str(root / "u/DeepSeek-V4.1-Flash-1017-UD-Q8_K_XL-00001-of-00009.gguf"),
                   "--dspark-gguf", str(root / "u/dspark.gguf"), "--mmproj", str(root / "d/mmproj.gguf"), "--out", str(pack)],
          "пак — по рецепту Strata для официального набора: пять частей шестичастной раскладки по именам, Engram, "
          "часть метаданных Unsloth, драфтер и читатель картинок — каждый там, куда его принёс скаут")
    check((pack / "expert-profile.bin").read_text() == "hot", "в пак положен профиль частых экспертов, который Strata шлёт с собой")
    again = json.loads(ds_launch(home, root, work=work).config().read_text())
    check(runs("dspack") == 1 and runs("engine") == 0 and again["model_name"] == "deepseek-v4.1-flash",
          "второй старт тех же файлов берёт пак прошлого и движок, что уже есть; без имени — имя семейства из таблицы Strata")
    longer = json.loads(ds_launch(home, root, "--context", "131072", work=work).config().read_text())
    check(longer["args"][longer["args"].index("--max-context") + 1] == "131072" and runs("dspack") == 1,
          "окно ячейки — её число; пак от окна не зависит")
    text = json.loads(ds_launch(home, root, work=work, mmproj=False).config().read_text())
    check(text["args"][text["args"].index("--vision") + 1] == "off" and runs("dspack") == 2
          and "--mmproj" not in json.loads((pack / "argv.json").read_text()) and "--reserve-mib" not in text["args"],
          "negative: без читателя картинок — пак собран заново без него, ячейка читает только текст, и запаса для картинок нет")
    before = strata_home("ds-0.2.9", setup=SETUP.replace("def dsv41_vision_reserve_args", "def dsv41_vision_reserve_was"),
                         engine=False, record=False, dsv41=True)
    old = json.loads(ds_launch(before, root, work=TMP / "ds-0.2.9-work").config().read_text())
    check(old["args"][-2:] == ["--tp", "2"],
          "negative: Strata без этого правила (0.2.9) запаса не писала — и запуск его не пишет, а не выдумывает число")
    setup_py = home / "setup.py"
    setup_py.write_text(setup_py.read_text() + "\n# another Strata's setup.py\n")
    other = json.loads(ds_launch(home, root, work=work, mmproj=False).config().read_text())
    check(runs("dspack") == 3 and other["exe"] == cfg["exe"],
          "negative: другая Strata (её setup.py — другой файл) делает пак заново: пак делают её инструменты; записи сборки движка Qwen, "
          "которой у пакета strata-ds нет, это не спрашивает")
    four = ds_set("ds-four", parts=DS4)
    json.loads(ds_launch(home, four, first=DS4[0], work=TMP / "ds-four-work").config().read_text())
    check(json.loads((TMP / "ds-four-work/pack/argv.json").read_text())[3:7] == DS4,
          "четырёхчастная раскладка, закреплённая Strata, — её четыре части")
    one = EnvOf(FAKE_GPUS='[{"index": 1, "name": "RTX 5090", "vram_gb": 31.8, "arch": "120"}]')(
        lambda: json.loads(ds_launch(home, root, work=work).config().read_text()))
    check(one["gpu"] == 1 and "gpus_asked" not in one and "--tp" not in one["args"],
          "boundary: одна карта — её номер, без деления слоёв")
    launch = ds_launch(home, root, "--cards", "1", work=work)
    python = home / ".venv/bin/python"
    python.parent.mkdir(parents=True)
    python.symlink_to(sys.executable)
    (TMP / "engine_home.sh").write_bytes((ROOT / "cells/engine_home.sh").read_bytes())
    (home / "serve/server.py").write_text(
        "import json, sys\n"
        "from pathlib import Path\n"
        "cfg = json.loads(Path(sys.argv[sys.argv.index('--config') + 1]).read_text())\n"
        "print(json.dumps(cfg))\n"
    )
    args = launch.args
    ran = subprocess.run(
        ["bash", str(ROOT / "engines/strata/run_strata.sh"), str(args.port), args.model,
         "--family", "deepseek41", "--cards", "1", "--engram", args.engram, "--meta", args.meta,
         "--dspark", args.dspark, "--mmproj", args.mmproj, "--work", str(work)],
        env={**os.environ, "HOME": str(TMP), "CARAVAN_ENGINE_HOME": str(home), "CUDA_VISIBLE_DEVICES": "0",
             "FAKE_GPUS": '[{"index": 0, "name": "RTX 3090", "vram_gb": 24}, {"index": 1, "name": "RTX 5090", "vram_gb": 31.8}]'},
        capture_output=True, text=True, check=True,
    )
    selected = json.loads(ran.stdout.splitlines()[-1])
    check(selected["gpu"] == 1 and "--gpus" not in selected["args"]
          and selected["args"][selected["args"].index("--tp") + 1] == "1"
          and "RTX 5090" in ran.stdout and "RTX 3090" not in ran.stdout,
          "обычный запуск: при двух картах план и конфиг сервера используют только RTX 5090, с --tp 1 и без физических индексов в аргументах движка")
    other_card = json.loads(ds_launch(home, root, "--cards", "0", work=work).config().read_text())
    check(other_card["gpu"] == 0, "другая сборка всё ещё может выбрать RTX 3090")
    for indices in ("", "01", "0,0", "1,7"):
        check("DeepSeek GPU selection" in refused(lambda: ds_launch(home, root, "--cards", indices, work=work).config()),
              f"negative: недопустимый выбор {indices!r} останавливает запуск")
    conflicting = ds_launch(home, root, "--cards", "1", work=work)
    conflicting.args.extra = ["--gpu=0"]
    check("conflicts with the DeepSeek GPU selection" in refused(conflicting.config),
          "negative: параметры сервера не могут подменить карты, уже учтённые планировщиком")
    cramped = EnvOf(FAKE_GPUS='[{"index": 1, "name": "small card", "vram_gb": 4}]')
    check("cannot use GPU 1" in cramped(lambda: refused(lambda: ds_launch(home, root, "--cards", "1", work=work).config())),
          "negative: карта, которую исключил планировщик, не попадёт в конфиг запуска")
    print("  отказы DeepSeek:")
    gone = ds_set("ds-gone")
    (gone / "set" / DS6[2]).unlink()
    check(refused(lambda: ds_launch(home, gone).config()) == f"the set's part is not here: {gone / 'set' / DS6[2]}",
          "negative: части набора нет — отказ с её путём")
    (root / "e/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf").rename(root / "e/away.gguf")
    check(refused(lambda: ds_launch(home, root, work=work).config()).startswith("the Engram (DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf) is not here:"),
          "negative: Engram не принесён — отказ, до движка и пака")
    (root / "e/away.gguf").rename(root / "e/DeepSeek-V4.1-Flash-Engram-IQ4_NL.gguf")
    check(refused(lambda: ds_launch(home, root, first="DeepSeek-V4.1-Flash-1017-UD-IQ1_M-00001-of-00005.gguf").config())
          == "Strata does not know DeepSeek-V4.1-Flash-1017-UD-IQ1_M-00001-of-00005.gguf as the first part of an IST-DAS DeepSeek-V4.1-Flash set",
          "negative: набор не IST-DAS (у Unsloth свой рецепт) — отказ по имени")
    old_home = strata_home("ds-old", setup=SETUP_V0142)
    check(refused(lambda: ds_launch(old_home, root).config()) == "this Strata has no setup.MULTI_FILE_FAMILIES: DeepSeek needs Strata 0.2.9 or newer",
          "negative: Strata без шагов DeepSeek — отказ с её версией")
    fresh = strata_home("ds-fresh", engine=False, record=False)
    check(refused(lambda: ds_launch(fresh, root).config())
          == f"DeepSeek's engine (strata-dsv41) is not installed at {fresh}: install the package strata-ds on the machine",
          "negative: движка DeepSeek нет — отказ с пакетом, который его ставит, а не старт без движка")
    check(not (fresh / "runs.txt").exists() or "engine" not in (fresh / "runs.txt").read_text().split(),
          "negative: и ничего не скачано: лента последней Strata движка DeepSeek не везёт, а скачанный при старте был бы не тот, что закреплён")
    check(EnvOf(FAKE_GPUS="[]")(lambda: refused(lambda: ds_launch(home, root, work=work).config())).startswith("Strata finds no card"),
          "negative: карт нет — отказ")
    check(refused(lambda: ds_launch(home, root, "--context", "4096", work=work).config()) == "context 4096 is outside 8K to 1M",
          "negative: окно вне того, что читает модель, — отказ словами Strata")
    check(refused(lambda: ds_launch(home, root, work=TMP / "ds-broken", env={"FAKE_PACK_BROKEN": "1"}).config())
          == f"the pack in {TMP / 'ds-broken/pack'} is not complete: MISSING tensors.txt",
          "negative: движок говорит, что пак неполон, — отказ с его словами")
    picked = []
    keep = (strata_launch.DeepSeekLaunch.start, StrataLaunch.start)
    strata_launch.DeepSeekLaunch.start = lambda self: picked.append(type(self).__name__)
    StrataLaunch.start = lambda self: picked.append(type(self).__name__)
    try:
        strata_launch.main(["--strata-home", str(home), "22030", str(root / "set" / DS6[0]), "--family", "deepseek41"])
        strata_launch.main(["--strata-home", str(HOME), "22009", str(ROOT_M / FIRST)])
    finally:
        strata_launch.DeepSeekLaunch.start, StrataLaunch.start = keep
    check(picked == ["DeepSeekLaunch", "StrataLaunch"], "--family deepseek41 — запуск DeepSeek; без него — запуск Qwen, как раньше")


#: What a build's folder holds beside its .strata (#529), as the stand-in's bytes: the PLE tables and the Loop file are taken at the size
#: Strata pins (the stand-in pins these), the tokenizer's four files at their size and SHA-256.
Q4_LOOP = "Qwen4-35B-A3B-Loop.safetensors"
Q4_SIDE = {"Qwen4-35B-A3B-PLE-Q4.gguf": "GGUF ple q4", "Qwen4-35B-A3B-PLE-Q8_0.gguf": "GGUF ple q8_0", Q4_LOOP: "loop adapter"}
Q4_TOKENIZER = {"tokenizer.json": '{"model": {"type": "BPE"}}', "tokenizer_config.json": '{"eos_token": "<|im_end|>"}',
                "chat_template.jinja": "{% for m in messages %}{{ m.content }}{% endfor %}",
                "generation_config.json": '{"eos_token_id": [248046, 248044]}'}
#: Strata's Qwen4 family (strata_control/qwen4_family.py, v0.2.28), trimmed to the names a start reads and what they call: its tables
#: and functions as Strata has them, the pins of its files made the stand-in's.
Q4_FAMILY = r'''
from __future__ import annotations

from pathlib import Path

from strata_control import qwen4_fit

FAMILY = "qwen4-35b-a3b"
TAG = "qwen4-35b-a3b-"
ARCH = "qwen4exp_q4_lite"
SHAPE = "q4_lite"
COMPONENT = "strata-q4-lite"
GGUF_PROGRAM = "strata"
STRATA_PROGRAM = "strata-q4-lite"
QWEN4_STRATA_ENGINE_MIN = "0.1.74"
PROGRAM_BY_SOURCE_BACKEND = {("strata", "cuda"): STRATA_PROGRAM, ("strata", "hip"): STRATA_PROGRAM, ("strata", "metal"): GGUF_PROGRAM,
                             ("strata", "sycl"): STRATA_PROGRAM, ("gguf", "cuda"): GGUF_PROGRAM, ("gguf", "hip"): GGUF_PROGRAM,
                             ("gguf", "metal"): GGUF_PROGRAM, ("gguf", "sycl"): GGUF_PROGRAM}


def program_for(build=None, backend=None) -> str:
    src = "strata" if build in BUILDS else "gguf"
    return PROGRAM_BY_SOURCE_BACKEND.get((src, str(backend or "cuda").lower()), GGUF_PROGRAM)


def exe_reference(build=None, backend=None) -> str:
    from strata_control import engine_component as ec
    program = program_for(build, backend)
    return ec.program_reference(COMPONENT, "" if program == GGUF_PROGRAM else program)


def engine_has_program(components=None, program: str = STRATA_PROGRAM) -> bool | None:
    try:
        from strata_control import engine_component as ec, shape_engine
        have = shape_engine.installed(SHAPE, components)
        if not have:
            return None
        newest = have[-1]
        if not ec.program_path(newest.exe, program).is_file():
            return False
        if QWEN4_STRATA_ENGINE_MIN and ec._version_key(newest.version) < ec._version_key(QWEN4_STRATA_ENGINE_MIN):
            return False
        return True
    except Exception:
        return None


BUILDS = ("Compact", "Balanced", "Ultra")
DEFAULT_BUILD = "Compact"
PLE_KINDS = ("Q4", "Q8")
DEFAULT_PLE = "Q4"
MODEL_FILES = {"Compact": "Qwen4-35B-A3B-Compact.strata", "Balanced": "Qwen4-35B-A3B-Balanced.strata", "Ultra": "Qwen4-35B-A3B-Ultra.strata"}
PLE_FILES = {"Q4": "Qwen4-35B-A3B-PLE-Q4.gguf", "Q8": "Qwen4-35B-A3B-PLE-Q8_0.gguf"}
LOOP_FILE = "Qwen4-35B-A3B-Loop.safetensors"
LOOP_STEPS = 2
LOOP_CONFIG_KEY = "qwen4_loop"
LOOP_READY = {("strata", "cuda"): True, ("strata", "hip"): True, ("strata", "metal"): True,
              ("gguf", "cuda"): True, ("gguf", "hip"): False, ("gguf", "metal"): True}
GGUF_BUILDS = ("UD-Q4_K_XL", "UD-IQ4_XS", "UD-IQ3_XXS", "UD-Q5_K_XL", "UD-Q6_K_XL", "UD-Q8_K_XL")
ALL_BUILDS = BUILDS + GGUF_BUILDS


def loop_source(build) -> str:
    return "gguf" if build in GGUF_BUILDS else "strata"


def loop_ready(build, backend=None) -> bool:
    if build not in ALL_BUILDS:
        return False
    return bool(LOOP_READY.get((loop_source(build), str(backend or "cuda").lower()), False))


def loop_coda(build) -> str:
    return "compact" if str(build or "") == "Compact" else "universal"


def loop_engine_args(path, build=None, backend=None) -> list[str]:
    if not path:
        return []
    if loop_source(build) == "strata" and str(backend or "").strip().lower() != "metal":
        return [ENGINE_FILE_FLAGS["loop"], str(path), ENGINE_LOOP_STEPS_FLAG, str(LOOP_STEPS)]
    return [ENGINE_FILE_FLAGS["loop"], str(path), ENGINE_LOOP_STEPS_FLAG, str(LOOP_STEPS), ENGINE_LOOP_CODA_FLAG, loop_coda(build)]


TOKENIZER_FILE = "tokenizer.json"
CHAT_TEMPLATE_FILE = "chat_template.jinja"
TOKENIZER_DIR = "tokenizer"
TOKENIZER_FILES = @TOKENIZER_FILES@
TOKENIZER_PRE = "qwen35"
DEFAULT_CONTEXT = qwen4_fit.DEFAULT_CONTEXT
DEFAULT_EFFORT = "high"
EFFORT_CONFIG_KEY = "effort"
ENGINE_FILE_FLAGS = {"model": "--native", "ple": "--ple-gguf", "mtp": "--mtp", "vision": "--vision", "loop": "--loop-adapter"}
ENGINE_LOOP_STEPS_FLAG = "--loop-passes"
ENGINE_LOOP_CODA_FLAG = "--loop-coda"
LOOP_DIRECT_CONFIG_KEY = "loop_direct_t1"
STRATA_BUILD_FLAGS = {"model": "--model", "ple": "--ple-gguf", "ctx": "--max-ctx", "device": "--device", "mtp": "--mtp", "spec": "--spec",
                      "vision": "--vision", "loop": ENGINE_FILE_FLAGS["loop"], "loop_passes": ENGINE_LOOP_STEPS_FLAG, "parallel": "--parallel"}
STRATA_BUILD_FLAG_READY = {"model": True, "ple": True, "ctx": True, "device": True, "mtp": True, "vision": False, "loop": True,
                           "serve": True, "parallel": False}
STRATA_SPEC_ARGS = ["--spec", "2"]
KV_CHOICES = {"gguf": ["int8", "fp16", "k8v4", "fp8", "q4_0"], "strata": ["int8", "fp16", "k8v4", "fp8", "q4_0"]}
KV_DEFAULT = {"gguf": "int8", "strata": "int8"}
KV_READY = {("gguf", "fp16"): True, ("gguf", "int8"): True, ("gguf", "k8v4"): True, ("gguf", "q4_0"): True, ("gguf", "fp8"): True,
            ("strata", "fp16"): True, ("strata", "int8"): True, ("strata", "k8v4"): True, ("strata", "q4_0"): True, ("strata", "fp8"): True}
KV_BACKEND_CHOICES = {"metal": ["int8"]}
STRATA_KV_FLAG = "--kv"


def kv_flag_wanted(backend=None) -> bool:
    return str(backend or "").strip().lower() not in KV_BACKEND_CHOICES


def kv_ready(build, word) -> bool:
    return bool(KV_READY.get((loop_source(build), str(word or "").strip().lower()), False))


def kv_default(build) -> str:
    word = KV_DEFAULT[loop_source(build)]
    return word if kv_ready(build, word) else "fp16"


def strata_kv_flag_ready() -> bool:
    return any(KV_READY.get(("strata", k), False) for k in KV_CHOICES["strata"] if k != "fp16")


def strata_kv_args(kv, build=None, backend=None) -> list[str]:
    if not strata_kv_flag_ready() or not kv_flag_wanted(backend):
        return []
    word = str(kv or "").strip().lower()
    return [STRATA_KV_FLAG, word if kv_ready(build or DEFAULT_BUILD, word) else kv_default(build or DEFAULT_BUILD)]


FILES = @FILES@


def ple_file(ple: str = DEFAULT_PLE) -> str:
    try:
        return PLE_FILES[ple]
    except KeyError:
        raise KeyError(ple) from None


def size_of(name: str) -> int | None:
    got = FILES.get(name)
    return got[0] if got else None


def model_key(build: str = DEFAULT_BUILD) -> str:
    if build not in ALL_BUILDS:
        raise KeyError(build)
    return TAG + build.lower()


def build_of_model_name(model_name: str | None) -> str | None:
    low = str(model_name or "").lower()
    if low == FAMILY:
        return DEFAULT_BUILD
    for b in ALL_BUILDS:
        if low == TAG + b.lower():
            return b
    return None


def build_of_file(path) -> str | None:
    name = str(path or "").replace("\\", "/").rsplit("/", 1)[-1]
    for b, f in MODEL_FILES.items():
        if name == f:
            return b
    return None


def engine_args(model, *, ple=None, mtp=None, vision=None, loop=None, ctx=None, device=None, kv=None, backend=None) -> list[str]:
    f = STRATA_BUILD_FLAGS
    ready = STRATA_BUILD_FLAG_READY
    out = [f["model"], str(model)]
    if ple:
        out += [f["ple"], str(ple)]
    if ctx:
        out += [f["ctx"], str(qwen4_fit.clamp_context(None, ctx))]
    if device is not None:
        out += [f["device"], str(int(device))]
    out += strata_kv_args(kv, build_of_file(model), backend)
    if loop and ready["loop"]:
        out += loop_engine_args(loop, build_of_file(model), backend)
    if vision and ready["vision"]:
        out += [f["vision"], str(vision)]
    if mtp and ready["mtp"]:
        out += [f["mtp"], str(mtp), *STRATA_SPEC_ARGS]
    return out


def find_file(name: str, model, extra_dirs=()) -> Path | None:
    dirs = ([Path(model).parent] if model else []) + [Path(d) for d in extra_dirs]
    pin = size_of(name)
    for d in dirs:
        p = d / name
        try:
            if p.is_file() and (pin is None or p.stat().st_size == pin):
                return p
        except OSError:
            continue
    return None
'''.replace("@TOKENIZER_FILES@", repr({name: (len(text.encode()), hashlib.sha256(text.encode()).hexdigest())
                                       for name, text in Q4_TOKENIZER.items()})).replace(
    "@FILES@", repr({name: (len(text.encode()), "") for name, text in Q4_SIDE.items()}))
#: Its fit rules as far as a start's arguments meet them: the default window, and the most a .strata build takes on the engines released
#: (1M comes with the engine of ENGINE_FEATURE_MIN["context_1m"]).
Q4_FIT = '''
DEFAULT_CONTEXT = 131072
CONTEXTS = [8192, 32768, 65536, 131072, 262144, 524288, 1048576]
METAL_DENSE_BYTES = {"Compact": 3_600_000_000, "Balanced": 3_600_000_000, "Ultra": 5_700_000_000}
MAX_CONTEXT_STRATA = CONTEXTS[-2]
def clamp_context(build, ctx):
    return ctx if ctx is None else min(int(ctx), MAX_CONTEXT_STRATA)
'''
#: Where its packages are installed (strata_control/engine_component.py and shape_engine.py, v0.2.28): a package's manifest names its
#: component, version and program; the real reading checks much more of it, the server then every file's SHA-256 and the signature.
ENGINE_COMPONENT = r'''
import json
import os
import re
from pathlib import Path

ENV_DIR = "STRATA_COMPONENTS_DIR"
MANIFEST = "engine-component.json"
REFERENCE_PREFIX = "component:"
PROGRAM_SEP = "/"


class EngineComponent:
    def __init__(self, raw: dict, root: Path):
        self.id, self.version, self.entrypoint, self.root = raw["id"], raw["version"], raw["entrypoint"], root
        self.raw = raw

    @property
    def exe(self) -> Path:
        return self.root / self.entrypoint


def components_dir(environ=None) -> Path:
    environ = os.environ if environ is None else environ
    return Path(environ.get(ENV_DIR) or Path.home() / ".local/share/strata/components")


def engine_dir(root=None) -> Path:
    return (root or components_dir()) / "engine"


def _version_key(value: str) -> tuple:
    return tuple(int(part) if part.isdigit() else 0 for part in re.split(r"[.\-+]", value))


def scan(root=None, component_id="strata-engine"):
    try:
        entries = sorted(item for item in engine_dir(root).iterdir() if item.is_dir() and not item.name.startswith("."))
    except OSError:
        return [], []
    found = []
    for entry in entries:
        raw = json.loads((entry / MANIFEST).read_text())
        if raw.get("id") == component_id:
            found.append(EngineComponent(raw, entry))
    return found, []


def program_reference(component: str, program: str = "") -> str:
    return REFERENCE_PREFIX + component + (PROGRAM_SEP + program if program else "")


def program_path(exe: Path, program: str) -> Path:
    suffix = ".exe" if (os.name == "nt" or str(exe).lower().endswith(".exe")) else ""
    return Path(exe).parent / (program + suffix)
'''
SHAPE_ENGINE = '''
from pathlib import Path

from strata_control import engine_component as ec

DIR = "shapes"


def component_id(shape: str) -> str:
    return "strata-" + str(shape).replace("_", "-")


def shapes_dir(components=None) -> Path:
    return (Path(components) if components else ec.components_dir()) / DIR


def root(shape: str, components=None) -> Path:
    return shapes_dir(components) / shape


def installed(shape: str, components=None) -> list:
    found, _ = ec.scan(root(shape, components), component_id(shape))
    return sorted(found, key=lambda item: (ec._version_key(item.version), item.root.name))
'''
#: setup.py's tokenizer step for Qwen4 (qwen4_tokenizer_dir and qwen4_tokenizer_raw, v0.2.28): the four files found beside the build at
#: their pins, converted by Strata's tokenizer tool. Where the real one downloads a file it does not find (not for the person's own files,
#: `own`), this one notes it: a start must never come there.
Q4_SETUP = '''
import hashlib as _hashlib
import shutil as _shutil
import sys as _sys
from strata_control import qwen4_family
def qwen4_tokenizer_find(name, dirs):
    size, sha = qwen4_family.TOKENIZER_FILES[name]
    for d in dirs:
        p = _Path(d) / name
        try:
            if p.is_file() and p.stat().st_size == size and _hashlib.sha256(p.read_bytes()).hexdigest() == sha:
                return p
        except OSError:
            continue
    return None
def qwen4_tokenizer_raw(model, out, folder=None, data=None, own=False):
    out = _Path(out)
    raw = out.parent / (qwen4_family.TOKENIZER_DIR + "-hf")
    near = [d for d in (raw, _Path(model).parent / qwen4_family.TOKENIZER_DIR if model else None, _Path(model).parent if model else None,
                        _Path(folder) / qwen4_family.TOKENIZER_DIR if folder else None,
                        _Path(data) / "models" / qwen4_family.FAMILY / qwen4_family.TOKENIZER_DIR if data else None) if d is not None]
    got = {}
    for name in qwen4_family.TOKENIZER_FILES:
        p = qwen4_tokenizer_find(name, near)
        if p is None and not own:
            _note("download " + name)
        if p is None:
            return None
        got[name] = p
    return got
def qwen4_tokenizer_dir(model, out, engine, folder=None, data=None, own=False):
    out = _Path(out)
    if (out / "vocab.json").is_file() and (out / qwen4_family.CHAT_TEMPLATE_FILE).is_file():
        return out
    raw = out.parent / (qwen4_family.TOKENIZER_DIR + "-hf")
    got = qwen4_tokenizer_raw(model, out, folder, data, own)
    if got is None:
        return None
    raw.mkdir(parents=True, exist_ok=True)
    for name, p in got.items():
        if p.parent != raw:
            _shutil.copyfile(p, raw / name)
    if str(_ROOT / "tools") not in _sys.path:
        _sys.path.insert(0, str(_ROOT / "tools"))
    import strata_tokenizer
    strata_tokenizer.extract_hf(raw, out.parent, pre=qwen4_family.TOKENIZER_PRE)
    return out if (out / "vocab.json").is_file() else None
'''
#: Strata's tokenizer tool (tools/strata_tokenizer.py), stood in for: its vocab.json says what it was made of.
STRATA_TOKENIZER = '''
import json
from pathlib import Path
def extract_hf(raw, out, pre=None):
    tok = Path(out) / "tokenizer"
    tok.mkdir(parents=True, exist_ok=True)
    (tok / "vocab.json").write_text(json.dumps({"pre": pre, "from": sorted(p.name for p in Path(raw).iterdir())}))
    (tok / "chat_template.jinja").write_text((Path(raw) / "chat_template.jinja").read_text())
'''


def q4_home(name, version="0.1.74", programs=("strata", "strata-q4-lite"), setup=SETUP + Q4_SETUP, qwen4=Q4_FAMILY,
            tool=STRATA_TOKENIZER, features=None):
    """A Strata of v0.2.26 or newer as the package strata installs it (#544): its Terminal in <version>/terminal, and the package of
    strata-q4-lite, the program of Qwen4, in <version>/components/shapes/q4_lite/engine/ — none when `version` is None. `qwen4` None:
    its strata_control knows no Qwen4, as a Strata before 0.2.26."""
    folder = TMP / name
    files = {"terminal/setup.py": setup, "terminal/serve/server.py": "", "terminal/strata_control/__init__.py": "",
             "terminal/strata_control/acquisition.py": "", "terminal/tools/strata_tokenizer.py": tool}
    if qwen4 is not None:
        files.update({"terminal/strata_control/qwen4_family.py": qwen4, "terminal/strata_control/qwen4_fit.py": Q4_FIT,
                      "terminal/strata_control/shape_engine.py": SHAPE_ENGINE,
                      "terminal/strata_control/engine_component.py": ENGINE_COMPONENT})
    if version is not None:
        package = f"components/shapes/q4_lite/engine/{version}-linux-x64-cuda"
        manifest = {"id": "strata-q4-lite", "version": version, "entrypoint": "strata", "shape": "q4_lite"}
        if features is not None:
            manifest["features"] = features
        files[f"{package}/engine-component.json"] = json.dumps(manifest)
        files.update({f"{package}/{program}": "ELF" for program in programs})
    for rel, text in files.items():
        (folder / rel).parent.mkdir(parents=True, exist_ok=True)
        (folder / rel).write_text(text)
    return folder / "terminal"


def q4_build(library, build="Compact", ple="Qwen4-35B-A3B-PLE-Q4.gguf", loop=True, tokenizer=True):
    """A build's own folder as the library keeps it (#529): the .strata and, beside it, the PLE table, the Loop file and tokenizer/."""
    folder = TMP / library / "Qwen4-35B-A3B-Strata/strata-engine" / build.lower()
    (folder / "tokenizer").mkdir(parents=True, exist_ok=True)
    model = folder / f"Qwen4-35B-A3B-{build}.strata"
    model.write_text("STRATA v1.2")
    for name in (ple, Q4_LOOP if loop else None):
        if name:
            (folder / name).write_text(Q4_SIDE[name])
    for name, text in (Q4_TOKENIZER.items() if tokenizer else ()):
        (folder / "tokenizer" / name).write_text(text)
    return model


def q4_afresh():
    """Strata's own package (strata_control) and its tokenizer tool read again from the next home: Python keeps a module it has
    imported, a start reads one Strata in its life, and each stand-in home here is a Strata of its own."""
    for name in [name for name in sys.modules if name.split(".")[0] in ("strata_control", "strata_tokenizer")]:
        del sys.modules[name]
    sys.path[:] = [entry for entry in sys.path if not (entry.startswith(str(TMP)) and entry.endswith("tools"))]


def q4_launch(home, model_path, *extra, env=None, clock=None):
    """`clock`: the moments the start reads, in order, where it measures how long Strata's conversion took."""
    q4_afresh()
    args = StrataLaunch.parser().parse_args(["--strata-home", str(home), "22009", str(model_path), "--family", "qwen4", *extra])
    moments = iter(clock or [])
    return strata_launch.Qwen4Launch(args, env={"PATH": os.environ.get("PATH", ""), **(env or {})}, meminfo=NO_MEMINFO,
                                     **({"clock": lambda: next(moments)} if clock else {}))


def q4_main(words):
    """main() of the launcher with its exec caught: the exit code, the lines it wrote to the cell's log, and whether it went on to
    become the server."""
    def no_exec(path, argv, env):
        raise Exec(path)

    q4_afresh()
    err = io.StringIO()
    keep, cwd = os.execve, os.getcwd()
    os.execve = no_exec
    try:
        with contextlib.redirect_stderr(err):
            code = strata_launch.main(words)
    except Exec:
        code = "exec"
    finally:
        os.execve = keep
        os.chdir(cwd)
    return code, err.getvalue().splitlines()


def section_qwen4():
    print("Qwen4-35B-A3B на strata-q4-lite, программе Qwen4 (эпик #527):")
    home = q4_home("q4-v0.2.28")
    model = q4_build("q4-library")
    folder = model.parent
    work = TMP / "q4-work"
    cached = q4_launch(home, model, "--work", str(work), "--conversation-cache-mib", "0")
    check(json.loads(cached.config().read_text())["args"][-2:] == ["--conversation-cache-mib", "0"],
          "явный ноль отключает кэш разговоров в движке")
    cfg = json.loads(q4_launch(home, model, "--loop", "on", "--name", "qwen4-cell", "--work", str(work)).config().read_text())
    check(cfg["model_name"] == "qwen4-35b-a3b-compact",
          "Loop включён — model_name равен ключу сборки Strata (qwen4_family.model_key): сервер узнаёт сборку по нему, а с другим именем "
          f"молча снимает флаги Loop (Strata #8403) (получено {cfg['model_name']!r})")
    check(cfg.get("aliases") == ["qwen4-cell"],
          "имя ячейки — псевдоним, на который сервер тоже отвечает (aliases, Strata #297), а не model_name")
    check(cfg["args"] == ["--model", str(model), "--ple-gguf", str(folder / "Qwen4-35B-A3B-PLE-Q4.gguf"), "--max-ctx", "131072",
                          "--kv", "int8", "--loop-adapter", str(folder / Q4_LOOP), "--loop-passes", "2"],
          "аргументы программы — qwen4_family.engine_args самой Strata: сборка, таблица PLE рядом с ней, окно Strata по умолчанию 131072, "
          f"KV int8, файл Loop и два прохода (получено {cfg['args']})")
    check(cfg.get("qwen4_loop") == str(folder / Q4_LOOP) and cfg.get("loop_direct_t1") is True,
          "файл Loop — в ключе qwen4_loop, и loop_direct_t1 включён: так пишет setup Strata, и сервер сам обходит Loop при Effort Off")
    check((cfg["exe"], cfg["arch"], cfg["cwd"], cfg["tokenizer"], cfg["log"], cfg["port"], cfg["gpu"], cfg["lib_dirs"], cfg["drafting"],
           cfg["effort"], cfg["thinking"])
          == ("component:strata-q4-lite/strata-q4-lite", "qwen4exp_q4_lite", str(home), str(work / "tokenizer"), str(work / "engine.log"),
              22009, 0, [], "off", "high", "on"),
          "программа — strata-q4-lite из компонентов версии (ссылка, которую сервер раскрывает сам), вид qwen4exp_q4_lite, токенизатор и "
          "журнал в рабочей папке ячейки, черновика нет, усилие — умолчание Strata: так setup пишет конфиг сборки .strata")
    check(json.loads((work / "tokenizer/vocab.json").read_text()) == {"pre": "qwen35", "from": sorted(Q4_TOKENIZER)},
          "токенизатор сделан шагом setup Strata (qwen4_tokenizer_dir) из четырёх файлов tokenizer/ рядом со сборкой")
    check(not (home / "runs.txt").exists(),
          "запуск ничего не качает: файл токенизатора, которого нет рядом со сборкой, Strata не ищет в своих источниках (own)")
    import inspect

    def reads(*classes):
        body = "".join(inspect.getsource(kind) for kind in classes)
        return ({"qwen4_family": set(re.findall(r"\bfamily\.([A-Za-z_]\w*)", body)) | set(re.findall(r"self\.qwen4\(\)\.([A-Za-z_]\w*)", body)),
                 "shape_engine": set(re.findall(r"self\.shape_engine\.([A-Za-z_]\w*)", body)),
                 "engine_component": set(re.findall(r"self\.engine_component\.([A-Za-z_]\w*)", body))},
                set(re.findall(r"(?:self\.strata\(\)|self\.setup)\.(qwen4_\w+)", body)))

    read, setup_read = reads(strata_launch.Qwen4Launch, strata_launch.Qwen4Route)
    needed = strata_launch.Qwen4Launch.NEED
    check(all(read[module] and read[module] <= set(needed[module]) for module in needed)
          and setup_read == set(strata_launch.Qwen4Launch.SETUP_NEEDS),
          "каждое имя Strata, которое читает запуск Qwen4, проверено заранее (NEED, SETUP_NEEDS): Strata без него получает отказ по имени, "
          f"а не AttributeError посреди запуска (читает {read})")
    main = strata_launch.Qwen4MainRoute
    main_read, main_setup = reads(main)
    check(main_read["qwen4_family"] and main_read["qwen4_family"] <= set(needed["qwen4_family"]) | set(main.NEED)
          and main_read["qwen4_family"] & set(main.NEED) == set(main.NEED)
          and main_setup == set(main.SETUP_NEEDS) and not main_read["shape_engine"] and not main_read["engine_component"],
          "и путь главного движка (v0.2.32 и новее): каждое имя, которое он читает сверх NEED, — в его NEED и SETUP_NEEDS, и ни одного "
          f"лишнего (читает {main_read['qwen4_family']}, {main_setup})")
    package = (ROOT / "engines/strata/engine.toml").read_text(encoding="utf-8")
    check(f"it came with {strata_launch.Qwen4Launch.FIRST}" in package and 'pathlib.Path("../components")' in package,
          "версия, которую просит отказ, — та, с которой программа пришла, по словам шага пакета strata (#544), а папка компонентов — "
          "та, куда шаг её ставит: components/ рядом с Терминалом версии")

    seen = {}
    keep, cwd = os.execve, os.getcwd()
    os.execve = lambda path, argv, env: seen.update(path=path, argv=argv, env=env)
    try:
        q4_launch(home, model, "--work", str(TMP / "q4-exec"), env={"MARK": "1"}).start()
    finally:
        os.execve = keep
        os.chdir(cwd)
    check(seen.get("argv", [])[1:] == [str(home / "serve/server.py"), "--engine", "strata", "--config", str(TMP / "q4-exec/strata.json"),
                                       "--host", "127.0.0.1", "--port", "22009"]
          and seen.get("env", {}).get("STRATA_COMPONENTS_DIR") == str(home.parent / "components") and seen.get("env", {}).get("MARK") == "1",
          "процесс ячейки становится тем же сервером Strata, с окружением ячейки и папкой компонентов версии в STRATA_COMPONENTS_DIR: "
          "там сервер находит strata-q4-lite и проверяет его")

    plain = q4_build("q4-loop-off", loop=False)
    cfg = json.loads(q4_launch(home, plain, "--work", str(TMP / "q4-off")).config().read_text())
    check(not any(key in cfg for key in ("qwen4_loop", "loop_direct_t1", "aliases")) and "--loop-adapter" not in cfg["args"]
          and cfg["model_name"] == "qwen4-35b-a3b-compact",
          "negative: Loop по умолчанию выключен — ни ключа, ни флагов Loop, и файл Loop не нужен; без имени ячейки нет и псевдонима")
    check("parallel" not in cfg,
          "negative: старт не сказал число запросов — ключа parallel нет, и Strata выбирает его сама, как до #580")
    told = json.loads(q4_launch(home, plain, "--context", "32768", "--work", str(TMP / "q4-par"),
                                env={"CARAVAN_STRATA_PARALLEL": "16"}).config().read_text())
    check(told.get("parallel") == 16 and "--parallel" not in told["args"],
          "старт сказал 16 запросов (#580) — конфиг несёт parallel 16: сервер Strata берёт его вместо своего правила, и сборка держит "
          f"столько, сколько посчитала цифра карты контроллера; флаг программе пишет сам сервер (получено {told.get('parallel')!r})")
    balanced = q4_build("q4-balanced", build="Balanced", ple="Qwen4-35B-A3B-PLE-Q8_0.gguf")
    cfg = json.loads(q4_launch(home, balanced, "--loop", "on", "--context", "32768", "--kv", "q4_0", "--work", str(TMP / "q4-bal"),
                               env={"CUDA_VISIBLE_DEVICES": "1"}).config().read_text())
    check(cfg["model_name"] == "qwen4-35b-a3b-balanced" and cfg["gpu"] == 1
          and cfg["args"] == ["--model", str(balanced), "--ple-gguf", str(balanced.parent / "Qwen4-35B-A3B-PLE-Q8_0.gguf"), "--max-ctx",
                              "32768", "--kv", "q4_0", "--loop-adapter", str(balanced.parent / Q4_LOOP), "--loop-passes", "2"],
          f"Balanced — свой ключ сборки, таблица PLE Q8_0, окно и KV ячейки, карта из её окружения (получено {cfg['args']})")

    print("  отказы Qwen4 — до старта, одной строкой:")
    install = "install Strata v0.2.26 or newer on /engines"
    bare = q4_home("q4-without-program", version=None)
    said = refused(lambda: q4_launch(bare, model, "--loop", "on", "--work", str(TMP / "q4-r1")).config())
    check(said == f"this Strata has no strata-q4-lite, the program of Qwen4-35B-A3B, in {bare.parent / 'components'}: {install} "
                  f"(a version installed without it: remove it there and install it again)"
          and not (TMP / "q4-r1/strata.json").exists(),
          f"сборка .strata на версии без программы Qwen4 (v0.2.28, поставленная до #544) — отказ словами до старта: чего нет, где и что "
          f"сделать на /engines (получено {said!r})")
    code, lines = q4_main(["--strata-home", str(bare), "22009", str(model), "--family", "qwen4", "--work", str(TMP / "q4-r1b")])
    check(code == 1 and lines == [f"strata: {said}"],
          f"этот отказ — одна строка в журнале ячейки и код 1, сервер не запущен: строку доска и покажет причиной (получено {code}, {lines})")
    gguf_only = q4_home("q4-gguf-program-only", programs=("strata",))
    check(refused(lambda: q4_launch(gguf_only, model, "--work", str(TMP / "q4-r2")).config())
          == f"this Strata has no strata-q4-lite, the program of Qwen4-35B-A3B, in {gguf_only.parent / 'components'}: {install} "
             f"(a version installed without it: remove it there and install it again)",
          "negative: в пакете компонента только программа strata (сборки GGUF) — для .strata тот же отказ")
    old = q4_home("q4-program-0.1.73", version="0.1.73")
    check(refused(lambda: q4_launch(old, model, "--work", str(TMP / "q4-r3")).config())
          == f"strata-q4-lite 0.1.73 in {old.parent / 'components'} is older than 0.1.74, the first that runs Qwen4-35B-A3B's .strata builds: "
             f"{install}",
          "negative: программа старше 0.1.74 (QWEN4_STRATA_ENGINE_MIN) — отказ с её версией")
    before = q4_home("q4-before-0.2.26", setup=SETUP, qwen4=None)
    check(refused(lambda: q4_launch(before, model, "--work", str(TMP / "q4-r4")).config())
          == "this Strata has no strata_control.qwen4_family: Qwen4-35B-A3B needs Strata v0.2.26 or newer — install it on /engines",
          "negative: Strata до v0.2.26 Qwen4 не знает — отказ с именем того, чего нет")
    unnamed = q4_home("q4-no-rule", qwen4=Q4_FAMILY.replace("def engine_has_program", "def engine_has_program_was"))
    check(refused(lambda: q4_launch(unnamed, model, "--work", str(TMP / "q4-r5")).config())
          == "this Strata has no qwen4_family.engine_has_program: Qwen4-35B-A3B needs Strata v0.2.26 or newer — install it on /engines",
          "negative: Strata переименовала правило — отказ по имени, которого нет, а не трассировка посреди запуска")
    stepless = q4_home("q4-no-step", setup=SETUP + Q4_SETUP.replace("def qwen4_tokenizer_dir", "def qwen4_tokenizer_was"))
    check(refused(lambda: q4_launch(stepless, model, "--work", str(TMP / "q4-r6")).config())
          == "this Strata has no setup.qwen4_tokenizer_dir: Qwen4-35B-A3B needs Strata v0.2.26 or newer — install it on /engines",
          "negative: в setup.py нет шага токенизатора — отказ с его именем")
    check(refused(lambda: q4_launch(home, folder / "Qwen4-35B-A3B-Ultra.strata", "--work", str(TMP / "q4-r7")).config())
          == f"the model's file is not here: {folder / 'Qwen4-35B-A3B-Ultra.strata'}",
          "negative: файла сборки нет — отказ с его путём")
    unsloth = folder / "Qwen4-35B-A3B-UD-Q4_K_XL-00001-of-00002.gguf"
    unsloth.write_text("GGUF")
    check(refused(lambda: q4_launch(home, unsloth, "--work", str(TMP / "q4-r8")).config())
          == "Strata does not know the file Qwen4-35B-A3B-UD-Q4_K_XL-00001-of-00002.gguf: it runs Qwen4-35B-A3B's .strata builds by their "
             "names (Qwen4-35B-A3B-Compact.strata, Qwen4-35B-A3B-Balanced.strata, Qwen4-35B-A3B-Ultra.strata)",
          "negative: GGUF Unsloth — не сборка .strata: отказ по имени, программа strata-q4-lite его не запускает")
    no_ple = q4_build("q4-no-ple", ple=None)
    said_ple = (f"the PLE table of Qwen4-35B-A3B-Compact.strata is not beside it: {no_ple.parent} has no Qwen4-35B-A3B-PLE-Q4.gguf or "
                f"Qwen4-35B-A3B-PLE-Q8_0.gguf of its pinned size — download the build's files on /hf")
    check(refused(lambda: q4_launch(home, no_ple, "--work", str(TMP / "q4-r9")).config()) == said_ple,
          "negative: рядом со сборкой нет таблицы PLE — отказ с папкой и именами файлов")
    (no_ple.parent / "Qwen4-35B-A3B-PLE-Q4.gguf").write_text(Q4_SIDE["Qwen4-35B-A3B-PLE-Q4.gguf"][:-1])
    check(refused(lambda: q4_launch(home, no_ple, "--work", str(TMP / "q4-r10")).config()) == said_ple,
          "boundary: таблица PLE на байт короче закреплённого размера (не докачана) — не взята, тот же отказ")
    check(refused(lambda: q4_launch(home, plain, "--loop", "on", "--work", str(TMP / "q4-r11")).config())
          == f"the Loop file of Qwen4-35B-A3B-Compact.strata is not beside it: {plain.parent} has no {Q4_LOOP} of its pinned size — download "
             f"the build's files on /hf, or start the cell with Loop off",
          "negative: Loop включён, а файла Loop рядом со сборкой нет — отказ, а не старт без Loop")
    loopless = q4_home("q4-loop-not-ready", qwen4=Q4_FAMILY.replace('LOOP_READY = {("strata", "cuda"): True',
                                                                    'LOOP_READY = {("strata", "cuda"): False'))
    check(refused(lambda: q4_launch(loopless, model, "--loop", "on", "--work", str(TMP / "q4-r12")).config())
          == "this Strata does not run Loop for Qwen4-35B-A3B Compact on an NVIDIA card: start the cell with Loop off",
          "negative: таблица Strata говорит, что Loop этой сборки на NVIDIA ещё не готов, — отказ: молча без Loop сервер запустил бы "
          "не то, что просила ячейка")
    tokenless = q4_build("q4-no-tokenizer")
    (tokenless.parent / "tokenizer/tokenizer.json").unlink()
    check(refused(lambda: q4_launch(home, tokenless, "--work", str(TMP / "q4-r13")).config())
          == f"Strata finds no tokenizer for Qwen4-35B-A3B-Compact.strata in {tokenless.parent / 'tokenizer'}: it needs tokenizer.json, "
             f"tokenizer_config.json, chat_template.jinja, generation_config.json there, at the sizes and SHA-256 Strata pins — download the "
             f"build's files on /hf",
          "negative: рядом со сборкой нет tokenizer.json — отказ с папкой и списком файлов")
    check(not (home / "runs.txt").exists(), "negative: и за ним Strata в сеть не идёт: запуск ничего не качает")
    broken = q4_home("q4-tool-fails", tool="def extract_hf(raw, out, pre=None):\n    raise ValueError('tokenizer.json: no model section')\n")
    check(refused(lambda: q4_launch(broken, model, "--work", str(TMP / "q4-r14")).config())
          == "Strata cannot make the tokenizer of Qwen4-35B-A3B-Compact.strata: tokenizer.json: no model section",
          "negative: инструмент Strata упал на токенизаторе — отказ одной строкой с его словами, а не трассировка")
    check(refused(lambda: q4_launch(home, model, "--vram-reserve-mib", "4096", "--work", str(TMP / "q4-r15")).config())
          == "the caravan does not hand strata-q4-lite a VRAM reserve yet: the cell asks for 4096 MiB — start it with none",
          "negative: запас видеопамяти ячейки engine_args Strata не передаёт — отказ, а не запас, молча потерянный")
    for word in ("lots", "0", "-2", "²"):
        check(refused(lambda: q4_launch(home, plain, "--work", str(TMP / "q4-r17"), env={"CARAVAN_STRATA_PARALLEL": word}).config())
              == f"CARAVAN_STRATA_PARALLEL={word} is no count of requests: the controller tells 1 or more"
              and not (TMP / "q4-r17/strata.json").exists(),
              f"negative: старт сказал {word!r} вместо числа запросов — отказ по имени переменной до конфига, а не сервер со своим числом")
    draft = ROOT_M / "mtp-q2_0.gguf"
    check(refused(lambda: q4_launch(home, model, "--mtp", str(draft), "--work", str(TMP / "q4-r16")).config())
          == f"the caravan does not hand Qwen4-35B-A3B a draft layer yet: the cell names {draft} — start it with none",
          "negative: слой черновика Flash-Next у сборки Qwen4 — отказ, а не черновик, молча пропущенный")
    code, lines = q4_main(["--strata-home", str(HOME), "22009", str(ROOT_M / FIRST), "--loop", "on"])
    check(code == 2 and lines == ["strata: Loop is Qwen4-35B-A3B's (--family qwen4): --family qwen has none"],
          f"negative: --loop on у Flash-Next — код 2 до чтения Strata, а не Loop, молча пропущенный (получено {code}, {lines})")
    picked = []
    keep = strata_launch.Qwen4Launch.start
    strata_launch.Qwen4Launch.start = lambda self: picked.append(type(self).__name__)
    try:
        q4_main(["--strata-home", str(home), "22009", str(model), "--family", "qwen4", "--loop", "on"])
    finally:
        strata_launch.Qwen4Launch.start = keep
    check(picked == ["Qwen4Launch"], "--family qwen4 — запуск Qwen4")
    q4_afresh()


#: Strata v0.2.33's Qwen4 family, as far as a start reads it (strata_control/qwen4_family.py): ONE ENGINE (release 0.2.32, owner of
#: Strata 2026-12-14) — on an NVIDIA card every .strata build runs on the main `strata`, from its dense half converted once to a GGUF; the
#: package of that card holds no strata-q4-lite. Appended to v0.2.28's: a later definition takes the place of the one before it, as the
#: names v0.2.33 changed did.
Q4_MAIN_FAMILY = Q4_FAMILY + r'''

PROGRAM_BY_SOURCE_BACKEND[("strata", "cuda")] = GGUF_PROGRAM
Q4LITE_BACKENDS = ("hip",)
QWEN4_ON_MAIN_ENV = "STRATA_QWEN4_ON_MAIN"
MAIN_BACKENDS = ("cuda", "hip", "sycl")
MAIN_SUBDIR = "main"
METAL_PROFILE_FILE = "profile.bin"
MAIN_ENV = {"STRATA_PREFILL_CPU_SHARE": "auto"}
MAIN_RUN_ARGS = ["--ple-io", "direct", "--expert-cache", "auto", "--kv-grow", "--prefill", "4096"]
MAIN_SPEC_ARGS = ["--spec", "2"]
MAIN_DISK_HEADROOM_BYTES = 5_000_000_000
MAIN_PACK_OVERHEAD_BYTES = 100_000_000
MAIN_MTP_RT_BYTES = 120_000_000
MAIN_VISION_MMPROJ_BYTES = 902_822_144
ENGINE_CAPABILITY_FLAGS = {"strata_on_main": "strata_on_main"}
GGUF_BUILD = "UD-Q4_K_XL"


def has_q4lite(backend=None) -> bool:
    return str(backend or "cuda").strip().lower() in Q4LITE_BACKENDS


def uses_main_converter(build=None, backend=None, *, env=None, components=None, parallel=1, **old_rule) -> bool:
    if build not in BUILDS:
        return False
    be = str(backend or "cuda").strip().lower()
    if be not in MAIN_BACKENDS:
        return False
    return not has_q4lite(be) or str((env or {}).get(QWEN4_ON_MAIN_ENV) or "") == "1"


def program_for(build=None, backend=None, *, env=None, components=None, parallel=1, **old_rule) -> str:
    if uses_main_converter(build, backend, env=env, components=components, parallel=parallel):
        return GGUF_PROGRAM
    src = "strata" if build in BUILDS else "gguf"
    return PROGRAM_BY_SOURCE_BACKEND.get((src, str(backend or "cuda").lower()), GGUF_PROGRAM)


def exe_reference(build=None, backend=None, *, env=None, components=None, parallel=1) -> str:
    from strata_control import engine_component as ec
    program = program_for(build, backend, env=env, components=components, parallel=parallel)
    return ec.program_reference(COMPONENT, "" if program == GGUF_PROGRAM else program)


def engine_declares(flag, components=None) -> bool:
    from strata_control import shape_engine
    have = shape_engine.installed(SHAPE, components)
    return bool(have) and flag in [str(x) for x in have[-1].raw.get("features") or []]


def tier_engine_ready(build=None, backend=None, components=None, *, env=None):
    if build not in BUILDS:
        return None
    be = str(backend or "cuda").strip().lower()
    if not uses_main_converter(build, be, env=env, components=components):
        return engine_has_program(components)
    from strata_control import shape_engine
    if not shape_engine.installed(SHAPE, components):
        return None
    return engine_declares(ENGINE_CAPABILITY_FLAGS["strata_on_main"], components)


def loop_ready(build, backend=None, *, env=None, components=None) -> bool:
    if build not in ALL_BUILDS:
        return False
    be = str(backend or "cuda").lower()
    if uses_main_converter(build, be, env=env, components=components):
        return bool(LOOP_READY.get(("gguf", be), False))
    return bool(LOOP_READY.get((loop_source(build), be), False))


def loop_engine_args(path, build=None, backend=None, *, env=None, components=None) -> list[str]:
    if not path:
        return []
    be = str(backend or "").strip().lower()
    if loop_source(build) == "strata" and be != "metal" and not uses_main_converter(build, be or "cuda", env=env, components=components):
        return [ENGINE_FILE_FLAGS["loop"], str(path), ENGINE_LOOP_STEPS_FLAG, str(LOOP_STEPS)]
    return [ENGINE_FILE_FLAGS["loop"], str(path), ENGINE_LOOP_STEPS_FLAG, str(LOOP_STEPS), ENGINE_LOOP_CODA_FLAG, loop_coda(build)]


def main_paths(models_folder, build: str) -> dict:
    d = Path(models_folder) / MAIN_SUBDIR / build.lower()
    return {"dir": d, "hf": d / "hf", "gguf": d / (build + ".gguf"), "pack": d / "pack", "profile": d / METAL_PROFILE_FILE,
            "mtp_dir": d / "mtp", "mtp_rt": d / "mtp" / "rt", "vision_dir": d / "vision", "mmproj": d / "vision" / "mmproj.gguf"}


def main_disk_need_bytes(build: str, *, mtp: bool = True, vision: bool = True) -> int:
    dense = qwen4_fit.METAL_DENSE_BYTES.get(build, qwen4_fit.METAL_DENSE_BYTES[DEFAULT_BUILD])
    return int(dense + MAIN_PACK_OVERHEAD_BYTES + (MAIN_MTP_RT_BYTES if mtp else 0) + (MAIN_VISION_MMPROJ_BYTES if vision else 0))


def main_disk_check(models_folder, build, *, mtp=True, vision=True, free_bytes=None, backend=None):
    need = main_disk_need_bytes(build, mtp=mtp, vision=vision)
    required = need + MAIN_DISK_HEADROOM_BYTES
    if free_bytes is None:
        said = Path(__file__).resolve().parents[1] / "free_bytes.txt"     # the stand-in's disk: what the real one asks shutil.disk_usage
        free_bytes = int(said.read_text()) if said.is_file() else 10 ** 13
    if int(free_bytes) < required:
        return False, (f"Not enough free disk space to prepare {build} for the main strata engine "
                       f"(need {required / 1e9:.1f} GB including 5 GB headroom, {free_bytes / 1e9:.1f} GB free); "
                       + (f"staying on {STRATA_PROGRAM}." if has_q4lite(backend) else "free some disk space and run it again."))
    return True, None


def main_engine_args(paths, ple, *, ctx=None, kv=None, vision=False, loop=None, build=None, backend=None, mtp_rt=None, spec_k=None):
    be = str(backend or "cuda").strip().lower()
    out = ["--pack", str(paths["pack"]), "--native", str(paths["gguf"]), "--native-dense-gguf", str(paths["gguf"]),
           "--ple-gguf", str(ple), "--expert-profile", str(paths["profile"]), *MAIN_RUN_ARGS]
    if kv_flag_wanted(be):
        word = str(kv or "").strip().lower()
        out += ["--kv", word if kv_ready(GGUF_BUILD, word) else kv_default(GGUF_BUILD)]
    if loop:
        out += loop_engine_args(loop, build, be, env={QWEN4_ON_MAIN_ENV: "1"})
    if vision:
        out += ["--vision"]
    out += list(MAIN_SPEC_ARGS)
    if ctx:
        out += ["--max-context", str(int(ctx))]
    return out
'''
#: setup.py's preparation of a .strata build for the main engine (qwen4_main_prepare, v0.2.33), stood in for: the free-disk check
#: before anything is converted, then each step only when its output is not current (the real one: the GGUF's stamp names the .strata's
#: size and digest, the pack has its mark). The GGUF is written sparse at Strata's own size, so the start's account of what it wrote
#: reads gigabytes without writing them. Each conversion is noted in conversions.txt; a pip install of zstandard would be noted in
#: runs.txt, as a download is.
Q4_MAIN_SETUP = Q4_SETUP + '''
from strata_control import qwen4_fit
def qwen4_ensure_zstd():
    try:
        import zstandard  # noqa: F401
    except ImportError:
        _note("pip zstandard")
def _made(word):
    with open(_ROOT / "conversions.txt", "a") as made:
        made.write(word + "\\n")
def qwen4_main_prepare(paths, strata, ple, tok, mtp_strata=None, vision_strata=None, *, build=None, free_bytes=None):
    tier = build or qwen4_family.build_of_file(strata) or qwen4_family.DEFAULT_BUILD
    gguf, stamp = paths["gguf"], paths["gguf"].with_name(paths["gguf"].name + ".source")
    def current():
        return (gguf.is_file() and stamp.is_file() and stamp.read_text() == _Path(strata).read_text()
                and gguf.stat().st_mtime >= _Path(ple).stat().st_mtime)
    if not current():
        ok, said = qwen4_family.main_disk_check(paths["dir"].parent.parent, tier, mtp=mtp_strata is not None,
                                                vision=vision_strata is not None, free_bytes=free_bytes)
        if not ok:
            print("  [!]  " + said)
            return {"ok": False, "reason": "disk", "message": said, "mtp_ok": False, "vision_ok": False}
    paths["dir"].mkdir(parents=True, exist_ok=True)
    qwen4_ensure_zstd()
    paths["hf"].mkdir(parents=True, exist_ok=True)
    for name, p in tok.items():
        if not (paths["hf"] / name).is_file():
            _shutil.copyfile(p, paths["hf"] / name)
    if not current():
        print("  Converting the model for the main engine (about 30 seconds, one time) ...")
        _made("gguf " + tier)
        if (_ROOT / "converter-fails.txt").is_file():
            print("\\n  [X]  command failed (exit 1): python")
            raise SystemExit(1)
        with open(gguf, "wb") as dense:
            dense.truncate(qwen4_fit.METAL_DENSE_BYTES[tier])
        stamp.write_text(_Path(strata).read_text())
    pack = paths["pack"]
    if not ((pack / "native_experts.txt").is_file() and (pack / "tokenizer" / "vocab.json").is_file()):
        _made("pack " + tier)
        (pack / "tokenizer").mkdir(parents=True, exist_ok=True)
        (pack / "native_experts.txt").write_text("q4s v6")
        (pack / "tokenizer" / "vocab.json").write_text(_json.dumps({"from": sorted(tok)}))
    if not paths["profile"].is_file():
        paths["profile"].write_text("STRP")
    return {"ok": True, "reason": None, "message": None, "mtp_ok": False, "vision_ok": False}
'''


#: Strata v0.2.30 and v0.2.31 as the launcher sees them (tags 68d642d and 53f5815): the Qwen4 of v0.2.28 (Q4_FAMILY) and the first names of
#: the main route — its rule uses_main_converter, main_paths, main_engine_args, MAIN_ENV; qwen4_main_prepare in setup.py — but no
#: tier_engine_ready, which came with the ONE ENGINE of v0.2.32. Their rule goes by the card's size: here it answers what it answers for a
#: build the card cannot hold (Ultra on an RTX 5090), yes, and writes down that it was asked. Their main route is not the caravan's.
Q4_V031_FAMILY = Q4_FAMILY + r'''

QWEN4_ON_MAIN_ENV = "STRATA_QWEN4_ON_MAIN"
MAIN_ENV = {"STRATA_PREFILL_CPU_SHARE": "auto"}


def uses_main_converter(build=None, backend=None, *, env=None, components=None, parallel=1, **by_the_card) -> bool:
    with open(Path(__file__).resolve().parents[1] / "asked.txt", "a") as asked:
        asked.write(f"uses_main_converter {build} {backend}\n")
    return True


def main_paths(*args, **kwargs):
    raise AssertionError("the main route of v0.2.31 is not the caravan's")


main_disk_need_bytes = main_engine_args = main_paths
'''


def q4_main_home(name, programs=("strata", "strata-vision"), features=("strata_on_main", "strata_q4s_tier", "strata_spec_long_ctx"),
                 qwen4=Q4_MAIN_FAMILY, setup=SETUP + Q4_MAIN_SETUP, free=None, fails=False):
    """A Strata v0.2.33 as the package strata installs it: the engine 0.1.83 of its cuda package beside the Terminal, with `strata` and
    `strata-vision` and no strata-q4-lite (as on the GPU machine, 2026-12-17), declaring the main engine's words. `free`: the bytes its disk rule
    finds free; `fails`: its converter stops with exit 1. Its Python has zstandard (v0.2.33's requirements.txt pins 0.25.0)."""
    home = q4_home(name, version="0.1.83", programs=programs, setup=setup, qwen4=qwen4,
                   features=None if features is None else list(features))
    (home / "zstandard.py").write_text("")
    if free is not None:
        (home / "free_bytes.txt").write_text(str(free))
    if fails:
        (home / "converter-fails.txt").write_text("")
    return home


def q4_started(home, model_path, *extra, env=None, clock=None):
    """config() of a start, with the lines it wrote to the cell's log: the config's path and the launcher's own lines ([strata])."""
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        path = q4_launch(home, model_path, *extra, env=env, clock=clock).config()
    return path, [line for line in out.getvalue().splitlines() if line.startswith("[strata]")]


def q4_lines(home):
    """What Strata converted, in order: the stand-in's conversions.txt."""
    made = home / "conversions.txt"
    return made.read_text().splitlines() if made.is_file() else []


def section_qwen4_main():
    print("Qwen4-35B-A3B на главном движке strata — Strata v0.2.32 и новее (#713):")
    home = q4_main_home("q4m-v0.2.33")
    components = home.parent / "components"
    model = q4_build("q4m-library")
    folder = model.parent
    work = TMP / "q4m-work"
    made = work / "main" / "compact"
    path, log = q4_started(home, model, "--name", "qwen4-cell", "--work", str(work), clock=[100.0, 215.4])
    cfg = json.loads(path.read_text())
    check(cfg["exe"] == "component:strata-q4-lite",
          "программа — strata, главный движок версии: ссылка без strata-q4-lite, как её пишет qwen4_family.exe_reference Strata v0.2.33 "
          f"для сборки .strata на NVIDIA (получено {cfg['exe']!r})")
    check(cfg["args"] == ["--pack", str(made / "pack"), "--native", str(made / "Compact.gguf"), "--native-dense-gguf",
                          str(made / "Compact.gguf"), "--ple-gguf", str(folder / "Qwen4-35B-A3B-PLE-Q4.gguf"), "--expert-profile",
                          str(made / "profile.bin"), "--ple-io", "direct", "--expert-cache", "auto", "--kv-grow", "--prefill", "4096",
                          "--kv", "int8", "--spec", "2", "--max-context", "131072"],
          "аргументы — qwen4_family.main_engine_args самой Strata: пакет, плотная половина в GGUF и профиль экспертов из папки ячейки "
          f"main/compact, таблица PLE рядом со сборкой, окно Strata по умолчанию (получено {cfg['args']})")
    check((cfg["tokenizer"], cfg["env"]) == (str(made / "pack/tokenizer"), {"STRATA_PREFILL_CPU_SHARE": "auto"}),
          "токенизатор — из пакета главного движка, окружение — MAIN_ENV Strata: так конфиг пишет её qwen4_main_prepare_if_needed")
    check((cfg["model_name"], cfg["arch"], cfg["cwd"], cfg["log"], cfg["port"], cfg["gpu"], cfg["lib_dirs"], cfg["drafting"],
           cfg["effort"], cfg["thinking"], cfg.get("aliases"))
          == ("qwen4-35b-a3b-compact", "qwen4exp_q4_lite", str(home), str(work / "engine.log"), 22009, 0, [], "off", "high", "on",
              ["qwen4-cell"]),
          "остальное — как у сборки .strata на strata-q4-lite: ключ сборки, вид, журнал в папке ячейки, черновика нет, усилие Strata, "
          "имя ячейки псевдонимом")
    check(q4_lines(home) == ["gguf Compact", "pack Compact"] and not (home / "runs.txt").exists(),
          "первый старт: Strata делает свои файлы для главного движка в папке ячейки, и ничего не ставит и не качает "
          f"(получено {q4_lines(home)})")
    check(log == [f"[strata] preparing Qwen4-35B-A3B Compact for Strata's main engine in {made}: up to 3.7 GB, made once for this "
                  f"folder",
                  f"[strata] prepared in 115 s: 9 files, 3.6 GB written in {made}",
                  f"[strata] Qwen4-35B-A3B Compact on strata, Loop off: {work / 'strata.json'}"],
          f"журнал старта называет преобразование: где, сколько Strata считает нужным, сколько записано и за сколько секунд (получено {log})")
    again, log = q4_started(home, model, "--name", "qwen4-cell", "--work", str(work), clock=[300.0, 300.2])
    check(q4_lines(home) == ["gguf Compact", "pack Compact"] and again.read_text() == path.read_text()
          and log[1:2] == [f"[strata] prepared already: nothing written in {made} (0 s)"],
          "второй старт той же сборки на той же Strata берёт готовое: Strata ничего не преобразует, конфиг тот же, журнал говорит, что "
          f"записано ничего (получено {q4_lines(home)}, {log[1:2]})")
    q4_started(home, model, "--work", str(TMP / "q4m-uncached"))
    check(q4_lines(home) == ["gguf Compact", "pack Compact", "gguf Compact", "pack Compact"],
          "ячейка, что не хранит модели, получает новую папку на каждый старт — и преобразование на каждом старте (так и описано в docs)")
    edge = q4_main_home("q4m-edge-of-room", free=8_700_000_000)
    q4_started(edge, model, "--work", str(TMP / "q4m-edge"))
    check(q4_lines(edge) == ["gguf Compact", "pack Compact"],
          "boundary: свободно ровно столько, сколько Strata просит (3.6 + 0.1 + 5 ГБ запаса), — преобразование идёт: правило Strata «<»")

    looped = q4_build("q4m-loop")
    with contextlib.redirect_stdout(io.StringIO()):
        cfg = json.loads(q4_launch(home, looped, "--loop", "on", "--context", "32768", "--kv", "q4_0", "--work", str(TMP / "q4m-loop"),
                                   env={"CARAVAN_STRATA_PARALLEL": "4", "CUDA_VISIBLE_DEVICES": "1"}).config().read_text())
    loop_made = TMP / "q4m-loop/main/compact"
    check(cfg["args"][-12:] == ["--kv", "q4_0", "--loop-adapter", str(looped.parent / Q4_LOOP), "--loop-passes", "2", "--loop-coda",
                                "compact", "--spec", "2", "--max-context", "32768"]
          and cfg["args"][:2] == ["--pack", str(loop_made / "pack")]
          and (cfg["qwen4_loop"], cfg["loop_direct_t1"], cfg["parallel"], cfg["gpu"]) == (str(looped.parent / Q4_LOOP), True, 4, 1),
          "Loop на главном движке — флаги Strata для него (с --loop-coda), KV, окно, число запросов и карта ячейки — как прежде "
          f"(получено {cfg['args']})")

    seen = {}
    keep, cwd = os.execve, os.getcwd()
    os.execve = lambda path, argv, env: seen.update(path=path, argv=argv, env=env)
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            q4_launch(home, model, "--work", str(work)).start()
    finally:
        os.execve = keep
        os.chdir(cwd)
    check(seen.get("env", {}).get("STRATA_COMPONENTS_DIR") == str(components),
          "сервер ищет strata в компонентах версии (STRATA_COMPONENTS_DIR), как прежде strata-q4-lite")

    old = q4_home("q4m-v0.2.28")
    old_work = TMP / "q4m-old"
    with contextlib.redirect_stdout(io.StringIO()):
        cfg = json.loads(q4_launch(old, model, "--work", str(old_work)).config().read_text())
    check(cfg["exe"] == "component:strata-q4-lite/strata-q4-lite" and not (old_work / "main").exists() and "env" not in cfg,
          "negative: Strata v0.2.28 (правила главного движка у неё нет) — прежний путь: strata-q4-lite, без преобразования и без env")

    between = q4_home("q4m-v0.2.31", version="0.1.78", qwen4=Q4_V031_FAMILY, setup=SETUP + Q4_MAIN_SETUP, features=["strata_on_main"])
    between_work = TMP / "q4m-between"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        said = refused(lambda: q4_launch(between, model, "--work", str(between_work)).config())
    lines = [line for line in out.getvalue().splitlines() if line.startswith("[strata]")]
    took = json.loads((between_work / "strata.json").read_text()) if said is None else {}

    def plain(cfg, *folders):
        text = json.dumps(cfg, sort_keys=True)
        for folder, word in folders:
            text = text.replace(str(folder), word)
        return text

    check(said is None and plain(took, (between, "HOME"), (between_work, "WORK")) == plain(cfg, (old, "HOME"), (old_work, "WORK"))
          and lines == [f"[strata] Qwen4-35B-A3B Compact on strata-q4-lite, Loop off: {between_work / 'strata.json'}"]
          and q4_lines(between) == [] and not (between_work / "main").exists() and not (between / "asked.txt").exists(),
          "negative: Strata v0.2.30 и v0.2.31 — правило uses_main_converter у них есть, но старое, по размеру карты, а tier_engine_ready "
          "нет (он пришёл с одним движком v0.2.32): прежний путь strata-q4-lite, конфиг тот же, что у v0.2.28, ничего не преобразовано, "
          f"и старое правило запускатель не спрашивает (отказ: {said!r}, журнал: {lines})")
    kept = q4_main_home("q4m-rule-says-no", programs=("strata", "strata-q4-lite"),
                        qwen4=Q4_MAIN_FAMILY.replace("    return not has_q4lite(be) or ", "    return False and "))
    kept_work = TMP / "q4m-rule-says-no-work"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        said = refused(lambda: q4_launch(kept, model, "--work", str(kept_work)).config())
    lines = [line for line in out.getvalue().splitlines() if line.startswith("[strata]")]
    took = json.loads((kept_work / "strata.json").read_text()) if said is None else {}
    check(said is None and took.get("args", [])[:2] == ["--model", str(model)] and "env" not in took
          and lines == [f"[strata] Qwen4-35B-A3B Compact on strata-q4-lite, Loop off: {kept_work / 'strata.json'}"]
          and q4_lines(kept) == [] and not (kept_work / "main").exists(),
          f"negative: Strata одного движка, чьё правило оставляет сборку на strata-q4-lite, — её слово: прежний путь, без "
          f"преобразования (отказ: {said!r}, журнал: {lines})")

    print("  отказы главного движка — до сервера, одной строкой:")
    no_room = q4_main_home("q4m-no-room", free=2_000_000_000)
    with contextlib.redirect_stdout(io.StringIO()):
        said = refused(lambda: q4_launch(no_room, model, "--work", str(TMP / "q4m-r1")).config())
    check(said == f"Strata has no room to prepare Qwen4-35B-A3B Compact for its main engine in {TMP / 'q4m-r1'}: Not enough free disk "
                  f"space to prepare Compact for the main strata engine (need 8.7 GB including 5 GB headroom, 2.0 GB free); free some disk "
                  f"space and run it again."
          and q4_lines(no_room) == [] and not (TMP / "q4m-r1/strata.json").exists(),
          f"места на диске нет — правило Strata отказывает до преобразования: папка, сколько нужно, сколько свободно (получено {said!r})")
    with contextlib.redirect_stdout(io.StringIO()):
        code, lines = q4_main(["--strata-home", str(no_room), "22009", str(model), "--family", "qwen4", "--work", str(TMP / "q4m-r1b")])
    check(code == 1 and lines == [f"strata: {said.replace(str(TMP / 'q4m-r1'), str(TMP / 'q4m-r1b'))}"],
          f"этот отказ — одна строка в журнале ячейки и код 1, сервер не запущен (получено {code}, {lines})")
    q4lite_only = q4_main_home("q4m-no-strata", programs=("strata-q4-lite",))
    check(refused(lambda: q4_launch(q4lite_only, model, "--work", str(TMP / "q4m-r2")).config())
          == f"this Strata has no strata, the program of Qwen4-35B-A3B, in {q4lite_only.parent / 'components'}: install Strata v0.2.32 or "
             f"newer on /engines (a version installed without it: remove it there and install it again)",
          "negative: Strata v0.2.33 без программы strata в пакете — отказ с её именем: strata-q4-lite здесь не нужна и не спасает")
    undeclared = q4_main_home("q4m-engine-before-main", features=None)
    check(refused(lambda: q4_launch(undeclared, model, "--work", str(TMP / "q4m-r3")).config())
          == f"strata 0.1.83 in {undeclared.parent / 'components'} is not ready for Qwen4-35B-A3B's .strata builds on Strata's main "
             f"engine (its tier_engine_ready: the engine's manifest does not declare strata_on_main): install Strata v0.2.32 or newer on "
             f"/engines",
          "negative: движок не объявляет главный путь — отказ по правилу самой Strata, а не сервер, что не поднимет сборку")
    for gone, kept, what in (("def main_engine_args(", "def main_engine_args_was(", "main_engine_args"),
                             ("def main_paths(", "def main_paths_was(", "main_paths"), ("\nMAIN_ENV = ", "\nMAIN_ENV_was = ", "MAIN_ENV")):
        lacking = q4_main_home(f"q4m-no-{what.lower()}", qwen4=Q4_MAIN_FAMILY.replace(gone, kept))
        what = f"qwen4_family.{what}"
        check(refused(lambda: q4_launch(lacking, model, "--work", str(TMP / "q4m-r4")).config())
              == f"this Strata has no {what}: Qwen4-35B-A3B on its main engine needs Strata v0.2.32 or newer — install it on /engines",
              f"negative: у Strata главного движка нет {what} — отказ с его именем, а не трассировка посреди старта")
    for gone in ("qwen4_main_prepare", "qwen4_tokenizer_raw"):
        lacking = q4_main_home(f"q4m-no-{gone}", setup=SETUP + Q4_MAIN_SETUP.replace(f"def {gone}(", f"def {gone}_was("))
        check(refused(lambda: q4_launch(lacking, model, "--work", str(TMP / "q4m-r5")).config())
              == f"this Strata has no setup.{gone}: Qwen4-35B-A3B on its main engine needs Strata v0.2.32 or newer — install it on /engines",
              f"negative: в setup.py нет {gone} — отказ с его именем")
    sys.modules["zstandard"] = None          # Python's own way to say a module cannot be imported
    try:
        said = refused(lambda: q4_launch(home, model, "--work", str(TMP / "q4m-r6")).config())
    finally:
        del sys.modules["zstandard"]
    check(said == "Strata's Python has no zstandard, which its conversion for the main engine reads the .strata file with: a start "
                  "installs nothing — install Strata again on /engines"
          and not (home / "runs.txt").exists() and not (TMP / "q4m-r6/main").exists(),
          f"negative: в Python Strata нет zstandard — отказ до преобразования: setup Strata поставил бы его pip-ом посреди старта (получено {said!r})")
    failing = q4_main_home("q4m-converter-fails", fails=True)
    fail_made = TMP / "q4m-r7/main/compact"
    with contextlib.redirect_stdout(io.StringIO()):
        said = refused(lambda: q4_launch(failing, model, "--work", str(TMP / "q4m-r7")).config())
    check(said == f"Strata could not prepare Qwen4-35B-A3B Compact for its main engine in {fail_made}: it stopped with exit 1, its lines "
                  f"above say why" and not (TMP / "q4m-r7/strata.json").exists(),
          f"negative: преобразователь Strata упал — отказ одной строкой с папкой, а не трассировка SystemExit (получено {said!r})")
    unfinished = q4_main_home("q4m-no-profile", setup=SETUP + Q4_MAIN_SETUP.replace('paths["profile"].write_text("STRP")', "pass"))
    part_made = TMP / "q4m-r8/main/compact"
    with contextlib.redirect_stdout(io.StringIO()):
        said = refused(lambda: q4_launch(unfinished, model, "--work", str(TMP / "q4m-r8")).config())
    check(said == f"Strata's files for its main engine in {part_made} are incomplete: no {part_made / 'profile.bin'}",
          f"negative: Strata сказала «готово», а файла, который называет конфиг, нет — отказ с его путём (получено {said!r})")
    tokenless = q4_build("q4m-no-tokenizer")
    (tokenless.parent / "tokenizer/tokenizer.json").unlink()
    check(refused(lambda: q4_launch(home, tokenless, "--work", str(TMP / "q4m-r9")).config())
          == f"Strata finds no tokenizer for Qwen4-35B-A3B-Compact.strata in {tokenless.parent / 'tokenizer'}: it needs tokenizer.json, "
             f"tokenizer_config.json, chat_template.jinja, generation_config.json there, at the sizes and SHA-256 Strata pins — download the "
             f"build's files on /hf"
          and not (home / "runs.txt").exists(),
          "negative: рядом со сборкой нет tokenizer.json — тот же отказ, что у strata-q4-lite, и Strata в сеть не идёт")
    q4_afresh()

def main():
    section_the_config()
    section_budget_packs()
    section_the_machine_s_ram()
    section_the_wrapper_finds_the_terminal()
    section_a_strata_put_back()
    section_the_engine_knows_the_card()
    section_refusals()
    section_the_draft_layer()
    section_kept_with_the_cache()
    section_becomes_the_server()
    section_deepseek()
    section_qwen4()
    section_qwen4_main()
    if _fail:
        print(f"\nFAILED ({len(_fail)}):")
        for msg in _fail:
            print("  -", msg)
        return 1
    print("\nstrata launch OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
