#!/usr/bin/env python3
"""The «Engine ID» step of a machine's page in a real Chrome (issue #748): what only a browser knows.

What the step says, state by state, is test_js_engine_step.py's, in node. Here is where it stands and what a hand does with it: whether the row of
facts is one line and all three parts of a saved build are in sight in a low block, in every language; whether every engine ID of a new build is
seen without scrolling, and no tile moves when one is picked; whether a menu is cut by the block it stands in; where the keyboard goes when a press
goes away with what it did; the same tiles in a saved build's settings. The page is drawn over the real modules and stylesheets of this tree, with
made-up models and engine IDs; the mouse, the keys and a finger are Chrome's own.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_engine_step_chrome.py [--only words-of-a-case]
"""
import argparse
import calendar
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import ROOT  # noqa: E402
from test_js_model_card_chrome import NameCases, PAGE, Runner  # noqa: E402

#: What this step's page has over the Model step's (test_js_model_card_chrome.py PAGE): the engines, their IDs and marks, and how the step is read.
STEP = r"""
<script type="module">
while (!window.page && !window.problem) await new Promise((done) => setTimeout(done, 5));
try {
const { AliasCatalogReader } = await import("/static/js/build-values.js");
const { ModelFitsReading } = await import("/static/js/model-fits.js");
const { setTopology } = await import("/static/js/state.js");
const { UI_MENUS } = await import("/static/js/ui-menus.js");
const { CELL_SETTINGS: settings } = await import("/static/js/cell-settings.js");
UI_MENUS.bind();
const { made, build, models, draw, node, topology } = page;
build.engineCatalog = made.catalog;
AliasCatalogReader.PAGE.data = { ok: true, groups: made.groups, aliases: made.aliases, roles: [], unread: 0, engineIds: made.ids };
Object.assign(ModelFitsReading.PAGE, { fits: made.fits, state: "read" });
// What the page writes is kept as the controller keeps it: the marks of the models and the owner's blocks of engines.
const wrote = [];
ModelFitsReading.PAGE.post = async (path, { model, engineId, fit }) => {
  if (page.slow) await new Promise((done) => setTimeout(done, page.slow));   // a real answer takes its time, and the star is shut meanwhile
  const { [engineId]: gone, ...rest } = made.fits[model] || {};
  made.fits[model] = fit ? { ...rest, [engineId]: { source: "manual", at: null } } : rest;
  wrote.push([model, engineId, fit]);
  return { ok: true, model, fits: made.fits[model] };
};
build.panel.deps.write = async (path, { model, runner, unwanted }) => {
  const { [runner]: gone, ...rest } = made.blocks[model] || {};
  made.blocks[model] = unwanted ? { ...rest, [runner]: true } : rest;
  wrote.push([model, runner, unwanted]);
};
build.ask = async () => ({ sets: [], warnings: structuredClone(made.blocks), engineCatalog: made.catalog });
await models.readTexts();
// The form a saved build's settings are read from and written to: it keeps what is put into it, and sends nothing.
const kept = (key) => node.servers.find((server) => server.cellId === key);
const form = { key: "", held: { hostId: "box" }, heard: {}, picks: [],
  holds: (key) => !!form.key && form.key === String(key), cellId: () => form.key, hostId: () => "box", element: () => null, mount: () => true,
  fill: (key) => { const { slotConfig, slotValues, engineId } = kept(key); Object.assign(form, { key: String(key), config: { ...slotConfig }, values: { ...slotValues }, number: engineId }); form.say("filled"); return true; },
  runner: () => form.config.RUNNER, engineId: () => form.number, read: () => ({ ...form.config }), readAs: () => form.read(), valuesNow: () => ({ ...form.values }), putValues: (next) => { form.values = { ...next }; },
  pick: (number, engine) => { form.picks.push(number); form.number = number; form.config.RUNNER = engine; },
  on: (kind, heard) => { (form.heard[kind] ||= []).push(heard); }, say: (kind, ...said) => { for (const heard of form.heard[kind] || []) heard(...said); } };
settings.basisAsk = async () => "values";
settings.bind(document, { form, admin: () => true, catalog: { data: { sets: [], meanings: [], engineCatalog: made.catalog }, read: async () => ({}), favorites: null } });
const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
const words = (el) => el.innerText.replace(/\s+/g, " ").trim();
const all = (what, from = document) => [...from.querySelectorAll(what)];
const cut = (el) => el.scrollWidth > el.clientWidth + 1;
const seen = (el) => el.getClientRects().length > 0;
/** The signs of `el` in the order an eye meets them from the left, whatever their order in the text; a mark that takes no room is not met. */
const eyed = (el) => {
  const met = [], range = document.createRange(), texts = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let text = texts.nextNode(); text; text = texts.nextNode()) for (let i = 0; i < text.length; i += 1) {
    range.setStart(text, i); range.setEnd(text, i + 1);
    const box = range.getBoundingClientRect();
    if (box.width && text.data[i].trim()) met.push([box.left, text.data[i]]);
  }
  return met.sort((a, b) => a[0] - b[0]).map(([, sign]) => sign).join("");
};
const [wide, high] = [1, 2].map(() => document.head.appendChild(document.createElement("style")));
Object.assign(page, {
  wrote,
  /** The stage given a height of its own, whatever the window's. */
  high(px) { high.textContent = `[data-build-stage] { height: ${px}px !important; max-height: ${px}px !important; min-height: 0 !important; }`; },
  /** A new build of a model, its step the engine's, with `picked` in the place or nothing. */
  fresh(model, picked = "") { page.inspect(""); models.pick(model); draw(); if (picked) build.pick("engine", picked); else build.unpick("engine"); build.step = "engine"; draw(); },
  /** The tiles in sight as an eye reads them, each with its IDs in sight; `list` is what scrolls them. */
  grid() {
    const list = document.querySelector("[data-stage-list]") || document.querySelector("[data-build-stage]"), box = document.querySelector("[data-fit-grid]");
    const look = (el) => { const s = getComputedStyle(el); return { line: s.borderTopStyle, color: s.borderTopColor, ring: s.boxShadow }; };
    return {
      list: { ...at(list), outer: list.offsetWidth, high: list.clientHeight, holds: list.scrollHeight, wide: list.clientWidth, spread: list.scrollWidth },
      columns: getComputedStyle(box.querySelector(".fit-grid")).gridTemplateColumns.split(" ").length, bar: at(box.querySelector(".fit-grid-bar")), empty: all(".fit-grid-empty", box).filter(seen).map(words),
      tiles: all(".engine-tile", box).filter(seen).map((tile) => {
        const said = tile.querySelector(".engine-tile-said"), more = tile.querySelector(".ui-menu > .ui-btn"), box = at(tile), room = said && at(said);
        return { id: tile.dataset.tId, state: tile.dataset.tState, at: box, ...look(tile), says: said && words(said), whole: !said || (!cut(said) && said.scrollHeight <= said.clientHeight + 1 && room.left >= box.left && room.right <= box.right && room.bottom <= at(tile.querySelector(".engine-tile-versions")).top),
          more: more && { at: at(more), seen: Number(getComputedStyle(more).opacity) },
          ids: all(".engine-version-box", tile).filter(seen).map((one) => {
            const press = one.querySelector(".engine-version"), star = one.querySelector(".fit-card-star"), last = [...press.children].at(-1);
            return { key: words(press.querySelector(".eid-number")), at: at(press), says: words(press), ends: at(last).right, on: press.getAttribute("aria-pressed") === "true", shut: press.disabled || press.getAttribute("aria-disabled") === "true",
                     ...look(press), ran: eyed(press.querySelector(".engine-version-ran") || document.createElement("i")), star: star && { at: at(star), on: star.getAttribute("aria-pressed") === "true" }, cut: all("bdi", press).filter(cut).map(words) };
          }) };
      }),
    };
  },
  /** The list of a menu that stands open, and whether a hand can press each of its items where it is. */
  menu() {
    const list = document.querySelector(".ui-menu-list:not([hidden])");
    return list && { at: at(list), items: all(".ui-menu-item", list).map((item) => { const r = at(item); return { says: words(item), at: r, top: !!document.elementFromPoint((r.left + r.right) / 2, (r.top + r.bottom) / 2)?.closest(".ui-menu-item")?.isSameNode(item) }; }) };
  },
  /** The stage given the width it has beside the machine's list in a window of its own; 0 takes the width back. */
  wide(px) { wide.textContent = px ? `.machine-build.is-path { width: ${px + 310}px; }` : ""; },
  /** A saved build shown, its step the engine's; `over` is what the machine reports of it. */
  async saved(id, over = {}, step = "engine") {
    Object.assign(node.servers.find((server) => server.cellId === id), over);
    setTopology({ ...topology });
    page.inspect(id, step);
  },
  form, settings,
  /** The settings of a saved build with the list of the engine IDs open. */
  async settle(id) { await page.saved(id, {}, "params"); await settings.open(id, document); if (!settings.picking) settings.togglePicker(document); page.draw(); },
  /** What the machine reports of a build, as the board takes it: the block is written again in place, not drawn whole. */
  report(id, over) { Object.assign(node.servers.find((server) => server.cellId === id), over); page.patch(); },
  /** The step as an eye reads it. */
  step() {
    const stage = document.querySelector("[data-build-stage]"), row = stage.querySelector(".stage-facts"), card = stage.querySelector(".stage-card");
    const inner = getComputedStyle(stage);
    return {
      stage: { ...at(stage), high: stage.clientHeight, holds: stage.scrollHeight, wide: stage.clientWidth, spread: stage.scrollWidth,
               from: stage.getBoundingClientRect().left + parseFloat(inner.paddingLeft), to: stage.getBoundingClientRect().left + stage.clientWidth - parseFloat(inner.paddingRight) },
      row: { ...at(row), ends: all(".stage-ends > *", row).map((el) => ({ says: words(el), at: at(el) })),
             facts: all("dl > div", row).map((one) => ({ id: one.dataset.tId, says: words(one), hover: one.title, at: at(one), word: cut(one.querySelector("dt")), value: cut(one.querySelector("dd")), color: getComputedStyle(one.querySelector("dd")).color })) },
      parts: card && all(".stage-part", card).map((part) => ({ id: part.dataset.tId, at: at(part), says: words(part) })),
      card: card && at(card),
    };
  },
  /** The press that holds the keyboard, by its words or the step's name. */
  held() { const el = document.activeElement; return el === document.body ? "" : el.dataset.buildStep ? `step ${el.dataset.buildStep}` : `${el.tagName.toLowerCase()} ${el.getAttribute("aria-label") || words(el)}`; },
});
draw();
page.ready = true;
} catch (error) { window.problem = error.stack; }
</script>
"""


