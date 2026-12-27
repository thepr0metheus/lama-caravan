#!/usr/bin/env python3
"""The «Quant» step of a machine's page in a real Chrome (issue #749, the owner's choice of 2026-12-22, «3 · Столбики»): what only a browser knows.

What the step says is test_js_quant_step.py's, which files its bars are test_js_quant_row.py's, their heights in percent test_js_quant_scale.py's, all of it
in node. Here is what an eye and a hand meet: how many bars stand in the block of a window and what of the step is scrolled for, in every language; that a
bar, a card's line and their words stand where the numbers say; that no bar moves when one is pressed; that the one under the hand stays when Hugging Face answers late, and
where it cannot, no press lands on another; the arrows, the wheel, the keys and a finger; the copy under the hand; where the keyboard goes. The page is drawn over the real modules and stylesheets of this tree, with
made-up models and files; the mouse, the keys and a finger are Chrome's own.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it. `--only draft`, `--only hand` and `--only saved` are its
three parts: they may run at once.

Run: python3 scripts/test_js_quant_step_chrome.py [--only words-of-a-case]
"""
import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_engine_step_chrome import Cases as StepCases, MadeUp as Engines, SavedCases as EngineSaved, STEP  # noqa: E402
from test_js_model_card_chrome import PAGE, Runner  # noqa: E402

#: What this step's page has over the engine's (test_js_engine_step_chrome.py STEP): Hugging Face, which answers when it is told to, and how the bars are read.
QUANT = r"""
<script type="module">
while (!window.page?.ready && !window.problem) await new Promise((done) => setTimeout(done, 5));
try {
const { QUANT_PLACE } = await import("/static/js/quant-place.js");
const { setState } = await import("/static/js/state.js");
const { made, build, models, node, draw } = page;
QUANT_PLACE.bind(document);
// The page's clock, and the time a press says it was made at, are the case's to move on or to stop: the row takes no press of a hand for half a second after it has changed, and
// what is done within that time may not hang on the speed of the machine. How far the two are apart in the browser itself is kept (`apart`).
const real = performance.now.bind(performance), stamp = Object.getOwnPropertyDescriptor(Event.prototype, "timeStamp").get;
let stood = null, ahead = 0;
performance.now = () => (stood ?? real()) + ahead;
Object.defineProperty(Event.prototype, "timeStamp", { get: () => performance.now() });
document.addEventListener("pointerdown", (e) => { page.apart = real() - stamp.call(e); }, true);
// There is no /hf here: the way there is told, not gone.
document.addEventListener("click", (e) => { const link = e.target.closest?.("a[data-launch-catalog]"); if (link) { e.preventDefault(); page.went = link.getAttribute("href"); } });
Object.assign(node, { gpus: made.gpus, loadFailures: made.failures });
// A repository named in `late` answers when `answer` is called, one in `refused` with a refusal.
const hub = { late: [], refused: [], waits: [], async answer() { hub.late = []; hub.waits.splice(0).forEach((done) => done()); await page.answered(); } };
build.quantRow.ask = async (path) => {
  const repo = new URLSearchParams(path.split("?")[1]).get("repo");
  if (hub.late.includes(repo)) await new Promise((done) => hub.waits.push(done));
  if (hub.refused.includes(repo)) throw new Error("no answer");
  return { ok: true, repo, files: made.hub[repo] };
};
const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width, high: r.height }; };
const words = (el) => el.innerText.replace(/\s+/g, " ").trim();
const all = (what, from = document) => [...from.querySelectorAll(what)];
const cut = (el) => el.scrollWidth > el.clientWidth + 1;
const told = (el) => ({ says: words(el), color: getComputedStyle(el).color, at: at(el), cut: cut(el), hover: el.title });
const frame = () => new Promise((done) => requestAnimationFrame(done));
Object.assign(page, {
  hub,
  answered: () => Promise.all([...build.quantRow.repos.values()].map((one) => one.pending)),
  /** A new build of a model, its step the quant's, with `picked` in the place or nothing. The files of Hugging Face are there, but for the `late` ones, and have been for a while. */
  async quant(model, picked = "", engine = "E3") {
    page.inspect(""); models.pick(""); draw(); models.pick(model); draw(); build.empty("quant");
    build.pick("engine", engine);
    if (picked) build.pick("quant", picked);
    build.step = "quant"; draw();
    if (!hub.late.length) await page.answered();
    page.pass(1000);
  },
  /** The clock stands, or goes on by so many ms. */
  stop() { stood = real(); },
  pass(ms) { ahead += ms; },
  /** The library read again, with one file more. */
  comes(row) { setState({ models: [...made.rows, row] }); draw(); },
  /** Back on the step, as a press on it in the path does. */
  back() { build.step = "quant"; draw(); },
  /** A saved build shown, its step the quant's. */
  async run(id, over = {}) { build.empty("quant"); await page.saved(id, over, "quant"); await page.answered(); page.pass(1000); },
  /** The row has come to rest. */
  async rest() { const view = document.querySelector("[data-quant-viewport]"); for (let was = -1, same = 0; same < 4;) { await frame(); same = view.scrollLeft === was ? same + 1 : 0; was = view.scrollLeft; } return view.scrollLeft; },
  /** The bar a point of the window is on, by the end of its key. */
  under(x, y) { return document.elementFromPoint(x, y)?.closest("[data-quant-key]")?.dataset.quantKey || ""; },
  /** The step as an eye reads it. */
  bars() {
    const stage = document.querySelector("[data-build-stage]"), view = stage.querySelector("[data-quant-viewport]"), card = stage.querySelector(".stage-card"), line = stage.querySelector('[data-t-id="line"]');
    const facts = all(".stage-facts dl > div", stage).map((one) => ({ id: one.dataset.tId, says: words(one), at: at(one), cut: all("dt, dd", one).some(cut), color: getComputedStyle(one.querySelector("dd")).color }));
    const out = { stage: { ...at(stage), high: stage.clientHeight, holds: stage.scrollHeight, wide: stage.clientWidth, spread: stage.scrollWidth, down: stage.scrollTop },
      facts, ends: all(".stage-ends > *", stage).map((el) => ({ says: words(el), at: at(el) })), card: at(card), parts: all(".stage-part", card).map((one) => ({ id: one.dataset.tId, says: words(one), at: at(one) })),
      line: line && { says: words(line), at: at(line), words: all(".launch-quant-words", line).map(told)[0] || null, legend: all(".launch-quant-legend", line).map(told)[0] || null, load: all(".launch-quant-load", line).map((el) => ({ href: el.getAttribute("href"), at: at(el) }))[0] || null } };
    if (!view) return out;
    const room = at(view), look = (el) => { const s = getComputedStyle(el); return { line: parseFloat(s.borderTopWidth) ? s.borderTopStyle : "none", color: s.borderTopColor, fill: s.backgroundColor, image: s.backgroundImage, ring: s.boxShadow, dim: Number(s.opacity), hand: s.cursor }; };
    return { ...out, view: { ...room, wide: view.clientWidth, holds: view.scrollWidth, from: view.scrollLeft }, plot: view.querySelector(".launch-quant-plot").getBoundingClientRect().height,
      beside: parseFloat(getComputedStyle(stage.querySelector(".launch-quant")).getPropertyValue("--quant-beside")),
      arrows: all("[data-quant-arrow]", stage).map((one) => ({ way: one.dataset.tId, hidden: one.hidden, shut: one.getAttribute("aria-disabled") === "true" })),
      bars: all("[data-quant-key]", view).map((bar) => {
        const box = at(bar), fill = bar.querySelector(".launch-quant-fill"), plot = at(bar.querySelector(".launch-quant-plot")), slot = bar.parentElement, mark = slot.querySelector(".launch-quant-mark").firstElementChild;
        return { key: bar.dataset.quantKey, quant: bar.getAttribute("aria-label").split(" · ")[0], hover: bar.title, says: words(bar), at: box, slot: at(slot), state: bar.dataset.tState, look: look(bar),
          seen: box.left >= room.left - .6 && box.right <= room.right + .6, on: ["aria-pressed", "aria-current"].some((name) => bar.getAttribute(name) === "true"),
          floor: plot.bottom, fill: fill && { ...at(fill), ...look(fill), mark: getComputedStyle(fill, "::after").content !== "none" }, over: all("small", bar).map((one) => ({ says: words(one), cut: cut(one), at: at(one) })),
          cut: all("b, .launch-quant-size", bar).filter(cut).map(words), mark: mark && { says: words(mark), at: at(mark), color: getComputedStyle(mark).color, link: mark.getAttribute("href") } };
      }),
      bands: all(".launch-quant-band", view).map((one) => { const said = one.querySelector(".launch-quant-band-words"); return { tone: one.dataset.tId, at: at(one), high: at(said).high, cut: cut(said), line: getComputedStyle(said).borderTopColor, color: getComputedStyle(one).getPropertyValue("--band") }; }),
      lines: all(".launch-quant-line", stage).map((one) => ({ says: one.title, top: at(one).top, words: at(one.querySelector("span")), bare: one.classList.contains("is-bare") })) };
  },
});
page.quantReady = true;
} catch (error) { window.problem = error.stack; }
</script>
"""


