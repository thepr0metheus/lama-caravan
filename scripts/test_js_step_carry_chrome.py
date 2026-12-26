#!/usr/bin/env python3
"""Routing's rows and cards carried by a quick hand, in a real Chrome (issue #764; static/js/step-carry.js).

What the carrier makes of each event is held in node (test_js_step_carry.py), and so is what the board does between a carry and its save
(test_js_pool_board.py). Here are the events themselves, as Chrome makes them of a mouse, a finger and a pen, on the page over a made-up controller that
keeps the orders it is told (`Keeper`):
  * `fifty`: 50 carries of a row one after another, with one move of the mouse between the press and the release or with none, the next one while the last
    row still glides and its order is being saved: 50 orders are kept, and the rows stand as the controller keeps them;
  * `clicks`: 50 clicks on the grips by a hand that trembles by 5 px: no order is told and no row moves;
  * `cards`: a client's, a pool's and a machine's card, two carries of each in a row;
  * `again`: the very row that still glides is taken again;
  * `finger`, `pen`: a row and a card by a finger, which does not scroll the column instead; a row by a pen;
  * `slow`: a row carried while the last order is being saved: nothing is drawn under the hand, both orders are kept, then the page is drawn;
  * `polls`: a row held through the page's own readings while another window takes a row off and gives a pool another name: the row taken off does not come
    back, and what waited for the hand is drawn;
  * `other`: another window puts the rows, or the pools, in an order of its own while one is in the hand, and the page reads it: that order stays, and the
    page says so (#762);
  * `same`: another window makes the very carry that is in the hand, and the page reads it: nothing is told and nothing is said, the row or the card stays where
    it was let go, and the next carry, flung at once, goes from there (#762);
  * `refused`: the controller refuses the first order while the second row is in the hand: the page says why, the first row goes back, the second is kept;
  * `away`: the button let go outside the window, and where the page could not hear it;
  * `esc`: Esc gives the row back;
  * `scrolls`: a row held at the lower edge of its column: the column scrolls to its end and the row is the last one;
  * `lone`: one row and one card have no order to change;
  * `next`: a click made at once after a carry is the person's, not the carry's own (#772);
  * `button`: the answer to a carry comes while a card is pressed: nothing is drawn under the hand, and its click is heard (#772).

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_step_carry_chrome.py [--only WALK …]
"""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import Chrome  # noqa: E402
from test_js_routing_chrome import OLD, Caravan, HandCases  # noqa: E402


class Keeper(Caravan):
    """A controller that keeps the orders it is told. `late` — how long it saves, `refuse` — how many of the next orders it does not keep, `kept` — every
    order it kept: whose it is and the order itself. The pool every row is carried in stands first and has `rows` of them."""

    REFUSAL = "The disk is full: the order was not written"

    def __init__(self, rows=4, late=.03, clients=3):
        super().__init__(second=True)
        self.late, self.clients, self.refuse, self.kept, self.layout = late, clients, 0, [], {}
        self.pools[0] = self.pool(0, "first of all", *OLD[:rows])

    @property
    def rows(self):
        return [row["id"] for row in self.pools[0]["steps"]]

    def topology(self, query):
        top = super().topology(query)
        return {**top, "proxies": top["proxies"][:self.clients], "layout": {**self.layout, "serverOrderRev": len(self.kept)}}

    def keep(self, whose, order, write):
        time.sleep(self.late)
        if self.refuse:
            self.refuse -= 1
            return 409, {"ok": False, "error": self.REFUSAL}
        write()
        self.kept.append((whose, order))
        return 200, {"ok": True, "topology": self.topology({})}

    def save_pool(self, body):
        steps, order = next(pool for pool in self.pools if pool["id"] == body["pool"]["id"])["steps"], [row["id"] for row in body["pool"]["steps"]]
        return self.keep("rows", order, lambda: steps.sort(key=lambda row: order.index(row["id"])))

    def order_pools(self, body):
        return self.keep("pools", body["ids"], lambda: self.pools.sort(key=lambda pool: body["ids"].index(pool["id"])))

    def order_clients(self, body):
        return self.keep("clients", body["order"], lambda: self.layout.update(clientOrder=body["order"]))

    def order_machines(self, body):
        return self.keep("models", body["order"], lambda: self.layout.update(serverOrder=body["order"]))

    @property
    def said(self):
        return {**super().said, "POST /api/pools/save": self.save_pool, "POST /api/pools/order": self.order_pools,
                "POST /api/consumers/order": self.order_clients, "POST /api/topology/server-order": self.order_machines}


