#!/usr/bin/env python3
"""The clients of the main board and the window of a client's key in a real Chrome, seen and pressed (issue #786; the owner's word of 2026-12-26: OpenCode's clients are
cards as any other's, Open WebUI stays the special one).

What a card says and what a press sends is held in node (test_js_consumers.py, test_js_copy_out.py). Here is what an eye and a hand meet, on the page itself over a
made-up controller (`Clients`): Open WebUI, three clients of OpenCode with the mark 2.2.87 gave them, and others.

`--only eye`: windows 340, 390, 930, 1280 and 1440 px wide and a low one, in six languages and both themes:
  * the block of Open WebUI alone stands first; a client of OpenCode is a card of the same parts and the same height as any other's, in the order of Routing; there is one «＋»;
  * the page is no wider than the window; no word of the column and no word of the key's window is cut or stands on another;
  * the window of the key stands inside the screen with its three buttons in sight, and what it says of a copy moves none of them.
`--only hand`: one person's way, by the keys and by the mouse:
  * «＋», a name and Enter open the window on «Copy the key»; Tab goes over its three buttons and round, Enter gives the browser's clipboard the key, then the config, which names
    the client's pool and neither the key nor a model by itself; the window stays open and says which it was; a press beside it leaves it, Esc shuts it, and the new card is there;
  * «New key» of a client of OpenCode opens the same window; for Open WebUI there is no config in it, and without an address of the entry for nobody;
  * the last client of OpenCode goes by its ✕; Open WebUI has none.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_clients_chrome.py [--only eye|hand] [--shots DIR]
"""
import json
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_engine_moves_chrome import EYE as LINES_EYE  # noqa: E402
from test_js_engine_moves_chrome import Person, Walk, main  # noqa: E402
from test_js_engine_rows_chrome import EYE as WINDOWS_EYE  # noqa: E402
from test_js_system_page_chrome import EYE as PLACES_EYE  # noqa: E402


class Clients:
    """What the controller says of the clients of its entry, and what a press changes in them."""

    ADDRESS = "https://caravan-api.example.org/v1"
    #: As many as a caravan gives a client, and the window of its key names them all.
    MODELS = ("coder-auto", "search-auto", "north-35b", *(f"helper-{at}b-instruct" for at in range(33)))
    #: The first two of them are pools, and one of the two is no chat; the third pool is blocked for every client.
    POOLS = (("coder-auto", {"jobs": ["llm"], "inputs": ["text"]}), ("search-auto", {"jobs": ["embed"]}), ("shut-auto", {"jobs": ["llm"], "inputs": ["text"]}))
    #: A client's name and the mark of its record. Routing's order names the first three after Open WebUI, the others go by name. Beside each client of OpenCode is one whose name is
    #: of the same letters, so as long: their cards are as high wherever a name leaves the buttons no room in its line.
    KEPT = (("Open WebUI", "open-webui"), ("codenope 2", None), ("opencode 2", "opencode"), ("Zebra", None), ("Ann", None), ("codenope", None), ("codenope laptop", None), ("opencode", "opencode"), ("opencode laptop", "opencode"))

    def __init__(self):
        self.address = self.ADDRESS
        self.rows = [self.row(at, name, mark) for at, (name, mark) in enumerate(self.KEPT)]
        self.given = 0
        self.sent = []

    @classmethod
    def row(cls, at, name, mark=None):
        return {"id": f"client-{at}", "kind": "consumer", "label": name, "keyTail": f"a{at:03d}", "deny": [], "models": cls.MODELS, **({"builtin": mark} if mark else {})}

    def topology(self, _query=None):
        return {"ok": True, "server": {"id": "controller", "hostname": "caravan", "ip": "127.0.0.1", "gpus": []}, "nodes": [], "routers": [], "pools": [{"id": name, "name": name, "steps": [], "kind": kind} for name, kind in self.POOLS], "cloudAccounts": [], "clients": [], "assignments": {},
                "proxies": self.rows, "layout": {"clientOrder": [f"client-{at}" for at in (1, 2, 3)]}, "entryModels": self.MODELS, "entry": {"url": self.address, "port": 23999, "listening": True}}

    def answer(self, row):
        """A key, said once: as long as the controller's own."""
        self.given += 1
        key = "lcv1_" + f"{self.given:x}".rjust(48, "0")
        row["keyTail"] = key[-4:]
        return 200, {"ok": True, "routeId": row["id"], "name": row["label"], "key": key, "entryUrl": self.address, "topology": self.topology()}

    def create(self, body):
        self.sent.append(body)
        self.rows.append(self.row(len(self.rows) + 10, body["name"]))
        return self.answer(self.rows[-1])

    def new_key(self, body):
        return self.answer(next(row for row in self.rows if row["id"] == body["routeId"]))

    def delete(self, body):
        self.rows = [row for row in self.rows if row["id"] != body["routeId"]]
        return 200, {"ok": True, "topology": self.topology()}

    @property
    def said(self):
        state = {"ok": True, "config": {}, "service": {}, "service_warnings": [], "gpu": [], "models": []}
        return {"/api/state": state, "/api/topology": self.topology, "POST /api/consumers/create": self.create, "POST /api/consumers/key": self.new_key, "POST /api/agent-proxies/route-delete": self.delete}