class MadeUp(Engines):
    """Models nobody has. Their quants are named as repositories name them, and a file is as large as its quant's share of the model's F16 makes it."""

    GIB = 2 ** 30
    #: 36 quants, worst first: the share of F16, in thousandths. The model of 26 goes without the ones after the bar.
    SHARE = {"UD-IQ1_S": 140, "UD-IQ1_M": 150, "UD-IQ2_XXS": 160, "UD-IQ2_M": 170, "Q2_K": 185, "Q2_K_L": 187, "UD-Q2_K_XL": 190, "UD-IQ3_XXS": 205, "Q3_K_S": 218, "UD-Q3_K_XL": 227, "Q3_K_M": 240, "IQ4_XS": 268, "IQ4_NL": 283,
             "Q4_0": 284, "Q4_K_S": 286, "UD-Q4_K_XL": 291, "Q4_K_M": 304, "Q4_1": 314, "Q5_K_S": 345, "Q5_K_M": 356, "UD-Q5_K_XL": 374, "Q6_K": 411, "UD-Q6_K_XL": 430, "Q8_0": 532, "UD-Q8_K_XL": 589, "BF16": 1000}
    MORE = {"UD-IQ3_S": 208, "UD-Q3_K_S": 212, "UD-Q3_K_M": 226, "UD-IQ4_XS": 241, "UD-IQ4_NL": 246, "UD-Q4_K_S": 289, "UD-Q4_K_M": 309, "UD-Q5_K_S": 350, "UD-Q5_K_M": 372, "UD-Q6_K": 413}

    #: 26 quants, two of them here; 37 of two repositories, three here; three small ones under both cards; three whose lines of memory lie close to one another;
    #: three files of one quant's name; one with something wrong with every other file; one of one quant; 26 again, the three worst and one more here.
    CODER, NEXT, SMALL, CLOSE, TWIN, ODD, ONE = "Tern-Coder-30B-A3B-GGUF", "Tern-Coder-Next-GGUF", "Tern-Small-4B-GGUF", "Tern-Close-90B-GGUF", "Tern-Twin-GGUF", "Tern-Odd-GGUF", "Tern-One-GGUF"
    FEW = "Tern-Few-30B-A3B-GGUF"

    def __init__(self):
        super().__init__()
        self.gpus = [{"index": n, "name": f"NVIDIA GeForce RTX {name}", "memoryTotalMiB": most, "memoryUsedMiB": 512, "memoryFreeMiB": most - 512} for n, (name, most) in enumerate((("3090", 24576), ("5090", 32607)))]
        self.hub, self.rows = {}, []
        self.model(self.CODER, {quant: 56.9 * share / 1000 for quant, share in self.SHARE.items()}, ("Q4_K_M", "Q5_K_M"))
        self.model(self.NEXT, {quant: 148.5 * share / 1000 for quant, share in {**self.SHARE, **self.MORE}.items()}, ("Q4_0", "UD-Q4_K_XL"))
        self.model(self.NEXT, {quant: 148.5 * share / 1000 for quant, share in {"Q4_K_M": 304, "Q5_0": 345, "Q5_K_M": 356, "Q6_K": 411, "Q8_0": 532}.items()}, ("Q4_K_M",), author="moss")
        self.model(self.SMALL, {"Q4_0": 4.3, "Q8_0": 7.5, "BF16": 14.0}, ("Q8_0",))
        self.model(self.CLOSE, {"UD-IQ1_S": 20.0, "Q4_K_M": 70.0, "Q8_0": 240.0}, ("Q4_K_M",))
        self.model(self.TWIN, {f"{words}-UD-Q4_K_XL": gib for words, gib in (("26B-A4B", 17.0), ("31B", 21.0), ("Instruct-Preview-12B", 9.0))}, ("26B-A4B-UD-Q4_K_XL", "31B-UD-Q4_K_XL", "Instruct-Preview-12B-UD-Q4_K_XL"))
        self.model(self.ODD, {"UD-IQ1_S": 8.0, "Q2_K": 0, "Q4_K_M": 17.3, "NVFP4": 19.0, "Q6_K": 24.5, "Q8_0": 30.3}, ("Q2_K", "Q4_K_M", "NVFP4", "Q6_K"))
        self.model(self.ONE, {"Q4_K_M": 17.3}, ("Q4_K_M",))
        self.model(self.FEW, {quant: 56.9 * share / 1000 for quant, share in self.SHARE.items()}, ("UD-IQ1_S", "UD-IQ1_M", "UD-IQ2_XXS", "Q4_K_M"))
        # Of two parts of IQ3_S one is here; the header of Q6_K names more than the file holds; Q4_K_M did not load the last time.
        part = "Tern-Odd-IQ3_S-0000{}-of-00002.gguf"
        self.hub[f"acme/{self.ODD}"] += [{"kind": "model", "quant": "IQ3_S", "path": part.format(n), "size": 6 * self.GIB} for n in (1, 2)]
        self.rows.append({**self.rows[0], "path": f"{self.ODD}/acme/IQ3_S/{part.format(1)}", "sizeGb": 6.0, "parts": 2, "partsFound": 1})
        next(row for row in self.rows if row["path"].endswith("Odd-Q6_K.gguf"))["ggufMeta"] = {"fits": False}
        self.failures = [{"file": self.path(self.ODD, "Q4_K_M"), "runner": "llama-server", "version": "v1.2.1", "error": "out of memory", "line": "alloc: out of memory", "at": self.RAN}]
        # E34 starts by its own line, and reads no GGUF.
        next(one for one in self.ids if one["number"] == "E34")["weightFormats"] = ["safetensors"]
        self.servers = [self.server(cell, "llama-server", "E3", self.path(model, quant, author)) for cell, model, quant, author in
                        (("c1", self.CODER, "Q4_K_M", "acme"), ("c2", self.SMALL, "Q4_0", "acme"), ("c3", self.ONE, "Q4_K_M", "acme"), ("c4", self.NEXT, "Q4_K_M", "moss"))]
        self.fits, self.notes = {}, {**self.notes, "notes": {}}

    @staticmethod
    def path(model, quant, author="acme"):
        """Where a file lies in the library: in the folder of its quant, which has no maker's prefix."""
        return f"{model}/{author}/{quant.split('UD-')[-1]}/{model.removesuffix('-GGUF')}-{quant}.gguf"

    def model(self, name, files, here, author="acme"):
        """A model's repository with files of these sizes, in GiB, and the ones of them that are in the library."""
        self.hub[f"{author}/{name}"] = [{"kind": "model", "quant": quant[quant.find("UD-"):] if "UD-" in quant else quant, "path": self.path(name, quant).split("/")[-1], "size": round(gib * self.GIB)} for quant, gib in files.items()]
        self.rows += [{"kind": "model", "format": "gguf", "path": self.path(name, quant, author), "sizeGb": round(files[quant], 2), "ggufMeta": {"contextLength": 262144}} for quant in here]


