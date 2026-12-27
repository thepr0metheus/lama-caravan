#!/usr/bin/env python3
"""Routing in a real Chrome: the cards' tiles, the pools' rows and the panel below, seen and pressed (issue #754; the owner's choice of 2026-12-22, «2 · Плитки карт»).

What each part says is held in node: the tiles (test_js_pool_tiles.py), the rows (test_js_pool_rows.py), the panel (test_js_pool_panel.py). Here is
what an eye and a hand meet, on the page itself over a made-up controller (`Caravan`), whose names are as long as a person's.

`--only eye`: four windows, the lowest 713 px high and the narrowest 747 px wide, in six languages:
  * no words stand on other words, none leave their card, and what may not be cut is whole: a model's memory, its state, what the panel says of it and
    what comes of a request; a name that does not fit ends with «…», and so do the words that give a name their room;
  * a model of a card's tile is one line of one height, its bar is as long as its memory is of the page's largest card, the models that stand take the
    card one after another, any other one's share starts at the card's beginning;
  * the panel has one height and the columns stand where they stood, whatever it says: nothing, a model, a pool;
  * in both themes a word stands out from its ground by 4.5 to 1 and a mark by 3 to 1.
`--only hand`: one person's way through the page:
  * a model pointed at is said in the panel by one phrase, and left alone the hint comes back; a long name goes to its last letter and starts again
    neither with the page's beat nor with a drawing of it; for one who asked for less motion nothing moves;
  * «+ 72 switched off» opens the list where it stands; a model carried from it onto a pool is a row there with its mark; a cable let go beside
    everything takes nothing of the page with it, and one held through two drawings of the page is not lost;
  * «Switch on» is refused, says why and gives two ways out; one of them switches the group on; who is no administrator has none of the four buttons;
  * Tab comes to the new buttons, the keyboard stays on them through a drawing of the page, Esc lets the chosen card go;
  * a pool's name typed while the last one's is being saved stays as it is typed, and Enter shows its own answer at once (issue #762);
  * a request waits, its model starts, answers and is done: the words follow, every ring of the page turns as one;
  * the page asks the controller for what it asked for before the tiles, and no oftener.
`--only phone`: the panel in windows of 340, 360 and 390 px, in six languages (issue #772):
  * the details of a card stand under its name, over the whole width, and no words of them are cut; both limits of a subscription are seen at once;
  * the panel keeps its height, the columns stand, and all of it is seen by scrolling; the next card begins at its top, and a drawing of the page
    leaves the panel where it was scrolled to;
  * in a window one pixel wider than the last one of these the details stand beside the name, as on a desk.
`--only levels`: what a subscription's two levels mean, in the panel of its models, in six windows of 660 to 1877 px and in six languages (issue #787):
  * it stands whole in one column of the details, or, where there is one column, is come to by scrolling it: no phrase of it goes on in another place;
  * the same with the limits that came after the panel was opened, and with the second model of the account; an account with no limits read says nothing of levels.
`--only gone`: the rows whose model is deleted, in six windows of 340 to 1877 px and in six languages (issue #775):
  * 150 px of the name are seen at the least, and 220 px of the list of its replacements; the day goes under the name, the tick and the button under the
    list, where there is no room for them, and only there; nothing leaves its row, and no words stand on others;
  * the dot no cable leaves is dashed, and in both themes every word is read from its ground.
`--only silence`: the controller goes away and comes back (issue #772), at 1432 × 900 and on a phone of 390 × 844:
  * after 10 s without an answer the page says nothing of it; after 25 s the panel does, over the details of the chosen model, which stay whole;
  * the line of the panel moves nothing: every pool, every tile and the panel itself stand where they stood; it is whole in six languages;
  * the controller answers again: the line is gone, and what came in between is on the page.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_routing_chrome.py [--only eye|hand|silence|phone|levels|gone] [--shots DIR]
"""
import argparse
import base64
import itertools
import json
import re
import sys
import time
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402

NORTH, SOUTH, EAST = "north-35b-a3b-nvfp4.basalt", "south-27b-it-ud-iq3_xxs-uncensored-heretic-max-i1-extended-context-preview-gguf.basalt", "east-5-nano-preview-mxfp4.basalt"
EAR, VOICE, GUEST = "hearing-rnnt-turbo-v3-e2e", "speaking-large-v3-turbo", "guest-31b-it-ud-q4_k_m"
#: Off, and of no group: as many as a person has on one machine. The first one is a pool's row too, the other 72 are folded.
OLD = [f"old-{number:02d}-{words}" for number, words in zip(range(1, 74), itertools.cycle(("7b-instruct-q4_k_m", "32b-a4b-thinking-ud-q3_k_xl", "vision-8b", "coder-next-80b-a3b-instruct-ud-q4_k_xl-mtp")))]


