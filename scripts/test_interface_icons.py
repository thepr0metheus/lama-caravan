#!/usr/bin/env python3
"""#693. Check the sources, including CSS and escaped JS, and exercise the rendered words separately from data."""
import html
import re
import subprocess
from pathlib import Path

from _node import find_node, node_args


class InterfaceIcons:
    ROOT = Path(__file__).resolve().parents[1]
    # These are drawings used as controls, not operators, punctuation, key names or numbered instructions.
    MARK = re.compile(r"[\U0001F000-\U0001FAFFⅡ↗↩↪↳⇄↟↥↶↺↻⇅⇈⇢⇣⇪⊘⊞⊟⋮⋯⎘⏏⏰⏱⏳⏸⏹⏻ⓘ■▢▤▲▴▶▸▼▾◇○◌●☁★☆☕☰♥⚖⚙⚠⚡⛔✍✎✓✕✗✱❄❤➕⟳⠿⤓⤢⧉⬆⬇＋]")
    CONTROL = re.compile(r'>…</button>|<button[^>]*>[←→↑↓]|[←→]</a>|pbChipYielding: "[↑↓]')
    LANGUAGES = (("English", "☕"), ("中文", "🐼"), ("Español", "🥘"), ("Deutsch", "🥨"), ("Русский", "🪆"), ("العربية", "🕌"))
    # The emoji of the categories of /benchmarks: the ready ones in the choice, as they stand there, and what the first twelve categories have (#792).
    READY = ("🧠🧮🧩💻🎨⚙️👔🐞", "👆🏁😇📚🏆🎯🔬🧰", "🪆📜🖼️🌐🎓🕵️⚡🔥", "🚀🛡️🗣️🎧📷🧪🗂️💡")
    CATEGORIES = (("all", "aa_index", "🧠"), ("count", "critpt", "🧮"), ("logic", "livebench_reasoning", "🧩"), ("code", "livebench_coding", "💻"),
                  ("front", "arena_webdev", "🎨"), ("back", "terminal41", "⚙️"), ("boss", "automation", "👔"), ("review", "kodus", "🐞"),
                  ("computer", "livebench_browser", "👆"), ("finish", "livebench_agentic", "🏁"), ("honest", "omniscience", "😇"),
                  ("research", "livebench_research", "📚"))
    # Signatures, not whole files. A second icon on the same line must still fail.
    PRESERVED = {
        "page_shell.html": ('<h1>&#129433; LAMA CARAVAN</h1>',),
        "llama-edit.js": ('id: "llama-server", icon: "🦙"', 'id: "custom", icon: "🛠️"'),
        "engine-mark.js": ('static NEUTRAL = "◌"',),
        "form.js": ('class="mc-run-exp">⚡', 'title="vLLM">⚡'),
        # The owner's exception for the list of languages (#700, 2026-12-22): a picture of its own for each, by the row of the table.
        "i18n-data.js": tuple(f'label: "{label}", emoji: "{picture}"' for label, picture in LANGUAGES),
        "hf-text.js": tuple(f'"{label}", "{picture}"' for label, picture in LANGUAGES),
        "system.html": ('<span class="sys-tab-ico" aria-hidden="true">⚡</span><span class="sys-tab-label">vLLM',),
        # The owner's second exception (#792, 2026-12-27): an emoji for each category. The two tables above and no other line of the caravan.
        "nomination-emoji.js": tuple(", ".join(f'"{one}"' for one in re.findall(r".\uFE0F?", row)) + "," for row in READY),
        "nominations/mod.rs": tuple(f'("{id}", "{source}", "{emoji}",' for id, source, emoji in CATEGORIES),
    }

    @classmethod
    def scan(cls, file, text):
        text = re.sub(r"/\*.*?\*/|<!--.*?-->", lambda m: "\n" * m[0].count("\n"), text, flags=re.S)
        for n, line in enumerate(text.splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            line = re.split(r"\s+//\s", line, maxsplit=1)[0]
            for pattern in cls.PRESERVED.get(file.name, ()) or cls.PRESERVED.get(f"{file.parent.name}/{file.name}", ()):
                line = line.replace(pattern, "", 1)
            line = html.unescape(re.sub(r"\\u(?:\{([0-9a-fA-F]+)\}|([0-9a-fA-F]{4}))",
                                        lambda m: chr(int(m[1] or m[2], 16)), line))
            if file.suffix == ".css" or "content:" in line:
                line = re.sub(r"\\([0-9a-fA-F]{1,6})\s?", lambda m: chr(int(m[1], 16)), line)
            line = line.encode("utf-16", "surrogatepass").decode("utf-16", "surrogatepass")
            if found := cls.MARK.search(line) or cls.CONTROL.search(line):
                yield f"{file}:{n} {found[0]}"

    PROBE = r"""
import "./scripts/_js_globals.mjs";
import assert from "node:assert/strict";
import { CaravanIcon } from "./static/js/caravan-icons.js";
import { allMessages, translate } from "./static/js/i18n-data.js";
import { EngineMark } from "./static/js/engine-mark.js";
import { ModelRating } from "./static/js/model-rating.js";
import { setTopology } from "./static/js/state.js";
import { CellNote } from "./static/js/cell-note.js";
import { CellContext } from "./static/js/card-rows.js";
import { StageParts } from "./static/js/stage-parts.js";

const name = '🦙 ⚡ [[add|+]] {n} <demo>', encoded = name.replace("<demo>", "&lt;demo&gt;");
// A name somebody gave is a name, whatever marks stand in it; the window's own mark is drawn, never written out as markup (#693). The row of facts of a
// machine's page says both (#676): it took the place of the line of the model's name, the engine and the window.
const facts = StageParts.factsHtml([{id:"engine", word:name, text:name, said:name, state:"known"}]);
assert.ok(facts.includes(`<dt><bdi>${encoded}</bdi></dt><dd><bdi>${encoded}</bdi>`), facts);
assert.doesNotMatch(facts, /<svg|&lt;svg|<demo>/);
const context = new CellContext({set:262144});
assert.ok(context.html().includes(`>${CaravanIcon.html("context-window")} 262k</span>`), context.html());
assert.doesNotMatch(context.html(), /&lt;svg/);
assert.equal(new CellContext().html(), "");
const tables = Object.entries(await allMessages());
assert.equal(tables.length, 6);
for (const [lang, table] of tables) {
  for (const [key, words] of Object.entries(table)) {
    if (typeof words !== "string" || !words.includes("[[")) continue;
    const label = translate(lang, key), rich = translate(lang, key, {}, true);
    assert.doesNotMatch(label, /<svg|\[\[/, lang + key);
    assert.doesNotMatch(rich, /&lt;svg|\[\[/, lang + key);
    assert.match(rich, /<svg class="caravan-icon"/, lang + key);
  }
  const vars = {engine:name, n:42};
  assert.ok(translate(lang, "shelfAllHaveCells", vars).includes(name));
  const rendered = translate(lang, "shelfAllHaveCells", vars, true);
  assert.ok(rendered.includes(encoded) && !rendered.includes("<demo>"));
  assert.equal(rendered.split("<svg ").length, 2);
  const words = key => translate(lang, key);
  for (const [n, kind] of [[-2,"dislike"],[0,""],[3,"like"]]) {
    const mark = ModelRating.markHtml(n, words), buttons = ModelRating.buttonsHtml(name, n, words);
    assert.equal((buttons.match(/aria-pressed="true"/g) || []).length, n ? 1 : 0);
    assert.ok(buttons.includes(encoded) && !buttons.includes("<demo>"));
    assert.doesNotMatch(buttons, /(?:title|aria-label)="[^"]*<svg/);
    if (n) assert.ok(mark.includes(CaravanIcon.html(kind)) && mark.includes("×" + Math.abs(n)));
    else assert.equal(mark, "");
  }
}
assert.equal(translate("xx", name), name);
assert.equal(translate("xx", name, {}, true), encoded);
setTopology({cellNotes: {id:name}});
const note = CellNote.lineHtml("id", name);
assert.ok(note.includes(CaravanIcon.html("note")+" "+encoded) && !note.includes("<demo>"));
assert.equal(EngineMark.from({icon:name}).html(), encoded);
assert.match(EngineMark.from({iconImage:"data:image/png;base64,YQ=="}).html(), /<img .*YQ==/);
assert.throws(() => CaravanIcon.html("constructor"), /Unknown/);
import { IncidentRows } from "./static/js/charts.js";
for (const [lang, table] of tables) {
  assert.ok(table.fieldHelp.PAGE_URL.includes(table.pageOpen), lang + " page action");
  for (const value of ["true","false"]) assert.ok(table.fieldHelp.ENABLE_THINKING.includes("enable_thinking=" + value), lang);
  for (const key of ["serverOrderUp", "serverOrderDown", "close"]) assert.ok(table[key], lang + key);
}
const cloudName = "☁ " + name;
for (const upstreamType of ["cloud", "machine", undefined]) {
  const detail = IncidentRows.detailHtml({exit:cloudName, upstreamType, client:name});
  assert.equal(detail.includes(CaravanIcon.html("cloud")), upstreamType === "cloud");
  assert.ok(detail.includes("☁ " + encoded) && !detail.includes("<demo>"));
}
const masks = new Map();
CaravanIcon.install({documentElement:{style:{setProperty:(key,v)=>masks.set(key,v)}}});
for (const key of process.argv.slice(1)) assert.ok(masks.get(key)?.includes("data:image/svg+xml"), key);
const button = {};
for (const key of ["start", "stop", "pending"]) {
  CaravanIcon.paint(button, key, name);
  assert.equal(button.innerHTML, CaravanIcon.html(key) + " " + encoded);
}
console.log("Real SVG, routing, history, incidents, six dictionaries, ratings, notes, engine marks and CSS masks OK");
"""

    @classmethod
    def runtime(cls, files):
        node = find_node()
        if not node:
            raise SystemExit("interface icons: Node required")
        masks = {var for file in files if file.suffix in {".html", ".css"}
                 for var in re.findall(r"var\((--icon-[a-z-]+)\)", file.read_text(encoding="utf-8"))}
        subprocess.run(node_args(node, "--input-type=module", "-e", cls.PROBE, "--", *sorted(masks)),
                       cwd=cls.ROOT, check=True)

    @classmethod
    def check(cls):
        for sample in (r'"\u{1F3A7}"', r'"\uD83C\uDFA7"', r'content: "\26a0 "', 'content: "▸"', "&#x1F4AC;", "<button>…</button>", "<button>← Back</button>"):
            if not list(cls.scan(Path("sample.js"), sample)):
                raise AssertionError(sample)
        for file, sample in (("i18n-data.js", 'label: "Русский", emoji: "🎎"'), ("i18n-data.js", 'label: "Русский", emoji: "🪆", mark: "🪆"'),
                             ("hf-text.js", '["ru", "Русский", "🥨"]'), ("onboarding-tours.js", 'label: "Русский", emoji: "🪆"'),
                             ("nomination-emoji.js", '"🚀", "🛡️", "🗣️", "🎧", "📷", "🧪", "🗂️", "🎉",'),
                             ("nomination-emoji.js", cls.PRESERVED["nomination-emoji.js"][0] + ' "🎉",'),
                             ("nomination-rows.js", cls.PRESERVED["nomination-emoji.js"][0]),
                             ("nominations/mod.rs", '("all", "aa_index", "🚀", "Overall intelligence", "")'),
                             ("nominations/mod.rs", '("all", "aa_index", "🧠", "Overall intelligence 🧠", "")'),
                             ("benchmarks/mod.rs", '("all", "aa_index", "🧠", "Overall intelligence", "")')):
            if not list(cls.scan(Path(file), sample)):
                raise AssertionError(f"{file}: {sample}")
        files = [p for p in (cls.ROOT / "static").rglob("*") if p.suffix in {".html", ".css", ".js", ".mjs"}]
        admin = cls.ROOT / "rust/crates/admin/src"
        files.extend(admin / path for path in ("web/page_shell.html", "proxies/stats.rs",
                                               "monitoring/incidents.rs", "cloud/subscription.rs", "config/field_help.json",
                                               "nominations/mod.rs"))
        failures = [hit for p in sorted(files) for hit in cls.scan(p.relative_to(cls.ROOT), p.read_text(encoding="utf-8"))]
        if failures:
            print("\n".join(failures))
            raise SystemExit(f"interface icons: {len(failures)} lines with legacy UI marks")
        cls.runtime(files)
        print(f"interface icons: {len(files)} source files OK")


if __name__ == "__main__":
    InterfaceIcons.check()