EYE = r"""
Object.assign(window.eye, {
  cards: () => eye.all('[data-t="board-consumer-card"]'),
  names: () => eye.cards().map((card) => card.querySelector(".consumer-name").textContent),
  // What a card is made of, and how high it is, without what is this client's own: a card of one look with another has the same.
  look: (name) => { const card = eye.cards()[eye.names().indexOf(name)]; return [Math.round(eye.box(card).height), ...eye.all("*", card).map((el) => `${el.tagName}.${el.getAttribute("class")}[${el.dataset.t || ""}]`)].join(" "); },
  column() {
    const bad = eye.place(document.querySelector("#topologyClients"), ".consumer-line, .consumer-block-head, .consumer-acts, .consumer-entry > *");
    for (const name of eye.names().filter((one) => one.startsWith("opencode"))) if (eye.look(name) !== eye.look(name.replace("opencode", "codenope"))) bad.push(`the card of «${name}» is not as any other's`);
    const blocks = eye.all(".consumer-block").map((block) => block.dataset.tId), adds = eye.all('[data-t^="client-add"]').filter((el) => el.checkVisibility()).length;
    if (blocks.join() !== "open-webui") bad.push(`blocks: ${blocks.join() || "none"}`);
    if (adds !== 1) bad.push(`${adds} buttons to add a client`);
    return bad;
  },
  buttons: () => eye.all("#confirmOverlay .modal-actions button").filter((el) => el.checkVisibility()),
  // The window of the key: what it is, and where each thing a press may meet stands.
  given: () => ({ buttons: eye.buttons().map((el) => el.textContent.trim()), said: document.querySelector(".dlg-said")?.textContent ?? null, note: !!document.querySelector(".dlg-note"), open: !document.querySelector("#confirmOverlay").hidden }),
  // An Arabic phrase with a program's name in it keeps its order: what the window says by itself takes its direction from its first letter.
  key() { return [...eye.question(), ...eye.all("#confirmOverlay :is(.dlg-copy, .dlg-said, .dlg-note)").filter((el) => getComputedStyle(el).unicodeBidi !== "plaintext").map((el) => `«${eye.said(el)}» is not read its own way`)]; },
  stands: () => JSON.stringify(eye.buttons().map((el) => { const r = eye.box(el); return [r.left, r.top, r.width, r.height].map(Math.round); })),
  held: () => document.activeElement.textContent.trim() || document.activeElement.id,
});
"""