class Caravan:
    """What the controller says of a machine with two video cards, a group on each, the pools over their models and a subscription, and what a press
    changes in it. `looks` — what each model of the big card's group does; `guest` — the card an assembly of no group stands on; `off` — the groups
    switched off."""

    HOST, IP = "hotel", "10.0.0.5"
    CARDS = {0: ("NVIDIA GeForce RTX 3090", 24576), 1: ("NVIDIA GeForce RTX 5090", 32607)}
    HOLDS = {NORTH: 22976, SOUTH: 31666, EAST: 26966, EAR: 582, VOICE: 2336, GUEST: 25190}
    WHY = ("torch.OutOfMemoryError: CUDA out of memory. Tried to allocate 2.41 GiB. GPU 1 has a total capacity of 31.84 GiB of which 1.98 GiB is free. "
           "The model has 48 layers and asks for a window of 262144 tokens")

    def __init__(self, looks=None, guest=None, off=(), role="admin", second=False):
        self.looks = {NORTH: "live", SOUTH: "held", EAST: "held", EAR: "live", VOICE: "live", **(looks or {})}
        self.guest, self.off, self.role, self.second = guest, set(off), role, second
        self.former = {}
        self.requests = []
        self.presses = []
        self.slow = 0   # how long the answer to a pool's save takes, seconds
        self.born = time.time() - 9000
        self.pools = [self.pool(at, *said) for at, said in enumerate((
            ("assistants of the whole house", "", "", "@sol"), ("conductor", "", ""), ("first of all", NORTH, SOUTH, OLD[0], "@sol"),
            ("coder", SOUTH, NORTH, OLD[0]), ("hearing", EAR), ("helper of everybody who has no pool", OLD[0], NORTH)))]

    @staticmethod
    def row(at, said):
        """A row by one word: a model of the machine, «@sol» — of the account, "" — no cable."""
        kind = "account" if said.startswith("@") else "output" if said else "open"
        return {"id": f"r{at}", "enabled": True, "kind": kind, **({"accountId": "plan", "model": said[1:]} if kind == "account" else {"output": f"mm:{said}" if said else ""})}

    def pool(self, at, name, *rows):
        return {"id": f"p{at}", "name": name, "steps": [self.row(number, said) for number, said in enumerate(rows, 1)], "kind": {"jobs": ["llm"], "inputs": ["image"], "languages": []}}

    @staticmethod
    def cell_of(name):
        return f"c-{name}"

    @property
    def models(self):
        return [NORTH, SOUTH, EAST, EAR, VOICE, *([GUEST] if self.guest is not None else []), *OLD]

    def card(self, name):
        return self.guest if name == GUEST else 0 if name in (EAR, VOICE) else 1

    def look(self, name):
        return "live" if name == GUEST else self.looks.get(name, "off")

    # ── what the page asks for
    def topology(self, _query):
        now, on = time.time(), {name: self.look(name) in ("live", "down") for name in self.models}
        used = {card: sum(self.HOLDS[name] for name in self.models if on[name] and self.card(name) == card) for card in self.CARDS}
        starts = [name for name in self.models if self.look(name) == "up"]
        servers = [{"cellId": self.cell_of(name), "phase": "running" if on[name] else "starting" if name in starts else "stopped", "gpuIndexes": [self.card(name)] if on[name] else [],
                    "gpuMem": {str(self.card(name)): self.HOLDS[name] if on[name] else 900} if on[name] or name in starts else {}, "crash": None, "lastError": None} for name in self.models]
        entry = [{"id": name, "state": "running" if on[name] else "loading" if name in starts else "stopped", "slots": 2, "copies": [{"id": self.cell_of(name), "slots": 2, "busy": 0}] * (2 if name == EAR else 1)} for name in self.models]
        gpus = [{"index": card, "name": name, "memoryTotalMiB": str(total), "memoryUsedMiB": str(used[card] + 400), "memoryFreeMiB": str(total - used[card] - 400)} for card, (name, total) in self.CARDS.items()]
        node = {"id": self.HOST, "name": "render-box-in-the-hall", "ip": self.IP, "online": True, "lastSeen": now, "gpus": gpus, "engines": [], "servers": servers, "entryModels": entry}
        far = {"id": "far", "name": "far-away-workstation", "ip": "10.0.0.6", "online": False, "lastSeen": now - 90000, "gpus": gpus[:1], "engines": [], "servers": [], "entryModels": [{"id": "far-9b-instruct", "state": "stopped", "slots": 1, "copies": []}]}
        outs = [self.output(name, self.HOST, self.IP) for name in self.models] + ([self.output("far-9b-instruct", "far", "10.0.0.6")] if self.second else [])
        account = {"id": "plan", "provider": "chatgpt", "label": "Subscription", "name": "Subscription", "accountType": "openai-subscription", "subscription": True, "hasCredential": True, "models": ["sol", "luna"], "connected": True}
        return {"ok": True, "nodes": [node, *([far] if self.second else [])], "routers": [{"id": "router:default", "outputs": outs}], "pools": self.pools, "cloudAccounts": [account], "clients": [], "assignments": {},
                "machineEntryLookedAt": now, "liveCatalog": [{"id": name, "output": f"mm:{name}", "pool": f"live:mm:{name}"} for name in (NORTH, SOUTH)],
                "proxies": [{"id": f"client-{at}", "kind": "consumer", "label": label, "keyTail": "0a1b", "deny": [], "models": [], "calls": []} for at, label in enumerate(("Web page of the house", "bot", "editor"))],
                "poolsRuntime": {"available": True, "pools": {}, "events": [{"poolId": "p3", "at": now - 60 * at, "from": f"r{at % 3 + 1}", "to": f"r{(at + 1) % 3 + 1}"} for at in range(5)], "next": {pool["id"]: self.next_of(pool) for pool in self.pools}}}

    @staticmethod
    def output(name, host, ip):
        return {"id": f"mm:{name}", "upstreamType": "machine", "upstreamHost": ip, "upstreamPort": 8092, "upstreamModel": name, "label": name, "hostId": host, "jobs": ["asr"] if name in (EAR, VOICE) else ["llm"]}

    def next_of(self, pool):
        """Who takes the pool's next request. The proxy decides it by a rule of its own; here the pools need the answer the made-up machine would give."""
        words = {}
        for row in pool["steps"]:
            name = row.get("output", "")[3:]
            look = self.look(name)
            grouped = name in self.looks and self.card(name) not in self.off
            words[row["id"]] = "ready" if row["kind"] == "account" or name == GUEST or grouped and look in ("live", "held", "up", "down") else "not_connected" if not name else "turned_away" if look == "bad" else "stopped"
        takes = next((row for row, word in words.items() if word == "ready"), None)
        return {"answer": "row", "stepId": takes, "reasons": words} if takes else {"answer": "nobody", "reasons": words}

    def member(self, name):
        look, card, now = self.look(name), self.card(name), time.time()
        waits = {"up": {"reason": "starting", "card": card, "since": now - 5, "expectSeconds": 25}, "down": {"reason": "leaving", "card": card, "next": self.cell_of(SOUTH), "since": now - 2},
                 "bad": {"reason": "failed", "error": self.WHY, "retryAt": now + 24, "stopped": True}}.get(look)
        source = {"formerVersion": self.former[name]} if name in self.former else {}
        off, stands = card in self.off, look in ("live", "up", "down")
        return {"cellId": self.cell_of(name), "output": f"mm:{name}", "name": name, "mark": "off" if off else "failed" if look == "bad" else "open" if stands else "held", "card": card if stands and not off else None,
                "goes": {"card": None if off else card, "reason": "off" if off else "on" if stands else "busy"}, "waits": waits, "queue": {"waiting": 0, "waitingSince": None, "running": 0, "lastDoneAt": None},
                "lastRun": {**source, "state": "stale" if name == EAST else "measured", "at": 700, "healthSeconds": 24.8, "vramMiB": [{"card": card, "mib": self.HOLDS[name]}], "ramMiB": 4096},
                "cardFit": {"by": "lastRun", "takes": [card], "refused": [], "words": None}}

    def group(self, card, names):
        cells = [self.member(name) for name in names]
        held = [{"cellId": self.cell_of(GUEST), "name": GUEST, "cards": [card], "barred": None if card in self.off else "stands on a card of a group", "stopping": False}] if self.guest == card else []
        holders = [{"cellId": cell["cellId"], "since": self.born} for cell in cells if cell["card"] == card]
        return {"id": f"g{card}", "hostId": self.HOST, "cards": [card], "sliceMinutes": 1, "waitSeconds": 10, "on": card not in self.off, "heldBy": held, "cells": cells,
                "admits": [{"cellId": one["cellId"], "may": True, "error": None, "key": None, "params": None, "cardFit": None} for one in held],
                "switch": {"state": "steady", "holders": holders, "next": None, "since": None, "history": [], "lanes": [{"card": card, "state": "steady", "holders": holders, "next": None, "since": None}]}}

    def groups(self, _query):
        return {"ok": True, "groups": [self.group(0, [EAR, VOICE]), self.group(1, [SOUTH, NORTH, EAST])]}

    def monitor(self, _query):
        agents = {}
        for at, request in enumerate(self.requests):
            client = f"client-{at % 3}"
            agents.setdefault(client, {"routeId": client, "active": [], "recent": []})["active"].append({"id": f"q{at}", "route": "bot", "routeId": client, "clientDeadline": time.time() + 3300, **request})
        return {"ok": True, "now": time.time(), "latest": {"agentProxies": {"agents": agents, "slotTotals": {}}}}

    def ask(self, way, name, waits=None):
        """A request of a pool's row («p3/r1»), or straight («live:mm:…»): answered, or in its model's queue for `waits` seconds."""
        now, straight = time.time(), way.startswith("live:")
        self.requests.append({"cloudPoolId": way if straight else way.split("/")[0], "poolStepId": "" if straight else way.split("/")[1], "routedOutputId": f"mm:{name}", "upstream": f"{self.IP}:8092/{name}", "startedAt": now - (waits or 5),
                              **({"phase": "queued", "slotAt": None, "queue": {"since": now - waits, "leaveAt": now - waits + 3000, "leaveTo": "row", "position": 0}} if waits else {"phase": "streaming", "slotAt": now - 5, "firstByteMs": 300})})

    # ── what a press asks for
    def add_row(self, body):
        self.presses.append(("add-row", body))
        pool = next(one for one in self.pools if one["id"] == body["poolId"])
        pool["steps"].append(self.row(len(pool["steps"]) + 1, body["target"]["output"][3:]))
        return 200, {"ok": True, "topology": self.topology({})}

    def connect_row(self, body):
        self.presses.append(("connect-row", body))
        pool = next(one for one in self.pools if one["id"] == body["poolId"])
        at = next(at for at, row in enumerate(pool["steps"]) if row["id"] == body["rowId"])
        pool["steps"][at] = self.row(at + 1, body["target"]["output"][3:])
        return 200, {"ok": True, "topology": self.topology({})}

    def save(self, body):
        self.presses.append(("save", [body["pool"]["id"], body["pool"]["name"]]))
        next(one for one in self.pools if one["id"] == body["pool"]["id"])["name"] = body["pool"]["name"]
        answer = self.topology({})
        time.sleep(self.slow)
        return 200, {"ok": True, "topology": answer}

    def switch(self, body):
        self.presses.append(("switch", body))
        card = int(body["groupId"][1:])
        if body["on"] and self.guest == card and body.get("stopCellId") != self.cell_of(GUEST):
            return 409, {"ok": False, "error": "held", "key": "onDemandCardsHeld", "params": {"group": body["groupId"], "held": f"GPU {card} — {GUEST}"}}
        self.guest = None if body["on"] and self.guest == card else self.guest
        (self.off.discard if body["on"] else self.off.add)(card)
        return 200, {"ok": True}

    @property
    def said(self):
        return {"/api/topology": self.topology, "/api/on-demand/groups": self.groups, "/api/system-monitor": self.monitor,
                "/api/auth/me": lambda _query: {"enabled": True, "authenticated": True, "user": "someone", "role": self.role},
                "POST /api/pools/add-row": self.add_row, "POST /api/pools/connect-row": self.connect_row, "POST /api/pools/save": self.save,
                "POST /api/on-demand/group/switch": self.switch}