class Cases(StepCases):
    """What every case of the step does with the page."""

    READY = "quantReady"
    #: The blocks of the windows people have, px: a large one, a middle one, two low ones, a narrow one.
    LARGE, MIDDLE, LOW, LOWEST, NARROW = (1568, 490), (1187, 490), (931, 369), (738, 274), (666, 490)

    @staticmethod
    def there(model, quant):
        """Where «Download» of a file goes: its repository on /hf, the file by its name and its quant (issue #772)."""
        return f"/hf?repo=acme%2F{model}&file={MadeUp.path(model, quant).split('/')[-1]}&pick={quant}"

    def block(self, size):
        self.page.eval(f"page.wide({size[0]}); page.high({size[1]})")

    def look(self):
        return self.page.eval("page.bars()")

    def quant(self, model, picked=""):
        self.page.eval(f"page.quant({json.dumps(model)}, {json.dumps(picked and MadeUp.path(model, *picked.split(' · ')))})")
        return self.look()

    @staticmethod
    def of(got, quant):
        return next(bar for bar in got["bars"] if bar["quant"] == quant)

    def press(self, quant):
        """The bar of a quant, as a selector."""
        return f'[data-quant-key="{self.of(self.look(), quant)["key"]}"]'

    @staticmethod
    def seen(got):
        return [bar["quant"] for bar in got["bars"] if bar["seen"]]

    @staticmethod
    def places(got):
        """Where every bar stands, by its key."""
        return {bar["key"]: [round(bar["at"][side], 1) for side in ("left", "top", "right", "bottom")] for bar in got["bars"]}

    def fits(self, where, got, narrow=False):
        """Nothing of the step is scrolled for but the row of bars, and every word of it is whole: the facts are one line, a name, a size and a grade are not cut."""
        stage = got["stage"]
        assert stage["holds"] <= stage["high"] and got["card"]["bottom"] <= stage["bottom"], (where, "the step stands in the block without scrolling", stage, got["card"])
        self.whole_words(where, got)
        assert len({round(fact["at"]["top"]) for fact in got["facts"]}) == 1, (where, "one line of facts", got["facts"])
        assert not [fact for fact in got["facts"] if fact["cut"] and fact["id"] != "file" and not narrow], (where, "only the name of the file is cut", got["facts"])
        assert all(fact["at"]["right"] <= got["ends"][0]["at"]["left"] for fact in got["facts"]) and got["ends"][-1]["at"]["right"] <= stage["right"], (where, "what stands at the row's end stands over nobody", got["facts"], got["ends"])

    @staticmethod
    def whole_words(where, got):
        assert got["stage"]["spread"] <= got["stage"]["wide"], (where, "nothing is scrolled sideways but the row", got["stage"])
        assert not [bar for bar in got["bars"] if bar["cut"]], (where, "a name and a size are whole", [bar["cut"] for bar in got["bars"]])
        assert not [band for band in got["bands"] if band["cut"] or band["high"] > 34], (where, "a grade is said under its own bars, in two lines at the most", got["bands"])
        assert 84 <= got["plot"] <= 186, (where, "the bars have their height", got["plot"])