class MadeUp:
    """Models and engine IDs nobody has. The engines are the caravan's own registry (contract/controller.json), with an engine more that starts by its
    own line and two that came by a link; the machine is «Test»."""

    RAN = calendar.timegm((time.gmtime().tm_year, 12, 21, 12, 0, 0))   # a day of this year is said with no year
    #: That day as an eye meets it from the left in each language. An Arabic one is read from the right: 21, the stroke, 12.
    DAY = {"ru": "21.12", "en": "12/21", "de": "21.12.", "es": "21/12", "zh": "12/21", "ar": "12/21"}
    #: The first has started with an ID and is marked for another, the second has started with one, the third has no mark at all.
    MODEL, ROBOT, PLAIN = "Tern-35B-A3B-Basalt", "tern-robot-3b-GGUF", "Tern-Plain-7B-GGUF"

    #: number, engine, version, name of its own, on the machine.
    IDS = (("E1", "vllm", "0.31.0"), ("E2", "llama-server", "v1.2.0", None, False), ("E3", "llama-server", "v1.2.1"), ("E4", "prism", "prism-b10700-adfffbe", None, False), ("E5", "prism", "prism-b12200-f702476"),
           ("E6", "strata", "v0.3.1", None, False), ("E7", "strata", "v0.3.4"), ("E8", "strata-ds", "v0.3.2.1"), ("E9", "inferssd", "v0.2.1"), ("E10", "gr00t", "n1.8-release-12-gd2b7e75"), ("E11", "whisper", "1.3.1"),
           ("E12", "moonshine", "0.2.6"), ("E13", "transcribe", "b6a6aca"), ("E14", "seamless", "5.16.0"), ("E15", "translate", "5.16.0"), ("E16", "personaplex", "3428dfd"), ("E17", "lfm-audio", "v1.4.0"),
           ("E18", "step-audio2", "0.31.0"), ("E19", "qwen3-omni", "0.31.0"), ("E20", "qwen3-tts", "0.31.0"), ("E21", "basalt", "0.12.0"), ("E22", "basalt", "0.7.0"), ("E23", "voice-clone", "074ca6d"),
           ("E24", "minicpm-omni", "b290"), ("E25", "custom", None), ("E26", "ollama", None), ("E27", "lmstudio", None), ("E28", "linkr", "v0.4.0"), ("E30", "linkd", "t0003"), ("E32", "strata", "v0.3.9"), ("E33", "basalt", "0.9.0"),
           ("E34", "lineengine", "v0.3.20-poly.15", "LineEngine v0.3.20-poly.15"))
    #: How many aliases have a command on an ID; the rest have none.
    COMMANDS = {"E1": 14, "E2": 81, "E3": 81, "E4": 74, "E5": 74, "E6": 6, "E7": 6, "E8": 2, "E9": 3, "E10": 3, "E21": 7, "E22": 7, "E30": 3, "E32": 6, "E33": 7, "E34": 6}
    JOBS = {"gr00t": ["robot-policy"], "whisper": ["asr"], "moonshine": ["asr", "tts"], "transcribe": ["asr"], "seamless": ["speech-translate"], "translate": ["translate"], "personaplex": ["voice-chat"],
            "lfm-audio": ["tts"], "step-audio2": ["llm", "voice-chat"], "qwen3-omni": ["llm", "voice-chat"], "qwen3-tts": ["tts"], "voice-clone": ["tts"], "minicpm-omni": ["voice-chat"],
            "custom": None, "ollama": None, "lmstudio": None}

    def __init__(self):
        self.runners = json.loads((ROOT / "contract" / "controller.json").read_text(encoding="utf-8"))["runners"]
        self.catalog = [{"id": row["id"], "name": None, "labelKey": row.get("labelKey") or "", "noteKey": row.get("noteKey") or "", "icon": row.get("icon") or "", "registered": True, "package": "catalog",
                         "jobs": self.JOBS.get(row["id"], ["llm"])}
                        for row in self.runners] + [{"id": one, "name": None, "icon": "", "registered": False, "package": "link", "jobs": ["llm"]} for one in ("linkd", "linkr")]
        self.ids = [self.id(*said) for said in self.IDS]
        self.rows = [{"kind": "model", "path": f"{name}/acme/Q4/{name}-Q4.gguf", "sizeGb": 17.6, "ggufMeta": {"contextLength": 262144}} for name in (self.MODEL, self.ROBOT, self.PLAIN)]
        self.folders, self.ratings, self.blocks = [], {}, {}
        self.fits = {self.MODEL: {"E33": {"source": "auto", "at": self.RAN}, "E22": {"source": "manual", "at": None}}, self.ROBOT: {"E10": {"source": "auto", "at": self.RAN}}}
        self.notes = {"notes": {}, "params": {}, "comments": {}, "runners": [{**row, "note": ""} for row in self.catalog], "limits": {"note": 1000, "params": 4000, "comment": 1000}}
        self.servers = [self.server("c1", "basalt", "E33", self.rows[0]["path"]), self.server("c2", "gr00t", "E10", self.rows[1]["path"]), self.server("c3", "llama-server", "E3", self.rows[2]["path"])]
        self.groups = [{"id": "made", "label": "Made up"}]
        self.aliases = [{"id": f"made-{n}", "name": f"Setting {n}", "comment": "", "group": "made", "place": n, "role": None, "template": {"type": "text"},
                         "commands": {number: {"words": [f"--made-{n}", "{v}"]} for number, most in self.COMMANDS.items() if n < most}} for n in range(max(self.COMMANDS.values()))]

    @staticmethod
    def id(number, engine, version, name=None, here=True):
        return {"number": number, "rowId": f"row-{number}", "name": name, "engine": engine, "version": None, "resolvedVersion": version, "place": None, "assemblies": 1, "commands": 3,
                "missingMachines": [] if here else [{"hostId": "box", "name": "Test"}], "commandOffers": 0, "reservedFlags": [], "fromCommands": True, "serviceFields": [],
                **({"ownLine": {"refusal": None, "modelField": "MODEL_FILE"}} if engine == "lineengine" else {})}

    @staticmethod
    def server(cell, runner, engine_id, path):
        return {"cellId": cell, "phase": "running", "status": "running", "engineId": engine_id, "slotConfig": {"RUNNER": runner, "MODEL_FILE": path}}

    def html(self):
        said = json.dumps(vars(self), ensure_ascii=False).replace("</", "<\\/")
        return f'<script type="application/json" id="made-up">{said}</script>'