#: What the test reads off the page. `parts` — every piece of words in an element as it can be seen: what stands of it after every box that cuts, and by
#: which box it is cut; a part scrolled out of a list is not there. `faint` — the words and the marks that read too weakly on their ground.
EYE = r"""
window.eye = {
  box: (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width, high: r.height }; },
  at: (what) => { const el = typeof what === "string" ? document.querySelector(what) : what; return el && eye.box(el); },
  all: (what, from = document) => [...from.querySelectorAll(what)],
  model: (name, where = ".pb-host") => document.querySelector(`${where} .pb-model[data-name="${name}"]`),
  words: (el) => (el ? el.innerText.replace(/\s+/g, " ").trim() : null),
  shut: (box) => { const s = getComputedStyle(box); return { across: s.overflowX !== "visible", down: s.overflowY !== "visible", rolls: ["auto", "scroll"].includes(s.overflowY) }; },
  BLOCKS: ".pb-direct, .pb-pool, .pb-src-head, .pb-count, .pb-tile, .pb-dock",
  texts(root) {
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT), found = [];
    for (let text; (text = walk.nextNode());) if (text.data.trim() && text.parentElement.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && !text.parentElement.closest(".sr-only, svg")) found.push(text);
    return found;
  },
  parts(root) {
    const said = [];
    for (const text of eye.texts(root)) {
      const holder = text.parentElement;
      const range = document.createRange(); range.selectNodeContents(text);
      const ink = eye.box(range), seen = { ...ink }; let cut = "", gone = false;
      for (let box = holder; box && root.contains(box); box = box.parentElement) {
        const { across, down, rolls } = eye.shut(box), r = eye.box(box);
        if (across) { if (seen.right > r.right + 1 || seen.left < r.left - 1) cut ||= box.closest("[class]").className; seen.left = Math.max(seen.left, r.left); seen.right = Math.min(seen.right, r.right); }
        if (down) { if (!rolls && (seen.bottom > r.bottom + 3 || seen.top < r.top - 3)) cut ||= box.closest("[class]").className; seen.top = Math.max(seen.top, r.top); seen.bottom = Math.min(seen.bottom, r.bottom); }
        if (seen.right - seen.left < 1 || seen.bottom - seen.top < 4) { gone = rolls || cut === ""; if (!gone) break; }
      }
      const hover = !!holder.closest("[title]")?.title.includes(text.data.trim());
      if (!gone) said.push({ words: text.data.trim().slice(0, 60), by: holder.closest("[class]").className, cut, hover, ...seen });
    }
    // A mark, and under the mouse the dots of a grip with a pixel of room about them.
    const drawn = (what, words, room) => eye.all(what, root).filter((el) => el.checkVisibility() && Number(getComputedStyle(el.closest(".pb-mark, .pb-model-grab, [data-pool-grip]")).opacity) > .3)
      .map((el) => { const r = eye.box(el); return { words, by: "", cut: "", hover: true, ...r, left: r.left - room, right: r.right + room }; });
    return [...said, ...drawn(".pb-mark", "a mark", 0), ...drawn(".pb-model-grab path, [data-pool-grip] path", "a grip", 1)];
  },
  // The rows whose model is deleted (issue #775): how much of the name is seen, whether the name, the day and the button stand inside the row, and whether the
  // name and the day share a line — where there is room for both, and only there.
  lost: () => eye.all(".pb-row:has(.pb-swap-open)").map((row) => {
    const [name, day, target, swap] = [".pb-row-name", ".pb-place", ".pb-target", ".pb-swap-open"].map((what) => row.querySelector(what)), own = eye.box(row), [first, second, press] = [name, day, swap].map(eye.box);
    const whole = Object.assign(day.cloneNode(true), { style: "position: absolute; max-width: none; white-space: nowrap" }); target.append(whole);
    const asks = name.querySelector(".launch-path-line > span").scrollWidth + parseFloat(getComputedStyle(target).columnGap) + eye.box(whole).wide; whole.remove();
    return { name: first.wide, day: eye.ink(day).right <= second.right + 1 && day.scrollWidth <= day.clientWidth + 1, line: second.top < first.bottom, fits: asks <= eye.box(target).wide, high: own.high,
      inside: [first, second, press].every((r) => r.top >= own.top && r.bottom <= own.bottom && r.left >= own.left && r.right <= own.right), dot: getComputedStyle(row.querySelector(".pb-dot")).borderTopStyle };
  }),
  // The replacement opened under a row: its list, whether the tick and the button share a line with each other, and with the list where 220px of it have room.
  swap() {
    const box = document.querySelector(".pb-row-swap"), s = getComputedStyle(box), own = eye.box(box), [list, tick, press] = ["select", "label", "button"].map((what) => eye.box(box.querySelector(what))), gap = parseFloat(s.columnGap);
    return { list: list.wide, line: press.top < list.bottom, pair: tick.top < press.bottom && press.top < tick.bottom, fits: 220 + gap + tick.wide + gap + press.wide <= box.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight),
      inside: [list, tick, press].every((r) => r.top >= own.top && r.bottom <= own.bottom && r.left >= own.left && r.right <= own.right) };
  },
  ink(el) { const range = document.createRange(); range.selectNodeContents(el); return eye.box(range); },
  // How far a name has gone, and whether its last letter stands in its place.
  gone(line) { const words = eye.ink(line.firstElementChild), place = eye.box(line); return { left: words.left - place.left, last: words.right - place.right, wide: words.right - words.left > place.wide + 1 }; },
  // The way of a model's name under the hand, frame by frame, until its last letter stands in its place: the longest leap past the pace it goes at, how
  // far it is from its end, and how many times it was drawn anew on the way.
  async follow(name, pace, seconds = 15) {
    const began = performance.now(), told = { leap: 0, last: null, anew: 0, wide: null }; let line = null, left = 0, at = began;
    while (performance.now() - began < seconds * 1000) {
      await new Promise(requestAnimationFrame);
      const now = eye.model(name)?.querySelector(".launch-path-line"), time = performance.now();
      if (!now) continue;
      const gone = eye.gone(now);
      if (line) told.leap = Math.max(told.leap, Math.abs(gone.left - left) - pace * (time - at) / 1000);
      told.anew += line && line !== now ? 1 : 0;
      Object.assign(told, { last: gone.last, wide: gone.wide }); line = now; left = gone.left; at = time;
      if (gone.last <= 1) break;
    }
    return told;
  },
  // A chosen card brings its path into sight, smoothly: what lies where is read when nothing moves any more.
  async still() {
    const at = () => eye.all("[data-pb-scroll], [data-pb-root]").map((el) => [el.scrollTop, el.scrollLeft]).join();
    for (let was = at(), same = 0; same < 4;) { await new Promise(requestAnimationFrame); const now = at(); same = now === was ? same + 1 : 0; was = now; }
    return eye;
  },
  // The page as it lies: its columns and its panel, every block with its words, and each model of a card's tile with its room in the card's memory.
  lies() {
    const rooms = eye.all(".pb-tile:not(.rest) > .pb-model").map((el) => { const line = el.querySelector(".launch-path-line"), size = el.querySelector(".pb-model-size"), room = el.querySelector(".pb-room");
      const figure = document.createRange(), text = size.firstChild; figure.setStart(text, 0); figure.setEnd(text, (text.data.match(/^[≈\d.,\s]+\S+/) || [""])[0].length);
      return { model: el.dataset.name, look: el.dataset.look, hand: el.matches(":hover"), box: eye.box(el), name: eye.box(line).wide, asks: line.firstElementChild.scrollWidth, figure: eye.box(figure).right <= eye.box(size).right + 1, room: eye.box(room).wide,
        shares: [...room.querySelectorAll("s")].map((one) => { const r = eye.box(one), all = eye.box(one.parentElement); return [(r.left - all.left) / all.wide, r.wide / all.wide]; }) }; });
    // A page narrower than its columns goes sideways to a path that is chosen: a column is told from where the board begins.
    const from = eye.at(".pb-cols").left, columns = [...eye.all(".pb-col").map((el) => { const r = eye.box(el); return [r.left - from, r.top, r.right - from, r.bottom]; }), Object.values(eye.at(".pb-dock")).slice(0, 4)].map((one) => one.map(Math.round));
    const torn = eye.all(".pb-pool-name").filter((el) => el.scrollWidth > el.clientWidth && getComputedStyle(el).textOverflow !== "ellipsis").map((el) => el.value);
    return { columns, rooms, torn, page: [document.documentElement.scrollWidth, document.documentElement.scrollHeight],
      blocks: eye.all(eye.BLOCKS).map((el) => ({ by: el.dataset.t || el.className, box: eye.box(el), parts: eye.parts(el) })) };
  },
  // How far each ring of the page is, in thousandths of a turn, from one that has turned since the page was opened.
  turns: () => document.getAnimations().filter((one) => one.animationName === "pb-mark-turn").map((one) => Math.round((document.timeline.currentTime - one.currentTime) % 1000)),
  // The same frame by frame: what the rings showed besides all of them in step.
  async watch(seconds) {
    const till = performance.now() + seconds * 1000, odd = new Set();
    while (performance.now() < till) { await new Promise(requestAnimationFrame); const turns = eye.turns(); if (turns.some(Boolean)) odd.add(turns.join(", ")); }
    return [...odd];
  },
  // The ring of a mark: a border, which on a screen of one dot a pixel is a whole number of pixels, or a shadow inside, which is as thick as it was said.
  ring(mark) {
    const s = getComputedStyle(mark, "::before"), shadow = s.boxShadow.match(/^(.+?) 0px 0px 0px ([\d.]+)px inset$/);
    return s.borderTopWidth !== "0px" ? { color: s.borderTopColor, thick: parseFloat(s.borderTopWidth) } : shadow && { color: shadow[1], thick: Number(shadow[2]) };
  },
  // How well an element's words, or the mark drawn before it, stand out from everything laid under them: the contrast ratio of WCAG 2.
  contrast(el, before = "") {
    const pen = (eye.pen ??= Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true })), lay = (color) => { pen.fillStyle = color; pen.fillRect(0, 0, 1, 1); };
    const light = () => [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3).map((x) => x / 255).map((x) => (x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4)).reduce((sum, x, i) => sum + x * [.2126, .7152, .0722][i], 0);
    const under = [];
    for (let one = el; one; one = one.parentElement) under.unshift(getComputedStyle(one).backgroundColor);
    under.forEach(lay);
    const ground = light(), s = getComputedStyle(el, before || null);
    lay(before ? eye.ring(el)?.color ?? s.backgroundColor : s.color);
    const [low, high] = [ground, light()].sort((a, b) => a - b);
    return (high + .05) / (low + .05);
  },
  // Words are read from 4.5, a mark from 3.
  faint: () => eye.all(eye.BLOCKS).flatMap((block) => [...eye.texts(block).map((text) => [text.data.trim(), eye.contrast(text.parentElement), 4.5]),
    ...eye.all(".pb-mark", block).map((mark) => [`the mark «${mark.dataset.look}»`, eye.contrast(mark, "::before"), 3])]).filter(([, got, least]) => got < least).map(([what, got]) => `${what}: ${got.toFixed(1)}`),
};
"""