class DraftCases(Cases):
    """A new build: what stands in the block, and where."""

    def whole(self):
        """The block of a large window: all 26 quants of a model are in sight, and nothing of the step scrolls. Of a model with 37 the three files that are here
        are in sight together. In every language. How many the block of a smaller window shows is printed."""
        shown = {}
        for lang in self.tongues(1980):
            for size in (self.LARGE, self.MIDDLE):
                self.block(size)
                got, next_ = self.quant(MadeUp.CODER), None
                self.fits((lang, size), got)
                assert len(got["bars"]) == 26 and (size != self.LARGE or len(self.seen(got)) == 26 and all(arrow["hidden"] for arrow in got["arrows"]) and got["view"]["holds"] <= got["view"]["wide"]), (lang, size, self.seen(got))
                assert "Q4_K_M" in self.seen(got) and "Q5_K_M" in self.seen(got), (lang, size, "what is here is in sight", self.seen(got))
                next_ = self.quant(MadeUp.NEXT)
                self.fits((lang, size), next_)
                assert len(next_["bars"]) == 37 and {"Q4_0", "Q4_K_M", "Q4_K_XL"} <= set(self.seen(next_)), (lang, size, "the three that are here", self.seen(next_))
                shown.setdefault(f"{size[0]} × {size[1]}", {})[lang] = [len(self.seen(got)), len(self.seen(next_))]
        print("  bars in sight of 26 and of 37:", shown)

    def low(self):
        """A low block and a narrow one: every part of the step is in sight without scrolling, before a pick, after it, and with a file looked at that is not here.
        In every language. In the lowest one the block scrolls down, never sideways. What the step takes beside its bars is printed: with 84 px of
        bars it is the least height of the block."""
        beside = {}
        for lang in self.tongues(1980):
            for size in (self.LOW, self.NARROW, self.LOWEST):
                self.block(size)
                for name, picked, viewed in (("fresh", "", ""), ("picked", "Q5_K_M", ""), ("viewed", "", "UD-Q8_K_XL")):
                    got = self.quant(MadeUp.CODER, picked)
                    if viewed:
                        self.page.click(self.press(viewed))
                        got = self.look()
                    if size == self.LOWEST:
                        self.whole_words((lang, size, name), got)
                        assert got["plot"] == 84, (lang, size, "the bars are never lower", got["plot"])
                    else:
                        self.fits((lang, size, name), got, narrow=size == self.NARROW)
                    if size != self.NARROW:
                        beside.setdefault(lang, set()).add(round(got["beside"]) + 24 + 84)
        print("  the least height of the block, px:", {lang: sorted(high) for lang, high in beside.items()})

    def stands(self):
        """No bar moves, by a pixel, when a file is looked at — one that is not here, a part of one, one cut short —, looked at no more, or picked and come back
        to; nor when the launch is locked, or nobody has read which engines are blocked. The row of facts and the line over the bars are of one height
        whatever they say. In every language, on the stage of three windows."""
        for width in (1024, 1432, 1840):
            for lang in self.tongues(width):
                stood = self.places(self.quant(MadeUp.CODER))
                rows = {key: at[1::2] for key, at in stood.items()}
                for quant in ("UD-Q8_K_XL", "UD-Q8_K_XL", "BF16", "UD-IQ1_S"):
                    if quant in self.seen(self.look()):   # the narrowest stage shows a part of the row, and a person comes to a bar by the row's own move
                        self.page.click(self.press(quant))
                        assert self.places(self.look()) == stood, (width, lang, quant, "looked at, and no bar moves")
                for name, act in {"picked": "page.build.pick('quant', PATH); page.back()", "locked": "page.build.assembly.fixed = true; page.draw()", "blocks not read": "page.build.assembly.fixed = false; page.build.warnings = null; page.draw()"}.items():
                    self.page.eval(act.replace("PATH", json.dumps(MadeUp.path(MadeUp.CODER, "Q5_K_M"))))
                    got = self.places(self.look())
                    assert {key: at[1::2] for key, at in got.items()} == rows and (width < 1840 or got == stood), (width, lang, name, "no bar moves", got, stood)
                self.page.eval("page.build.warnings = {}")
                stood = self.places(self.quant(MadeUp.ODD))
                for quant in ("IQ3_S", "Q6_K", "NVFP4"):
                    self.page.click(self.press(quant))
                    self.page.eval("page.back()")
                    assert self.places(self.look()) == stood, (width, lang, quant, "no bar moves")

    def opens(self):
        """The row opens on the file picked, else on the first one from the left that is here, in the middle of what is seen. While Hugging Face has not
        answered these are the only bars, and it opens so once more when it has."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        middle = lambda got, quant: abs((self.of(got, quant)["at"]["left"] + self.of(got, quant)["at"]["right"] - got["view"]["left"] - got["view"]["right"]) / 2) < 2
        assert middle(self.quant(MadeUp.NEXT), "Q4_0") and middle(self.quant(MadeUp.NEXT, "Q4_K_M · moss"), "Q4_K_M"), "the first that is here, then the one picked"
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        page.eval(f"page.hub.late = ['acme/{MadeUp.NEXT}', 'moss/{MadeUp.NEXT}']")
        got = self.quant(MadeUp.NEXT)
        assert [bar["quant"] for bar in got["bars"]] == ["Q4_0", "Q4_K_M", "Q4_K_XL"] and all(arrow["hidden"] for arrow in got["arrows"]), ("the files that are here", [bar["quant"] for bar in got["bars"]])
        page.eval("page.hub.answer()")
        got = self.look()
        assert len(got["bars"]) == 37 and middle(got, "Q4_0"), ("all of them, on the first that is here", self.seen(got))

    def late(self):
        """The person has moved the row, then Hugging Face answers, or refuses: under the mouse is the bar that was there, and it has not moved. One the hub
        adds stands between the bars seen before."""
        for refused in (False, True):
            page = self.open(1980, 1000)
            self.block(self.MIDDLE)
            page.eval(f"page.hub.late = ['moss/{MadeUp.NEXT}']; page.hub.refused = {json.dumps([f'moss/{MadeUp.NEXT}'] if refused else [])}")
            self.quant(MadeUp.NEXT)
            page.eval("page.rest()")
            page.eval("page.pass(1000)")   # the first repository's files have been there for a while too
            page.click('[data-quant-arrow="1"]')
            page.eval("page.rest()")
            before = self.look()
            bar = self.of(before, "Q6_K")
            x, y = (bar["at"]["left"] + bar["at"]["right"]) / 2, bar["at"]["bottom"] - 8
            page.mouse(x, y)
            page.eval("page.hub.answer()")
            after = self.look()
            assert (len(before["bars"]), len(after["bars"])) == (36, 36 if refused else 37), (refused, len(before["bars"]), len(after["bars"]))
            assert page.eval(f"page.under({x}, {y})") == bar["key"] and self.places(after)[bar["key"]] == self.places(before)[bar["key"]], (refused, "the bar under the mouse stays", self.places(after)[bar["key"]], self.places(before)[bar["key"]])
            assert ("moss" in after["line"]["legend"]["says"]) is refused, (refused, "and that a repository did not answer is said", after["line"]["legend"])

    def silent(self):
        """Hugging Face is asked, does not answer for one of the model's repositories, or for any: its words stand in the card beside what is said of the files and
        the press that fetches one. Each of the two has room for some words, and the whole of what is cut is in its hover; on a phone neither is cut. In every
        language."""
        both = [f"{author}/{MadeUp.NEXT}" for author in ("acme", "moss")]
        for phone in (False, True):
            for lang in self.tongues(393 if phone else 1980, touch=phone):
                for size in ((None,) if phone else (self.LOW, self.NARROW, self.LOWEST)):
                    if size:
                        self.block(size)
                    for name, late, refused, viewed in (("asked", both, [], ""), ("one silent", [], both[1:], ""), ("one silent, a file looked at", [], both[1:], "UD-Q8_K_XL"), ("silent", [], both, "")):
                        self.page.eval(f"(page.build.quantRow.repos.clear(), Object.assign(page.hub, {json.dumps({'late': late, 'refused': refused})}), 0)")
                        got = self.quant(MadeUp.NEXT)
                        if viewed:
                            self.page.eval(f"(document.querySelector({json.dumps(self.press(viewed))}).click(), 0)")
                            got = self.look()
                        where, line, card, stage = (lang, size or "phone", name), got["line"], got["card"], got["stage"]
                        said, hub = line["words"], line["legend"]
                        assert stage["spread"] <= stage["wide"] and hub["at"]["left"] >= card["left"] and hub["at"]["right"] <= card["right"], (where, "what is said of Hugging Face stands in the card", hub, card, stage)
                        assert all(not one["cut"] or not phone and one["hover"] == one["says"] and one["at"]["wide"] >= 120 for one in (said, hub)), (where, "what is cut has room for some words, and is whole in its hover", said, hub)
                        beside = [one["at"] for one in (said, line["load"], hub) if one]
                        assert phone or all(a["right"] <= b["left"] for a, b in zip(beside, beside[1:])), (where, "nothing stands over another", beside)
                        assert bool(line["load"]) is bool(viewed), (where, line["load"])
                        if late:
                            self.page.eval("page.hub.answer()")

    def scale(self):
        """What is drawn is true to the numbers: a bar is as high as its size, a line of memory stands at its card's size among the bars; the file of full
        precision is cut to the top and has the slanted mark. Bars stand from the lowest bits to the highest, and in Arabic too."""
        sizes = {quant: 56.9 * share / 1000 for quant, share in MadeUp.SHARE.items()}
        for lang in ("ru", "ar"):
            self.open(1980, 1000, lang=lang)
            for size in (self.LARGE, self.LOW):
                self.block(size)
                got = self.quant(MadeUp.CODER)
                floor, unit = got["bars"][0]["fill"]["bottom"], self.of(got, "UD-Q8_K_XL")["fill"]["high"] / sizes["UD-Q8_K_XL"]
                for bar in got["bars"][:-1]:
                    assert abs(bar["fill"]["high"] - sizes[bar["quant"]] * unit) < .8 and abs(bar["fill"]["bottom"] - floor) < 1.5, (lang, size, bar["quant"], "as high as it is large", bar["fill"], sizes[bar["quant"]] * unit)
                assert got["bars"][-1]["quant"] == "BF16" and got["bars"][-1]["fill"]["mark"] and abs(got["bars"][-1]["fill"]["high"] - got["plot"]) < 1.5 and not any(bar["fill"]["mark"] for bar in got["bars"][:-1]), (lang, size, "BF16 is cut", got["bars"][-1]["fill"])
                assert len(got["lines"]) == 2 and all(abs(floor - line["top"] - gib * unit) < 1.5 for line, gib in zip(got["lines"], (24.0, 31.84))), (lang, size, "the cards' lines", floor, unit, [(line["says"], line["top"]) for line in got["lines"]])
                assert [bar["at"]["left"] for bar in got["bars"]] == sorted(bar["at"]["left"] for bar in got["bars"]), (lang, "the worst at the left")

    def captions(self):
        """The words of a line of memory stand at the right where no bar is under them, else at the left, over the low bars. Those of two lines close to one another
        stand side by side. Words there is no room for are not drawn, and the line says them under the mouse; a bar under such a line is still pressed."""
        page = self.open(1980, 1000)
        self.block(self.LARGE)
        got = self.quant(MadeUp.SMALL)
        assert [line["says"] for line in got["lines"]] == ["RTX 3090 · 24,0\u00a0ГиБ, выше графика"] and got["lines"][0]["words"]["left"] > got["bars"][-1]["at"]["right"], ("at the right, over nobody", got["lines"])
        got = self.quant(MadeUp.CODER)
        assert all(abs(line["words"]["left"] - got["view"]["left"]) < 2 for line in got["lines"]), ("at the left, where the bars are low", got["lines"])
        low = [bar for bar in got["bars"] if bar["at"]["left"] < max(line["words"]["right"] for line in got["lines"])]
        assert min(bar["fill"]["top"] for bar in low) > max(line["words"]["bottom"] for line in got["lines"]) - 1, ("over no bar", low[-1]["quant"], got["lines"])
        got = self.quant(MadeUp.CLOSE)
        first, second = got["lines"][:2]
        assert [first["says"], second["says"]] == ["RTX 3090 · 24,0\u00a0ГиБ", "RTX 5090 · 31,8\u00a0ГиБ"] and 0 < first["top"] - second["top"] < 15, (first, second)
        assert second["words"]["left"] > got["bars"][-1]["at"]["right"] and (first["words"]["right"] <= second["words"]["left"] or second["words"]["right"] <= first["words"]["left"]), ("side by side, over no word of one another", first["words"], second["words"])
        page = self.open(393, 852, touch=True)
        self.quant(MadeUp.CLOSE)
        page.eval("document.querySelector('[data-quant-carousel]').scrollIntoView({ block: 'center' })")
        got = self.look()
        bare = [line for line in got["lines"] if line["bare"]]
        assert bare and all(line["words"]["right"] <= got["view"]["right"] + .6 for line in got["lines"] if not line["bare"]), ("what has no room is not drawn", got["lines"], got["view"])
        x, y = got["view"]["right"] - 20, bare[0]["top"]
        assert page.eval(f"document.elementFromPoint({x}, {y}).closest('.launch-quant-line').title") == bare[0]["says"], "the line says its words"
        bar = self.of(got, "Q4_K_M")["at"]
        page.mouse((bar["left"] + bar["right"]) / 2, y)
        for kind in ("mousePressed", "mouseReleased"):
            page.mouse((bar["left"] + bar["right"]) / 2, y, kind, button="left", clickCount=1)
        assert page.eval("page.build.picked.quant") == MadeUp.path(MadeUp.CLOSE, "Q4_K_M"), "the bar under the line is pressed"

    def signs(self):
        """What a bar is, is seen on it: here — filled with the colour of its grade, that is under it too; not here — a dashed frame; cut short — a red one; its last load failed —
        striped; the one picked — in a frame. A file the engine does not read is dim, and a press on it is nothing. What stops the launch is said in amber."""
        page = self.open(1980, 1000)
        self.block(self.LARGE)
        got = self.quant(MadeUp.ODD)
        looks = {bar["quant"]: bar for bar in got["bars"]}
        bad = next(fact["color"] for fact in self.viewed("Q6_K")["facts"] if fact["id"] == "file")
        assert [looks[quant]["fill"] and looks[quant]["fill"]["line"] for quant in ("UD-IQ1_S", "Q2_K", "IQ3_S", "Q4_K_M", "NVFP4", "Q6_K", "Q8_0")] == ["dashed", None, None, "none", "none", "dashed", "dashed"], {quant: bar["fill"] for quant, bar in looks.items()}
        assert looks["Q6_K"]["fill"]["color"] == bad and looks["Q8_0"]["fill"]["color"] != bad and "repeating-linear-gradient" in looks["Q4_K_M"]["fill"]["image"], (bad, looks["Q6_K"]["fill"], looks["Q4_K_M"]["fill"])
        assert [looks[quant]["mark"] and (looks[quant]["mark"]["says"] or bool(looks[quant]["mark"]["link"])) for quant in ("Q4_K_M", "Q8_0", "NVFP4")] == ["!", True, False], [bar["mark"] for bar in got["bars"]]
        got = self.quant(MadeUp.CODER)
        fills = {band["tone"]: {bar["fill"]["fill"] for bar in got["bars"] if bar["at"]["left"] >= band["at"]["left"] - 1 and bar["at"]["right"] <= band["at"]["right"] + 1} for band in got["bands"]}
        assert len(fills) == 5 and all(len(colors) == (2 if tone in ("mid", "high") else 1) for tone, colors in fills.items()) and len({band["line"] for band in got["bands"]}) == 4, ("the colours of the grades, two of which wear one green; the files that are not here paler", fills)
        ring = self.of(self.viewed("UD-Q8_K_XL"), "UD-Q8_K_XL")["look"]["ring"]
        assert ring != "none" and self.of(self.look(), "Q8_0")["look"]["ring"] == "none", ring
        quiet = self.look()["line"]["legend"]["color"]
        page.eval(f"page.quant({json.dumps(MadeUp.CODER)}, '', 'E34')")
        got = self.look()
        assert "E34" in got["line"]["words"]["says"] and got["line"]["words"]["color"] not in (quiet, bad) and {(bar["look"]["dim"], bar["look"]["hand"]) for bar in got["bars"]} == {(.45, "not-allowed")}, (got["line"], got["bars"][0]["look"])
        page.click(self.press("Q5_K_M"))
        page.click(self.press("UD-Q8_K_XL"))
        assert page.eval("[page.build.picked.quant, page.build.quantViewName, page.build.step]") == ["", "", "quant"], "a press on a dim bar is nothing"

    def viewed(self, quant):
        self.page.click(self.press(quant))
        return self.look()

    def double(self):
        """Three files of one quant's name with a maker's prefix: the prefix and what tells them apart are two lines over the name, both read; a long word ends with «…», and
        is whole in the hover."""
        self.open(1980, 1000)
        for size in (self.LARGE, self.LOW):
            self.block(size)
            got = self.quant(MadeUp.TWIN)
            self.fits(size, got)
            said = {bar["over"][-1]["says"]: bar for bar in got["bars"]}
            assert set(said) == {"26B-A4B", "31B", "Instruct-Preview-12B"} and all([one["says"] for one in bar["over"]][:-1] in ([], ["UD"]) and bar["over"][0]["at"]["bottom"] <= bar["over"][-1]["at"]["bottom"] for bar in got["bars"]), [bar["over"] for bar in got["bars"]]
            assert [said[words]["over"][-1]["cut"] for words in ("26B-A4B", "31B", "Instruct-Preview-12B")] == [False, False, True] and "Instruct-Preview-12B" in said["Instruct-Preview-12B"]["hover"], (size, [bar["over"] for bar in got["bars"]])


class HandCases(Cases):
    """A new build: the mouse, the keys and a finger."""

    def turned(self, act):
        """How far the row goes by what a person does."""
        self.page.eval("page.rest()")
        was = self.look()["view"]["from"]
        act()
        self.page.eval("page.rest()")
        return round(self.look()["view"]["from"] - was)

    def arrows(self):
        """An arrow turns the row by what is seen of it less three bars, which stay in sight; at the end it is shut and keeps the keyboard. A row that is whole on the page has none."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        got = self.quant(MadeUp.NEXT)
        assert [(arrow["hidden"], arrow["shut"]) for arrow in got["arrows"]] == [(False, False)] * 2, got["arrows"]
        room = got["view"]["holds"] - got["view"]["wide"] - got["view"]["from"]
        page.eval("document.querySelector('[data-quant-arrow=\"1\"]').focus()")
        assert self.turned(lambda: page.key("Enter", 13)) == round(min(room, got["view"]["wide"] - 170)), "to the right"
        while not self.look()["arrows"][1]["shut"]:
            assert self.turned(lambda: page.key("Enter", 13)) > 0
        got = self.look()
        assert got["bars"][-1]["seen"] and not got["arrows"][0]["shut"] and page.eval("document.activeElement.dataset.quantArrow") == "1", ("the end, and the keyboard is on the arrow", got["arrows"])
        assert self.turned(lambda: page.click('[data-quant-arrow="1"]')) == 0 and self.turned(lambda: page.click('[data-quant-arrow="-1"]')) < -500, "shut it does nothing; the other goes back"

    def wheel(self):
        """The wheel turns the row sideways while it can. Over a row that is whole on the page, and at the row's end, it moves the block down, as anywhere else."""
        page = self.open(1980, 1000)
        self.block(self.LOWEST)

        def roll(by):
            x, y = page.middle("[data-quant-viewport]")
            page.mouse(x, y, "mouseWheel", deltaX=0, deltaY=by)
            time.sleep(.15)

        got = self.quant(MadeUp.NEXT)
        assert self.turned(lambda: roll(120)) == 120 and self.turned(lambda: roll(-60)) == -60 and self.look()["stage"]["down"] == 0, "the row, not the block"
        page.eval("document.querySelector('[data-quant-viewport]').scrollLeft = 9999")
        page.eval("page.rest()")
        assert self.turned(lambda: roll(120)) == 0 and self.look()["stage"]["down"] > 20, ("at the end the block goes down", self.look()["stage"])
        got = self.quant(MadeUp.SMALL)
        page.eval("document.querySelector('[data-build-stage]').scrollTop = 0")
        assert got["view"]["holds"] <= got["view"]["wide"]
        roll(120)
        assert self.look()["stage"]["down"] > 20, ("a row that is whole gives the wheel to the block", self.look()["stage"])

    def keys(self):
        """Tab goes over the bars from the worst to the best and over nothing between them; a bar out of sight comes into sight. The arrows turn the row. Enter looks at a file that is
        not here, and the keyboard stays on its bar; «Download» is the next press before the bars; Enter on one that is here picks it, and the launch goes on."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        got = self.quant(MadeUp.NEXT)
        page.eval("document.querySelector('[data-quant-arrow=\"-1\"]').focus()")
        walked = []
        for _ in got["bars"]:
            page.key("Tab", 9)
            page.eval("page.rest()")
            at = page.eval("document.activeElement.dataset.quantKey || ''")
            walked.append(at)
            assert next(bar for bar in self.look()["bars"] if bar["key"] == at)["seen"], (at, "the bar with the keyboard is in sight")
        assert walked == [bar["key"] for bar in got["bars"]], ("bar by bar", walked)
        page.key("Tab", 9)
        assert page.eval("document.activeElement.dataset.quantArrow") == "1", "after the last bar comes the arrow: no sign under a bar is a stop"
        page.eval(f"document.querySelector({json.dumps(self.press('Q4_K_M'))}).focus()")
        assert self.turned(lambda: page.key("ArrowLeft", 37)) == -160 and self.turned(lambda: page.key("ArrowRight", 39)) == 160, "160 px a key"
        far = self.press("UD-Q6_K_XL")
        page.eval(f"document.querySelector({json.dumps(far)}).focus()")
        page.eval("page.rest()")
        stood = self.places(self.look())
        for on in (True, False, True):
            page.key("Enter", 13)
            assert page.eval(f"[document.activeElement.matches({json.dumps(far)}), document.activeElement.getAttribute('aria-pressed')]") == [True, str(on).lower()], (on, page.eval("page.held()"))
            assert self.places(self.look()) == stood, (on, "and the row stands where it stood")
        page.eval("document.querySelector('.stage-ends button').focus()")
        page.key("Tab", 9)
        assert page.eval("document.activeElement.dataset.t") == "launch-quant-load" and self.look()["line"]["load"]["href"].endswith("pick=UD-Q6_K_XL"), page.eval("page.held()")
        page.eval("document.querySelector('.stage-ends button').focus()")
        page.key("Enter", 13)
        assert page.eval("page.held()") == "step quant" and not any(bar["on"] for bar in self.look()["bars"]), ("the pick cleared, its press has gone: the step has the keyboard", page.eval("page.held()"))
        page.eval(f"document.querySelector({json.dumps(self.press('Q4_K_M'))}).focus()")
        page.key("Enter", 13)
        assert page.eval("[page.build.picked.quant, page.build.step]") == [MadeUp.path(MadeUp.NEXT, "Q4_K_M", "moss"), "params"], page.eval("page.build.picked")

    def still(self):
        """With less motion asked for the row is at its place at once; else it goes there."""
        for less in (True, False):
            page = self.open(1980, 1000, still=less)
            self.block(self.MIDDLE)
            was = self.quant(MadeUp.NEXT)["view"]["from"]
            page.eval("document.querySelector('[data-quant-arrow=\"-1\"]').click()")
            at_once = self.look()["view"]["from"]
            page.eval("page.rest()")
            assert (at_once == self.look()["view"]["from"] < was) is less and self.look()["view"]["from"] < was, (less, was, at_once, self.look()["view"]["from"])

    def pressed(self):
        """What a person does with the mouse: reads the hover; looks at a file that is not here, whose «Download» goes to its own repository and names the file; clears it; picks one that is — the page goes
        on, and back on the step the bar is marked and in sight. A part of a file is only looked at: the path still asks for a quant."""
        page = self.open()
        self.quant(MadeUp.CODER)
        assert self.of(self.look(), "UD-Q8_K_XL")["hover"] == "UD-Q8_K_XL · 33,5\u00a0ГиБ · 8,5 бита · почти без потерь · нет на машине · Tern-Coder-30B-A3B-UD-Q8_K_XL.gguf", self.of(self.look(), "UD-Q8_K_XL")["hover"]
        got = self.viewed("UD-Q8_K_XL")
        assert got["line"]["load"]["href"] == self.there(MadeUp.CODER, "UD-Q8_K_XL") and self.of(got, "UD-Q8_K_XL")["on"] and page.eval("page.build.picked.quant") == "", got["line"]
        assert self.of(got, "Q8_0")["mark"]["link"].endswith("pick=Q8_0"), "and so does the sign under a bar"
        page.click('[data-build-empty="quant"]')
        assert not any(bar["on"] for bar in self.look()["bars"]), "cleared"
        page.click(self.press("Q5_K_M"))
        assert page.eval("[page.build.picked.quant, page.build.step]") == [MadeUp.path(MadeUp.CODER, "Q5_K_M"), "params"], page.eval("page.build.picked")
        page.click('[data-build-step="quant"]')
        bar = self.of(self.look(), "Q5_K_M")
        assert bar["on"] and bar["seen"] and "Tern-Coder-30B-A3B-Q5_K_M.gguf" in self.look()["facts"][-1]["says"], bar
        self.quant(MadeUp.ODD)
        for quant, words, press in (("IQ3_S", "1 из 2", "Докачать"), ("Q6_K", "обрезан", "Скачать заново")):
            got = self.viewed(quant)
            assert words in got["facts"][-1]["says"] and got["line"]["load"] and press in got["line"]["says"] and got["line"]["load"]["href"].endswith(f"pick={quant}"), got["line"]
            assert page.eval("[page.build.picked.quant, page.build.step, page.words('quant').said]") == ["", "quant", "Выбрать квант"], (quant, page.eval("page.words('quant').said"))

    viewed = DraftCases.viewed

    def asked(self, model, *late):
        """The step while repositories have not answered: the files that are here alone. The page's clock stands."""
        self.page.eval(f"(page.stop(), page.build.quantRow.repos.clear(), page.hub.late = {json.dumps(late)}, 0)")
        return self.quant(model)

    def hit(self, x, y, touch=False):
        """A press by hand at a point of the window."""
        if touch:
            for kind, points in (("touchStart", [{"x": x, "y": y}]), ("touchEnd", [])):
                self.page.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})
        else:
            for kind in ("mousePressed", "mouseReleased"):
                self.page.mouse(x, y, kind, button="left", clickCount=1)

    #: What is picked, what is looked at, which step is shown, and where a link led.
    STATE = "[page.build.picked.quant, page.build.quantView, page.build.step, page.went || '']"

    def settles(self):
        """Four files are here, the hand is on one of them, and Hugging Face answers. The row is whole and cannot be turned: another file comes to that point. For half a second a press there is not
        taken — on a file that is here, on one that is not, on the sign under a bar, by a finger —, nor is a bar carried; after it is. The keyboard is on the file it was on, and Enter is taken at once."""
        for how, quant in (("here", "IQ2_XXS"), ("not here", "UD-IQ2_M"), ("the sign under it", "UD-IQ2_M"), ("a finger", "UD-IQ2_M")):
            touch, sign = how == "a finger", how == "the sign under it"
            page = self.open(*((393, 852) if touch else (1980, 1000)), touch=touch)
            if not touch:
                self.block(self.LARGE)
            self.quant(MadeUp.FEW)
            page.eval("(document.querySelector('[data-quant-viewport]').scrollIntoView({ block: 'center' }), 0)")
            whole = self.look()
            to, room = self.of(whole, quant), whole["view"]
            box = to["mark"]["at"] if sign else to["at"]
            x, y = (max(box["left"], room["left"]) + min(box["right"], room["right"])) / 2, (box["top"] + box["bottom"]) / 2 if sign else box["bottom"] - 8
            few = self.asked(MadeUp.FEW, f"acme/{MadeUp.FEW}")
            was = next(bar for bar in few["bars"] if bar["at"]["left"] <= x < bar["at"]["right"])
            assert len(few["bars"]) == 4 and was["key"] != to["key"], (how, "the hand is on another file", was["quant"])
            if not touch:
                page.mouse(x, y)
            page.eval("page.hub.answer()")
            assert page.eval(f"page.under({x}, {to['at']['bottom'] - 8})") == to["key"], (how, "the file that has come under the hand", page.eval(f"page.under({x}, {y})"))
            if how == "here":
                page.mouse(x, y, "mousePressed", button="left", clickCount=1)
                for part in (.05, .5, 1):
                    page.mouse(*(at + (end - at) * part for at, end in zip((x, y), page.middle("[data-build-rail]"))), buttons=1)
                assert not page.eval("!!document.querySelector('.machine-build-ghost')"), "nothing is carried"
                page.mouse(*page.middle("[data-build-rail]"), "mouseReleased", button="left", clickCount=1)
                page.mouse(x, y)
            self.hit(x, y, touch)
            assert page.eval(self.STATE) == ["", "", "quant", ""], (how, "at once: nothing is pressed", page.eval(self.STATE))
            assert 0 <= page.eval("page.apart") < 5000, ("a press tells its time by the page's own clock", page.eval("page.apart"))
            page.eval("page.pass(600)")
            self.hit(x, y, touch)
            assert page.eval(self.STATE) == {"here": [to["key"], "", "params", ""], "the sign under it": ["", "", "quant", to["mark"]["link"]]}.get(how, ["", to["key"], "quant", ""]), (how, "in 0.6 s what stands there is pressed", page.eval(self.STATE))
        self.open(1980, 1000)
        self.block(self.LARGE)
        key = self.of(self.asked(MadeUp.FEW, f"acme/{MadeUp.FEW}"), "IQ1_M")["key"]
        self.page.eval(f"document.querySelector({json.dumps(self.press('IQ1_M'))}).focus()")
        self.page.eval("page.hub.answer()")
        self.page.key("Enter", 13)
        assert self.page.eval(self.STATE) == [key, "", "params", ""], ("Enter at once", self.page.eval(self.STATE))

    def holds(self):
        """The same in a row that is longer than the block: it is turned, and the bar under the mouse stays under it, though it is narrower now, the arrows have come and moved the row's edge, and two
        repositories have answered one right after another. A press on it is taken at once. With the mouse gone, the next drawing leaves the row where it is."""
        page = self.open(1980, 1000)
        for size, quant in ((self.MIDDLE, "Q4_0"), (self.LOW, "Q4_K_M"), (self.LOW, "Q4_K_XL")):
            self.block(size)
            for part in (.55, .9):
                page.mouse(1, 1)
                got = self.asked(MadeUp.NEXT, *(f"{author}/{MadeUp.NEXT}" for author in ("acme", "moss")))
                bar = self.of(got, quant)
                x, y = bar["at"]["left"] + part * bar["at"]["wide"], bar["at"]["bottom"] - 8
                page.mouse(x, y)
                page.eval("page.hub.answer()")
                now = self.look()
                assert [len(one["bars"]) for one in (got, now)] == [3, 37] and [one["arrows"][0]["hidden"] for one in (got, now)] == [True, False], (quant, len(got["bars"]), len(now["bars"]))
                assert page.eval(f"page.under({x}, {y})") == bar["key"], (quant, part, "it is under the mouse", page.eval(f"page.under({x}, {y})"))
                self.hit(x, y)
                assert page.eval(self.STATE)[::2] == [bar["key"], "params"], (quant, part, "and is pressed at once", page.eval(self.STATE))
        self.asked(MadeUp.NEXT, *(f"{author}/{MadeUp.NEXT}" for author in ("acme", "moss")))
        page.over(self.press("Q4_0"))
        page.eval("page.hub.answer()")
        stood = self.places(self.look())
        page.mouse(1, 1)
        page.eval("page.draw()")
        assert self.places(self.look()) == stood, ("the mouse has gone, and the row stands", self.look()["view"])
        # The first bar stood at the block's edge, where the arrow stands now: it is whole beside the arrow, and the press at once turns nothing.
        got = self.asked(MadeUp.NEXT, *(f"{author}/{MadeUp.NEXT}" for author in ("acme", "moss")))
        x, y = self.of(got, "Q4_0")["at"]["left"] + 12, page.middle(self.press("Q4_0"))[1]
        page.mouse(x, y)
        page.eval("page.hub.answer()")
        got = self.look()
        assert self.of(got, "Q4_0")["at"]["left"] == round(got["view"]["left"]) and page.eval(f"document.elementFromPoint({x}, {got['view']['top'] + 95})") is not None, (self.of(got, "Q4_0")["at"], got["view"])
        self.hit(x, y)
        assert page.eval("page.rest()") == got["view"]["from"], "the arrow that has come is not pressed"

    def comes(self):
        """A file is looked at, and comes to the machine while the page stands open, whole or its first part: its bar stays where it is, marked, with the keyboard on it, and the step says where the file is
        now. Enter picks the whole one, and looks no more at the part of one."""
        path = MadeUp.path(MadeUp.NEXT, "UD-Q6_K_XL")
        part = path.replace(".gguf", "-00001-of-00002.gguf")
        for row, says, line, then in (({"path": path, "sizeGb": 63.9}, "Файл на машине", "Файл уже на машине. Выберите его.", [path, "", "params"]),
                                      ({"path": part, "sizeGb": 31.9, "parts": 2, "partsFound": 1}, "1 из 2 частей", "в библиотеке 1 из 2 частей", ["", "", "quant"])):
            page = self.open(1980, 1000)
            self.block(self.MIDDLE)
            self.quant(MadeUp.NEXT)
            page.eval("(document.querySelector('[data-quant-viewport]').scrollLeft += 130, 0)")
            page.eval("page.rest()")
            page.click(self.press("UD-Q6_K_XL"))
            was = self.of(self.look(), "UD-Q6_K_XL")
            page.mouse(1, 1)
            page.eval(f"page.comes({json.dumps({'kind': 'model', 'format': 'gguf', **row})})")
            got = self.look()
            bar = self.of(got, "Q6_K_XL")
            assert (bar["key"], bar["on"], bar["at"]["left"], len(got["bars"])) == (row["path"], True, was["at"]["left"], 37) and was["key"].startswith("hf:"), (bar, was["at"])
            assert says.lower() in got["facts"][-1]["says"].lower() and line in got["line"]["says"], (got["facts"][-1], got["line"]["says"])
            assert page.eval("document.activeElement.dataset.quantKey || ''") == row["path"], ("the keyboard stays on the file", page.eval("page.held()"))
            page.key("Enter", 13)
            assert page.eval(self.STATE)[:3] == then, page.eval(self.STATE)

    def carried(self):
        """A bar taken by the mouse and let go over the path: its copy under the pointer looks as it does, as high and as wide, and its file is picked. One that is not here is not carried."""
        page = self.open()
        got = self.quant(MadeUp.CODER)
        for quant, taken in (("UD-Q8_K_XL", False), ("Q5_K_M", True)):
            bar = self.of(got, quant)
            x, y = page.middle(self.press(quant))
            page.mouse(x, y)
            page.mouse(x, y, "mousePressed", button="left", clickCount=1)
            to = page.middle("[data-build-rail]")
            for part in (.05, .5, 1):
                page.mouse(x + (to[0] - x) * part, y + (to[1] - y) * part, buttons=1)
            ghost = page.eval("""(() => { const el = document.querySelector(".machine-build-ghost"); if (!el) return null; const fill = el.querySelector(".launch-quant-fill"), s = getComputedStyle(fill);
              return { says: el.innerText.replace(/\\s+/g, " ").trim(), size: [el.offsetWidth, el.offsetHeight], fill: [fill.offsetHeight, s.backgroundColor], over: document.querySelector("[data-build-rail]").classList.contains("is-over") }; })()""")
            page.mouse(*to, "mouseReleased", button="left", clickCount=1)
            time.sleep(.05)
            if not taken:
                assert ghost is None and page.eval("page.build.picked.quant") == "", (quant, "stays where it is", ghost)
                continue
            assert ghost and ghost["says"] == bar["says"] and ghost["over"] and abs(ghost["size"][0] - bar["at"]["wide"]) < 1.5 and abs(ghost["size"][1] - bar["at"]["high"]) < 1.5, (ghost, bar)
            assert abs(ghost["fill"][0] - bar["fill"]["high"]) < 1.5 and ghost["fill"][1] == bar["fill"]["fill"], ("the picture too", ghost["fill"], bar["fill"])
            assert page.eval("[page.build.picked.quant, page.build.step]") == [MadeUp.path(MadeUp.CODER, quant), "params"] and not page.eval("!!document.querySelector('.machine-build-ghost')"), page.eval("page.build.picked")

    def drawn(self):
        """The board writes the block again at every change: the row stays where the person left it, the file looked at stays looked at, and the keyboard is where it was."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        self.quant(MadeUp.NEXT)
        page.eval("document.querySelector('[data-quant-viewport]').scrollLeft += 130")
        page.eval("page.rest()")
        far, stood = self.seen(self.look())[-2], self.places(self.look())   # not in the middle, where the row would open on it anew
        page.click(self.press(far))
        page.eval(f"document.querySelector({json.dumps(self.press(far))}).focus()")
        page.mouse(1, 1)
        held = page.eval("document.activeElement.dataset.quantKey")
        for how in ("", "draw", "patch", "draw"):
            page.eval(f"page.{how}()" if how else "0")
            got = self.look()
            assert self.places(got) == stood and self.of(got, far)["on"] and page.eval("document.activeElement.dataset.quantKey || ''") == held, (how, page.eval("page.held()"), got["view"])

    def finger(self):
        """A phone: the page does not go sideways, a finger moves the row, and the block under it when it goes down; the bars keep 84 px; the facts go on to more lines, and every word of them is whole. A tap picks."""
        for lang in self.LANGS:
            page = self.open(393, 852, lang=lang, touch=True)
            got = self.quant(MadeUp.CODER, "Q5_K_M")
            self.whole_words(lang, got)
            assert page.eval("document.documentElement.scrollWidth") <= 393 and got["plot"] >= 84 and len({round(fact["at"]["top"]) for fact in got["facts"]}) > 1, (lang, got["plot"], got["facts"])
            assert not [fact for fact in got["facts"] if fact["at"]["right"] > got["stage"]["right"]], (lang, "the facts go on to the next line", got["facts"])
        self.quant(MadeUp.CODER)
        was = self.look()["view"]["from"]
        assert page.swipe(self.press("Q4_K_M"), -140), "the row goes with the finger"
        page.eval("page.rest()")
        assert self.look()["view"]["from"] > was + 80 and page.eval("page.build.picked.quant") == "", ("and nothing is picked by it", self.look()["view"])
        x, y = page.middle("[data-quant-viewport]")
        for kind, at in (("touchStart", y), *(("touchMove", y - 90 * part / 6) for part in range(1, 7)), ("touchEnd", None)):
            page.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [] if at is None else [{"x": x, "y": at}]})
            time.sleep(.02)
        assert self.look()["stage"]["down"] + page.eval("scrollY") > 20, ("a finger that goes up moves the page", self.look()["stage"])
        page.tap(self.press("Q5_K_M"))
        assert page.eval("[page.build.picked.quant, page.build.step]") == [MadeUp.path(MadeUp.CODER, "Q5_K_M"), "params"], page.eval("page.build.picked")


class SavedCases(Cases):
    """A saved build: its own bar among the others, and how its quant is changed."""

    def run(self, cell, over=None):
        self.page.eval(f"page.run('{cell}', {json.dumps(over or {})})")
        return self.look()

    def whole(self):
        """The facts, the bars and «Change the quant» are in sight in a low block, in every language and state of the build, of a model with 26 quants, of one whose file is not here, and
        of one with one quant, which has no bars. The build's own bar is in sight, its words no wider than it."""
        beside = {}
        for lang in self.tongues(1980):
            for size in (self.LARGE, self.LOW, self.NARROW):
                self.block(size)
                for cell in ("c1", "c2", "c3"):
                    for state, over in EngineSaved.STATES.items() if cell == "c1" else (("stopped", {"phase": "stopped"}),):
                        got, where = self.run(cell, over), (lang, size, cell, state)
                        assert [part["id"] for part in got["parts"]] == (["line", "bars", "change"] if cell != "c3" else ["line", "change"]), (where, got["parts"])
                        assert got["stage"]["holds"] <= got["stage"]["high"] and got["parts"][-1]["at"]["bottom"] <= got["stage"]["bottom"], (where, "the parts stand in the block without scrolling", got["stage"], got["parts"][-1])
                        if cell == "c3":
                            continue
                        self.fits(where, got, narrow=size == self.NARROW)
                        own = [bar for bar in got["bars"] if bar["on"]]
                        assert len(own) == 1 and own[0]["seen"] and own[0]["look"]["ring"] != "none", (where, "its own bar is in sight, in a frame", own)
                        assert own[0]["mark"]["at"]["wide"] <= own[0]["slot"]["wide"] + .5 and own[0]["mark"]["at"]["bottom"] <= own[0]["slot"]["bottom"] + .5, (where, "its words are no wider than the bar", own[0]["mark"], own[0]["slot"])
                        if size == self.LOW:
                            beside.setdefault(lang, set()).add(round(got["beside"]) + 24 + 84)
        print("  the least height of the block, px:", {lang: sorted(high) for lang, high in beside.items()})

    def opens(self):
        """The row opens on the build's own quant, in the middle; the machine's reports do not move it, and once the person has moved it, it is theirs."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        got = self.run("c4", {"phase": "running"})
        own = self.of(got, "Q4_K_M")
        assert own["on"] and abs((own["at"]["left"] + own["at"]["right"] - got["view"]["left"] - got["view"]["right"]) / 2) < 2, (own, got["view"])
        page.eval("page.report('c4', { phase: 'loading' })")
        assert self.places(self.look()) == self.places(got), "a report moves no bar"
        page.click('[data-quant-arrow="1"]')
        page.eval("page.rest()")
        page.mouse(1, 1)
        moved = self.places(self.look())
        page.eval("page.report('c4', { phase: 'running' })")
        assert moved != self.places(got) and self.places(self.look()) == moved, "the person's place is kept"

    def seen_only(self):
        """The bars are seen, not pressed: a click changes nothing, and no hand is over them. The row is a stop of the keyboard, its arrows turn it, and the keyboard stays on it
        when the block is written again; the sign under a bar is a stop too, and goes to /hf with that quant."""
        page = self.open(1980, 1000)
        self.block(self.MIDDLE)
        self.run("c4", {"phase": "stopped"})
        page.click(self.press("Q4_0"))
        got = self.look()
        assert page.eval("[page.build.inspected, page.build.picked.quant, page.build.quantViewName]") == ["c4", "", ""] and self.of(got, "Q4_K_M")["on"] and self.of(got, "Q4_0")["look"]["hand"] in ("auto", "default"), (self.of(got, "Q4_0")["look"], page.eval("page.build.picked"))
        page.eval("document.querySelector('[data-quant-viewport]').focus()")
        was = self.look()["view"]["from"]
        page.key("ArrowRight", 39)
        page.eval("page.rest()")
        assert self.look()["view"]["from"] == was + 160, "the arrow turns the row"
        page.eval("page.report('c4', { phase: 'loading' })")
        assert page.eval("document.activeElement.matches('[data-quant-viewport]')") and self.look()["view"]["from"] == was + 160, page.eval("page.held()")
        page.key("Tab", 9)
        first = page.eval("[document.activeElement.dataset.t, document.activeElement.getAttribute('href')]")
        assert first == ["launch-quant-fetch", self.there(MadeUp.NEXT, "UD-IQ1_S")], first

    def gone(self):
        """The build's file is not here: its bar is in a red frame with red words, the fact over the bars is red, and «Download» stands in the first line."""
        page = self.open(1980, 1000)
        for size in (self.LARGE, self.LOW):
            self.block(size)
            got = self.run("c2", {"phase": "stopped"})
            own, fact = self.of(got, "Q4_0"), got["facts"][-1]
            assert own["on"] and own["state"] == "absent" and own["mark"]["color"] == fact["color"] and fact["id"] == "file" and "нет в библиотеке" in fact["says"], (own, fact)
            well = page.eval("(() => { const probe = document.body.appendChild(document.createElement('i')); probe.style.color = 'var(--ui-bad)'; const said = getComputedStyle(probe).color; probe.remove(); return said; })()")
            assert fact["color"] == well and well.removeprefix("rgb(").rstrip(")") in own["look"]["ring"], (well, own["look"]["ring"])
            assert got["line"]["load"] and got["line"]["load"]["href"].endswith("pick=Q4_0") and got["line"]["load"]["at"]["right"] <= got["line"]["legend"]["at"]["left"], got["line"]

    def presses(self):
        """«Stop» by the keyboard, the build stops, its lock is released: the keyboard is never thrown to the top of the page, and the draft is on the same file."""
        page = self.open()
        self.run("c1", {"phase": "running"})
        page.eval("document.querySelector('.stage-acts .is-power').focus()")
        page.eval("page.report('c1', { phase: 'stopping', status: 'stopping' })")
        assert page.eval("page.held()") == "step quant", ("«Stop» has gone: the step has the keyboard", page.eval("page.held()"))
        page.eval("page.report('c1', { phase: 'stopped', status: 'stopped' })")
        assert "черновиком" in self.look()["parts"][-1]["says"], self.look()["parts"][-1]
        page.eval("document.querySelector('.stage-acts .is-fix').focus()")
        page.key("Enter", 13)
        assert page.eval("[page.build.inspected, page.build.picked.quant]") == ["", MadeUp.path(MadeUp.CODER, "Q4_K_M")], ("released, the build is a draft on the same file", page.eval("page.build.picked"))
        page.eval("page.back()")
        bar = self.of(self.look(), "Q4_K_M")
        assert bar["on"] and bar["seen"] and bar["look"]["hand"] == "grab", ("and its bar can be let go or changed for another", bar)

    def finger(self):
        """A phone: the facts and «Change the quant» go on to more lines, whole, and the page does not go sideways."""
        for lang in self.LANGS:
            page = self.open(393, 852, lang=lang, touch=True)
            for cell in ("c1", "c2", "c3"):
                got = self.run(cell, {"phase": "stopped"})
                wide = got["stage"]["right"]
                assert page.eval("document.documentElement.scrollWidth") <= 393 and got["stage"]["spread"] <= got["stage"]["wide"] and all(one["at"]["right"] <= wide for one in (*got["facts"], *got["ends"], *got["parts"])), (lang, cell, got["stage"])
                assert not page.eval("[...document.querySelectorAll('.stage-change > *, .stage-acts > *')].some((el) => el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).overflowX !== 'visible')"), (lang, cell, "its words and presses are whole")


class QuantRunner(Runner):
    NAME = "quant step"
    CASES = {"draft": (DraftCases, ("whole", "low", "stands", "opens", "late", "silent", "scale", "captions", "signs", "double")),
             "hand": (HandCases, ("arrows", "wheel", "keys", "still", "pressed", "settles", "holds", "comes", "carried", "drawn", "finger")),
             "saved": (SavedCases, ("whole", "opens", "seen_only", "gone", "presses", "finger"))}

    @staticmethod
    def page():
        return MadeUp().html() + PAGE + STEP + QUANT


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", default="")
    sys.exit(QuantRunner().run(asked.parse_args().only))
