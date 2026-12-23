#!/usr/bin/env python3
"""The notes beside the values of an alias in a real Chrome (issue #692, step 3): the keyboard of the build form's list, and the pictures.

`scripts/test_js_alias_notes.py` pins the rows, the keys and the words with a made-up DOM. This test runs the same real modules of static/js
in a real headless Chrome over made-up answers of the controller, and presses real keys and real clicks (Input.dispatchKeyEvent,
Input.dispatchMouseEvent):
  * ArrowDown on a list's field opens its list: `aria-expanded` is «true», an option is active and named by `aria-activedescendant`, and it
    wears a visible outline (a focus the eye can find); the options are `role="option"` in a `role="listbox"`;
  * Enter takes the active option: the field holds its value and the form heard «input»; the list is shut;
  * Escape shuts an open list and goes no further — a window listener above it does not hear it — and, with the list shut, it is the window's;
  * Tab shuts the list and moves the keyboard on; a click outside shuts it; a click on an option takes it;
  * a number with hints takes a value typed by hand as well, and says the comment of a hint's value in the tip of its field;
  * /params: the rows of a list's variants, the hints, the switch's two rows, drawn by the real editor.

`--shots DIR` also writes the pictures for the merge request at the widths 1440 and 390 (PNG), named in the last line.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not
named in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md names it.

Run: python3 scripts/test_js_alias_notes_chrome.py [--shots DIR]
"""
import base64
import http.server
import shutil
import sys
import tempfile
import threading
import time
from pathlib import Path

from test_js_build_focus import BoardPage, Chrome, Quiet

#: The stylesheets of the machine's page, whose step the second half is, and the one of /params.
LINKS = BoardPage.links() + '<link rel="stylesheet" href="/static/css/params.css">'

