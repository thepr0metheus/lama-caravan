#!/usr/bin/env python3
"""Snapshot of static/js/store-card.js — one place's disk as a card.

The rule /models and /hf share (issue #25): the name and state, the room left
and the bar of how full, drawn from one place so two screens cannot disagree
about one disk. Pinned by value: every state's word and tone, numbers only
when the server measured them, the bar of how full, escaping, and the way
into the place only where a list of places exists. The last pins hold the
two pages to the same block: the /models card (shared dictionary) and the
/hf card (its own table) carry the same room, bar and percent for one disk.

Run: python3 scripts/test_js_store_card.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


# The same neighbours the models page stubs: model-stores.js pulls the app in
# behind it, and canvas.js alone needs a browser (MutationObserver at import).
STUBS = ("dialogs,dialog-llamas,polling,canvas,topology-dnd,topology-render,charts,cables,cloud,history,favorites,"
         "config-locator,system-panels,onboarding,onboarding-tours,usage-stats,system-page,memory,command-preview,"
         "llama-edit,remote-cells,topology-nodes,topology-modals,routers,topology-activity,topology-proxies,model-meta,form")

PROBE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
const sc = await import(pathToFileURL(process.env.JS_ROOT + "/store-card.js").href);
const ms = await import(pathToFileURL(process.env.JS_ROOT + "/model-stores.js").href);
const hf = await import(pathToFileURL(process.env.JS_ROOT + "/hf-text.js").href);
const i18n = await import(pathToFileURL(process.env.JS_ROOT + "/i18n.js").href);
const t = i18n.t, hfT = hf.hfT, C = sc.StoreCard;
const GB = 2 ** 30;
const local = (over = {}) => ({ id: "local", name: "", path: "/models", role: "local", builtin: true, state: "ok", free: 120 * GB, total: 1800 * GB, ...over });
const out = {};
out.card_ok = C.html(local(), t);
out.card_low = C.html(local({ state: "low-space", free: 49 * GB }), t);
out.card_missing = C.html(local({ state: "missing", detail: "gone" }), t);
out.card_unknown = C.html(local({ state: "weird" }), t);
out.card_lib = C.html({ id: "lib-a", name: "shelf <b>&\"'</b>", builtin: false, state: "ok", free: 5400 * GB, total: 7000 * GB }, t);
out.card_unnamed = C.html({ id: "lib-b", name: "", builtin: false, state: "ok", free: 1 * GB, total: 2 * GB }, t);
out.used = [C.used(local()), C.used(local({ state: "low-space", free: 49 * GB })), C.used(local({ state: "missing" })), C.used(local({ total: 0 })), C.used(local({ free: 0 }))];
out.open = C.html(local(), t, '<button class="mdl-open">Open ⟦forward⟧</button>');
// The two pages, one disk: the room, the bar and the percent must be the same
// block whether the words come from the shared dictionary or /hf's own table.
const roomOf = (html) => html.slice(html.indexOf('<div class="mdl-free">'));
const panel = new ms.StoresPanel({ innerHTML: "" });
out.same_room = roomOf(panel.card(local())) === roomOf(C.html(local(), hfT));
out.same_room_low = roomOf(panel.card(local({ state: "low-space", free: 49 * GB }))) === roomOf(C.html(local({ state: "low-space", free: 49 * GB }), hfT));
out.no_room_missing = !panel.card(local({ state: "missing" })).includes("mdl-free") && !C.html(local({ state: "missing" }), hfT).includes("mdl-free");
// A state's word by itself (a rename's refusal of a place that is not usable now, model-rename.js): the card's own map.
out.state_words = ["not-mounted", "read-only", "ok", "glacier", ""].map((state) => C.stateWord(state, t));
""" + emit("out")

node = find_node()
harness = ROOT / "scripts" / "_js_harness.mjs"
path = ROOT / "scripts" / ".probe_js_store_card.tmp.mjs"
path.write_text(PROBE, encoding="utf-8")
try:
    env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
           "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
    run = subprocess.run(probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
finally:
    path.unlink(missing_ok=True)
if run.returncode != 0:
    print(run.stdout)
    print(run.stderr)
    print("js store-card FAILED: node exited with code", run.returncode)
    sys.exit(1)
got = json.loads(run.stdout.strip().splitlines()[-1])

HEAD = '<div class="mdl-card" data-t="models-place-card" data-t-id="local"><div class="mdl-card-h"><span aria-hidden="true">⟦home⟧</span><span class="nm">This controller&#39;s disk</span>'
check(got["card_ok"] == HEAD + '</div><div class="mdl-free"><b>120 GB</b><span>free of 1.8 TB</span></div><span class="mdl-store-bar" aria-hidden="true"><i style="width:93%"></i></span><div class="mdl-full">93% full</div></div>',
      f"здоровый диск: имя, свободно и всего, полоса и процент заполнения; состояния нет — слово не печатаем (получено {got['card_ok'][:120]!r})")
check(got["card_low"] == HEAD + '<span class="mdl-store-state warn">low on space</span></div><div class="mdl-free"><b>49.0 GB</b><span>free of 1.8 TB</span></div><span class="mdl-store-bar low" aria-hidden="true"><i style="width:97%"></i></span><div class="mdl-full">97% full</div></div>',
      "low-space: янтарное слово состояния и янтарная полоса — вердикт сервера, не клиента")
check(got["card_missing"] == HEAD + '<span class="mdl-store-state bad" title="gone">folder not found</span></div></div>',
      "negative: не измерено — цифр нет, даже если числа пришли; причина в подсказке слова")
check('<span class="mdl-store-state bad">not answering</span>' in got["card_unknown"] and "mdl-free" not in got["card_unknown"],
      "negative: неизвестное состояние — «not answering», не «available», и без цифр")
check('<span aria-hidden="true">⟦library⟧</span><span class="nm">shelf &lt;b&gt;&amp;&quot;&#39;&lt;/b&gt;</span>' in got["card_lib"],
      "библиотека: своё имя и 📚; имя экранировано")
check('<span class="nm">lib-b</span>' in got["card_unnamed"], "negative: библиотека без имени — её id, не пустота")
check(got["used"] == [93, 97, None, None, 100],
      f"полнота в процентах: 93 и 97; не измерено и нулевой всего — null, не 0; пусто свободно — 100 (получено {got['used']})")
check(got["open"].endswith('<button class="mdl-open">Open ⟦forward⟧</button></div><div class="mdl-free"><b>120 GB</b><span>free of 1.8 TB</span></div><span class="mdl-store-bar" aria-hidden="true"><i style="width:93%"></i></span><div class="mdl-full">93% full</div></div>') and "mdl-open" not in got["card_ok"],
      "вход в место — только где есть список мест (/models); /hf рисует без кнопки")
check(got["same_room"] and got["same_room_low"],
      "одна диск — один блок: комната, полоса и процент /models (общий словарь) и /hf (своя таблица) совпадают дословно")
check(got["no_room_missing"], "negative: не измерено — ни одна страница не рисует цифр")
check(got["state_words"] == ["not mounted", "read-only", "available", "not answering", "not answering"],
      f"слово состояния само по себе — из той же карты, что у карточки; незнакомое и пустое — «not answering», не «available» (получено {got['state_words']})")

print()
if _fail:
    print(f"js store-card FAILED ({len(_fail)}):")
    for m in _fail:
        print("  -", m)
    sys.exit(1)
print("js store-card OK: одна карта диска для /models и /hf, значениями")