class CarryCases(HandCases):
    """Each walk has a page of its own and one list on it, whose grips are taken by their places."""

    ROWS = ('.pb-pool[data-pb-pool="p0"] .pool-ladder', "[data-pool-grip]")
    CARDS = {whose: (f'[data-pb-list="{whose}"]', "[data-pb-card-grip]") for whose in ("clients", "pools", "models")}
    #: Every card of a column in sight: nothing is near an edge that scrolls.
    HIGH = (1432, 1700)
    #: What is pressed and released is told by the page itself: a press beside a grip is the test's own miss.
    TOLD = """(() => { window.pressed = 0; window.addEventListener("pointerdown", (event) => { window.pressed += !!event.target.closest?.("[data-pool-grip], [data-pb-card-grip]"); }, true); })()"""
    #: The hand is empty and the controller has answered: `busy` of the board itself.
    REST = "import('/js/pool-board.js').then((page) => !page.POOL_BOARD.busy)"
    TOAST = "(() => { const said = document.querySelector('#toast'); return said.classList.contains('show') && said.textContent.trim(); })()"
    WALKS = ("fifty", "clicks", "cards", "again", "finger", "pen", "slow", "polls", "other", "same", "refused", "away", "esc", "scrolls", "lone", "next", "button")

    def run(self, only=()):
        for walk in only or self.WALKS:
            try:
                getattr(self, walk)()
            except RuntimeError as error:
                self.problems.append(f"{walk}: {error}")
        return self.problems

    def page(self, world, window=HIGH):
        person = self.person(world, window)
        person.read(self.TOLD)
        return person

    @staticmethod
    def places(person, what=ROWS):
        """The list as it stands: each card's id, where its grip is taken, its top and its bottom."""
        items, grip = what
        return person.read(f"""[...document.querySelector('{items}').children].filter((el) => el.matches(".pool-rung, .pb-seat")).map((el) => {{
            const hold = eye.box(el.querySelector('{grip}')), card = eye.box(el);
            return {{ id: el.dataset.pbSeat ?? el.querySelector("[data-pool-step]").dataset.poolStep, x: (hold.left + hold.right) / 2, y: (hold.top + hold.bottom) / 2, top: card.top, bottom: card.bottom }}; }})""")

    def stands(self, person, what=ROWS):
        return [place["id"] for place in self.places(person, what)]

    @staticmethod
    def drawn(what=ROWS):
        """What `stands` says, as the page's own words: for what is waited for."""
        return f"[...document.querySelector('{what[0]}').children].map((el) => el.dataset.pbSeat ?? el.querySelector('[data-pool-step]')?.dataset.poolStep).filter(Boolean)"

    @staticmethod
    def take(person, place):
        person.mouse(place["x"], place["y"])
        person.mouse(place["x"], place["y"], "mousePressed", held=True)

    @staticmethod
    def past(place, onto):
        """Where a card carried from `place` is let go to stand on the other side of `onto`: past its middle, by most of its height."""
        return onto["bottom"] - 3 if onto["top"] > place["top"] else onto["top"] + 3

    def fling(self, person, place, onto, moves=1):
        """Pressed, moved at most once and let go, with no time between."""
        self.take(person, place)
        y = self.past(place, onto)
        if moves:
            person.mouse(place["x"], y, held=True)
        person.mouse(place["x"], y, "mouseReleased")

    def rest(self, person, seconds=20):
        self.comes(person, "every order has its answer", self.REST, seconds=seconds)

    def kept(self, what, person, world, *orders, whose="rows"):
        """The controller kept these orders and no others, and the page's own is the last of them."""
        self.rest(person)
        self.expect(f"{what}: the orders the controller kept", world.kept, [(whose, list(order)) for order in orders])
        if orders:
            self.expect(f"{what}: the page stands as the controller keeps it", self.stands(person, self.CARDS.get(whose, self.ROWS)), list(orders[-1]))

    # ── the walks
    def fifty(self):
        world = Keeper(rows=16)
        person = self.page(world)
        places, meant, orders = self.places(person), world.rows, []
        for turn in range(50):
            upper = turn * 2 % 16   # two neighbours change their places; the pair has come to rest by the time it is taken again
            self.fling(person, places[upper], places[upper + 1], moves=turn % 3 % 2)
            meant[upper], meant[upper + 1] = meant[upper + 1], meant[upper]
            orders.append(list(meant))
            time.sleep((0, .05, .12, .2)[turn % 4])
        self.expect("50 presses, each on a grip", person.read("window.pressed"), 50)
        self.kept("50 quick carries", person, world, *orders)

    def clicks(self):
        world = Keeper(rows=16)
        person = self.page(world)
        places = self.places(person)
        for turn in range(50):
            place, (x, y) = places[turn % 16], ((0, 0), (3, 4), (-3, 4), (0, -5), (4, -3))[turn % 5]
            self.take(person, place)
            person.mouse(place["x"] + x, place["y"] + y, held=True)
            person.mouse(place["x"] + x, place["y"] + y, "mouseReleased")
        self.expect("50 presses, each on a grip", person.read("window.pressed"), 50)
        self.kept("50 clicks", person, world)
        self.expect("50 clicks: no row moved", self.places(person), places)

    def cards(self):
        for whose, what in self.CARDS.items():
            world = Keeper()
            person = self.page(world)
            first, second, third, *rest = self.places(person, what)
            self.fling(person, first, second)
            self.fling(person, third, first, moves=0)
            a, b, c, *others = (place["id"] for place in (first, second, third, *rest))
            self.kept(f"two quick carries of {whose}", person, world, [b, a, c, *others], [c, b, a, *others], whose=whose)

    def again(self):
        world = Keeper(rows=5)
        person = self.page(world)
        first, second, third, *_ = self.places(person)
        a, b, c, *others = world.rows
        self.fling(person, first, second)
        # Where it was let go it still is: it has only begun to glide.
        self.fling(person, {**first, "y": self.past(first, second)}, {**third, "top": third["top"], "bottom": third["bottom"] + 10})
        self.kept("a row taken again before it lands", person, world, [b, a, c, *others], [b, c, a, *others])

    def finger(self):
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 1})
        try:
            for whose, what in {"rows": self.ROWS, "pools": self.CARDS["pools"]}.items():
                world = Keeper()
                person = self.page(world)
                first, second, *rest = self.places(person, what)
                y, to = first["y"], self.past(first, second)
                for step in range(6):
                    self.chrome.call("Input.dispatchTouchEvent", {"type": "touchMove" if step else "touchStart", "touchPoints": [{"x": first["x"], "y": y + (to - y) * step / 5}]})
                self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
                self.kept(f"a finger on one of {whose}", person, world, [place["id"] for place in (second, first, *rest)], whose=whose)
        finally:
            self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": False})

    def pen(self):
        world = Keeper()
        person = self.page(world)
        first, second, *_ = self.places(person)
        a, b, *others = world.rows
        for kind, y, held in (("mouseMoved", first["y"], 0), ("mousePressed", first["y"], 1), ("mouseMoved", self.past(first, second), 1), ("mouseReleased", self.past(first, second), 0)):
            self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": first["x"], "y": y, "pointerType": "pen", "button": "left" if held or kind == "mouseReleased" else "none", "buttons": held, "clickCount": 1})
        self.kept("a row carried by a pen", person, world, [b, a, *others])

    #: The list the hand works in is marked: a drawing of the page puts another one in its place.
    MARK = f"document.querySelector('{ROWS[0]}').stood = true"
    STOOD = f"!!document.querySelector('{ROWS[0]}').stood"

    def slow(self):
        world = Keeper(late=.7)
        person = self.page(world)
        first, second, third, _ = self.places(person)
        a, b, c, d = world.rows
        person.read(self.MARK)
        self.fling(person, first, second)
        time.sleep(.4)   # it stands in its place, its order is on the way
        self.take(person, third)
        person.mouse(third["x"], self.past(third, second), held=True)
        self.comes(person, "the first order is kept", self.REST, False, seconds=1)
        for _ in range(60):
            if world.kept:
                break
            time.sleep(.02)
        time.sleep(.2)
        self.expect("the first order was kept while the second row was in the hand", world.kept, [("rows", [b, a, c, d])])
        self.expect("nothing was drawn under the hand", [person.read(self.STOOD), self.stands(person)], [True, [b, c, a, d]])
        person.mouse(third["x"], self.past(third, second), "mouseReleased")
        self.kept("a row carried while the last order is being saved", person, world, [b, a, c, d], [b, c, a, d])
        self.comes(person, "the hand is empty: the page is drawn", self.STOOD, False)

    def polls(self):
        world = Keeper()
        person = self.page(world)
        first, second, *_ = self.places(person)
        a, b, c, d = world.rows
        person.read(self.MARK)
        self.take(person, first)
        person.mouse(first["x"], self.past(first, second), held=True)
        world.pools[0]["steps"] = [row for row in world.pools[0]["steps"] if row["id"] != c]
        world.pools[1]["name"] += ", all of it"
        time.sleep(2.5 * self.BEAT)
        self.expect("two readings later the row is in the hand, and nothing was drawn under it", [person.read(self.STOOD), self.stands(person)], [True, [b, a, c, d]])
        person.mouse(first["x"], self.past(first, second), "mouseReleased")
        self.rest(person)
        self.expect("the row taken off in another window does not come back", world.kept, [("rows", [b, a, d])])
        self.comes(person, "what waited for the hand is drawn", f"""[document.querySelector('[data-pb-pool="p1"] .pb-pool-name').value, {self.STOOD}]""", [world.pools[1]["name"], False])
        self.expect("the page has the controller's rows", self.stands(person), [b, a, d])

    def other(self):
        for whose, what in (("rows", self.ROWS), ("pools", self.CARDS["pools"])):
            world = Keeper()
            person = self.page(world)
            first, second, *_ = self.places(person, what)
            self.take(person, first)
            person.mouse(first["x"], self.past(first, second), held=True)
            theirs = world.pools if whose == "pools" else world.pools[0]["steps"]
            theirs.reverse()
            time.sleep(2.5 * self.BEAT)
            person.mouse(first["x"], self.past(first, second), "mouseReleased")
            self.comes(person, f"{whose}: the place it was let go at means nothing in the new order, and the page says so", self.TOAST,
                       "Доску изменили в другой вкладке или окне. Ваше изменение не сохранено: страница показывает то, что есть сейчас.", seconds=2)
            self.comes(person, f"{whose}: they stand as the other window left them", self.drawn(what), [one["id"] for one in theirs])
            self.expect(f"{whose}: nothing was written over them", world.kept, [])

    def same(self):
        for whose, what in (("rows", self.ROWS), ("pools", self.CARDS["pools"])):
            world = Keeper()
            person = self.page(world)
            first, second, *_, before, last = self.places(person, what)
            theirs = world.pools if whose == "pools" else world.pools[0]["steps"]
            self.take(person, first)
            person.mouse(first["x"], self.past(first, second), held=True)
            theirs[0], theirs[1] = theirs[1], theirs[0]
            time.sleep(2.5 * self.BEAT)
            person.mouse(first["x"], self.past(first, second), "mouseReleased")
            self.fling(person, last, before)
            meant = [one["id"] for one in theirs]
            self.kept(f"{whose}: carried after what another window had carried already", person, world, [*meant[:-2], meant[-1], meant[-2]], whose=whose)
            self.expect(f"{whose}: nothing is said", person.read(self.TOAST), False)

    def refused(self):
        world = Keeper(late=.5)
        person = self.page(world)
        first, second, _, fourth = self.places(person)
        a, b, c, d = world.rows
        world.refuse = 1
        self.fling(person, first, second)
        time.sleep(.35)
        self.take(person, fourth)
        person.mouse(fourth["x"], first["top"] + 3, held=True)
        self.comes(person, "the page says why the order is not kept", self.TOAST, world.REFUSAL)
        self.expect("the first row is back, the second one still in the hand", self.stands(person), [d, a, b, c])
        person.mouse(fourth["x"], first["top"] + 3, "mouseReleased")
        self.kept("an order refused under the hand", person, world, [d, a, b, c])
        # And the last one of all refused: the row goes back, and the page is drawn by what the controller keeps.
        world.refuse = 1
        first, second, *_ = self.places(person)
        self.fling(person, first, second)
        self.rest(person)
        self.comes(person, "a refusal gives the row back", self.drawn(), [d, a, b, c])

    def away(self):
        for where, x, y in (("below the window", 0, 2500), ("above it", 0, -400), ("to the left of it", -900, None)):
            world = Keeper()
            person = self.page(world)
            _, second, third, _ = self.places(person)
            a, b, c, d = world.rows
            to = self.past(second, third) if y is None else y
            self.take(person, second)
            person.mouse(second["x"] + x, to, held=True)
            person.mouse(second["x"] + x, to, "mouseReleased")
            self.kept(f"let go {where}", person, world, {2500: [a, c, d, b], -400: [b, a, c, d]}.get(y, [a, c, b, d]))
        world = Keeper()
        person = self.page(world)
        first, second, *_ = self.places(person)
        a, b, c, d = world.rows
        self.take(person, first)
        person.mouse(first["x"], self.past(first, second), held=True)
        person.mouse(first["x"] + 300, first["y"] + 400)   # no button is held any more, and nobody said when it was let go
        self.kept("let go where the page could not hear it", person, world, [b, a, c, d])

    def esc(self):
        world = Keeper()
        person = self.page(world)
        first, second, *_ = self.places(person)
        a, b, c, d = world.rows
        self.take(person, first)
        person.mouse(first["x"], self.past(first, second), held=True)
        self.comes(person, "the row is in the hand", f"{self.REST}.then((rest) => [rest, document.body.classList.contains('step-carrying')])", [False, True])
        person.key("Escape", 27)
        self.comes(person, "Esc gives it back", f"{self.REST}.then((rest) => [rest, document.body.classList.contains('step-carrying')])", [True, False])
        person.mouse(first["x"], self.past(first, second), "mouseReleased")
        self.expect("given back, nothing is told", [world.kept, self.stands(person)], [[], [a, b, c, d]])
        self.fling(person, first, second)
        self.kept("the next carry after Esc", person, world, [b, a, c, d])

    def scrolls(self):
        world = Keeper(rows=30)
        person = self.page(world, (1432, 760))
        first, *_ = self.places(person)
        before = world.rows
        column = "document.querySelector('[data-pb-list=\"pools\"]').closest('[data-pb-scroll]')"
        floor = person.read(f"eye.box({column}).bottom")
        self.take(person, first)
        person.mouse(first["x"], floor - 6, held=True)
        self.comes(person, "the column scrolls under the hand until the row is the last of its pool", f"[...document.querySelectorAll('{self.ROWS[0]} [data-pool-step]')].at(-1).dataset.poolStep", first["id"], seconds=6)
        person.mouse(first["x"], floor - 6, "mouseReleased")
        self.kept("a row carried past the edge of its column", person, world, [*before[1:], before[0]])

    def lone(self):
        world = Keeper(clients=1)
        person = self.page(world)
        self.expect("a pool of one row has no grip to carry it by", person.read("""[document.querySelectorAll('[data-pb-pool="p4"] .pool-rung').length, document.querySelectorAll('[data-pb-pool="p4"] [data-pool-grip]').length]"""), [1, 0])
        [only] = self.places(person, self.CARDS["clients"])
        self.take(person, only)
        person.mouse(only["x"], only["y"] + 200, held=True)
        self.expect("one card of a column stays where it is", [person.read(self.REST), person.read("document.body.classList.contains('step-carrying')")], [True, False])
        person.mouse(only["x"], only["y"] + 200, "mouseReleased")
        self.kept("one card of a column", person, world)

    #: A client's card, and whether the panel below keeps to it: it does once the card was clicked.
    CLIENT = "document.querySelector('[data-pb-list=\"clients\"] [data-pb-client]')"
    CHOSEN = "((dock) => [dock.dataset.tState, !dock.querySelector(':scope > [inert]')])(document.querySelector('[data-pb-dock]'))"

    def next(self):
        for pause in (0, .06, .15, .3):
            world = Keeper()
            person = self.page(world)
            first, second, *_ = self.places(person)
            a, b, *others = world.rows
            x, y = person.middle(self.CLIENT)
            self.fling(person, first, second)
            time.sleep(pause)
            for kind, held in (("mouseMoved", False), ("mousePressed", True), ("mouseReleased", False)):
                person.mouse(x, y, kind, held=held)
            self.comes(person, f"a click {pause} s after a carry chooses the card", self.CHOSEN, ["client", True], seconds=2)
            self.kept(f"a carry with a click {pause} s after it", person, world, [b, a, *others])

    def button(self):
        world = Keeper(late=.4)
        person = self.page(world)
        first, second, *_ = self.places(person)
        a, b, *others = world.rows
        x, y = person.middle(self.CLIENT)
        person.read(self.MARK)
        self.fling(person, first, second)
        time.sleep(.4)   # it stands in its place, its order is on the way
        person.mouse(x, y)
        person.mouse(x, y, "mousePressed", held=True)
        self.kept("the answer comes while a card is pressed", person, world, [b, a, *others])
        time.sleep(.3)
        self.expect("nothing was drawn under the hand", person.read(self.STOOD))
        person.mouse(x, y, "mouseReleased")
        self.comes(person, "the click is heard", self.CHOSEN, ["client", True], seconds=2)
        self.comes(person, "the card is let go: the page is drawn", self.STOOD, False)


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", nargs="+", choices=CarryCases.WALKS, default=())
    said = asked.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    chrome = Chrome(binary)
    try:
        problems = CarryCases(chrome).run(said.only)
    finally:
        chrome.close()
    print("\n".join(f"  - {one}" for one in problems))
    print(f"carries in Chrome FAILED ({len(problems)})" if problems else f"carries in Chrome OK: {', '.join(said.only or CarryCases.WALKS)}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