class Person(PageInChrome):
    """The page with a person's hand on it: Chrome's own mouse and keys, and what stands on the page read by `eye`."""

    DRAWN = "document.body.dataset.tState === 'ready' && document.querySelector('[data-pb-dock]') && document.querySelector('.pb-host')"
    #: Between two columns nothing is pointed at.
    ASIDE = "(() => { const [, pools, models] = eye.all('.pb-col').map(eye.box); return [(pools.right + models.left) / 2, pools.top + 200]; })()"

    def __init__(self, chrome, world):
        self.world = world
        self.controller = PageController("routing", world.said)
        super().__init__(chrome, self.controller, self.DRAWN)
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})

    def read(self, script):
        return self.chrome.eval(script)

    def mouse(self, x, y, kind="mouseMoved", held=False):
        self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "none" if kind == "mouseMoved" and not held else "left", "buttons": int(held), "clickCount": int(kind != "mouseMoved")})

    def middle(self, what, along=.5):
        """Where the hand comes to an element: the middle of what is seen of it, brought into sight first."""
        return self.read(f"eye.still().then(() => {{ const el = {what}; el.scrollIntoView({{ block: 'nearest' }}); const r = eye.box(el); return [r.left + r.wide * {along}, r.top + r.high / 2]; }})")

    def over(self, what, along=.5):
        self.mouse(*self.middle(what, along))

    def aside(self):
        self.mouse(*self.read(self.ASIDE))

    def press(self, what, along=.5):
        x, y = self.middle(what, along)
        self.mouse(x, y)
        self.mouse(x, y, "mousePressed", held=True)
        self.mouse(x, y, "mouseReleased")

    def key(self, key, code, **more):
        text = {"text": "\r"} if key == "Enter" else {}
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyDown", "key": key, "code": key, "windowsVirtualKeyCode": code, **text, **more})
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyUp", "key": key, "code": key, "windowsVirtualKeyCode": code, **more})

    def type(self, field, words):
        """The field pressed, and its words typed over."""
        self.press(field)
        self.read("document.activeElement.select()")
        self.chrome.call("Input.insertText", {"text": words})

    def carry(self, what, onto, steps=8):
        """Taken by the mouse and held over another place; `drop` lets it go there."""
        x, y = self.middle(what)
        self.mouse(x, y)
        self.mouse(x, y, "mousePressed", held=True)
        to_x, to_y = onto if isinstance(onto, tuple) else self.read(f"(() => {{ const r = eye.box({onto}); return [r.left + r.wide / 2, r.top + r.high / 2]; }})()")
        for step in range(1, steps + 1):
            self.mouse(x + (to_x - x) * step / steps, y + (to_y - y) * step / steps, held=True)
        self.held = to_x, to_y

    def drop(self):
        self.mouse(*self.held, "mouseReleased")

    def shot(self, file):
        file.write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot")["data"]))

    @staticmethod
    def name(name, where=".pb-host"):
        return f"eye.model({json.dumps(name)}, {json.dumps(where)})"


class Cases:
    """What the two parts of the test share: the page over a made-up machine, and what of it is wrong."""

    #: Every group is read, and the page is drawn with it.
    READ = "document.querySelectorAll('.pb-tile[data-pb-tile-group]').length === 2 && !!document.querySelector('.pb-row-word, [data-t=pb-row-next]')"

    def __init__(self, chrome, shots=None):
        self.chrome, self.shots, self.problems = chrome, shots, []

    def person(self, world, window=(1432, 900), language="ru", still=False):
        """`still` — a person who asked their computer for less motion."""
        person = Person(self.chrome, world)
        person.window(*window)
        if still:
            self.chrome.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-motion", "value": "reduce"}]})
        return self.enter(person, language)

    def enter(self, person, language):
        person.open(language)
        person.wait(self.READ)
        person.aside()
        return person

    def shoot(self, person, *said):
        """The page as it stands, for a person to look at: `--shots`."""
        if self.shots:
            self.shots.mkdir(parents=True, exist_ok=True)
            person.shot(self.shots / f"{'-'.join(said).replace(' ', '-')}.png")

    def apart(self, where, parts):
        """No words stand on other words, on a mark or on a grip."""
        for one, two in itertools.combinations(parts, 2):
            across, down = min(one["right"], two["right"]) - max(one["left"], two["left"]), min(one["bottom"], two["bottom"]) - max(one["top"], two["top"])
            if across > 1 and down > 3:
                self.problems.append(f"{where}: «{one['words']}» stands on «{two['words']}», {across:.0f} × {down:.0f} px")

    def expect(self, what, got, want=True):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def comes(self, person, what, script, want=True, seconds=9):
        """What the page says once its next reading is over: the groups are read every 5 s."""
        for _ in range(int(seconds / .05)):
            got = person.read(script)
            if got == want:
                return
            time.sleep(.05)
        self.expect(what, got, want)


class EyeCases(Cases):
    """What lies where, in every window and language."""

    #: The owner's window, a usual one, the lowest and the narrowest: narrower than its columns the page goes sideways.
    WINDOWS = ((1877, 952), (1432, 900), (1070, 713), (747, 900))
    PANEL = 204
    LINE = 33
    #: What is cut by «…» where there is no room and is not whole in its hover: a name that goes to its last letter under the mouse, and what stands beside a name.
    YIELDS = {"launch-path-line", "pb-place", "pb-model-size", "pb-direct-sub", "pb-turns", "pb-target", "pb-dock-sub", "pb-queue-who", "names"}

    @staticmethod
    def quiet():
        world = Caravan()
        world.former[SOUTH] = "b10"
        world.ask(f"live:mm:{NORTH}", NORTH)
        return world

    @staticmethod
    def busy():
        """A model gives its card up to one that starts, a third did not start; the other group is off, a stranger on its card; there is a second
        machine, and nobody hears it; three requests wait."""
        world = Caravan({NORTH: "down", SOUTH: "up", EAST: "bad", EAR: "held", VOICE: "held"}, guest=0, off=(0,), second=True)
        for waits in (74, 12, 3):
            world.ask("p3/r1", SOUTH, waits)
        return world

    def run(self):
        choose = {f"the panel of {name}": Person.name(name) for name in (NORTH, SOUTH, EAST, EAR)}
        pool = lambda number: f"""document.querySelector('[data-pb-pool="p{number}"].pb-pool .pb-pool-id')"""  # noqa: E731
        more = "document.querySelector('.pb-host .pb-more')"
        for name, world, views in (("quiet", self.quiet(), {**choose, "the panel of a pool": pool(3), "the whole list": more}), ("busy", self.busy(), {**choose, "the panel of a pool": pool(3)})):
            person = Person(self.chrome, world)
            for language in LANGUAGES:
                person.window(*self.WINDOWS[0])
                self.enter(person, language)
                if name == "quiet":
                    size = f"{Person.name(SOUTH)}.querySelector('.pb-model-size')"
                    self.expect(f"{language}: the measurement names its engine version in both places",
                                person.read(f"[{size}.textContent, {size}.title].map(word => word.includes('b10'))"), [True, True])
                for wide, high in self.WINDOWS:
                    person.window(wide, high)
                    self.windows(person, f"{name}, {language}, {wide} × {high}", views, world.off)
                    self.shoot(person, name, language, f"{wide}x{high}")
            self.inks(person, name)
        return self.problems

    def inks(self, person, where):
        """Every word and every mark can be told from its ground, in both themes."""
        for theme in ("dark", "llm"):
            person.read(f"document.documentElement.dataset.theme = {json.dumps(theme)}")
            for name in (EAST, SOUTH):
                person.press(Person.name(name), .3)
                person.wait("!document.querySelector('.pb-dock-empty')")
                self.expect(f"{where}, the theme «{theme}», the panel of {name}: what reads too weakly", person.read("eye.faint()"), [])
                self.shoot(person, where, theme, name[:5])
                person.key("Escape", 27)

    def windows(self, person, where, views, off):
        person.aside()
        person.wait("!!document.querySelector('.pb-dock-empty')")
        rest = person.read("eye.lies()")
        self.weigh(where, rest)
        self.expect(f"{where}: the page is no larger than its window", rest["page"], rest["page"][:1] and [person.read("innerWidth"), person.read("innerHeight")])
        if not off:
            self.rooms(where, rest["rooms"])
        for view, what in views.items():
            person.press(what, .3)
            person.wait("!document.querySelector('.pb-dock-empty')" if "panel" in view else "document.querySelector('.pb-host .pb-more').getAttribute('aria-expanded') === 'true'")
            lies = person.read("eye.still().then(eye.lies)")
            self.weigh(f"{where}, {view}", lies)
            self.expect(f"{where}, {view}: the columns and the panel stand where they stood", lies["columns"], rest["columns"])
            person.key("Escape", 27) if "panel" in view else person.press(what, .3)
            person.aside()

    def weigh(self, where, lies):
        """No words on other words, none past their block, none cut that may not be."""
        *_, (_, top, _, bottom) = lies["columns"]
        self.expect(f"{where}: the panel is of one height", bottom - top, self.PANEL)
        self.expect(f"{where}: a pool's name that does not fit ends with «…»", lies["torn"], [])
        for block in lies["blocks"]:
            said = f"{where}: {block['by']}"
            for part in block["parts"]:
                if part["cut"] and not part["hover"] and not self.YIELDS & {*part["by"].split(), *part["cut"].split()}:
                    self.problems.append(f"{said}: «{part['words']}» ({part['by']}) is cut by «{part['cut']}»")
                if part["left"] < block["box"]["left"] - 1 or part["right"] > block["box"]["right"] + 1:
                    self.problems.append(f"{said}: «{part['words']}» leaves its block")
            self.apart(said, block["parts"])
        for room in lies["rooms"]:
            said = f"{where}: {room['model']}"
            self.expect(f"{said}: the height of its line", room["box"]["high"], self.LINE)
            self.expect(f"{said}: how much memory is read whole", room["figure"])
            # Under the mouse the model has a tool more, and its name goes to its last letter: there it may be narrower.
            self.expect(f"{said}: its name keeps 96 px, or all it asks for", room["name"] >= min(40 if room["hand"] else 96, room["asks"]) - 1)

    def rooms(self, where, rooms):
        """A gibibyte is one length on every card, and who stands on a card stands one after another."""
        largest = max(total for _, total in Caravan.CARDS.values())
        taken = Counter()
        for room in rooms:
            card = 0 if room["model"] in (EAR, VOICE) else 1
            total, holds = Caravan.CARDS[card][1], Caravan.HOLDS[room["model"]]
            self.expect(f"{where}: {room['model']}: its bar is as long as its card is of the largest", abs(room["room"] - (room["box"]["wide"] - 18) * total / largest) < 1)
            [[starts, takes]] = room["shares"]
            stands = room["look"] == "live"
            self.expect(f"{where}: {room['model']}: where its share starts and what it takes", [round(abs(starts - (taken[card] / total if stands else 0)), 2), round(abs(takes - max(holds / total, 4 / room["room"])), 2)], [0, 0])
            taken[card] += holds if stands else 0