class Cases:
    """The page, and what every case of the step does with it."""

    LANGS = ("ru", "en", "de", "es", "zh", "ar")
    #: What the page says of itself once it can be read (`window.page`).
    READY = "ready"

    def __init__(self, page):
        self.page = page

    def open(self, *size, **how):
        page = self.page.open(*size, **how)
        for _ in range(200):
            if page.eval(f"!!window.problem || !!window.page?.{self.READY}"):
                break
            time.sleep(.02)
        assert not page.eval("window.problem || ''"), page.eval("window.problem")
        return page

    def step(self):
        return self.page.eval("page.step()")

    def tongues(self, width, **how):
        """Every language in a window of that width: one page, its words changed — a page of its own for each is six times as long."""
        page = self.open(width, 900, **how)
        for lang in self.LANGS:
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            yield lang


    def one_line(self, where, narrow=False):
        """The row of facts is one line, its presses and links at its end over no word of it. A version or a type is cut, never to nothing, and where the
        words are long for a `narrow` stage what comes after them too; the ID itself is whole, and what is cut is whole in its hover."""
        got = self.step()
        row, stage = got["row"], got["stage"]
        assert stage["spread"] <= stage["wide"], (where, "nothing is scrolled sideways", stage)
        assert len({round(fact["at"]["top"]) for fact in row["facts"]}) == 1 and row["bottom"] - row["top"] < 40, (where, "one line of facts", row)
        for fact in row["facts"]:
            assert not fact["value"] and not fact["word"] or fact["id"] in ("version", "job", *(("host", "fit") if narrow else ())), (where, "only a version or a type is cut", fact)
            assert not fact["value"] or fact["says"].endswith(fact["hover"]), (where, "the hover has it whole", fact)
            assert fact["at"]["right"] - fact["at"]["left"] >= 40, (where, "what is cut says something still", fact)
        ends = row["ends"]
        assert abs(ends[-1]["at"]["right"] - stage["to"]) < 5 and all(fact["at"]["right"] < ends[0]["at"]["left"] for fact in row["facts"]), (where, "what stands at the row's end stands over nobody", row)
        return got


