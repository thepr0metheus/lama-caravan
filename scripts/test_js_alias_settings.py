#!/usr/bin/env python3
"""Value snapshot: one alias of a launch drawn the one way (static/js/alias-settings.js, #651 step 5.4c).

The launch builder's Settings step asks this module, and nothing else, how a value of a launch is shown: where it came from in words
(`source`: an edit typed over it, the card the values stand on, a saved build's own card, the caravan under everything), what the engine
leaves to be decided where an alias says no value (`defaultWord`: the trained window, the place's threads, the engine's own word — each by
the role the alias holds, never by its ID), the flags its command writes (`flags`), its row (`field`: a switch, a list, a word, with the
host's hooks as attribute strings), a typed word read as the value the launch keeps (`value`), and the values a card leaves unsent
(`skipped`, named, never dropped in silence).

It takes the place of the drawing of the dictionary's meanings (meaning-settings.js, gone with the page's dictionary): a row says the
alias's own name, comment, template and command, and no field of a build stands behind it. The builder's own pins
(test_js_launch_settings.py) hold the delegation; these pins hold each face and its words.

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


def esc(text):
    """A word as the page writes it: escapeHtml of static/js/utils.js."""
    return (str(text).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            .replace('"', "&quot;").replace("'", "&#39;"))


PROBE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const root = process.env.JS_ROOT;
const { AliasSettings } = await import(pathToFileURL(root + "/alias-settings.js").href);
const en = (await import(pathToFileURL(root + "/i18n/en.js").href)).default;
const out = { en: Object.fromEntries(Object.entries(en).filter(([k]) => /^launch|^enabled$|^disabled$|^paramsComment$/.test(k))),
              cacheHelp: en.fieldHelp.CACHE_RAM };

// Aliases as GET /api/aliases says them: IDs of the caravan's own (`u-…`), the role the only tie to what the caravan reads (R0).
const WINDOW = { id: "u-window", name: "Context window", comment: "How much text the model keeps in mind.", role: "context",
                 template: { type: "number", integer: true, min: 0 } };
const FLASH = { id: "u-flash", name: "Flash attention", comment: "", role: "flash-attention", template: { type: "boolean" } };
const KV = { id: "u-kv", name: "KV cache type", comment: "Quantized cache.", role: "kv-cache", template: { type: "list" } };
const THREADS = { id: "u-threads", name: "Threads", comment: "", role: "threads", template: { type: "number" } };
const BATCH_THREADS = { id: "u-bt", name: "Batch threads", comment: "", role: "batch-threads", template: { type: "number" } };
const TEMP = { id: "u-temp", name: "Temperature", comment: "Higher is more varied.", template: { type: "number" } };
const NOROLE = { id: "threads", name: "Threads by name", comment: "", template: { type: "number" } };
const CACHE = { id: "u-cache", name: "Conversation cache", comment: "The owner's words.", role: "cache-ram", template: { type: "number" } };
const NAME = { id: "u-name", name: "Served name", comment: "", template: { type: "text" } };
const COMMANDS = {
  window: { words: ["--ctx-size", "{v}"] },
  flash: { on: ["--flash-attn", "on"], off: ["--flash-attn", "off"] },
  kv: { words: ["--cache-type-k", "{v}", "--cache-type-v", "{v}"], choices: ["f16", "q8_0", "q4_0"] },
  temp: { words: ["--temp={v}"] },
  cache: { words: ["--cache-ram", "{v}"] },
};

// ── source: every branch, in order ──
const set = (o) => ({ source: "owner", name: "Fast", values: { "u-window": 8192 }, ...o });
const S = (o) => AliasSettings.source("u-window", { engine: "llama-server", named: (card) => card.name || "its own", ...o });
out.source = {
  edit: S({ edits: { "u-window": 1 }, held: set({}) }),
  none: S({}),
  caravan: S({ held: { source: "caravan", values: { "u-window": 0 } } }),
  draft: S({ held: { source: "draft", values: {} } }),
  cellOwn: S({ held: { source: "cell", runner: "llama-server", fields: {}, values: { "u-window": "4096" }, name: "" } }),
  cellOther: S({ held: { source: "cell", runner: "vllm", fields: {}, values: { "u-window": "4096" } } }),
  maker: S({ held: { source: "maker", values: { "u-window": 1 } } }),
  set: S({ held: set({}) }),
  setWithout: S({ held: set({ values: { "u-temp": 0.6 } }) }),
  setSkipped: S({ held: set({}), applied: { skipped: [{ id: "u-window", value: 8192, why: "launchSetOnFields" }] } }),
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

// ── value: a typed word read as the value the launch keeps ──
out.value = {
  number: AliasSettings.value(WINDOW, "8192"), emptyLlama: AliasSettings.value(WINDOW, "  ", { llama: true }),
  emptyOther: AliasSettings.value(WINDOW, "", { llama: false }), notNumber: AliasSettings.value(TEMP, "abc"),
  text: AliasSettings.value(NAME, " my-name "), list: AliasSettings.value(KV, "q8_0"), emptyNumber: AliasSettings.value(TEMP, ""),
};

// ── skipped: what a card leaves unsent, named ──
const catalog = { alias: (id) => [WINDOW, TEMP, FLASH].find((one) => one.id === id) || null };
out.skipped = AliasSettings.skipped({ skipped: [{ id: "u-temp", value: 0.6, why: "launchSetOnFields" }, { id: "u-flash", value: true, why: "launchNotForModel" },
                                                { id: "gone", value: 2, why: "launchUnknownMeaning" }, { id: "u-window", value: 0, why: "launchNoCarrier" }] }, catalog);
out.skippedUnread = AliasSettings.skipped({ skipped: [{ id: "u-temp", value: 0.6, why: "launchAliasesUnread" }] }, null);

// ── field: one row, the host's hooks as attribute strings ──
const hooks = (id) => ({ row: `data-launch-field="${id}"`, control: `data-launch-value="${id}"`, remove: `data-launch-remove="${id}"`,
                         toggle: (word) => `data-launch-set="${id}" data-launch-word="${word}"` });
const windowRow = AliasSettings.field(WINDOW, { command: COMMANDS.window, value: 8192, source: { cls: "is-set", text: "Set: Fast" },
                                                placeholder: "Trained window: 131,072 tokens", ...hooks("u-window") });
const windowUnset = AliasSettings.field(WINDOW, { command: COMMANDS.window, value: undefined, placeholder: "Trained window: 131,072 tokens", ...hooks("u-window") });
const flashOn = AliasSettings.field(FLASH, { command: COMMANDS.flash, value: true, ...hooks("u-flash") });
const flashUnsaid = AliasSettings.field(FLASH, { command: COMMANDS.flash, value: undefined, ...hooks("u-flash") });
const kvRow = AliasSettings.field(KV, { command: COMMANDS.kv, value: "q8_0", placeholder: "llama-server decides", ...hooks("u-kv") });
const cacheRow = AliasSettings.field(CACHE, { command: COMMANDS.cache, value: 0, ...hooks("u-cache") });
const bare = AliasSettings.field(TEMP, { command: COMMANDS.temp, value: 0.6 });
const pressed = (html) => [...html.matchAll(/aria-pressed="true"([^>]*)>/g)].map((m) => m[1]);
out.field = {
  window: { row: windowRow.includes('data-launch-field="u-window"') && windowRow.startsWith('<div data-launch-field="u-window" title="Set: Fast">'),
            input: (windowRow.match(/<input [^>]*>/) || [""])[0], code: (windowRow.match(/<code>([^<]*)<\/code>/) || [])[1],
            hint: (windowRow.match(/class="am-hint" title="([^"]*)"/) || [])[1] ?? null,
            tip: (windowRow.match(/<b title="([^"]*)" data-t="alias-comment-tooltip"/) || [])[1] ?? null,
            remove: windowRow.includes('<button type="button" class="launch-field-remove" data-launch-remove="u-window">') },
  windowUnset: { hint: (windowUnset.match(/class="am-hint" title="([^"]*)"/) || [])[1] ?? null, value: (windowUnset.match(/value="([^"]*)"/) || [])[1] ?? null },
  flash: { on: pressed(flashOn), unsaid: pressed(flashUnsaid), hooks: flashOn.includes('data-launch-set="u-flash" data-launch-word="0"'),
           input: /<input|<select/.test(flashOn), code: (flashOn.match(/<code>([^<]*)<\/code>/) || [])[1] },
  kv: { select: kvRow.includes('<select class="am-input" data-launch-value="u-kv"><option value="">llama-server decides</option>'),
        picked: (kvRow.match(/<option value="([^"]*)" selected>/) || [])[1] ?? null,
        options: [...kvRow.matchAll(/<option value="([^"]+)"/g)].map((m) => m[1]) },
  cache: { hint: (cacheRow.match(/class="am-hint" title="([^"]*)"/) || [])[1] ?? null, value: (cacheRow.match(/value="([^"]*)"/) || [])[1] ?? null },
  bare: { row: bare.startsWith("<div >") || bare.startsWith("<div>"), remove: bare.includes("launch-field-remove"), code: (bare.match(/<code>([^<]*)<\/code>/) || [])[1] },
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
    caravan = {"cls": "is-caravan", "text": en["launchCaravanSource"]}

    print("откуда значение:")
    s = got["source"]
    check(s["edit"] == {"cls": "is-edit", "text": en["launchEdited"]},
          "поверх значения напечатали — «Изменено»; negative: правка перевешивает карточку, на которой стоят значения")
    check(s["none"] == caravan and s["caravan"] == caravan,
          "ничего под значением и карточка каравана — «Караван»: нижний слой назван, а не промолчан")
    check(s["draft"] == {"cls": "is-edit", "text": en["launchDraft"]}, "черновик — своим словом «Черновик»")
    check(s["cellOwn"] == {"cls": "is-set", "text": "its own"},
          "своя карточка сохранённой сборки своего движка — её имя: запуск идёт с ней целиком")
    check(s["cellOther"] == caravan, "negative: карточка сборки другого движка — не источник значения этого движка")
    check(s["maker"] == {"cls": "is-maker", "text": en["launchMakerSource"]}, "числа создателя модели — «Модель»")
    check(s["set"] == {"cls": "is-set", "text": en["launchSetSource"].replace("{name}", "Fast")}, "значение сохранённого набора — «Набор: Fast»")
    check(s["setWithout"] == caravan, "negative: значения, которого в наборе нет, набору не приписывают")
    check(s["setSkipped"] == caravan,
          "negative: значение набора, которое запуск не берёт (ID на полях), — не значение набора на этом запуске")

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

    print("напечатанное слово → значение:")
    v = got["value"]
    check(v["number"] == 8192 and v["list"] == "q8_0" and v["text"] == " my-name ", "число числом, слово списка и текст — как напечатаны")
    check(v["emptyLlama"] == 0, "пустое окно у движка с конфигом llama.cpp — 0, окно модели (Runner::zero_window)")
    check(v["emptyOther"] == "", "negative: пустое окно у другого движка — не значение: 0 он прочтёт как сказанный ноль")
    check(v["notNumber"] == "abc" and v["emptyNumber"] == "",
          "negative: нечисло в числовом шаблоне остаётся словом — его отказ скажет проверка значений, а не догадка здесь")

    print("чего запуск не отправит:")
    sk = got["skipped"]
    check([r["label"] for r in sk] == ["Temperature", "Flash attention", "gone", "Context window"]
          and [r["value"] for r in sk] == ["0.6", en["enabled"], "2", en["launchTrainedWindow"]]
          and [r["why"] for r in sk] == [en["launchSetOnFields"], en["launchNotForModel"], en["launchUnknownMeaning"], en["launchNoCarrier"]],
          "не отправленное названо: алиас своим именем, неизвестный — своим ID, переключатель и окно 0 — словами, почему — словами страницы")
    check(got["skippedUnread"] == [{"id": "u-temp", "label": "u-temp", "value": "0.6", "why": en["launchAliasesUnread"]}],
          "negative: алиасы не прочитаны — значение названо своим ID и словами «не прочитаны», а не пропущено")

    print("строка алиаса:")
    fw = got["field"]["window"]
    check(fw["row"] and 'data-launch-value="u-window"' in fw["input"] and 'value="8192"' in fw["input"] and 'inputmode="decimal"' in fw["input"],
          "строка: хуки хозяина на обёртке и на поле, источник — в title обёртки; число — в поле с цифровой клавиатурой")
    check(fw["code"] == "--ctx-size", "под именем — флаги его команды на этом айдишнике, а не поле сборки")
    check(fw["hint"] == "How much text the model keeps in mind." and fw["tip"] == f"{en['paramsComment']}: How much text the model keeps in mind.",
          "под полем со значением — комментарий алиаса (/params), и он же — подсказка у имени")
    check(fw["remove"], "кнопка «вынуть» несёт хук хозяина")
    fu = got["field"]["windowUnset"]
    check(fu["hint"] == "Trained window: 131,072 tokens" and fu["value"] == "",
          "без значения — под полем слово движка, что он решит сам (окно модели), поле пусто: отсутствие названо")
    ff = got["field"]["flash"]
    check(ff["hooks"] and not ff["input"] and ff["code"] == "--flash-attn" and len(ff["on"]) == 1 and 'data-launch-word="1"' in ff["on"][0],
          "переключатель — две кнопки «вкл/выкл» с хуками хозяина, нажата сказанная")
    check(ff["unsaid"] == [], "negative: переключатель без значения — не нажата ни одна кнопка, не «вкл» каравана")
    fk = got["field"]["kv"]
    check(fk["select"] and fk["picked"] == "q8_0" and fk["options"] == ["f16", "q8_0", "q4_0"],
          "закрытый список команды — select: пустой выбор назван словом движка, выбрано сказанное")
    fc = got["field"]["cache"]
    check(fc["hint"] == esc(got["cacheHelp"]) and fc["value"] == "0",
          "держатель кэша разговоров (#660): под полем всегда слова его умолчаний и пределов, ноль — значение, не пустота")
    fb = got["field"]["bare"]
    check(fb["remove"] is False and fb["code"] == "--temp",
          "negative: без хука «вынуть» кнопки нет — её не обещают, если хозяин её не держит")

    print()
    if _fail:
        print(f"js alias-settings FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print("js alias-settings OK: источники (все ветки), слово движка по роли, флаги, слово→значение, skipped, строка — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