class HandCases(Cases):
    """One person's way through the page, done with Chrome's own mouse and keys. Every walk has a page of its own."""

    #: The big card's group, as its tile stands.
    TILE = '.pb-tile[data-pb-tile-group="g1"]'
    MORE = "document.querySelector('.pb-host .pb-more')"
    FOLDED = "eye.all('.pb-tile.rest .pb-model').length"
    PANEL = "eye.words(document.querySelector('.pb-dock-phrase'))"
    #: Seconds between two of the page's own readings: the picture of the machines, and with it every word on the page.
    BEAT = 1.5

    def run(self):
        for walk in (self.points, self.goes, self.lanes, self.calm, self.folds, self.cable, self.refused, self.viewer, self.keys, self.typed, self.request, self.asks):
            try:
                walk()
            except RuntimeError as error:
                self.problems.append(f"{walk.__name__}: {error}")
        return self.problems

    def anew(self, person):
        """A pool was given another name: the page is drawn as a whole, and none of its elements is the one that stood there."""
        person.read("document.querySelector('.pb-host').stood = true")
        person.world.pools[1]["name"] += ", all of it"
        person.wait("!document.querySelector('.pb-host').stood")

    # ── the walks
    def points(self):
        """A card pointed at is said by one phrase, and left alone the hint comes back; nothing else of the page moves."""
        person = self.person(Caravan())
        hint = person.read("eye.words(document.querySelector('.pb-dock-empty'))")
        stood = person.read("eye.lies().columns")
        for name, phrase in ((NORTH, "Живая: отвечает сразу"), (SOUTH, "Заглушена: встанет сама, когда придёт запрос"), (OLD[0], "Выключена: сама не встанет, пулы её пропускают")):
            person.over(Person.name(name))
            self.comes(person, f"{name} under the mouse", self.PANEL, phrase)
            self.expect(f"{name} under the mouse: the columns and the panel stand", person.read("eye.lies().columns"), stood)
        person.over("""document.querySelector('[data-pb-pool="p3"] .pb-pool-head')""")
        self.comes(person, "a pool under the mouse: what each of its rows does", "eye.all('.pb-dock-step .pb-dock-say').map(eye.words)", [
            "заглушена: следующий запрос разбудит её, загрузка ≈25 с", "живая: запрос дойдёт сюда, если строка 1 не ответит", "выключена: пул её пропускает"])
        self.comes(person, "the models on its path are framed, in a group and outside",
                   f"{json.dumps([SOUTH, NORTH, OLD[0]])}.map((name) => getComputedStyle(eye.model(name)).boxShadow.replace(/^.*?\\) /, ''))", ["0px 0px 0px 1px"] * 3)
        self.expect("the ring of a model that is off is as thick as on the approved picture", person.read("""eye.ring(document.querySelector('.pb-tile.rest [data-look="off"].pb-mark')).thick"""), 1.5)
        person.aside()
        self.comes(person, "the mouse has left every card", "eye.words(document.querySelector('.pb-dock-empty'))", hint)

    def goes(self):
        """A long name goes to its last letter under the mouse; neither the page's beat nor a drawing of it sends the name back to its beginning."""
        person = self.person(Caravan(), (1070, 713))
        person.over(Person.name(SOUTH))
        person.read(f"void (window.way = eye.follow({json.dumps(SOUTH)}, 50))")
        time.sleep(self.BEAT)
        self.anew(person)
        way = person.read("window.way")
        self.expect("the name is longer than its line, and its last letter came to its place", [way["wide"], way["last"] <= 1], [True, True])
        self.expect("the page was drawn anew under the mouse, and the name went on from where it was", [way["anew"], way["leap"] < 6], [1, True])

    def lanes(self):
        """On its way a name keeps to its own place, wherever on the page it stands: on a card's tile, in a pool's row, in «Напрямую», in the panel."""
        world = Caravan()
        world.ask(f"live:mm:{SOUTH}", SOUTH)
        person = self.person(world, (1070, 713))
        person.press("""document.querySelector('[data-pb-pool="p3"] .pb-pool-id')""")
        person.wait("document.querySelector('.pb-dock-step')")
        for what in (".pb-tile > .pb-model", '[data-pb-pool="p3"] .pb-row', ".pb-direct-row", ".pb-dock-step"):
            row = f"eye.all({json.dumps(what)}).find((el) => el.textContent.includes({json.dumps(SOUTH)}))"
            self.expect(f"{what}: the name needs to move", person.read(f"eye.gone({row}.querySelector('.launch-path-line')).wide"), True)
            person.over(row)
            self.comes(person, f"{what}: the name is on its way", f"(() => {{ const gone = eye.gone({row}.querySelector('.launch-path-line')); return gone.left < -30 || gone.left < 0 && gone.last <= 1; }})()")
            self.apart(what, person.read(f"eye.parts({row})"))

    def calm(self):
        """For one who asked for less motion neither the rings turn nor a name goes: the name keeps its «…»."""
        person = self.person(Caravan({NORTH: "down", SOUTH: "up"}), still=True)
        person.over(Person.name(SOUTH))
        self.comes(person, "a model that starts, under the mouse", self.PANEL, "Встаёт на карту: запрос дождётся её")
        self.expect("nothing moves for one who asked for less motion", person.read("document.getAnimations().map((one) => one.animationName).filter((name) => ['pb-mark-turn', 'launch-path-line'].includes(name))"), [])
        self.expect("the long name ends with «…»", person.read(f"(() => {{ const line = {Person.name(SOUTH)}.querySelector('.launch-path-line > span'); return [getComputedStyle(line).textOverflow, line.scrollWidth > line.clientWidth]; }})()"), ["ellipsis", True])

    def folds(self):
        """«+ 72 switched off» opens the list where it stands and a drawing keeps it open; a model carried from it onto a pool is a row there."""
        person = self.person(Caravan())
        place = "(() => { const tile = eye.at('.pb-tile.rest'); return [tile.left, tile.top].map(Math.round); })()"
        stood = person.read(place)
        self.expect("those that are off are folded", person.read(f"[eye.words({self.MORE}), {self.FOLDED}]"), ["+ 72 выключенные", 1])
        person.press(self.MORE)
        self.comes(person, "the whole list", f"[eye.words({self.MORE}), {self.FOLDED}]", ["Показать меньше", len(OLD)])
        self.expect("it opens where it stands", person.read(place), stood)
        self.anew(person)
        self.expect("a drawing of the page keeps it open, and in its place", [person.read(self.FOLDED), person.read(place)], [len(OLD), stood])
        far = OLD[40]
        person.carry(f"{Person.name(far)}.querySelector('[data-pb-out=\"model\"]')", """document.querySelector('[data-pb-pool="p1"] .pb-pool-head')""")
        self.expect("the pool under the hand lights up", person.read("document.querySelector('.pb-drop')?.dataset.pbPool"), "p1")
        person.drop()
        self.comes(person, "the model is a row of the pool", """eye.words(document.querySelector('[data-pb-pool="p1"] [data-pb-row="r3"]'))""", f"3 {far} render-box-in-the-hall сборка выключена")
        self.expect("its row has the model's mark", person.read("""document.querySelector('[data-pb-pool="p1"] [data-pb-row="r3"] .pb-mark').dataset.look"""), "off")
        self.expect("what the controller was asked for", person.world.presses, [("add-row", {"poolId": "p1", "target": {"output": f"mm:{far}"}, "nameAfter": far})])
        self.expect("the list is still open", person.read(self.FOLDED), len(OLD))

    def cable(self):
        """A cable in the hand outlives the page's readings; let go beside everything it takes nothing of the page with it, and on a model it is a row."""
        world = Caravan()
        person = self.person(world)
        parts, out = "eye.all('[data-pb-live]').map((el) => el.dataset.pbLive)", """document.querySelector('[data-pb-pool="p0"] [data-pb-row="r1"] [data-pb-out="row"]')"""
        ends = "(() => { const path = document.querySelector('[data-pb-hand]'), cols = eye.at('.pb-cols'); if (!path) return null; const end = path.getPointAtLength(path.getTotalLength()); return [end.x + cols.left, end.y + cols.top].map(Math.round); })()"
        stood = person.read(parts)
        person.carry(out, tuple(person.read(Person.ASIDE)))
        hand = [round(one) for one in person.held]
        self.expect("a cable in the hand ends at the pointer", person.read(ends), hand)
        person.drop()
        self.expect("let go beside everything, the cable is gone and every part of the page stands", person.read(f"[eye.all('[data-pb-hand]').length, {parts}]"), [0, stood])
        person.carry(out, tuple(hand))
        world.pools[1]["name"] += ", all of it"
        world.looks[NORTH] = "down"
        time.sleep(2.5 * self.BEAT)
        self.expect("two readings of the page later it still does", person.read(ends), hand)
        person.drop()
        self.comes(person, "what waited for the hand is drawn", """document.querySelector('[data-pb-pool="p1"] .pb-pool-name').value""", world.pools[1]["name"])
        person.carry(out, Person.name(SOUTH))
        person.drop()
        self.comes(person, "let go on a model, the row has it, and takes the pool's next request",
                   """(() => { const row = document.querySelector('[data-pb-pool="p0"] .pb-row.next'); return [row?.dataset.pbRow, row?.querySelector('.pb-row-name')?.textContent]; })()""", ["r1", SOUTH])
        self.expect("what the controller was asked for", world.presses, [("connect-row", {"poolId": "p0", "rowId": "r1", "target": {"output": f"mm:{SOUTH}"}, "nameAfter": SOUTH})])

    def refused(self):
        """«Switch on» is refused while an assembly of no group holds the card: the tile says why and gives two ways out, and one of them switches it on."""
        world = Caravan({NORTH: "held"}, guest=1, off=(1,))
        person = self.person(world)
        buttons = f"eye.all('{self.TILE} [data-od-list-press]').map(eye.words)"
        self.expect("a group that is off", person.read(f"[eye.words(document.querySelector('{self.TILE} [data-t=\"pb-tile-news\"]')), {buttons}]"), ["группа выключена", ["Включить"]])
        person.press(f"document.querySelector('{self.TILE} .pb-tile-on')")
        self.comes(person, "why it is refused, said aloud, and the two ways out", f"[eye.words(document.querySelector('{self.TILE} [role=\"alert\"]')), {buttons}]",
                   [f"Карту держит сборка вне группы (GPU 1 — {GUEST}).", ["Взять её в группу и включить", "Остановить её и включить"]])
        person.press("""document.querySelector('[data-od-list-press="stop-and-switch"]')""")
        self.comes(person, "the group is on, and its tile says how much is free", f"[eye.words(document.querySelector('{self.TILE} .pb-tile-card > em')), {buttons}]", ["свободно 31,5 из 31,8 ГиБ", []])
        self.expect("what the controller was asked for", world.presses, [("switch", {"groupId": "g1", "on": True}), ("switch", {"groupId": "g1", "on": True, "stopCellId": world.cell_of(GUEST)})])

    def viewer(self):
        """Who is no administrator reads all of it, and has none of the four buttons."""
        person = self.person(Caravan({NORTH: "held"}, guest=1, off=(1,), role="viewer"))
        person.press(Person.name(NORTH), .3)
        self.comes(person, "a model of a group that is off", self.PANEL, "Группа выключена: сама не встанет, запросы получают отказ")
        self.expect("no buttons of a group, on the tile or in the panel", person.read("eye.all('[data-od-list-press]').length"), 0)

    def keys(self):
        """Tab comes to «Switch on» and to the folded list, the keyboard stays where it is through a drawing of the page, and Esc lets the chosen card go."""
        person = self.person(Caravan({NORTH: "held"}, off=(1,)))
        person.read("""document.querySelector('[data-t="pb-queue-settings"]').focus()""")
        met = []
        for _ in range(60):
            person.key("Tab", 9)
            on = person.read("(() => { const el = document.activeElement, s = getComputedStyle(el); return [el.className, s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0 || s.boxShadow !== 'none']; })()")
            met += [on] if on[0] in ("pb-tile-on", "pb-more") else []
            if on[0] == "pb-more":
                break
        self.expect("Tab comes to both new buttons, and each shows that the keyboard is on it", met, [["pb-tile-on", True], ["pb-more", True]])
        self.anew(person)
        self.expect("the keyboard is on the same button of the page drawn anew", person.read("document.activeElement.className"), "pb-more")
        person.key("Enter", 13)
        self.comes(person, "Enter opens the list, and the keyboard is still there", f"[{self.FOLDED}, document.activeElement.className, document.activeElement.getAttribute('aria-expanded')]", [len(OLD), "pb-more", "true"])
        person.press(Person.name(EAR), .3)
        person.aside()
        time.sleep(.6)
        self.expect("a card that was pressed stays in the panel", person.read(self.PANEL), "Живая: отвечает сразу")
        person.key("Escape", 27)
        self.comes(person, "Esc lets it go", "!!document.querySelector('.pb-dock-empty')")

    def typed(self):
        """A pool's name is saved while a person types the next one's: the answer leaves what is typed, and the page is drawn when the field has told it. Enter
        shows its own answer at once, with the keyboard still in the field."""
        world = Caravan()
        world.slow = .6
        person = self.person(world)
        field = "document.querySelector('[data-pb-pool=\"{}\"] .pb-pool-name')".format
        state = f"[document.activeElement.value, {field('p1')}.value, !!document.querySelector('.pb-host').stood]"
        person.read("document.querySelector('.pb-host').stood = true")
        person.type(field("p1"), "night")
        person.type(field("p4"), "ears")
        time.sleep(world.slow + 2 * self.BEAT)
        self.expect("the first name is saved, and the second one stands as it is typed", person.read(state), ["ears", "night", True])
        person.key("Enter", 13)
        self.comes(person, "Enter: the page is drawn with the answer, and the keyboard is in the field", state, ["ears", "night", False])
        self.expect("what the controller was asked for", world.presses, [("save", ["p1", "night"]), ("save", ["p4", "ears"])])

    def request(self):
        """A request waits, its model starts, answers and is done: the words follow it, and every ring of the page turns as one."""
        world = Caravan()
        person = self.person(world)
        said = f"""(() => {{ const row = document.querySelector('[data-pb-pool="p3"] [data-pb-row="r1"]'), tile = {Person.name(SOUTH)}, words = (el) => eye.words(el)?.replace(/ · ещё .*/, " · ещё …") ?? null;
            return [row.querySelector(".pb-mark").dataset.look, words(row.querySelector(".pb-word")), tile.dataset.look, words(tile.querySelector(".pb-queue-chip")), words(tile.querySelector(".pb-model-size"))]; }})()"""
        self.expect("nobody asks", person.read(said), ["held", "загрузка ≈25 с", "held", None, "30,9 ГиБ · ≈25 с"])
        world.ask("p3/r1", SOUTH, waits=6)
        self.comes(person, "a request waits for the model", said, ["ask", "ждёт · ещё …", "ask", "ждёт 1", "30,9 ГиБ · ≈25 с"])
        world.looks[NORTH] = "down"
        self.comes(person, "the one on the card gives it up", f"{Person.name(NORTH)}.querySelector('.pb-mark').getAttribute('aria-label')", "уступает карту")
        world.looks.update({NORTH: "held", SOUTH: "up"})
        self.comes(person, "the model starts", said, ["up", "ждёт · ещё …", "up", "ждёт 1", "30,9 ГиБ · стартует"])
        person.over(Person.name(SOUTH))
        self.comes(person, "… and so says the panel", self.PANEL, "Встаёт на карту: запрос дождётся её")
        # Its rows in two pools, its tile, the count over the tiles, and the panel, drawn last.
        self.expect("a ring at each place of the model, and all of them turn as one", person.read("eye.turns()"), [0] * 5)
        person.read(f"void (window.odd = eye.watch({2 * self.BEAT}))")
        self.anew(person)
        self.expect("… and a drawing of the page turns none of them back", person.read("window.odd"), [])
        world.requests.clear()
        world.ask("p3/r1", SOUTH)
        world.looks[SOUTH] = "live"
        self.comes(person, "the model answers", said, ["live", "отвечает", "live", "1 из ?", "30,9 ГиБ"])
        world.requests.clear()
        self.comes(person, "the answer is over", said, ["live", None, "live", None, "30,9 ГиБ"])

    def asks(self):
        """The open page asks the controller for three things, each at its own pace, whatever it is pointed at."""
        person = self.person(Caravan())
        person.over(Person.name(SOUTH))
        time.sleep(self.BEAT)
        began = time.monotonic()
        time.sleep(10)
        asked = Counter(f"{kind} {path}" for at, kind, path in person.controller.asked if at >= began)
        most = {"GET /api/topology": 7, "GET /api/system-monitor": 11, "GET /api/on-demand/groups": 3}
        self.expect("in 10 s the page asks only for these", sorted(asked), sorted(most))
        self.expect("… and no oftener than it did before the tiles", {path: n for path, n in asked.items() if n > most.get(path, 0)}, {})


