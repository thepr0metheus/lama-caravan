#!/usr/bin/env python3
"""Value snapshot: one alias of a launch, apart from any page (static/js/alias-settings.js, #651 step 5.4c, #752).

A new build asks this module what the engine leaves to be decided where an alias says no value (`defaultWord`: the trained window, the place's
threads, the engine's own word — each by the role the alias holds, never by its ID), which flags its command writes (`flags`), and how a word
typed into its field or pressed among its words is read as the value the launch keeps (`value`).

The rest of an alias's row was here until issue #752 and is the table's of the «Settings» step now, for a saved build and for a new one alike: its
field, its explanation and its help (test_js_settings_step.py), where its value came from and which values of a set do not go into the launch, each
named with why (test_js_launch_settings_step.py, `rows_*`).

Run: python3 scripts/test_js_alias_settings.py
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const root = process.env.JS_ROOT;
const { AliasSettings } = await import(pathToFileURL(root + "/alias-settings.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const out = { en: Object.fromEntries(Object.entries(en).filter(([k]) => /^launch/.test(k))) };

// Aliases as GET /api/aliases says them: IDs of the caravan's own (`u-…`), the role the only tie to what the caravan reads (R0).
const WINDOW = { id: "u-window", name: "Context window", comment: "How much text the model keeps in mind.", role: "context",
                 template: { type: "number", integer: true, min: 0 } };
const FLASH = { id: "u-flash", name: "Flash attention", comment: "", role: "flash-attention", template: { type: "boolean" } };
const KV = { id: "u-kv", name: "KV cache type", comment: "Quantized cache.", role: "kv-cache", template: { type: "list" } };
const THREADS = { id: "u-threads", name: "Threads", comment: "", role: "threads", template: { type: "number" } };
const BATCH_THREADS = { id: "u-bt", name: "Batch threads", comment: "", role: "batch-threads", template: { type: "number" } };
const TEMP = { id: "u-temp", name: "Temperature", comment: "Higher is more varied.", template: { type: "number" } };
const NOROLE = { id: "threads", name: "Threads by name", comment: "", template: { type: "number" } };
const NAME = { id: "u-name", name: "Served name", comment: "", template: { type: "text" } };
const COMMANDS = {
  window: { words: ["--ctx-size", "{v}"] },
  flash: { on: ["--flash-attn", "on"], off: ["--flash-attn", "off"] },
  kv: { words: ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], choices: ["f16", "q8_0", "q4_0"] },
  temp: { words: ["--temp={v}"] },
};

// ── defaultWord: what the engine leaves undecided, by the role ──
out.defaultWord = {
  trained: AliasSettings.defaultWord(WINDOW, { engine: "llama-server", trained: 131072 }),
  untrained: AliasSettings.defaultWord(WINDOW, { engine: "llama-server", trained: 0 }),
  threads: [AliasSettings.defaultWord(THREADS, { engine: "llama-server" }), AliasSettings.defaultWord(BATCH_THREADS, { engine: "llama-server" })],
  engine: AliasSettings.defaultWord(TEMP, { engine: "llama-server" }),
  byName: AliasSettings.defaultWord(NOROLE, { engine: "llama-server" }),
};

// ── flags: the flags a command writes, each once ──
out.flags = { window: AliasSettings.flags(COMMANDS.window), flash: AliasSettings.flags(COMMANDS.flash), kv: AliasSettings.flags(COMMANDS.kv),
              joined: AliasSettings.flags(COMMANDS.temp), none: AliasSettings.flags(null) };

// ── value: a word typed or pressed, read as the value the launch keeps ──
out.value = {
  pressed: ["1", "0", ""].map((word) => AliasSettings.value(FLASH, word)),
  number: AliasSettings.value(WINDOW, "8192"), emptyLlama: AliasSettings.value(WINDOW, "  ", { llama: true }),
  emptyOther: AliasSettings.value(WINDOW, "", { llama: false }), notNumber: AliasSettings.value(TEMP, "abc"),
  text: AliasSettings.value(NAME, " my-name "), list: AliasSettings.value(KV, "q8_0"), emptyNumber: AliasSettings.value(TEMP, ""),
};
""" + emit("out")


def main():
    node = find_node()
    if node is None:
        print("js alias-settings: SKIPPED — node не найден ни в PATH, ни у менеджеров версий: " + ", ".join(node_search_paths()))
        return 0
    probe = ROOT / "scripts" / ".probe_alias_settings.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {"JS_ROOT": str(ROOT / "static" / "js"), "PATH": "/usr/bin:/bin",
               "JS_STUBS": "command-preview,favorites,llama-edit,form,remote-cells,cloud,topology-render,polling"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True,
                              text=True, cwd=ROOT, env=env, timeout=60)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js alias-settings: FAILED — харнесс не отработал")
        print(proc.stderr.strip()[:1500])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    en = got["en"]

    print("что решает движок сам:")
    d = got["defaultWord"]
    check(("131,072" in d["trained"] or "131072" in d["trained"]) and en["launchTrained"].split("{")[0].strip() in d["trained"],
          "у держателя окна — окно, на котором модель училась, своим числом")
    check(d["untrained"] == en["launchWindowUnknown"], "negative: модель не сказала окна — так и сказано, а не ноль")
    check(d["threads"] == [en["launchPlaceThreads"]] * 2, "потоки и потоки пакета дают место, а не движок (issue #127)")
    check(d["engine"] == en["launchEngineDecides"].replace("{engine}", "llama-server"), "остальное решает движок, названный по имени")
    check(d["byName"] == en["launchEngineDecides"].replace("{engine}", "llama-server"),
          "negative: алиас с ID «threads» без роли — не держатель потоков: алиас читают по роли, не по ID (R0)")

    print("флаги команды:")
    f = got["flags"]
    check(f["window"] == ["--ctx-size"] and f["flash"] == ["--flash-attn"] and f["kv"] == ["--cache-type-k", "--cache-type-v"],
          "флаги команды по одному разу: слова значения, слова «вкл» и «выкл»")
    check(f["joined"] == ["--temp"] and f["none"] == [], "флаг со значением через «=» — сам флаг; нет команды — флагов нет")

    print("слово поля или кнопки → значение:")
    v = got["value"]
    check(v["pressed"] == [True, False, ""], "кнопки переключателя: «вкл» и «выкл» — значения, «—» — нет значения, а не «выкл»")
    check(v["number"] == 8192 and v["list"] == "q8_0" and v["text"] == " my-name ", "число числом, слово списка и текст — как напечатаны")
    check(v["emptyLlama"] == 0, "пустое окно у движка с конфигом llama.cpp — 0, окно модели (Runner::zero_window)")
    check(v["emptyOther"] == "", "negative: пустое окно у другого движка — не значение: 0 он прочтёт как сказанный ноль")
    check(v["notNumber"] == "abc" and v["emptyNumber"] == "",
          "negative: нечисло в числовом шаблоне остаётся словом — его отказ скажет проверка значений, а не догадка здесь")

    print()
    if _fail:
        print(f"js alias-settings FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print("js alias-settings OK: слово движка по роли, флаги, слово→значение — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