class SavedCases(Cases):
    """A saved build: the row of facts, the card, the hands."""

    #: The states in which the card holds the most: the long words of each beside its two presses.
    STATES = {"running": {"phase": "running"}, "starting": {"phase": "loading"}, "broken": {"phase": "broken"}, "failed": {"phase": "error"}, "stopped": {"phase": "stopped"}}

    def row(self):
        """The facts are one line on every computer's stage, whatever they are: a long version or type gives up its room, the rest is whole."""
        for width in (1432, 1840, 1101):
            for lang in self.tongues(width):
                for cell in ("c1", "c2"):
                    self.page.eval(f"page.saved('{cell}')")
                    stage = self.one_line((width, lang, cell))["stage"]
                    assert stage["holds"] <= stage["high"], (width, lang, cell, "nothing of the step is scrolled for", stage)

    def late_ids(self):
        """On a direct link the list receives the IDs while the assembly stays mounted."""
        page = self.open()
        seen = page.eval("""(async()=>{
          const {AliasCatalogReader}=await import("/static/js/build-values.js");
          const reader=AliasCatalogReader.PAGE, data=reader.data;
          await page.saved("c1");
          let answer;
          reader.data=null;reader.asking=new Promise(done=>{answer=()=>{reader.data=data;reader.asking=null;done(data)}});
          page.build.idsAsked=null;
          page.draw();
          const row=document.querySelector('[data-machine-model="Tern-35B-A3B-Basalt"]');
          const chips=()=>row.querySelectorAll('[data-t="model-fit"]').length;
          const before=chips();
          answer();await page.build.idsAsked;
          return [before, chips(), row.isConnected, !!page.build.train];
        })()""")
        assert seen == [0, 2, True, True], seen

    def marks(self):
        """The check at the end of a phone step never covers the last letters of its caption."""
        for lang in self.tongues(390, touch=True):
            self.page.eval("page.saved('c1')")
            gaps = self.page.eval("""[...document.querySelectorAll('.launch-path-mark:not(:empty)')].map(mark =>
                mark.getBoundingClientRect().left - mark.parentElement.querySelector('small').getBoundingClientRect().right)""")
            assert len(gaps) >= 3 and min(gaps) >= 0, (lang, gaps)

    def versions(self):
        """A second line of versions leaves both actions in sight at the compact stage height."""
        for lang in self.LANGS:
            page = self.open(1024, 768, lang=lang)
            page.eval("page.wide(666)")
            for count in (3, 4):
                if count == 4:
                    page.eval("""page.made.ids.push({...page.made.ids.find(id => id.number === "E21"),
                                  number: "E35", rowId: "row-35", resolvedVersion: "0.6.0"})""")
                page.eval("page.saved('c1')")
                stage = self.step()["stage"]
                buttons = page.eval("""[...document.querySelectorAll('.stage-acts button')].map(button => {
                    const r = button.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom];
                })""")
                assert page.eval("document.querySelectorAll('.engine-versions li').length") == count, (lang, count)
                assert len(buttons) == 2 and all(stage["left"] <= x < right <= stage["right"] and stage["top"] <= y < bottom <= stage["bottom"]
                                                 for x, y, right, bottom in buttons), (lang, count, stage, buttons)
                assert stage["holds"] <= stage["high"], (lang, count, stage)

    def vertical_swipe(self):
        """The path scrolls sideways on a phone. A vertical swipe over it still scrolls the page."""
        page = self.open(390, 600, touch=True)
        page.eval("page.saved('c1')")
        strip = "[data-build-nodes]"
        page.eval("document.querySelector('[data-build-nodes]').scrollIntoView({block:'end'})")
        x, y = page.middle(strip)
        for kind, at in (("touchStart", y), *(("touchMove", y - part * 20) for part in range(1, 8)), ("touchEnd", None)):
            page.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [] if at is None else [{"x": x, "y": at}]})
            time.sleep(.025)
        assert page.middle(strip)[1] < y - 50, (y, page.middle(strip))

    def card(self):
        """All three parts are in sight in a low block, in every language and state, on the stage of a window of 1440 px: the number of its floor
        (launch-path.css) is the highest of what this measures."""
        highest = {}
        for lang in self.LANGS:
            page = self.open(1440, 300, lang=lang)
            page.eval("page.wide(738)")
            for state, over in self.STATES.items():
                page.eval(f"page.saved('c1', {json.dumps(over)})")
                got = self.step()
                stage, card = got["stage"], got["card"]
                assert [part["id"] for part in got["parts"]] == ["versions", "basalt", "change"], got["parts"]
                assert stage["holds"] <= stage["high"] and card["bottom"] <= stage["bottom"], (lang, state, "the parts stand in the block without scrolling", stage, card)
                highest[lang] = max(highest.get(lang, 0), round(card["bottom"] - stage["top"] + 12))
        print("  what the step takes, px:", highest, "· its room:", stage["high"], "· the stage's width:", stage["wide"])

        assert stage["wide"] == 738, ("the stage of a window of 1440 px", stage)

    def presses(self):
        """«Stop» by the keyboard, the build stops, its lock is released: the keyboard is never thrown to the top of the page."""
        page = self.open()
        page.eval("page.saved('c1')")
        page.eval("document.querySelector('.stage-acts .is-power').focus()")
        page.eval("page.report('c1', { phase: 'stopping', status: 'stopping' })")
        assert page.eval("page.held()") == "step engine", ("«Stop» has gone: the step has the keyboard", page.eval("page.held()"))
        page.eval("page.report('c1', { phase: 'stopped', status: 'stopped' })")
        assert "черновиком" in self.step()["parts"][-1]["says"], self.step()["parts"][-1]
        page.eval("document.querySelector('.stage-acts .is-fix').focus()")
        page.key("Enter", 13)
        assert page.eval("page.build.inspected") == "" and page.eval("page.build.picked.engine") == "E33", ("released, the build is a draft on the same ID", page.eval("page.build.picked"))

    def line(self):
        """The ID at the left stands on one line, cut by «…»; under the mouse it travels to its last letter, as the model's name does (#747). With less
        motion asked for it stands still; the words of a build with no ID are read whole, on two lines at the most."""
        path = '[data-build-step="engine"]'
        for still in (False, True):
            page = self.open(still=still)
            page.eval("page.saved('c2')")
            rest = page.eval("page.words('engine')")
            assert rest["said"].startswith("E10 · ") and rest["said"].endswith("gd2b7e75") and rest["lines"] == 1 and rest["text"] > rest["room"] and rest["end"] == "ellipsis", (still, rest)
            page.over(path)
            time.sleep(.1)
            move = page.eval(NameCases.MOVE.replace('"model"', '"engine"'))
            if still:
                assert move is None and page.eval("page.words('engine')") == rest, ("less motion: it stands", move)
            else:
                assert move and abs(min(one["to"] for one in move["path"])) < .6, ("its last letter comes to the edge of its room", move)
        for lang in self.tongues(1432):
            page.eval(f"page.fresh({json.dumps(MadeUp.MODEL)})")
            said = page.eval("page.words('engine')")
            assert said["lines"] in (1, 2) and page.eval("(() => { const el = page.node$('engine').querySelector('strong'); return el.scrollHeight <= el.clientHeight + 1 && el.scrollWidth <= el.clientWidth + 1; })()"), (lang, "whole", said)

    def note(self):
        """The engine's note is written where it is read, by the keyboard alone: after «Save», «Cancel» and Escape the keyboard is on the press that opened the box."""
        page = self.open()
        page.eval("page.saved('c1')")
        add, pencil = "button Заметка о движке: Добавить", "button Заметка о движке: изменить"
        for leave, expected in (("Escape", add), ("cancel", add), ("save", pencil)):
            page.eval("document.querySelector('.stage-part[data-t-id=\"basalt\"] [data-model-text=\"edit\"]').focus()")
            page.key("Enter", 13)
            assert page.eval("page.held()").startswith("textarea Заметка о движке"), (leave, page.eval("page.held()"))
            for sign in "MoE":
                page.chrome.key(sign, ord(sign.upper()))
            if leave == "Escape":
                page.key("Escape", 27)
            else:
                page.eval(f"document.querySelector('[data-model-text=\"{leave}\"]').focus()")
                page.key("Enter", 13)
            time.sleep(.1)
            assert page.eval("page.held()") == expected, (leave, page.eval("page.held()"))
        assert page.eval("page.sent.map((one) => [one.model, one.field, one.note])") == [["basalt", "engineNote", "MoE"]], page.eval("page.sent")
        assert self.step()["parts"][1]["says"] == "Заметка о движке MoE", self.step()["parts"][1]