class SilentCases(EyeCases):
    """The controller goes away for longer than a restart takes, and comes back. One page, looked at as on a desk and as on a phone."""

    WINDOWS = ((1432, 900), (390, 844))
    #: Seconds since the controller went: a restart of it is over by the first moment, and by the second the page has waited for an answer long enough.
    SHORT, LONG = 10, 25
    LINE = "eye.words(document.querySelector('.pb-dock-old'))"
    SAID = r"Караван не отвечает с \d\d:\d\d\. На странице то, что он сказал последним\."
    #: Where every card of the page stands, from where its columns begin, and between which lines the panel does.
    STANDS = """(() => { const from = eye.at(".pb-cols").left, at = (el) => { const r = eye.box(el); return [r.left - from, r.top, r.right - from, r.bottom].map(Math.round); };
        return [...eye.all(".pb-col, .pb-client, .pb-direct, .pb-pool, .pb-row, .pb-tile, .pb-model").map((el) => [el.dataset.t || el.className, ...at(el)]), ["the panel", eye.at(".pb-dock").top, eye.at(".pb-dock").bottom]]; })()"""
    #: The line as it lies in the panel: how many of its words are out of sight, by how much the first thing under it begins above its end, and which way it is read.
    LIES = """(() => { const line = document.querySelector(".pb-dock-old > p"), under = document.querySelector(".pb-dock-in > *"), dock = eye.at(".pb-dock"), at = eye.at(line);
        const words = eye.ink(line), top = Math.min(...eye.texts(under).map((text) => eye.ink(text.parentElement).top));
        return { cut: Math.max(0, dock.left - words.left, words.right - Math.min(dock.right, innerWidth), words.bottom - dock.bottom), over: Math.max(0, at.bottom - top), way: getComputedStyle(line.firstElementChild).direction }; })()"""

    def run(self):
        world = self.quiet()
        person = self.person(world)
        for language in LANGUAGES:  # a language is a file of the controller's: once it is away there is nobody to ask for one
            person.read(f"import('/js/i18n/{language}.js').then(() => true)")
        person.press(Person.name(SOUTH), .3)
        person.wait("document.querySelector('.pb-dock-phrase')")
        person.aside()
        stood = self.looks(person)
        self.expect("the controller answers: no word of it", [said for said, _ in stood.values()], ["", ""])
        port, gone = person.controller.server_port, time.monotonic()
        person.controller.leave()
        time.sleep(max(0, gone + self.SHORT - time.monotonic()))
        self.expect(f"{self.SHORT} s without an answer: no word of it, and all of the page stands where it stood", self.looks(person), stood)
        time.sleep(max(0, gone + self.LONG - time.monotonic()))
        self.silent(person, "a model is chosen", stood)
        person.key("Escape", 27)
        person.wait("document.querySelector('.pb-dock-empty')")
        self.silent(person, "nothing is chosen", stood)
        world.pools[1]["name"] = "night shift"
        person.controller = PageController("routing", world.said, port)
        self.comes(person, "the controller answers again: the line is gone, and the page says what is new",
                   f"[{self.LINE}, document.querySelector('[data-pb-pool=\"p1\"] .pb-pool-name').value]", ["", "night shift"], seconds=40)
        self.expect("… and nothing of the page has moved", {wide: stands for wide, (_, stands) in self.looks(person).items()}, {wide: stands for wide, (_, stands) in stood.items()})
        return self.problems

    def looks(self, person):
        """What the panel's line says and where all of the page stands, in each window."""
        seen = {}
        for wide, high in self.WINDOWS:
            person.window(wide, high)
            seen[wide] = person.read(f"eye.still().then(() => [{self.LINE}, {self.STANDS}])")
        return seen

    def silent(self, person, when, stood):
        """The controller has been silent for long: the panel says so over what it said before, whole in every language, and nothing over the panel has moved."""
        where = f"{self.LONG} s without an answer, {when}"
        for wide, (said, stands) in self.looks(person).items():
            self.expect(f"{where}, {wide} px: the words", said if re.fullmatch(self.SAID, said) else [said], said)
            self.expect(f"{where}, {wide} px: what has moved", [[was, now] for was, now in zip(stood[wide][1], stands) if was != now], [])
        for wide, high in self.WINDOWS:
            person.window(wide, high)
            for language in reversed(LANGUAGES):  # the page's own language last
                person.read(f"import('/js/i18n.js').then(({{ setLang }}) => setLang('{language}')).then(eye.still)")
                self.expect(f"{where}, {wide} px, {language}: the line is whole and lies on nothing", person.read(self.LIES), {"cut": 0, "over": 0, "way": "rtl" if language == "ar" else "ltr"})
                self.shoot(person, "silence", when, language, str(wide))