class Owner(PageInChrome):
    """The main board with a person's hand on it."""

    read, key, middle, press, type, shoot = Person.read, Person.key, Person.middle, Person.press, Person.type, Person.shoot
    OPEN = "!!document.querySelector('.dlg-said')?.checkVisibility()"

    def __init__(self, chrome, controller):
        super().__init__(chrome, controller, "window.eye && document.body.dataset.tState === 'ready' && !document.querySelector('#appLoader:not(.pl-done)')")
        # The bar's tour is behind a person who has been here; what the test reads by is there with the page.
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": "localStorage.setItem('caravanTourSeen:index', '1'); addEventListener('DOMContentLoaded', () => { %s });" % "\n".join((LINES_EYE, WINDOWS_EYE, PLACES_EYE, EYE))})

    def theme(self, name):
        self.read(f"document.documentElement.dataset.theme = '{name}'")

    def settle(self):
        """What the page wrote last is painted, and a window that opens has opened."""
        self.read("(async () => { await eye.drawn(); await Promise.all(eye.all('#confirmOverlay, #confirmOverlay .modal').flatMap((el) => el.getAnimations()).map((one) => one.finished)); })()")

    def act(self, name, act):
        """A button of `name`'s card, brought in sight and pressed, and yes to the question it asks."""
        client = self.read(f"eye.cards()[eye.names().indexOf({json.dumps(name)})].dataset.tId")
        button = f'[data-t="board-consumer-card"][data-t-id="{client}"] [data-t="{act}"]'
        self.read(f"document.querySelector({json.dumps(button)}).scrollIntoView({{ block: 'center' }})")
        self.press(button)
        self.wait("document.querySelector('#confirmDelete')?.checkVisibility()")
        self.settle()
        self.press("#confirmDelete")

    def new_key(self, name):
        """«New key» of a client: the window of the key."""
        self.act(name, "consumer-new-key")
        self.wait(self.OPEN)
        self.settle()

    def clip(self):
        return self.read("navigator.clipboard.readText()")


class Eye(Walk):
    """The column and the window of the key at every width, in the six languages and both themes."""

    WINDOWS = ((1440, 900), (1280, 560), (1280, 800), (930, 900), (390, 844), (340, 700))
    #: Between these widths the board is wider than the window whatever stands in it: its three columns need 1196 px, and a phone's one column begins at 720.
    SIDEWAYS = range(721, 1196)
    ORDER = ["Open WebUI", "codenope 2", "opencode 2", "Zebra", "Ann", "codenope", "codenope laptop", "opencode", "opencode laptop"]
    SAYS = f"{len(WINDOWS)} windows, {len(LANGUAGES)} languages, both themes: one block, one look of a card, a window whole with its three buttons"

    def run(self):
        clients = Clients()
        self.controller.said.update(clients.said)
        person = Owner(self.chrome, self.controller)
        for language in LANGUAGES:
            person.window(1440, 900)
            person.open(language)
            self.expect(f"{language}: the order", person.read("eye.names()"), self.ORDER)
            self.each(person, language, "the column", "eye.column()", "#topologyClients")
            person.window(1440, 900)
            person.new_key("opencode laptop")
            self.each(person, language, "the window of the key", "eye.key()", "#confirmOverlay .modal")
            person.window(340, 700)
            stood = person.read("eye.stands()")
            person.read("document.querySelector('.dlg-copy').click()")
            person.wait("document.querySelector('.dlg-said').textContent")
            self.expect(f"{language}: a copy said moves no button", person.read("eye.stands()"), stood)
            self.expect(f"{language}: the words of a copy stand whole", person.read("eye.key()"), [])
            person.key("Escape", 27)
        return self.problems

    def each(self, person, language, what, script, home):
        for theme in ("dark", "llm"):
            person.theme(theme)
            for width, height in self.WINDOWS:
                person.window(width, height)
                person.settle()
                name = f"{language} {theme} {width}×{height}: {what}"
                self.expect(name, [bad for bad in person.read(script) if not (width in self.SIDEWAYS and bad.startswith("the page is "))], [])
                self.expect(f"{name}, no word but words", person.read(f"eye.raw({json.dumps(home)})"), [])
                self.expect(f"{name}, words told from their ground", person.read(f"eye.faint({json.dumps(home)})"), [])
                self.shoot(person, what.split()[-1], language, theme, width, height)