class DraftCases(Cases):
    """A new build: the tiles of the engines, the line over them, the hands."""

    KEYS = [number for number, *_rest in MadeUp.IDS]

    def grid(self):
        return self.page.eval("page.grid()")

    def fresh(self, model=MadeUp.MODEL, picked=""):
        self.page.eval(f"page.fresh({json.dumps(model)}, {json.dumps(picked)})")
        return self.grid()

    @staticmethod
    def ids(got):
        return {one["key"]: one for tile in got["tiles"] for one in tile["ids"]}

    @staticmethod
    def tile(got, engine):
        return next(tile for tile in got["tiles"] if tile["id"] == engine)

    @staticmethod
    def press(key):
        return f'[data-build-card="engine"][data-build-key="{key}"]'

    @staticmethod
    def more(engine):
        return f'[data-t="engine-tile-menu"][data-t-id="{engine}"]'

    def picked(self):
        return self.page.eval("[page.build.picked.engine, page.build.step]")

    @staticmethod
    def eye(got):
        """The tiles as an eye goes over them: row by row, along each from the left."""
        return [tile["id"] for tile in sorted(got["tiles"], key=lambda tile: (round(tile["at"]["top"]), tile["at"]["left"]))]

    @staticmethod
    def spans(got):
        """The rows of the grid from the top: how many columns each of its tiles takes."""
        column, rows = min(tile["at"]["right"] - tile["at"]["left"] for tile in got["tiles"]), {}
        for tile in got["tiles"]:
            rows.setdefault(round(tile["at"]["top"]), []).append(round((tile["at"]["right"] - tile["at"]["left"]) / column))
        return [rows[top] for top in sorted(rows)]

    def filled(self, where, got):
        """No row has an empty place where a tile of a row under it would stand."""
        rows = self.spans(got)
        for at, row in enumerate(rows):
            room, below = got["columns"] - sum(row), [wide for later in rows[at + 1:] for wide in later]
            assert not room or not below or min(below) > room, (where, f"row {at + 1} has {room} empty of {got['columns']} columns, and a tile that would fill it stands lower", rows)

    def walked(self, start, back=False):
        """The tiles as Tab, or Shift+Tab, goes over them from the press `start`, or from where the keyboard is; and each stop: its tile and its press."""
        page, stops = self.page, []
        if start:
            page.eval(f"document.querySelector({json.dumps(start)}).focus()")
        for _ in range(3 * len(self.KEYS)):
            page.key("Tab", 9, shift=back)
            at = page.eval("(() => { const el = document.activeElement, tile = el.closest('.engine-tile'); return tile && [tile.dataset.tId, el.dataset.t || el.dataset.cellSettingsPick || '']; })()")
            if not at and stops:
                break
            stops += [at] if at else []
        tiles = list(dict.fromkeys(tile for tile, _press in stops))
        assert [tile for tile, _press in stops] == [one for tile in tiles for one in [tile] * sum(stop[0] == tile for stop in stops)], ("all of a tile before the next one", stops)
        return tiles, stops

    def whole(self):
        """The block of a large window, 1568 × 490 px: every one of the 32 IDs is in sight, and nothing scrolls, of a model with marks and of one with
        none, before a pick and after it. In every language. In the block of a smaller window, 1187 × 490 px, no row has a hole either."""
        for lang in self.LANGS:
            page = self.open(1980, 1000, lang=lang)
            for model in (MadeUp.MODEL, MadeUp.PLAIN):
                page.eval("page.high(490); page.wide(1568)")
                got = self.fresh(model)
                assert sorted(self.ids(got)) == sorted(self.KEYS) and len(self.KEYS) == 32, (lang, "every ID is on a tile", sorted(self.ids(got)))
                assert got["list"]["wide"] == 1568 and got["list"]["holds"] <= got["list"]["high"] == 490, (lang, model, "all of them without scrolling", got["list"])
                assert got["columns"] == 6 and max(tile["at"]["bottom"] for tile in got["tiles"]) <= got["list"]["bottom"], (lang, got["columns"])
                assert {round(one["at"]["bottom"] - one["at"]["top"]) for one in self.ids(got).values()} == {24}, (lang, "the low versions of the accepted picture")
                assert {key: one["ran"] for key, one in self.ids(got).items() if one["ran"]} == ({"E33": MadeUp.DAY[lang]} if model == MadeUp.MODEL else {}), (lang, model, "the day of a run reads as its language writes it", {key: one["ran"] for key, one in self.ids(got).items() if one["ran"]})
                self.filled((lang, model, 1568), got)
                stood = {key: one["at"] for key, one in self.ids(got).items()}
                assert {key: one["at"] for key, one in self.ids(self.fresh(model, "E9")).items()} == stood, (lang, model, "a pick moves no tile")
                page.eval("page.wide(1187)")
                got = self.fresh(model)
                self.filled((lang, model, 1187), got)
                assert got["list"]["outer"] == 1187 and got["list"]["spread"] <= got["list"]["wide"] and sorted(self.ids(got)) == sorted(self.KEYS), (lang, model, got["list"])

    def stands(self):
        """No tile moves when an ID is picked, when the pick is cleared, when the marks are not known, when the launch is locked: the row and the line
        over the tiles are one height, whatever they say. In every language, on the stage of three windows."""
        long = "Our own build with corrections. " * 12
        for width in (1024, 1432, 1840):
            for lang in self.tongues(width):
                page = self.page
                page.eval(f"page.build.warnings = {{}}; page.made.notes.runners.find((row) => row.id === 'strata').note = {json.dumps(long)}; page.models.readTexts()")
                before = self.fresh()
                stood = {key: one["at"] for key, one in self.ids(before).items()}
                assert sorted(stood) == sorted(self.KEYS), (width, lang, "every ID stands on a tile", sorted(stood))
                assert before["list"]["spread"] <= before["list"]["wide"], (width, lang, "nothing is scrolled sideways", before["list"])
                for name, act in {"picked": "page.fresh(MODEL, 'E33')", "a note of many lines": "page.fresh(MODEL, 'E32')", "its own description": "page.fresh(MODEL, 'E9')", "no version": "page.fresh(MODEL, 'E25')",
                                  "a long version": "page.fresh(MODEL, 'E34')", "a version the machine lacks": "page.fresh(MODEL, 'E2')", "locked": "page.fresh(MODEL, 'E33'); page.build.assembly.fixed = true; page.draw()",
                                  "cleared": "page.build.assembly.fixed = false; page.build.empty('engine')", "blocks not read": "page.build.warnings = null; page.draw()"}.items():
                    page.eval(act.replace("MODEL", json.dumps(MadeUp.MODEL)))
                    got = {key: one["at"] for key, one in self.ids(self.grid()).items()}
                    assert got == stood, (width, lang, name, "the tiles stand where they stood", {key: (stood[key], got.get(key)) for key in stood if got.get(key) != stood[key]})

    def row(self):
        """The row over the tiles once an ID is picked: the same line of facts, with the link, «Clear the pick» and «⋯» at its end, on every stage."""
        for width in (1024, 1432, 1840):
            for lang in self.tongues(width):
                for model, picked in ((MadeUp.MODEL, "E33"), (MadeUp.ROBOT, "E10"), (MadeUp.MODEL, "E2"), (MadeUp.MODEL, "E25"), (MadeUp.MODEL, "E34")):
                    self.fresh(model, picked)
                    got = self.one_line((width, lang, picked), narrow=width == 1024 and lang in ("de", "es"))["row"]
                    ends = got["ends"]
                    assert picked != "E33" or not any(fact["word"] or fact["value"] for fact in got["facts"]), (width, lang, "an ID that has started with the model: four facts, all of them whole", got["facts"])
                    assert len(ends) == (2 if picked == "E34" else 3), (width, lang, picked, "the link, the way back, and the menu of an engine that can be blocked", ends)
        # The row's star is the one the ID wears in its tile: a mark is a filled yellow star in both, an empty one is «not marked».
        self.fresh(MadeUp.MODEL, "E22")
        looks = self.page.eval('''['[data-t="machine-build-fact"][data-t-id="fit"] svg', '.fit-card-star[data-fit-set="E22"] svg', '.fit-card-star[data-fit-set="E21"] svg']
          .map((one) => { const { color, fill } = getComputedStyle(document.querySelector(one)); return [color, fill]; })''')
        assert looks[0] == looks[1] and looks[0][1] == looks[0][0] and looks[2][1] == "none", ("the star of a mark in the row is the lit star of the tile", looks)

    def fits(self):
        """Whatever an ID says, it is in its tile: its number whole, its star beside its words and in its frame; only a version or a name of its own is cut."""
        for width in (1024, 1432, 1840):
            for lang in self.tongues(width):
                got = self.fresh()
                assert sorted(self.ids(got)) == sorted(self.KEYS), (width, lang, "every ID stands on a tile", sorted(self.ids(got)))
                self.filled((width, lang), got)
                for tile in got["tiles"]:
                    for one in tile["ids"]:
                        where = (width, lang, one["key"])
                        assert tile["at"]["left"] < one["at"]["left"] and one["at"]["right"] < tile["at"]["right"], (where, "the ID is inside its tile", tile["at"], one)
                        assert one["ends"] <= one["star"]["at"]["left"] + 4 and one["star"]["at"]["right"] <= one["at"]["right"] and one["star"]["at"]["top"] >= one["at"]["top"], (where, "the star is in its frame, over no word", one)
                        assert one["key"] not in one["cut"], (where, "the number is whole", one)
                    one_row = {round(one["at"]["top"]) for one in tile["ids"]}
                    assert len(tile["ids"]) > 2 or len(one_row) == 1, (width, lang, tile["id"], "one or two IDs stand on one line", tile["ids"])

    def search(self):
        """«E33» typed by the keyboard: the tile of its engine alone, a column wide, and the caret where it was; the filters; «Show all»."""
        page = self.open()
        before = self.fresh()
        column = self.tile(before, "vllm")["at"]
        wide = lambda tile: round((tile["at"]["right"] - tile["at"]["left"]) / (column["right"] - column["left"]))
        assert [wide(self.tile(before, engine)) for engine in ("basalt", "strata", "llama-server", "prism", "strata-ds")] == [2, 2, 2, 2, 1], "two versions or more take two columns"
        page.click("[data-fit-grid-search]")
        for sign in "E33":
            page.chrome.key(sign, ord(sign))
        got = self.grid()
        assert [(tile["id"], [one["key"] for one in tile["ids"]], wide(tile)) for tile in got["tiles"]] == [("basalt", ["E33"], 1)], got["tiles"]
        assert page.eval("(() => { const el = document.activeElement; return [el.dataset.t, el.selectionStart, el.value]; })()") == ["fit-grid-search", 3, "E33"], "the caret stays in the box"
        for _ in "E33":
            page.key("Backspace", 8)
        assert self.ids(self.grid()).keys() == self.ids(before).keys(), "the words taken out: every ID again"
        page.click('[data-fit-filter="host"]')
        got = self.grid()
        assert not {"E2", "E4", "E6"} & set(self.ids(got)) and [(one["key"], wide(self.tile(got, "llama-server"))) for one in self.tile(got, "llama-server")["ids"]] == [("E3", 1)], self.tile(got, "llama-server")
        page.click('[data-fit-filter="fit"]')
        assert [(tile["id"], [one["key"] for one in tile["ids"]]) for tile in self.grid()["tiles"]] == [("basalt", ["E33", "E22"])]
        page.click("[data-fit-grid-search]")
        page.chrome.key("z", 90)
        got = self.grid()
        assert got["tiles"] == [] and len(got["empty"]) == 1, ("nothing found is said", got)
        page.click('[data-t="fit-grid-reset"]')
        got = self.grid()
        assert {key: one["at"] for key, one in self.ids(got).items()} == {key: one["at"] for key, one in self.ids(before).items()}, "«Show all»: every tile where it stood"

    def menu(self):
        """The «⋯» of a tile: seen under the pointer, its list whole at the last tile and at the right edge, in a low window and on a phone, over the block
        that scrolls; it stays open when the page is written again, and Escape gives the keyboard back to the press."""
        for size, how in (((1432, 900), {}), ((1440, 300), {}), ((393, 852), {"touch": True})):
            page = self.open(*size, **how)
            got = self.fresh()
            right = max(tile["at"]["right"] for tile in got["tiles"])
            edge = next(tile["id"] for tile in got["tiles"] if tile["at"]["right"] == right and tile["more"])
            for engine in (edge, got["tiles"][-1]["id"]):
                page.eval(f"document.querySelector({json.dumps(self.more(engine))}).scrollIntoView({{ block: 'nearest' }})")
                if not how:
                    page.mouse(1, 1)
                    time.sleep(.02)
                    assert self.tile(self.grid(), engine)["more"]["seen"] == 0, (size, engine, "at rest the tile has no «⋯»")
                    page.over(self.more(engine))
                time.sleep(.02)
                assert self.tile(self.grid(), engine)["more"]["seen"] == 1, (size, engine, "under the hand it has")
                (page.tap if how else page.click)(self.more(engine))
                for written in (False, True):
                    if written:
                        page.eval("page.made.notes.runners[0].note += '.'; page.models.readTexts()")
                        page.eval("page.draw()")
                    menu = page.eval("page.menu()")
                    assert menu and menu["items"] and all(item["top"] for item in menu["items"]), (size, engine, written, "every item can be pressed", menu)
                    assert menu["at"]["left"] >= 0 and menu["at"]["top"] >= 0 and menu["at"]["right"] <= size[0] and menu["at"]["bottom"] <= size[1], (size, engine, written, "the list is whole in the window", menu)
                    at = self.tile(self.grid(), engine)["more"]["at"]
                    assert min(abs(menu["at"]["top"] - at["bottom"]), abs(at["top"] - menu["at"]["bottom"])) < 8 and min(abs(menu["at"]["right"] - at["right"]), abs(menu["at"]["left"] - at["left"])) < 8, (size, engine, "it stands by its press", menu, at)
                page.key("Escape", 27)
                assert page.eval("[page.menu(), document.activeElement.dataset.t, document.activeElement.dataset.tId]") == [None, "engine-tile-menu", engine], (size, engine, "Escape")

    def keys(self):
        """Enter opens «⋯», and its items come next; Enter on an ID picks it. A version, its star and the «⋯» of its tile are stops of their own."""
        page = self.open()
        got = self.fresh()
        _tiles, stops = self.walked('[data-fit-filter="host"]')
        assert len(stops) == 2 * len(self.KEYS) + sum(bool(tile["more"]) for tile in got["tiles"]), ("a version, its star, and the «⋯» of a tile", len(stops))
        page.eval(f"document.querySelector({json.dumps(self.more('prism'))}).focus()")
        page.key("Enter", 13)
        page.key("Tab", 9)
        page.key("Tab", 9)
        assert page.eval("document.activeElement.dataset.t") == "engine-menu-block", "the items of the open list come next"
        page.key("Enter", 13)
        time.sleep(.1)
        got = self.grid()
        assert self.tile(got, "prism")["state"] == "blocked" and page.eval("[document.activeElement.dataset.t, document.activeElement.dataset.tId]") == ["engine-tile-menu", "prism"], ("blocked, and the keyboard is on the «⋯» of the tile", self.tile(got, "prism"))
        page.eval(f"document.querySelector({json.dumps(self.press('E21'))}).focus()")
        page.key("Enter", 13)
        assert self.picked() == ["E21", "quant"], ("Enter picks the ID and goes on", self.picked())

    def laid(self):
        return self.fresh()

    def order(self):
        """Tab goes over the tiles as the eye does — row by row, along each from the left —, and Shift+Tab back the same way. A small tile stands in the
        place two wide ones leave between them, and the keyboard comes to it in its turn there, though the page names it later. A filter, or words
        typed, that leave an engine one version in sight make its tile a column wide and the rows anew: the order is the eye's again."""
        page, column = self.open(1980, 1000), lambda got, engine: self.tile(got, engine)["at"]["right"] - self.tile(got, engine)["at"]["left"]
        for wide in (1568, 1187):
            page.eval(f"page.high(490); page.wide({wide})")
            self.laid()
            for shown in ("all", "host", "2"):
                page.click(f'[data-fit-filter="{"all" if shown == "2" else shown}"]')
                if shown == "2":
                    page.click("[data-fit-grid-search]")
                    page.chrome.key("2", 50)
                got, where = self.grid(), (wide, shown)
                eye = self.eye(got)
                self.filled(where, got)
                assert where != (1568, "all") or eye != [tile["id"] for tile in got["tiles"]], (where, "a tile stands where the page does not name it: else this case holds nothing", eye)
                assert (column(got, "prism") > 1.5 * column(got, "strata-ds")) is (shown == "all"), (where, "an engine with one version in sight is a column wide", self.spans(got))
                tiles, stops = self.walked('[data-fit-filter="host"]')
                assert tiles == eye, (where, "Tab goes as the eye does", tiles, eye)
                presses = f"[...document.querySelectorAll('.engine-tile[data-t-id=\"{tiles[-1]}\"] button')].filter((one) => one.getClientRects().length && !one.disabled)"
                page.eval(f"{presses}.at(-1).focus()")
                assert self.walked("", back=True)[1] == stops[-2::-1], (where, "and Shift+Tab goes back the same way", eye)
            page.click("[data-fit-grid-search]")
            page.key("Backspace", 8)

    def starred(self):
        """A star pressed by the key keeps the keyboard, however long the answer takes and wherever its engine goes; a person who has gone on is
        not called back. A filter pressed by the key keeps it too."""
        page, held = self.open(), "(() => { const { fitSet, fitFilter } = document.activeElement.dataset; return fitSet || fitFilter || page.held(); })()"
        self.laid()
        page.eval("page.slow = 150")
        for key, on in (("E9", "true"), ("E9", "false")):
            page.eval(f"document.querySelector('.fit-card-star[data-fit-set=\"{key}\"]').focus()")
            page.key("Enter", 13)
            time.sleep(.4)
            assert page.eval(f"[{held}, document.activeElement.getAttribute('aria-pressed')]") == [key, on], (key, on, page.eval(held))
        page.key("Enter", 13)
        time.sleep(.05)
        page.eval("document.querySelector('[data-fit-filter=\"fit\"]').focus()")
        time.sleep(.4)
        assert page.eval(held) == "fit", ("the person is on the filters by then", page.eval(held))
        page.key("Enter", 13)
        time.sleep(.05)
        assert page.eval(held) == "fit" and [one["key"] for tile in self.grid()["tiles"] for one in tile["ids"]].count("E9") == 1, page.eval(held)
        # Under that filter a star put out goes with its ID: the keyboard is on the filter, and Tab goes on from there (#772).
        page.eval("document.querySelector('.fit-card-star[data-fit-set=\"E9\"]').focus()")
        page.key("Enter", 13)
        time.sleep(.4)
        assert page.eval(held) == "fit" and "E9" not in [one["key"] for tile in self.grid()["tiles"] for one in tile["ids"]], page.eval(held)

    def blocks(self):
        """An engine blocked by the mouse from its tile, and one that is picked from the row over the tiles; both taken off again."""
        page = self.open()
        self.fresh(picked="E33")
        page.over(self.more("prism"))
        page.click(self.more("prism"))
        page.click('[data-t="engine-menu-block"][data-t-id="prism"]')
        time.sleep(.1)
        got = self.grid()
        tile = self.tile(got, "prism")
        assert (tile["state"], tile["says"], [one["shut"] for one in tile["ids"]]) == ("blocked", "заблокирован для модели", [True, True]) and tile["more"]["seen"] == 1, tile
        missing = next(one for one in tile["ids"] if one["key"] == "E4")
        assert missing["line"] == "dashed" and missing["color"] == next(one for one in tile["ids"] if one["key"] == "E5")["color"], ("one the machine lacks stays dashed, in the same red", tile["ids"])
        page.click(self.press("E5"))
        assert self.picked() == ["E33", "engine"], ("a press on a blocked one is nothing", self.picked())
        page.click('[data-t="machine-build-engine-menu"]')
        page.click('.ui-menu-list:not([hidden]) [data-t="engine-menu-block"]')
        time.sleep(.1)
        assert self.picked() == ["", "engine"] and self.tile(self.grid(), "basalt")["state"] == "blocked", ("the one picked is out of the launch, and the page stays on the step", self.picked())
        for engine in ("prism", "basalt"):
            page.click(self.more(engine))
            page.click(f'[data-t="engine-menu-block"][data-t-id="{engine}"]')
            time.sleep(.1)
            assert self.tile(self.grid(), engine)["state"] == "open", (engine, "taken off")
        assert page.eval("page.wrote") == [[MadeUp.MODEL, "prism", True], [MadeUp.MODEL, "basalt", True], [MadeUp.MODEL, "prism", False], [MadeUp.MODEL, "basalt", False]], page.eval("page.wrote")

    def carried(self):
        """A version taken by the mouse and let go over the path: its copy under the pointer looks as it does, and it is picked."""
        page = self.open()
        before = self.ids(self.fresh())["E33"]
        x, y = page.middle(self.press("E33"))
        page.mouse(x, y)
        page.mouse(x, y, "mousePressed", button="left", clickCount=1)
        to = page.middle("[data-build-rail]")
        for part in (.05, .5, 1):
            page.mouse(x + (to[0] - x) * part, y + (to[1] - y) * part, buttons=1)
        ghost = page.eval("""(() => { const el = document.querySelector(".machine-build-ghost"), s = getComputedStyle(el), own = getComputedStyle(document.querySelector(".engine-version.is-lifted"));
          return { says: el.innerText.replace(/\\s+/g, " ").trim(), size: [el.offsetWidth, el.offsetHeight], same: ["fontFamily", "fontSize", "height", "display"].every((name) => s[name] === own[name]), over: document.querySelector("[data-build-rail]").classList.contains("is-over") }; })()""")
        assert ghost["says"] == before["says"] and ghost["same"] and ghost["over"] and abs(ghost["size"][0] - (before["at"]["right"] - before["at"]["left"])) < 1.5, (ghost, before)
        page.mouse(*to, "mouseReleased", button="left", clickCount=1)
        time.sleep(.05)
        assert self.picked() == ["E33", "quant"] and not page.eval("!!document.querySelector('.machine-build-ghost')"), self.picked()

    def finger(self):
        """A phone: a column of tiles, nothing to scroll sideways, «⋯» always there; the star and the version each under a finger of their own."""
        for lang in self.LANGS:
            page = self.open(393, 852, lang=lang, touch=True)
            got = self.fresh()
            assert got["columns"] == 1 and got["list"]["spread"] <= got["list"]["wide"] and page.eval("document.documentElement.scrollWidth") <= 393, (lang, got["columns"], got["list"])
            assert all(tile["more"]["seen"] == 1 for tile in got["tiles"] if tile["more"]), (lang, "«⋯» is always there")
            for one in self.ids(got).values():
                star = one["star"]["at"]
                assert star["right"] - star["left"] >= 34 and star["bottom"] - star["top"] >= 34 and one["at"]["bottom"] - one["at"]["top"] >= 36 and star["left"] - one["at"]["left"] > 60, (lang, "room for a finger", one)
            # The note of the engine picked, or its own description, is read on a line of its own, not on what its name and its press leave.
            self.fresh(MadeUp.MODEL, "E9")
            cut, head = page.eval("[...document.querySelectorAll('.stage-part-cut, .stage-part-head:has(> .stage-part-cut)')].map((one) => one.getBoundingClientRect()).map(({ width, height }) => [width, height])")[::-1]
            assert cut[0] > 240 and cut[1] < 24 and head[1] < 70, (lang, "a line of the engine's description", cut, head)
        self.fresh()
        page.tap('.fit-card-star[data-fit-set="E22"]')
        time.sleep(.1)
        assert self.picked() == ["", "engine"] and page.eval("page.wrote") == [[MadeUp.MODEL, "E22", False]] and not self.ids(self.grid())["E22"]["star"]["on"], ("the star marks, and picks nothing", self.picked(), page.eval("page.wrote"))
        page.tap(self.press("E22"))
        assert self.picked() == ["E22", "quant"], self.picked()

    def note(self):
        """The note of the engine picked: a line, whole after «Show all», and the tiles go down only then."""
        page = self.open()
        page.eval("page.made.notes.runners.find((row) => row.id === 'basalt').note = 'Our own build with corrections. '.repeat(14)")
        page.eval("page.models.readTexts()")
        self.fresh()
        page.click(self.press("E33"))
        assert self.picked() == ["E33", "quant"], self.picked()
        page.click('[data-build-step="engine"]')
        shut = self.grid()
        page.click("[data-engine-note-open]")
        opened = self.grid()
        assert opened["tiles"][0]["at"]["top"] > shut["tiles"][0]["at"]["top"] + 15 and page.eval("page.held()") == "button Свернуть", (page.eval("page.held()"), opened["tiles"][0]["at"], shut["tiles"][0]["at"])
        page.click("[data-engine-note-open]")
        assert self.grid()["tiles"] == shut["tiles"] and page.eval("page.held()") == "button Показать всё", page.eval("page.held()")


