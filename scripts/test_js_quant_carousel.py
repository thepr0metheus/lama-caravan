#!/usr/bin/env python3
"""The quant step as one line you scroll sideways (issue #268, the owner's approved «Микс A2», notes 5299–5300).

quant-carousel.js draws the step: a dot-axis of quality on top, a carousel of equal-width short cards under it, and one line below naming
the selected quant — its weight, its share of F16, whether it is on the machine — with a single «download» for a selected quant the machine
lacks. That button does not download: it opens /hf with the quant's files ticked (no auto-download). The drawing is pure and static, checked
here by value apart from any page; the scroll memory (`mounted`) is checked on a stand-in document. The merge and the hub reading stay
QuantRow's (test_js_quant_row.py); the builder's presses and the /hf boot are pinned in test_js_machine_build.py and test_js_hf_page.py.
Pinned here, each claim with its negative:
  * the axis place: a log spread from the least average the table weighs to the reference, clamped at the ends, monotonic — the low quants
    are not crowded into one corner;
  * the chip and the weight: the one reading of QuantName and HfQuant (the same /quants and the cards print), an unweighed name wears its
    nominal bits and a «?», a name nothing reads asks what it means; the weight by the library's own rule, "" for none;
  * the axis: a dot per quant the table weighs at its average in its band's tone, the selected larger and named, an absent one a hollow ring;
    a name the table does not weigh has no dot; the absence of a place (nothing picked, or unweighed) said in its words, never drawn as a mark;
  * the short card: name, chip and a status badge (here «✓ на машине» / lacking «⤓ скачать», the owner's chosen «Вариант 1»), a broken file's
    verdict on its own line; a here file pressed into the build (the builder's hook) and
    refused when it cannot stand (the builder's own state and aria-disabled); an absent one pressed only to view it, never carried; read-only
    it is a still thing; the selected wears the tick;
  * the line of the selected: weight, chip, share of F16 and state once; a here file has no «download»; an absent one carries the single
    button that opens /hf (repo|quant) and the hint saying where it leads; read-only offers no fetch;
  * the whole step: axis above carousel above the line, the hub reading's absence in its words, the unweighed note; the draft's selection is
    the viewed absent quant else the build pick, a saved assembly marks its own by name;
  * the scroll: a new selection centres its card, the same selection keeps where the operator scrolled.

The module is loaded FOR REAL; i18n (the English words) is a stand-in. Run: python3 scripts/test_js_quant_carousel.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

from _node import find_node, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


PROBE = r'''
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
const en = (await import("../static/js/i18n/en.js")).default;
globalThis.__stubReturns = { "i18n.t": (key, vars = {}) => String(en[key] ?? `?${key}`).replace(/\{(\w+)\}/g, (_, n) => (vars[n] === undefined ? `{${n}}` : vars[n])) };
const { QuantCarousel } = await import("../static/js/quant-carousel.js");
const out = {};

// Entries as the merge hands them (QuantRow.merge): a here file carries its card, an absent one its hub files and weight.
const here = (name, key, avg, bits, card = {}) => ({ here: true, name, quant: name, key, avg, bits, card: { ok: true, name, key, ...card } });
const absent = (name, avg, bits, sizeGb, repo = "acme/model") => ({ here: false, name, quant: name, repo, key: `hf:${repo}:${name}`, avg, bits, sizeGb, files: [] });
const Q4 = here("Q4_K_M", "m/Q4_K_M.gguf", 4.5, 4, { sizeGb: 17.6 });
const Q8 = here("Q8_0", "m/Q8_0.gguf", 8, 8, { sizeGb: 30.2 });
const IQ2 = absent("IQ2_XS", 1.2, 2, 2);
const UD2 = absent("UD-Q2_0", null, 2, 3);

// ── the axis place: a log spread, clamped, monotonic ──
out.pos = { lo: QuantCarousel.pos(0.5), hi: QuantCarousel.pos(16), mid: QuantCarousel.pos(4.5),
            below: QuantCarousel.pos(0.01), above: QuantCarousel.pos(1000),
            order: [QuantCarousel.pos(1.2), QuantCarousel.pos(2), QuantCarousel.pos(4.5), QuantCarousel.pos(8), QuantCarousel.pos(16)] };

// ── the chip and the weight: the one reading ──
out.chip = { q4: QuantCarousel.chip(Q4), q8: QuantCarousel.chip(Q8), ud: QuantCarousel.chip(UD2),
             unknown: QuantCarousel.chip({ name: "ZZZ_NOT_A_QUANT" }) };
out.size = { q4: QuantCarousel.size(Q4), big: QuantCarousel.size({ sizeGb: 157.5 }), small: QuantCarousel.size({ sizeGb: 0.01 }),
             none: QuantCarousel.size({ sizeGb: 0 }), hereCard: QuantCarousel.size({ card: { sizeGb: 30.24 } }) };
out.hfUrl = QuantCarousel.hfUrl("acme/model", "IQ2_XS");

// ── the axis ──
{
  const entries = [IQ2, Q4, Q8, UD2];
  const none = QuantCarousel.axisHtml(entries, null);
  out.axisNone = { state: (none.match(/data-t-state="([a-z]+)"/) || [])[1], note: none.includes(en.pathScalePickFirst),
                   on: none.includes("is-on"), udDot: none.includes('data-t-id="UD-Q2_0"'), dots: (none.match(/data-t="launch-quant-dot"/g) || []).length };
  const on = QuantCarousel.axisHtml(entries, Q8);
  out.axisOn = { state: (on.match(/data-t-state="([a-z]+)"/) || [])[1], mark: on.includes('class="launch-quant-dot is-top is-on"'),
                 current: on.includes('data-t-id="Q8_0" aria-current="true"'), label: on.includes('launch-quant-dot-label">Q8_0<'),
                 note: on.includes("launch-quant-axis-note"), left: on.includes(`left:${QuantCarousel.pos(8)}%`) };
  const unknown = QuantCarousel.axisHtml(entries, UD2);
  out.axisUnknown = { state: (unknown.match(/data-t-state="([a-z]+)"/) || [])[1], note: unknown.includes("UD-Q2_0"), on: unknown.includes("is-on") };
  out.axisAbsent = QuantCarousel.axisHtml(entries, IQ2).includes("launch-quant-dot is-low is-absent is-on");
}

// ── the short card ──
{
  const press = QuantCarousel.cardHtml(Q4, {});
  out.cardHere = { hook: press.includes('data-build-card="quant" data-build-key="m/Q4_K_M.gguf"'), state: (press.match(/data-t-state="([a-z]+)"/) || [])[1],
                   pressed: press.includes('aria-pressed="false"'), disabled: press.includes("aria-disabled"), tag: press.startsWith("<button"),
                   verdict: press.includes("launch-quant-card-verdict") };
  const on = QuantCarousel.cardHtml(Q4, { on: true });
  out.cardOn = { on: on.includes("is-on"), tick: on.includes("launch-quant-tick"), pressed: on.includes('aria-pressed="true"'), state: (on.match(/data-t-state="([a-z]+)"/) || [])[1] };
  const refused = QuantCarousel.cardHtml(here("Q8_K_XL", "m/x.gguf", 8, 8, { ok: false, unwanted: true, why: "1 of 9 parts" }), {});
  out.cardRefused = { state: (refused.match(/data-t-state="([a-z]+)"/) || [])[1], disabled: refused.includes('aria-disabled="true"'), cls: refused.includes("is-blocked") };
  const lack = QuantCarousel.cardHtml(here("Q8_K_XL", "m/x.gguf", 8, 8, { ok: false, lack: { state: "parts" }, detail: "1 of 9 parts" }), {});
  out.cardVerdict = lack.includes('launch-quant-card-verdict">1 of 9 parts<');
  const failed = QuantCarousel.cardHtml(here("F16", "m/f.gguf", 16, 16, { ok: true, failed: true, lack: { state: "failed" }, detail: "did not load" }), {});
  out.cardFailed = { cls: failed.includes("is-failed"), state: (failed.match(/data-t-state="([a-z]+)"/) || [])[1], disabled: failed.includes("aria-disabled") };
  const abs = QuantCarousel.cardHtml(IQ2, {});
  out.cardAbsent = { focus: abs.includes('data-quant-focus="hf:acme/model:IQ2_XS"'), name: abs.includes('data-quant-name="IQ2_XS"'),
                     build: abs.includes("data-build-card"), cls: abs.includes("is-absent") };
  out.cardUnweighed = QuantCarousel.cardHtml(UD2, {}).includes("is-unweighed");
  const ro = QuantCarousel.cardHtml(Q8, { on: true, pressable: false });
  out.cardReadonly = { tag: ro.startsWith("<div"), hook: ro.includes("data-build-card"), current: ro.includes('aria-current="true"') };
  out.cardStatus = { here: press.includes("launch-quant-card-status is-here"), absent: abs.includes("launch-quant-card-status is-absent"),
                     hereMark: press.includes('launch-quant-card-status-mark" aria-hidden="true">⟦installed⟧'),
                     absentMark: abs.includes('launch-quant-card-status-mark" aria-hidden="true">⟦download⟧'),
                     readonly: ro.includes("launch-quant-card-status is-here") };
  const roAbs = QuantCarousel.cardHtml(IQ2, { pressable: false });
  out.cardSavedDownload = { link: roAbs.includes('<a class="launch-quant-card-status is-absent" href="/hf?repo='),
                            pick: roAbs.includes("pick=IQ2_XS"),
                            pressableSpan: abs.includes('<span class="launch-quant-card-status is-absent" data-quant-download="'),
                            pressablePair: abs.includes("IQ2_XS\""),
                            pressableNoLink: !abs.includes('<a class="launch-quant-card-status') };
}

// ── the line of the selected ──
{
  const hereRow = QuantCarousel.selrowHtml(Q4, {});
  out.selHere = { name: hereRow.includes('launch-quant-selrow-name">Q4_K_M<'), weight: hereRow.includes("17.6 GiB"),
                  share: hereRow.includes("28% of F16"), state: hereRow.includes(en.quantRowHere), fetch: hereRow.includes("data-quant-download") };
  const absRow = QuantCarousel.selrowHtml(IQ2, {});
  out.selAbsent = { fetch: absRow.includes('data-quant-download="acme/model|IQ2_XS"'), word: absRow.includes(`>${en.quantRowDownload}<`),
                    hint: absRow.includes("launch-quant-fetch-hint"), state: absRow.includes(en.quantRowNotHere) };
  out.selReadonly = QuantCarousel.selrowHtml(IQ2, { pressable: false }).includes("data-quant-download");
  const lackRow = QuantCarousel.selrowHtml(here("Q8_K_XL", "m/x.gguf", 8, 8, { ok: false, lack: { state: "parts" }, detail: "1 of 9 parts", sizeGb: 0.01, why: "1 of 9 parts — fetch the rest" }), {});
  out.selLack = { weight: lackRow.includes("GB"), why: lackRow.includes("fetch the rest") };
}

// ── the whole step ──
{
  const builder = (over = {}) => ({ picked: { quant: "" }, quantView: "", pathKey: () => "draft:box",
    quantRowView: () => ({ entries: [IQ2, Q4, Q8, UD2], state: "read" }), cards: () => [], noneWords: () => "", ...over });
  const draft = QuantCarousel.html({ builder: builder({ picked: { quant: "m/Q4_K_M.gguf" } }) }, { pressable: true });
  out.stepDraft = { axis: draft.indexOf('data-t="launch-quant-axis"'), carousel: draft.indexOf('data-t="launch-quant-carousel"'),
                    sel: draft.indexOf('data-t="launch-quant-selrow"'), selected: draft.includes('data-selected="m/Q4_K_M.gguf"'),
                    fetch: draft.includes('class="launch-quant-fetch"'), unweighed: draft.includes("UD-Q2_0") };
  const viewed = QuantCarousel.html({ builder: builder({ picked: { quant: "m/Q4_K_M.gguf" }, quantView: "hf:acme/model:IQ2_XS" }) }, { pressable: true });
  out.stepView = { selected: viewed.includes('data-selected="hf:acme/model:IQ2_XS"'), fetch: viewed.includes('class="launch-quant-fetch"') };
  const saved = QuantCarousel.html({ builder: builder(), facts: { quant: "Q8_0" } }, { pressable: false, onName: "Q8_0" });
  out.stepSaved = { selected: saved.includes('data-selected="m/Q8_0.gguf"'), fetch: saved.includes('class="launch-quant-fetch"'), build: saved.includes("data-build-card") };
  out.stepAsking = QuantCarousel.html({ builder: builder({ quantRowView: () => ({ entries: [Q4], state: "asking" }) }) }, {}).includes("checking Hugging Face");
  out.stepFailed = QuantCarousel.html({ builder: builder({ quantRowView: () => ({ entries: [Q4], state: "failed" }) }) }, {}).includes("Hugging Face did not answer");
  const one = QuantCarousel.carouselHtml({ builder: builder() }, [Q4], Q4, true);
  out.carouselOne = { edges: one.includes("launch-quant-edge"), arrow: one.includes("data-quant-arrow"), swipe: one.includes("launch-quant-swipe"),
                      help: one.includes('href="/quants"') };
  const many = QuantCarousel.carouselHtml({ builder: builder() }, [IQ2, Q4, Q8], Q4, true);
  if (many.includes("launch-quant-edge")) throw Error("quality labels already on the axis");
  out.carouselMany = { worse: many.includes('data-quant-arrow="-1"'), better: many.includes('data-quant-arrow="1"'),
                       viewport: many.includes("data-quant-viewport"), stage: many.includes('data-stage-key="draft:box"'),
                       hook: many.includes(" data-quant-carousel ") };
}

// ── the scroll memory ──
{
  const c = new QuantCarousel();
  const card = { dataset: { quantKey: "k2" }, getBoundingClientRect: () => ({ left: 300, width: 210 }) };
  const viewport = { scrollLeft: 0, getBoundingClientRect: () => ({ left: 0, width: 600 }), querySelectorAll: () => [card] };
  const carousel = { dataset: { stageKey: "s", selected: "k2" }, querySelector: (sel) => (sel === "[data-quant-viewport]" ? viewport : null) };
  const doc = { querySelectorAll: (sel) => (sel === "[data-quant-carousel]" ? [carousel] : []) };
  c.mounted(doc);
  out.scrollCentre = { left: viewport.scrollLeft, selected: c.pos.get("s").selected };
  // The same selection keeps where the operator scrolled (the scroll listener keeps rec.scroll; here it is seeded as the listener would).
  c.pos.set("s", { scroll: 222, selected: "k2" });
  viewport.scrollLeft = 0;
  c.mounted(doc);
  out.scrollKeep = viewport.scrollLeft;
}
''' + emit("out")


def section_pos(got):
    print("место на оси (логарифмический разброс):")
    p = got["pos"]
    check(p["lo"] == 4 and p["hi"] == 96,
          f"ось от наименьшего среднего таблицы (0.5) до эталона (16): края 4% и 96%, место для крайних точек (получено {p['lo']}, {p['hi']})")
    check(p["below"] == 4 and p["above"] == 96,
          f"negative: вне диапазона — прижато к краю, не улетело за ось (получено {p['below']}, {p['above']})")
    check(p["order"] == sorted(p["order"]) and len(set(p["order"])) == 5 and 4 < p["mid"] < 96,
          f"монотонно: больше среднего — правее, низкие кванты не сдавлены в угол (получено {p['order']})")


def section_chip(got):
    print("бирка и вес — одно чтение таблицы:")
    c = got["chip"]
    check(c["q4"]["words"] == "4.5 bits · the usual balance" and c["q4"]["tone"] == "mid"
          and c["q8"]["words"] == "8 bits · near-lossless" and c["q8"]["tone"] == "top",
          f"взвешенный квант — средние биты и полоса, те же что /quants и чип карточки (получено {c['q4']}, {c['q8']})")
    check(c["ud"]["words"] == "2 bits · ?" and c["ud"]["tone"] == "",
          f"невзвешенный с известными битами — номинальные биты и «?», без тона: качество неизвестно, сказано, не угадано (получено {c['ud']})")
    check(c["unknown"]["words"] == "what it means" and c["unknown"]["tone"] == "",
          f"negative: имя, которое никто не читает, — «что значит», без цифр (получено {c['unknown']})")
    s = got["size"]
    check(s["q4"] == "17.6 GiB" and s["big"] == "158 GiB" and s["small"] == "0.0 GiB" and s["none"] == "" and s["hereCard"] == "30.2 GiB",
          f"вес по правилу библиотеки (>=100 — целый, иначе десятые); negative: нет веса — пусто, не «0 GiB» (получено {s})")
    check(got["hfUrl"] == "/hf?repo=acme%2Fmodel&pick=IQ2_XS",
          f"«скачать» ведёт на /hf с репозиторием и квантом в адресе, оба закодированы (получено {got['hfUrl']})")


def section_axis(got):
    print("ось качества:")
    n = got["axisNone"]
    check(n["state"] == "none" and n["note"] and not n["on"] and not n["udDot"] and n["dots"] == 3,
          f"ничего не выбрано — сказано словами, не отмечено; невзвешенный без точки; точки только у взвешенных (получено {n})")
    o = got["axisOn"]
    check(o["state"] == "placed" and o["mark"] and o["current"] and o["label"] and not o["note"] and o["left"],
          f"выбранный — точка больше, с именем, в своей полосе, на своём среднем; места есть — заметка не нужна (получено {o})")
    u = got["axisUnknown"]
    check(u["state"] == "unknown" and u["note"] and not u["on"],
          f"невзвешенный выбранный — сказано его именем, точки нет и не отмечена (получено {u})")
    check(got["axisAbsent"], "negative: отсутствующий квант — точка полая (is-absent), но на своём месте")


def section_card(got):
    print("короткая карточка:")
    h = got["cardHere"]
    check(h["hook"] and h["state"] == "ok" and h["pressed"] and not h["disabled"] and h["tag"] and not h["verdict"],
          f"файл на машине — нажатие в сборку (крюк билдера), состояние билдера, без вердикта (получено {h})")
    o = got["cardOn"]
    check(o["on"] and o["tick"] and o["pressed"] and o["state"] == "on", f"выбранная — с галочкой, is-on, aria-pressed (получено {o})")
    r = got["cardRefused"]
    check(r["state"] == "blocked" and r["disabled"] and r["cls"],
          f"негодный — состояние билдера blocked, aria-disabled, is-blocked: в руку не берут (получено {r})")
    check(got["cardVerdict"], "сломанный файл — вердикт своей строкой на карточке, не в подсказке")
    f = got["cardFailed"]
    check(f["cls"] and f["state"] == "failed" and not f["disabled"],
          f"прошлая неудачная загрузка — is-failed, failed, но берут (без aria-disabled): оператор пробует сознательно (получено {f})")
    a = got["cardAbsent"]
    check(a["focus"] and a["name"] and not a["build"] and a["cls"],
          f"отсутствующий — нажатие только смотреть (data-quant-focus), не в сборку и не в руку (получено {a})")
    check(got["cardUnweighed"], "невзвешенный отсутствующий — is-unweighed (серый с «?»)")
    ro = got["cardReadonly"]
    check(ro["tag"] and not ro["hook"] and ro["current"],
          f"negative: сохранённая сборка читает — div без крюка выбора, свой квант aria-current (получено {ro})")
    st = got["cardStatus"]
    check(st["here"] and st["absent"] and st["hereMark"] and st["absentMark"] and st["readonly"],
          f"бейдж статуса на каждой карточке (выбранный макет «Вариант 1»): на машине — is-here с ✓, отсутствующий — is-absent с ⤓, и в читающей сборке тоже (получено {st})")
    sd = got["cardSavedDownload"]
    check(sd["link"] and sd["pick"] and sd["pressableSpan"] and sd["pressablePair"] and sd["pressableNoLink"],
          f"бейдж отсутствующего ведёт на /hf в каждом режиме: сохранённая сборка — ссылка (repo+pick), нажимаемая — span с data-quant-download (repo|quant), без вложенной ссылки (получено {sd})")


def section_selrow(got):
    print("строка выбранного:")
    h = got["selHere"]
    check(h["name"] and h["weight"] and h["share"] and h["state"] and not h["fetch"],
          f"имя, вес, доля F16 и «на машине» — один раз; у файла на машине кнопки «скачать» нет (получено {h})")
    a = got["selAbsent"]
    check(a["fetch"] and a["word"] and a["hint"] and a["state"],
          f"отсутствующий — одна кнопка «скачать» (repo|quant) и подсказка куда ведёт, «нет на машине» (получено {a})")
    check(not got["selReadonly"], "negative: сохранённая сборка — кнопки «скачать» нет")
    l = got["selLack"]
    check(not l["weight"] and l["why"],
          f"сломанный выбранный — вес не повторён (вердикт на карточке), причина в строке (получено {l})")


def section_step(got):
    print("весь шаг:")
    d = got["stepDraft"]
    check(0 <= d["axis"] < d["carousel"] < d["sel"] and d["selected"] and not d["fetch"] and d["unweighed"],
          f"ось над каруселью над строкой; выбран сборочный квант, кнопки нет, невзвешенный назван (получено {d})")
    v = got["stepView"]
    check(v["selected"] and v["fetch"],
          f"просмотр отсутствующего — выбран он (не сборочный), кнопка «скачать» есть (получено {v})")
    s = got["stepSaved"]
    check(s["selected"] and not s["fetch"] and not s["build"],
          f"negative: сохранённая сборка отмечает свой квант по имени, без кнопки и без крюка выбора (получено {s})")
    check(got["stepAsking"] and got["stepFailed"],
          "чтение хаба: ещё спрашиваю / не дозвонился — своими словами под линией, не «других квантов нет»")
    one = got["carouselOne"]
    check(not one["edges"] and not one["arrow"] and not one["swipe"] and one["help"],
          f"negative: одно место — без краёв, стрелок и подсказки листать; плитка /quants на месте (получено {one})")
    m = got["carouselMany"]
    check(m["worse"] and m["better"] and m["viewport"] and m["stage"] and m["hook"],
          f"много мест — края хуже/лучше, стрелки в обе стороны, viewport, ключ сцены; negative: блок несёт data-quant-carousel — тот самый атрибут, что ищут bind/mounted (без него прокрутка и центровка не находят карусель) (получено {m})")


def section_scroll(got):
    print("память прокрутки:")
    c = got["scrollCentre"]
    check(c["left"] == 105 and c["selected"] == "k2",
          f"новый выбор — карточка по центру (300+105-300=105), выбор запомнен (получено {c})")
    check(got["scrollKeep"] == 222,
          f"negative: тот же выбор — прокрутка оператора сохранена (222), не сброшена в начало (получено {got['scrollKeep']})")


def main():
    node = find_node()
    if node is None:
        print("js quant-carousel: SKIPPED — node не найден")
        return 0
    probe = ROOT / "scripts" / ".probe_quant_carousel.tmp.mjs"
    probe.write_text(PROBE, encoding="utf-8")
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": "i18n", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        proc = subprocess.run(probe_args(node, ROOT / "scripts" / "_js_harness.mjs", probe), capture_output=True, text=True, env=env, timeout=90)
    finally:
        probe.unlink(missing_ok=True)
    if proc.returncode != 0:
        print("js quant-carousel: FAILED — харнесс не отработал")
        print(proc.stdout[-2000:])
        print(proc.stderr[-2000:])
        return 1
    got = json.loads(proc.stdout.strip().splitlines()[-1])
    section_pos(got)
    section_chip(got)
    section_axis(got)
    section_card(got)
    section_selrow(got)
    section_step(got)
    section_scroll(got)
    if _fail:
        print(f"\njs quant-carousel FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("js quant-carousel OK: ось, короткие карточки, строка выбранного, «скачать» на /hf без автоскачки, память прокрутки — значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