class Hand(Walk):
    """One person's way over the clients and the window of the key."""

    SAYS = "a client made and its two things copied by the keys, a new key, an entry with no address, the last client of OpenCode gone"

    def run(self):
        self.clients, self.last = Clients(), ""
        self.controller.said.update(self.clients.said)
        self.chrome.call("Browser.grantPermissions", {"origin": self.controller.url.rsplit("/", 1)[0], "permissions": ["clipboardReadWrite", "clipboardSanitizedWrite"]}, session=False)
        person = Owner(self.chrome, self.controller)
        person.window(1440, 900)
        person.open("en")
        for walk in (self.made, self.renewed, self.nowhere, self.gone):
            walk(person)
        return self.problems

    def made(self, person):
        person.press('[data-t="client-add"]')
        person.wait("document.activeElement.id === 'confirmInput'")
        person.type("Notebook")
        person.key("Enter", 13)
        person.wait(Owner.OPEN)
        person.settle()
        self.expect("＋ asks for a client by its name alone", self.clients.sent, [{"name": "Notebook"}])
        self.expect("the window gives the key and the config", person.read("eye.given()"), {"buttons": ["Done", "Copy the OpenCode config", "Copy the key"], "said": "", "note": True, "open": True})
        round_ = [person.read("eye.held()")]
        for _ in range(3):
            person.key("Tab", 9)
            round_.append(person.read("eye.held()"))
        self.expect("Tab goes over the three buttons and round", round_, ["Copy the key", "Done", "Copy the OpenCode config", "Copy the key"])
        person.key("Enter", 13)
        self.said(person, "Key copied")
        key = person.clip()
        self.expect("Enter on the main button copies the key shown", [key[-4:], key in person.read("document.querySelector('#confirmText').textContent")], [self.clients.rows[-1]["keyTail"], True])
        person.key("Tab", 9, shift=True)
        person.key("Enter", 13)
        self.said(person, "OpenCode config copied")
        text = person.clip()
        config = json.loads(text)["providers"]["caravan"]
        self.expect("the config has the address, has the list read there and names the pool that holds a chat", [config["settings"], config["discovery"], config["models"]],
                    [{"baseURL": Clients.ADDRESS}, {"format": "openrouter", "path": "/v1/models?show=accepted"}, {"coder-auto": {}}])
        self.expect("neither the key nor another name is in it", [word for word in ("lcv1_", key, "search-auto", "shut-auto", "north-35b", "apiKey") if word in text], [])
        self.expect("the keyboard stays on the button pressed", person.read("eye.held()"), "Copy the OpenCode config")
        for kind in ("mousePressed", "mouseReleased"):
            self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": 8, "y": 450, "button": "left", "clickCount": 1})
        person.settle()
        self.expect("a press beside the window leaves it", person.read("eye.given().open"), True)
        person.key("Escape", 27)
        person.settle()
        self.expect("Esc shuts it, with nothing of it left", person.read("[eye.given(), !!document.querySelector('.dlg-copy')]"), [{"buttons": [], "said": None, "note": False, "open": False}, False])
        self.expect("the new client is a card among the others", person.read("[eye.names().includes('Notebook'), eye.column()]"), [True, []])

    def said(self, person, words):
        person.wait(f"document.querySelector('.dlg-said').textContent !== {json.dumps(self.last)}")
        self.last = words
        self.expect("the window stays and says which thing went", person.read("[eye.given().open, eye.given().said]"), [True, words])

    def renewed(self, person):
        person.new_key("opencode 2")
        self.expect("a new key of a client of OpenCode: the same window", person.read("eye.given()"), {"buttons": ["Done", "Copy the OpenCode config", "Copy the key"], "said": "", "note": True, "open": True})
        person.press("#confirmCancel")
        person.settle()
        person.new_key("Open WebUI")
        self.expect("a new key of Open WebUI: no config", person.read("eye.given()"), {"buttons": ["Done", "Copy the key"], "said": "", "note": False, "open": True})
        person.press("#confirmCancel")
        person.settle()

    def nowhere(self, person):
        self.clients.address = ""
        person.open("en")
        person.new_key("Zebra")
        self.expect("without an address of the entry there is no config to give", person.read("eye.given()"), {"buttons": ["Done", "Copy the key"], "said": "", "note": False, "open": True})
        person.press("#confirmCancel")
        self.clients.address = Clients.ADDRESS
        person.open("en")

    def gone(self, person):
        for name in ("opencode", "opencode laptop", "opencode 2"):
            person.act(name, "consumer-delete")
            person.wait(f"!eye.names().includes({json.dumps(name)})")
            person.wait("document.querySelector('#confirmOverlay').hidden")
        self.expect("every client of OpenCode is gone, the last one too", person.read("eye.names().filter((name) => name.startsWith('opencode'))"), [])
        self.expect("Open WebUI has no ✕", person.read("eye.all('.consumer-block [data-t=\"consumer-delete\"]').length"), 0)


if __name__ == "__main__":
    sys.exit(main("clients in Chrome", {"eye": Eye, "hand": Hand}, lambda: PageController("board", {}, file="index.html")))