class SettingsCases(DraftCases):
    """The same tiles where a saved build is put on another engine ID: its settings."""

    @staticmethod
    def press(key):
        return f'[data-cell-settings-pick="{key}"]'

    def settle(self, cell="c3"):
        self.page.eval(f"page.settle('{cell}')")
        return self.grid()

    def laid(self):
        return self.settle()

    def whole(self):
        """The block of a window, 1187 × 490 px: at least 27 of the 32 IDs are in sight before a person scrolls, and no row has a hole. In every language,
        of a model with marks and of one with none."""
        seen = {}
        for lang in self.LANGS:
            self.open(1980, 1000, lang=lang).eval("page.high(490); page.wide(1187)")
            for cell in ("c1", "c3"):
                got = self.settle(cell)
                ids = self.ids(got)
                self.filled((lang, cell), got)
                assert sorted(ids) == sorted(self.KEYS) and got["list"]["wide"] <= 1187 and got["list"]["spread"] <= got["list"]["wide"], (lang, cell, got["list"])
                seen.setdefault(lang, []).append(sum(one["at"]["bottom"] <= got["list"]["bottom"] + .5 for one in ids.values()))
        print("  IDs in sight in the settings, marked and not:", seen)
        assert min(min(both) for both in seen.values()) >= 27, seen

    def pair(self):
        """Both versions stay legible in a tile even with a star and the mark of the current ID."""
        for width in (340, 390):
            page = self.open(width, 852, touch=True)
            page.eval("""page.made.ids.find(id => id.number === "E2").resolvedVersion = "v1";
                         page.made.ids.find(id => id.number === "E3").resolvedVersion = "v2-release-candidate";""")
            self.settle()
            widths = page.eval("""["E2", "E3"].map(id => {
                const version = document.querySelector('[data-cell-settings-pick="' + id + '"] .engine-version-of');
                return [version.clientWidth, version.scrollWidth];
            })""")
            assert widths[0][0] == widths[0][1] > 0 and widths[1][0] >= 30, (width, widths)

    def tried(self):
        """Another version pressed is a trial: yellow on its tile, compared over the tiles; «Cancel» leaves the build as it was, and nothing was kept."""
        page = self.open()
        got = self.settle()
        assert not any(tile["more"] for tile in got["tiles"]), "no «⋯» here"
        own = self.ids(got)["E3"]
        assert own["on"] and own["says"].endswith("81 сейчас"), own
        page.click(self.press("E33"))
        got = self.grid()
        tried = self.ids(got)["E33"]
        assert tried["says"].endswith("проба") and tried["color"] != own["color"] and tried["ring"] != "none" and self.ids(got)["E3"]["says"].endswith("81 сейчас"), (tried, own)
        trial = page.eval("(() => { const el = document.querySelector('.cws-trial'); return [el.getBoundingClientRect().bottom, el.innerText]; })()")
        assert trial[0] < got["bar"]["top"] and "Взять E33" in trial[1] and "Отмена" in trial[1], trial
        page.click("[data-cell-settings-trial-cancel]")
        got = self.grid()
        assert not page.eval("!!document.querySelector('.cws-trial')") and self.ids(got)["E33"]["says"].endswith(" 7") and page.eval("[page.form.picks, page.form.number]") == [[], "E3"], (self.ids(got)["E33"], page.eval("page.form.picks"))

    def keys(self):
        """An ID tried by the key keeps the keyboard: what it would change stands over the tiles, the tile stays under the person's hand."""
        page = self.open()
        self.settle()
        page.eval(f"document.querySelector({json.dumps(self.press('E33'))}).focus()")
        page.key("Enter", 13)
        time.sleep(.1)
        assert page.eval("[page.settings.trial, document.activeElement.dataset.cellSettingsPick]") == ["E33", "E33"], page.eval("[page.settings.trial, page.held()]")

    def own_line(self):
        """The controller offers a ready launch line without a runner in the registry."""
        page = self.open()
        got = self.settle()
        assert not self.ids(got)["E34"]["shut"]
        page.click(self.press("E34"))
        assert page.eval("page.settings.trial") == "E34"
        page.click('[data-cell-settings-take="E34"]')
        assert page.eval("[page.form.number, page.form.runner(), page.form.read().MODEL_FILE]") == ["E34", "lineengine", MadeUp().rows[2]["path"]]

    def refused(self):
        """Why an ID cannot be taken is read whole on its tile, on the stage of every window; it is shut, and a press on it is nothing."""
        for width in (1024, 1432, 1840, 393):
            for lang in self.tongues(width, touch=width == 393):
                self.page.eval("delete page.made.ids.find(id => id.number === 'E34').ownLine")
                got = self.settle()
                tile = self.tile(got, "lineengine")
                assert tile["state"] == "refused" and tile["whole"] and "lineengine" in tile["says"] and [one["shut"] for one in tile["ids"]] == [True], (width, lang, tile)
                assert got["list"]["spread"] <= got["list"]["wide"], (width, lang, "nothing is scrolled sideways", got["list"])
        self.page.tap(self.press("E34"))
        assert self.page.eval("page.settings.trial || ''") == "", "a press on it is nothing"


class EngineRunner(Runner):
    NAME = "engine step"
    CASES = {"saved": (SavedCases, ("row", "vertical_swipe", "late_ids", "marks", "versions", "card", "presses", "line", "note")),
             "draft": (DraftCases, ("whole", "stands", "row", "fits", "search", "menu", "order", "keys", "starred", "blocks", "carried", "finger", "note")),
             "settings": (SettingsCases, ("whole", "pair", "tried", "order", "keys", "starred", "own_line", "refused"))}

    @staticmethod
    def page():
        return MadeUp().html() + PAGE + STEP


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", default="")
    sys.exit(EngineRunner().run(asked.parse_args().only))