HARNESS = r"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
%LINKS%
<style>body{margin:0;padding:16px;background:var(--bg,#0f1417)} h1{font:600 14px/1.2 sans-serif;color:#8aa;margin:18px 0 8px}
#tab{max-width:1100px} #tab>.launch-stage{display:flex;flex-direction:column;height:360px} body{padding-bottom:260px} .alias-foot{position:static!important}</style></head><body>
<div id="paramsPage" class="params-page" style="margin:0;padding:0"><h1>/params</h1><div id="editors"></div></div>
<h1>A saved build, Settings</h1><div id="tab"><div class="launch-stage" data-build-stage></div></div>
<script type="module">
const R = "/static/js/";
const lang = new URLSearchParams(location.search).get("lang") || "en";
localStorage.setItem("llamacppAdminLang", lang);
try {
  const { loadLanguage } = await import(R + "i18n-data.js");
  await loadLanguage(lang);
  const { AliasCatalog } = await import(R + "alias-catalog.js");
  const { AliasEditor } = await import(R + "alias-editor.js");
  const { AliasDraft } = await import(R + "alias-draft.js");
  const { AliasFavorites } = await import(R + "alias-favorites.js");
  const { AliasCatalogReader } = await import(R + "build-values.js");
  const { CellSettings } = await import(R + "cell-settings.js");
  const { setState } = await import(R + "state.js");
  const { SavedForm } = await import("/scripts/_js_saved_form.mjs");
  const eid = (number, version) => ({ number, name: "", engine: "llama-server", version: { kind: "package" }, resolvedVersion: version, place: 1, assemblies: 1, commands: 3, missingMachines: [], reservedFlags: [], fromCommands: true });
  const rows = [
    { id: "u-split", name: "How to split between cards", comment: "Split a model between GPUs.", group: "g", place: 1, role: "gpu-split-mode", template: { type: "list" },
      commands: { E2: { words: ["--split-mode", "{v}"], choices: ["none", "layer", "row", "tensor"] }, E3: { words: ["--split-mode", "{v}"], choices: ["none", "layer"] } },
      valueNotes: [{ value: "layer", note: "By layers: the safe way, works everywhere." }, { value: "row", note: "By rows: faster on two equal cards." }, { value: "tensor", note: "By tensors: only for the newest builds." }, { value: "gone", note: "A variant no engine ID names now" }] },
    { id: "u-ctx", name: "Context window", comment: "How many tokens a build keeps.", group: "g", place: 2, role: null, template: { type: "number", integer: true, min: 512, max: 131072 },
      commands: { E2: { words: ["--ctx-size", "{v}"] } },
      valueNotes: [{ value: "8192", note: "Enough for chat." }, { value: "65536", note: "Slower." }, { value: "32768", note: "A long document. The KV cache takes more memory." }] },
    { id: "u-fa", name: "Flash attention", comment: "Use the engine's flash attention.", group: "g", place: 3, role: null, template: { type: "boolean" },
      commands: { E2: { on: ["--flash-attn", "on"], off: ["--flash-attn", "off"] } },
      valueNotes: [{ value: "on", note: "Needs a quantised V cache (q8_0, q4_0)." }, { value: "off", note: "A quantised V cache fails to start." }] }];
  const said = { ok: true, groups: [{ id: "g", label: "Group" }], aliases: rows, roles: [{ id: "gpu-split-mode", holder: "u-split", template: { type: "list", requiredChoices: ["layer"] } }],
    engineIds: [eid("E2", "v1.1.0"), eid("E3", "v1.0.0")], unread: 0 };
  const catalog = new AliasCatalog(said);
  const host = document.getElementById("editors");
  for (const id of ["u-split", "u-ctx", "u-fa"]) {
    const editor = new AliasEditor({ catalog, engines: [{ id: "llama-server", registered: true, name: "llama.cpp" }], admin: true });
    editor.open(AliasDraft.of(catalog.alias(id)));
    host.insertAdjacentHTML("beforeend", editor.html());
  }
  // The «Settings» step of a saved build (#752): the page's own, over a made-up build that holds a value of each.
  setState({ runners: (await (await fetch("/contract/controller.json")).json()).runners });
  AliasCatalogReader.PAGE.data = said;
  const board = { shut: "", engine: "llama-server", engineId: "E2", config: { RUNNER: "llama-server" }, provenance: null, values: { "u-split": "layer", "u-ctx": "8192", "u-fa": true }, details: [] };
  const form = new SavedForm({ read: () => board, write: () => {} }), stage = document.querySelector("#tab > .launch-stage");
  const cs = new CellSettings({ admin: () => true, catalog: { data: { sets: [], meanings: [] }, read: async () => ({}), favorites: new AliasFavorites(() => new Promise(() => {})) } });
  cs.lines.ask = async (config, hostId, engineId, values) => {
    const words = Object.entries(values).flatMap(([id, value]) => [[id, id], [String(value), id]]);
    return { ok: true, basis: "values", tokens: words.map(([word]) => word), sources: words.map(() => "alias"), aliases: words.map(([, id]) => id), command: words.map(([word]) => word).join(" ") };
  };
  // The window is one listener above the form: it hears Escape unless the open list kept it.
  window.__log = { input: [], window: [] };
  cs.bind(document, { form });
  cs.tell("c1", board);
  stage.innerHTML = cs.html("c1");
  cs.mounted();
  await cs.open("c1");
  window.__values = () => form.valuesNow();
  document.addEventListener("input", (e) => window.__log.input.push([e.target.id, e.target.value]));
  document.addEventListener("keydown", (e) => window.__log.window.push(e.key));
  window.__ready = true;
} catch (error) { window.__error = String(error?.stack || error); window.__ready = true; }
</script></body></html>
"""


class Page:
    """The harness page and the browser that holds it."""

    def __init__(self, chrome, port):
        self.chrome = chrome
        self.port = port

    def open(self, lang="en", width=1440, height=900):
        c = self.chrome
        c.open(f"http://127.0.0.1:{self.port}/__harness__.html?lang={lang}")
        for _ in range(200):
            if c.eval("window.__ready === true"):
                break
            time.sleep(.1)
        else:
            raise RuntimeError("the test page did not come up")
        error = c.eval("window.__error || ''")
        if error:
            raise RuntimeError(f"the page failed: {error}")
        self.size(width, height)

    def size(self, width, height):
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": False})

    def shot(self, path, selector=None, window=False):
        """The whole page, the box of `selector` with 8 px around it, or what the window shows: a list opened over the page is only there."""
        c = self.chrome
        if window:
            data = c.call("Page.captureScreenshot", {"format": "png"})["data"]
            Path(path).write_bytes(base64.b64decode(data))
            return path
        if selector:
            x, y, width, height = c.eval(f"(() => {{ const r = document.querySelector('{selector}').getBoundingClientRect(); return [Math.max(0, r.left - 8), r.top + scrollY - 8, r.width + 16, r.height + 16 + 230]; }})()")
        else:
            x, y, height, width = 0, 0, c.eval("document.documentElement.scrollHeight"), c.eval("document.documentElement.clientWidth")
        data = c.call("Page.captureScreenshot", {"format": "png", "captureBeyondViewport": True, "clip": {"x": x, "y": y, "width": width, "height": height, "scale": 1}})["data"]
        Path(path).write_bytes(base64.b64decode(data))
        return path


class AliasNotesChrome:
    COMBO = '[data-value-combo="u-split"] .vc-input'
    CTX = '[data-value-combo="u-ctx"] .vc-input'

    def __init__(self, page):
        self.page = page
        self.c = page.chrome
        self.problems = []

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def state(self, selector):
        return self.c.eval(f"""(() => {{
          const i = document.querySelector('{selector}'), root = i.closest('[data-value-combo]');
          const pop = root.querySelector('.vc-pop'), active = root.querySelector('.vc-opt.is-active');
          return {{ open: i.getAttribute('aria-expanded'), shown: !pop.hidden && getComputedStyle(pop).display !== 'none', value: i.value,
                   focus: document.activeElement === i, active: active ? active.dataset.vcValue : null,
                   descendant: i.getAttribute('aria-activedescendant'), activeId: active ? active.id : null,
                   outline: active ? getComputedStyle(active).outlineWidth + ' ' + getComputedStyle(active).outlineStyle : null }};
        }})()""")

    def run(self):
        c, e = self.c, self.expect
        # /params: the rows
        rows = c.eval("""(() => ({
          variants: document.querySelectorAll('[data-t="alias-values-list"] [data-alias-notes-field="choice"]').length,
          noComma: !document.querySelector('[data-alias-command="choices"]'),
          orphan: document.getElementById('editors').innerHTML.includes('A variant no engine ID names now'),
          hints: document.querySelectorAll('[data-t="alias-values-hints"] [data-alias-notes-field="hint"]').length,
          switchRows: document.querySelectorAll('[data-t="alias-values-switch"] [data-alias-notes-field="switch"]').length,
          lock: !!document.querySelector('[data-t="alias-note-lock"]'),
          shared: !!document.querySelector('[data-t="alias-note-shared"]') }))()""")
        e("/params: a row for each variant of E2", rows["variants"], 4)
        e("/params: the comma field is gone", rows["noComma"], True)
        e("/params: a note of a variant nobody names is not drawn", rows["orphan"], False)
        e("/params: three hints of a number", rows["hints"], 3)
        e("/params: a switch has two rows", rows["switchRows"], 2)
        e("/params: the role's variant has a lock, the comment says «shared»", [rows["lock"], rows["shared"]], [True, True])
        # The list opens with the keyboard.
        c.eval(f"document.querySelector('{self.COMBO}').focus()")
        c.key("ArrowDown", 40)
        s = self.state(self.COMBO)
        e("ArrowDown: the list is open", [s["open"], s["shown"]], ["true", True])
        e("ArrowDown: the active option is the value now («layer»)", s["active"], "layer")
        e("ArrowDown: the field names the active option for a screen reader", s["descendant"], s["activeId"])
        e("ArrowDown: the active option wears an outline", s["outline"] is not None and not s["outline"].startswith("0px"), True)
        e("ArrowDown: the keyboard stays in the field", s["focus"], True)
        c.key("ArrowDown", 40)
        e("ArrowDown again: the next option", self.state(self.COMBO)["active"], "row")
        c.key("ArrowUp", 38)
        c.key("ArrowUp", 38)
        e("ArrowUp twice: the variant before the first one", self.state(self.COMBO)["active"], "none")
        c.key("ArrowUp", 38)
        e("ArrowUp once more: the first option is «not set» (empty value)", self.state(self.COMBO)["active"], "")
        c.key("ArrowUp", 38)
        e("ArrowUp at the first option: it stays", self.state(self.COMBO)["active"], "")
        for _ in range(3):
            c.key("ArrowDown", 40)
        c.key("Enter", 13)
        s = self.state(self.COMBO)
        e("Enter: the field holds the option", s["value"], "row")
        e("Enter: the list is shut", [s["open"], s["shown"]], ["false", False])
        e("Enter: the page heard «input», and the build holds the option", [c.eval("window.__log.input.at(-1)"), c.eval("window.__values()['u-split']")], [["bv-u-split", "row"], "row"])
        # Escape: the open list keeps it; the window hears it only with the list shut
        c.eval("window.__log.window.length = 0")
        c.key("ArrowDown", 40)
        c.key("Escape", 27)
        e("Escape on an open list: shut", self.state(self.COMBO)["shown"], False)
        e("Escape on an open list: the window did not hear it", c.eval("window.__log.window.includes('Escape')"), False)
        c.key("Escape", 27)
        e("Escape with the list shut: the window hears it", c.eval("window.__log.window.includes('Escape')"), True)
        # Tab shuts it and goes on
        c.key("ArrowDown", 40)
        c.key("Tab", 9)
        s = self.state(self.COMBO)
        e("Tab: the list is shut", s["shown"], False)
        e("Tab: the keyboard moved on", s["focus"], False)
        # A click on the field of a list opens it; a click on an option takes it; a click outside shuts it
        c.click(self.COMBO)
        e("a click on a list's field opens it", self.state(self.COMBO)["shown"], True)
        c.click('[data-value-combo="u-split"] .vc-opt[data-vc-value="tensor"]')
        s = self.state(self.COMBO)
        e("a click on an option takes it and shuts the list", [s["value"], s["shown"]], ["tensor", False])
        c.click(self.COMBO)
        c.click("h1")
        e("a click outside shuts the list", self.state(self.COMBO)["shown"], False)
        # A number: typed by hand as well; the comment of the value stands in the tip of the field, and goes with the value
        tip = f"document.querySelector('{self.CTX}').title"
        e("a number: its field says the comment of the hint it holds", c.eval(tip), "8192 — Enough for chat.")
        c.eval(f"(() => {{ const i = document.querySelector('{self.CTX}'); i.focus(); i.setSelectionRange(i.value.length, i.value.length); }})()")
        c.key("7", ord("7"))
        e("a number is typed into its field", self.state(self.CTX)["value"], "81927")
        e("a number: the page heard the typed value, and the build holds it", [c.eval("window.__log.input.at(-1)"), c.eval("window.__values()['u-ctx']")], [["bv-u-ctx", "81927"], "81927"])
        e("a number with no comment of its own: the field says its bounds", c.eval(tip), "whole number, 512–131 072")
        # A switch says the comment of each of its two values in the tip of its button.
        e("a switch: the comment of a value in the tip of its button", c.eval("[...document.querySelectorAll('[data-cw-alias=\"u-fa\"] .ui-seg-opt')].map((el) => el.title)"),
          ["Needs a quantised V cache (q8_0, q4_0).", "A quantised V cache fails to start.", "Not set: the engine decides"])
        return self.problems

    def shots(self, directory):
        out = []
        directory = Path(directory)
        directory.mkdir(parents=True, exist_ok=True)
        for width in (1440, 390):
            self.page.size(width, 900)
            time.sleep(.3)
            # a closed page, and the list of a number open under its field, the way the owner drew it
            c = self.c
            c.eval("document.activeElement && document.activeElement.blur()")
            out.append(self.page.shot(directory / f"692-step3-params-and-window-{width}.png"))
            c.eval(f"document.querySelector('{self.CTX}').focus()")
            c.key("ArrowDown", 40)
            c.eval("document.querySelector('#tab').scrollIntoView()")
            out.append(self.page.shot(directory / f"692-step3-window-list-open-{width}.png", window=True))
            c.key("Escape", 27)
            out.append(self.page.shot(directory / f"692-step3-params-list-rows-{width}.png", '[data-t="alias-values-list"]'))
            out.append(self.page.shot(directory / f"692-step3-params-hints-and-switch-{width}.png", '[data-t="alias-values-hints"]'))
        return out


class Runner:
    def run(self):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return 0
        shots = None
        if "--shots" in sys.argv:
            shots = sys.argv[sys.argv.index("--shots") + 1]
        harness = Path(tempfile.mkdtemp(prefix="caravan-notes-page-")) / "page.html"
        harness.write_text(HARNESS.replace("%LINKS%", LINKS), encoding="utf-8")
        http.server.ThreadingHTTPServer.request_queue_size = 512
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Quiet)
        server.daemon_threads = True
        server.harness = harness
        threading.Thread(target=server.serve_forever, daemon=True).start()
        chrome = Chrome(binary)
        written = []
        try:
            page = Page(chrome, server.server_address[1])
            page.open()
            test = AliasNotesChrome(page)
            problems = test.run()
            if shots:
                page.open()
                written = test.shots(shots)
        except RuntimeError as error:
            problems = [str(error)]
        finally:
            chrome.close()
            server.shutdown()
            shutil.rmtree(harness.parent, ignore_errors=True)
        if problems:
            print("alias notes in Chrome FAILED:\n  - " + "\n  - ".join(problems))
            return 1
        print("alias notes in Chrome OK: the keys of the list (arrows, Enter, Escape, Tab), its roles and outline, a click on an option and outside, "
              "a number typed by hand; the rows of /params")
        for path in written:
            print(f"shot: {path}")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run())