class Subscribed(Caravan):
    """The same machine, and the subscription says its two limits, with the levels its models step aside and stop at."""

    def topology(self, query):
        levels = {"switchAt": {"18000": 30, "604800": 20}, "stopAt": {"18000": 10, "604800": 5}}
        return {**super().topology(query), "modelLevels": {"default": levels, "set": {}, "max": 50}}

    @property
    def said(self):
        limits = [{"windowSeconds": seconds, "remainingPct": left, "resetsAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(self.born + seconds))} for seconds, left in ((18000, 64), (604800, 38))]
        return {**super().said, "/api/cloud-accounts/subscription-usage": lambda _query: {"ok": True, "limits": limits}}


class PhoneCases(EyeCases):
    """A window with no room for one column of details beside the name (pool-board.css): they stand under it."""

    WINDOWS = ((340, 844), (360, 844), (390, 844))
    #: The last window of a phone, and the first one of a desk.
    TURNS = 552, 553
    LIMITS = """document.querySelector('[data-pb-node="model:acc:plan/sol"]')"""
    CARDS = {"the limits": LIMITS, "a pool": """document.querySelector('[data-pb-pool="p3"].pb-pool .pb-pool-id')""", "a model": Person.name(SOUTH), "a client": "document.querySelector('.pb-client')"}
    INSIDE = "document.querySelector('.pb-dock-in')"
    #: Where the parts of a card stand from the panel's own corner, and which bars of its limits are seen whole.
    STANDS = """(() => { const dock = eye.at(".pb-dock"), [name, body, route, foot] = [".pb-dock-name", ".pb-dock-body", ".pb-route", ".pb-dock-foot"].map((what) => eye.at(what)), whole = (r) => r.top >= dock.top && r.bottom <= dock.bottom;
        return { order: body.top >= name.bottom && route.top >= body.bottom && foot.top >= route.bottom, left: [name.left, body.left, route.left, foot.left].map(Math.round), wide: dock.wide - body.wide, name: Math.round(name.top - dock.top),
          bars: eye.all(".pb-dock .sub-usage-bar").map((el) => whole(eye.box(el))) }; })()"""

    def run(self):
        person = Person(self.chrome, Subscribed())
        for language in LANGUAGES:
            person.window(*self.WINDOWS[0])
            self.enter(person, language)
            for wide, high in self.WINDOWS:
                person.window(wide, high)
                for name, card in self.CARDS.items():
                    self.stacked(person, f"{language}, {wide} px, the panel of {name}", card, 2 if name == "the limits" else 0)
        self.scrolls(person)
        self.turns(person)
        return self.problems

    def choose(self, person, card):
        """The cards of a phone's page stand aside: one is brought into sight, then pressed."""
        person.wait(card)
        person.read(f"{card}.scrollIntoView({{ block: 'center', inline: 'center' }})")
        person.press(card, .3)
        person.wait("!!document.querySelector('.pb-dock-body')")

    def stacked(self, person, where, card, limits):
        self.choose(person, card)
        if limits:
            person.wait("!!document.querySelector('.pb-dock .sub-usage-bar')")
        stands = person.read(f"eye.still().then(() => {self.STANDS})")
        self.expect(f"{where}: the details under the name, the route and the foot under them, over the whole width", stands,
                    {"order": True, "left": [16] * 4, "wide": 32, "name": 13, "bars": [True] * limits})
        self.shoot(person, "phone", *where.replace(",", "").split())
        parts = [part for step in range(4) for part in self.seen(person, where, step)]
        self.expect(f"{where}: what is cut", sorted({part["words"] for part in parts if part["cut"] and not part["hover"] and not self.YIELDS & {*part["by"].split(), *part["cut"].split()}}), [])
        self.expect(f"{where}: scrolled to its end, the foot is whole in sight", person.read("(() => { const foot = eye.at('.pb-dock-foot'), dock = eye.at('.pb-dock'); return foot.bottom <= dock.bottom; })()"))
        self.expect(f"{where}: the height of the panel", person.read("eye.at('.pb-dock').high"), self.PANEL)
        person.key("Escape", 27)
        person.aside()

    def seen(self, person, where, step):
        """What is read in the panel, scrolled `step` thirds of its way down; no words of it stand on others. The legend of the levels is one paragraph
        of two phrases, and the second begins on the line the first one ends on: the boxes round them say nothing of the words."""
        parts = person.read(f"(() => {{ const el = {self.INSIDE}; el.scrollTop = (el.scrollHeight - el.clientHeight) * {step} / 3; return eye.parts(el); }})()")
        self.apart(f"{where}, scrolled {step} thirds down", [part for part in parts if part["by"] != "sub-usage-legend"])
        return parts

    def scrolls(self, person):
        """The scroll is the card's own: a drawing of the page keeps it, and the next card does not take it."""
        self.choose(person, self.CARDS["a model"])
        at = f"Math.round({self.INSIDE}.scrollTop)"
        person.read(f"{self.INSIDE}.scrollTop = 60")
        person.read("document.querySelector('.pb-host').stood = true")
        person.world.pools[1]["name"] += ", all of it"
        person.wait("!document.querySelector('.pb-host').stood")
        self.expect("the page is drawn anew: the panel stands where it was scrolled to", person.read(at), 60)
        self.choose(person, self.LIMITS)
        self.expect("the next card begins at its top", person.read(at), 0)
        person.key("Escape", 27)

    def turns(self, person):
        """On which side of the turn the details stand where."""
        beside = "eye.at('.pb-dock-body').top < eye.at('.pb-dock-name').bottom"
        for wide, want in zip(self.TURNS, (False, True)):
            person.window(wide, 844)
            self.choose(person, self.LIMITS)
            self.expect(f"{wide} px: the details stand beside the name", person.read(beside), want)
            person.key("Escape", 27)


class Unread(Subscribed):
    """The subscription whose limits are not said at once: with `wait` they come so many seconds late, without it never."""

    def __init__(self, wait=None):
        super().__init__()
        self.wait = wait

    @property
    def said(self):
        limits = super().said["/api/cloud-accounts/subscription-usage"]

        def late(query):
            time.sleep(self.wait or 0)
            return limits(query) if self.wait else {"ok": True, "limits": []}
        return {**super().said, "/api/cloud-accounts/subscription-usage": late}


class LevelCases(EyeCases):
    """What the two levels of a subscription's model mean is one piece in the panel, on a desk's every width."""

    WINDOWS = ((1877, 952), (1440, 900), (1280, 900), (930, 900), (800, 900), (660, 900))
    SOL, LUNA = ("""document.querySelector('[data-pb-node="model:acc:plan/%s"]')""" % name for name in ("sol", "luna"))
    LEGEND = ".pb-dock-body .sub-usage-legend"
    #: In how many pieces the words stand, and whether all of them are seen once the details are scrolled to their end.
    PIECES = """(() => { const legend = document.querySelector("%s"), body = eye.at(".pb-dock-body"), scroller = legend.closest(".pb-dock-levels"); scroller.scrollTop = scroller.scrollHeight; const r = eye.box(legend);
        return [legend.getClientRects().length, r.left >= body.left && r.right <= body.right + 1 && r.top >= body.top - 1 && r.bottom <= body.bottom + 1]; })()""" % LEGEND

    def run(self):
        world = Subscribed()
        world.pools[1]["steps"].append(world.row(3, "@luna"))
        person = Person(self.chrome, world)
        for language in LANGUAGES:
            person.window(*self.WINDOWS[0])
            self.enter(person, language)
            for name, card in (("sol", self.SOL), ("luna", self.LUNA)):
                person.wait(card)
                person.press(card, .3)
                person.wait(f"document.querySelector('.pb-dock-name')?.textContent.includes('{name}') && document.querySelector({json.dumps(self.LEGEND)})")
                self.whole(person, f"{language}, the levels of {name}")
                person.key("Escape", 27)
        self.unread()
        return self.problems

    def whole(self, person, where):
        for wide, high in self.WINDOWS:
            person.window(wide, high)
            self.expect(f"{where}, {wide} px: in how many pieces they are said, and whether they are seen", person.read(f"eye.still().then(() => {self.PIECES})"), [1, True])
            self.shoot(person, "levels", *where.replace(",", "").split(), str(wide))
        person.window(*self.WINDOWS[0])

    def unread(self):
        """The limits come after the panel is open, and never."""
        for wait, comes in ((2, True), (None, False)):
            person = Person(self.chrome, Unread(wait))
            person.window(*self.WINDOWS[2])
            self.enter(person, "ru")
            person.wait(self.SOL)
            person.press(self.SOL, .3)
            person.wait("!!document.querySelector('.pb-dock-body')")
            self.expect("no limits are read yet: nothing is said of levels", person.read(f"!!document.querySelector({json.dumps(self.LEGEND)})"), False)
            if comes:
                person.wait(f"document.querySelector({json.dumps(self.LEGEND)})")
                self.whole(person, "the levels that came late")
            person.key("Escape", 27)


class Forgetful(Caravan):
    """Two models of the machine are deleted, and four rows of the pools remember them: over the rows of others and under one, and each alone in its pool. The
    day of the last two is of another year, its words longer. Both models can be replaced, in every pool at once."""

    LONG, SHORT = "quarry-coder-30b-a3b-instruct-ud-q4_k_xl-mtp", "meadow-35b-a3b-nvfp4.basalt"

    def __init__(self):
        super().__init__()
        ago = {1: self.LONG, 2: self.SHORT}, {1: self.LONG}, {1: self.SHORT}, {2: self.LONG}
        for pool, lost, days in zip(self.pools, ago, (1, 1, 400, 400)):
            pool["steps"] = [{"id": f"r{at}", "enabled": True, "kind": "output", "output": f"mm:{name}", "outputName": name, "deletedAt": int(time.time()) - days * 86400} for at, name in lost.items()]
        self.pools[0]["steps"].append(self.row(3, NORTH))
        self.pools[3]["steps"].insert(0, self.row(1, SOUTH))

    def replacements(self, body):
        row = next(row for pool in self.pools if pool["id"] == body["poolId"] for row in pool["steps"] if row["id"] == body["rowId"])
        remember = [pool["name"] for pool in self.pools if any(one.get("output") == row["output"] for one in pool["steps"])]
        choices = [{"group": 0, "target": {"output": f"mm:{SOUTH}"}, "name": SOUTH, "place": "render-box-in-the-hall", "similar": True, "already": 0},
                   {"group": 2, "target": {"accountId": "plan", "model": "sol"}, "name": "sol", "place": "Subscription", "similar": False, "already": 0}]
        return 200, {"ok": True, "models": [{"output": row["output"], "name": row["outputName"], "pools": remember, "enabledPools": remember, "rows": len(remember), "empty": [], "choices": choices}]}

    @property
    def said(self):
        return {**super().said, "POST /api/pools/replacements": self.replacements}


class GoneCases(EyeCases):
    """A row whose model is deleted keeps its name, its day and its replacement to be read (issue #775), in the pools' narrowest column and in their widest."""

    WINDOWS = ((340, 844), (421, 900), (930, 900), (1280, 900), (1440, 900), (1877, 952))
    #: What is seen of a name and of the list at the least, px.
    NAME, LIST = 150, 220
    SWAP = """document.querySelector('[data-pb-pool="p0"] .pb-swap-open')"""

    def run(self):
        person, lines = Person(self.chrome, Forgetful()), Counter()
        for language in LANGUAGES:
            person.window(*self.WINDOWS[0])
            self.enter(person, language)
            for wide, high in self.WINDOWS:
                person.window(wide, high)
                lines.update(self.rows(person, f"{language}, {wide} px"))
                self.shoot(person, "gone", language, str(wide))
                if wide == 930:
                    self.inks(person, language)
                person.press(self.SWAP)
                person.wait("!document.querySelector('.pb-row-swap')")
        # One line and two, for a row and for a replacement: each was seen in some window.
        self.expect("what was seen on one line and on two", sorted(lines), sorted(itertools.product(("a row", "the replacement"), (False, True))))
        return self.problems

    def rows(self, person, where):
        """The rows at rest and one's replacement opened; what shared a line."""
        person.wait(self.SWAP)
        person.read(f"{self.SWAP}.scrollIntoView({{ block: 'center', inline: 'center' }})")
        person.press(self.SWAP)
        person.wait("document.querySelector('.pb-row-swap')")
        person.aside()
        rows, swap = person.read("eye.still().then(() => [eye.lost(), eye.swap()])")
        self.expect(f"{where}: the rows that remember a model", len(rows), 5)
        for number, row in enumerate(rows, 1):
            said = f"{where}, row {number} of a deleted model"
            self.expect(f"{said}: {row['name']:.0f} px of its name are seen, {self.NAME} at the least", row["name"] >= self.NAME)
            self.expect(f"{said}: the day is whole, and nothing leaves the row", [row["day"], row["inside"]], [True, True])
            self.expect(f"{said}: the name and the day share a line where both have room", row["line"], row["fits"])
            self.expect(f"{said}: the height of a row of one line", row["high"] if row["line"] else 26, 26)
            self.expect(f"{said}: no cable leaves it, its dot is dashed", row["dot"], "dashed")
        self.expect(f"{where}: {swap['list']:.0f} px of the list are seen, {self.LIST} at the least", swap["list"] >= self.LIST)
        self.expect(f"{where}: the tick and the button share a line, with the list too where it has room, and all three stand inside their box", [swap["pair"], swap["line"], swap["inside"]], [True, swap["fits"], True])
        for pool in range(4):
            self.apart(f"{where}, pool {pool}", person.read(f"""eye.parts(document.querySelector('.pb-pool[data-pb-pool="p{pool}"]'))"""))
        return [*(("a row", row["line"]) for row in rows), ("the replacement", swap["line"])]

    def inks(self, person, where):
        for theme in ("dark", "llm"):
            person.read(f"document.documentElement.dataset.theme = {json.dumps(theme)}")
            self.expect(f"{where}, the theme «{theme}»: what reads too weakly", person.read("eye.faint()"), [])
            self.shoot(person, "gone", where, theme)


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", choices=("eye", "hand", "silence", "phone", "levels", "gone"))
    asked.add_argument("--shots", type=Path)
    said = asked.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    problems = []
    for name, cases in {"eye": EyeCases, "hand": HandCases, "silence": SilentCases, "phone": PhoneCases, "levels": LevelCases, "gone": GoneCases}.items():
        if said.only in (None, name):
            chrome = Chrome(binary)
            try:
                problems += cases(chrome, said.shots).run()
            finally:
                chrome.close()
    print("\n".join(f"  - {one}" for one in problems))
    print(f"Routing in Chrome FAILED ({len(problems)})" if problems else "Routing in Chrome OK: seen and pressed in four windows and six languages")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
