"""A made-up town of models for the pages that show who is the first in what (#792): what each came to in the twelve categories of /benchmarks, and the places the controller gives for it.

The places are written down here and not counted: how they are counted is the controller's (rust/crates/admin/src/nominations/places.rs), and the pages count nothing."""

EMOJI = dict(all="🧠", count="🧮", logic="🧩", code="💻", front="🎨", back="⚙️", boss="👔", review="🐞", computer="👆", finish="🏁", honest="😇", research="📚")
#: Whom our tasks compare: the participant, its name, its layers' repetitions, and how many tasks it solved of each category that has some.
TASKS = dict(count=21, logic=19, code=20)
PEOPLE = (("fir", "Fir Flash Next", 0, (20, 19, 17)), ("dogwood", "Dogwood 1.5", 0, (21, 15, 19)), ("elm-3", "Elm Loop", 3, (18, 16, 16)), ("kapok", "Kapok 27B", 0, (19, 13, 15)),
          ("aspen", "Aspen 35B", 0, (18, 14, 14)), ("ginkgo", "Ginkgo 5 Nano", 0, (15, 12, 18)), ("elm", "Elm Loop", 0, (14, 18, 12)), ("cedar-3", "Cedar 2 Mini", 3, (12, 17, 13)),
          ("juniper", "Juniper 1", 0, (17, 11, 11)), ("cedar", "Cedar 2 Mini", 0, (11, 12, 10)), ("birch", "Birch Coder 40B", 0, (9, 10, 9)), ("hazel", "Hazel 4 Flash", 0, (8, 9, 7)))
#: What a site says of the models, the best first.
SITES = dict(front=dict(cedar=61, dogwood=55, juniper=47, fir=41, kapok=30), back=dict(fir=44, dogwood=41, cedar=33, kapok=29, juniper=12), boss=dict(dogwood=72, iris=64, cedar=51, fir=43, kapok=40),
             review=dict(kapok=31, dogwood=22), computer=dict(dogwood=57, kapok=49, fir=45), finish=dict(dogwood=42, fir=36, kapok=20), honest=dict(dogwood=84, kapok=77, fir=69, cedar=52, juniper=40),
             research=dict(fir=79, kapok=71, dogwood=60))
PLACES = dict(all=("fir", "dogwood", "elm-3"), count=("dogwood", "fir", "kapok"), logic=("fir", "elm", "cedar-3"), code=("dogwood", "ginkgo", "fir"), front=("cedar", "dogwood", "juniper"),
              back=("fir", "dogwood", "cedar"), boss=("dogwood", "iris", "cedar"), review=("kapok",), computer=("dogwood", "kapok"), finish=("dogwood", "fir"), honest=("dogwood", "kapok", "fir"),
              research=("fir", "kapok"))


class Winners:
    """What the controller answers about them: the page of the nominations (`GET /api/nominations`), and who is first to the drawer of a machine (`GET /api/nominations/places`)."""

    def __init__(self):
        people = PEOPLE + (("iris", "Iris 4 flash", 0, None),)
        self.participants = {id_: dict(id=id_, name=name, cell=f"c-{id_.removesuffix('-3')}", engine="river", file=f"{name.replace(' ', '-')}/example/Q4/weight.gguf", passes=passes, builtIn=False,
                                       thinking=None, version="2", hidden=False, buildGone=False, auto=True) for id_, name, passes, _ in people}
        self.tasks = {f"{category}{n}": dict(id=f"{category}{n}", nomination=category, title=f"Task {n + 1}", text=f"Text of the task {n + 1}.", answer="7", fresh=False, waiting=0, by=dict(user="Tester"), at=1798000000)
                      for category, count in TASKS.items() for n in range(count)}
        self.results = {id_: {f"{category}{n}": dict(mark="yes" if (n * 11) % count < solved[at] else "no", seconds=20 + 3 * who + at, version="2") for at, (category, count) in enumerate(TASKS.items()) for n in range(count)}
                        for who, (id_, _, _, solved) in enumerate(PEOPLE)}
        for id_, task in self.tasks.items():
            marks = [own[id_]["mark"] for own in self.results.values()]
            task.update(asked=len(marks), solved=marks.count("yes"))
        self.nominations = {id_: dict(id=id_, order=n, source=id_, emoji=emoji, last=None) for n, (id_, emoji) in enumerate(EMOJI.items())}
        self.nominations["mine"] = dict(id="mine", order=len(EMOJI), name="Sewing", emoji="", last=None)

    def scores(self, id_):
        """The row of a category, `place` at those the controller gave one."""
        tasks = [task for task, one in self.tasks.items() if id_ in ("all", one["nomination"])]
        need, places = -(-len(tasks) * 4 // 5), PLACES.get(id_, ())
        rows = []
        for person, own in self.results.items() if tasks else ():
            solved = sum(own[task]["mark"] == "yes" for task in tasks)
            place = dict(place=places.index(person) + 1) if person in places else {}
            rows.append(dict(participant=person, solved=solved, asked=len(tasks), waiting=0, stale=False, seconds=sum(own[task]["seconds"] for task in tasks) / len(tasks), state="yes" if solved >= need else "no", **place))
        rows.sort(key=lambda row: (-row["solved"], row["seconds"]))
        return dict(total=len(tasks), fresh=0, scored=tasks, need=need, best=rows[0]["participant"] if rows else None, tried=len(rows), passed=sum(row["state"] == "yes" for row in rows), scores=rows, pairs=[])

    def page(self):
        sources = {id_: dict(source="example", at=1798100000, error=None, loading=False, numbers=numbers, order=list(numbers)) for id_, numbers in SITES.items()}
        blank = dict(source="example", at=None, error=None, loading=False, numbers={}, order=[])
        return dict(ok=True, revision=0, nominations=self.nominations, participants=self.participants, tasks=self.tasks, results=self.results, scores={id_: self.scores(id_) for id_ in self.nominations}, changes=[],
                    builds={}, models={id_: n + 1 for n, id_ in enumerate(self.participants) if not id_.endswith("-3")}, sources={id_: sources.get(id_, blank) for id_ in EMOJI}, answers=dict(lock=None, kept={}, texts=0))

    def places(self):
        builds = {}
        for id_, people in PLACES.items():
            came = {row["participant"]: dict(solved=row["solved"], asked=row["asked"]) for row in self.scores(id_)["scores"]}
            for place, person in enumerate(people, 1):
                one = self.participants[person]
                builds.setdefault(one["cell"], []).append(dict(nomination=id_, place=place, passes=one["passes"], builtIn=False, **came.get(person, dict(number=SITES.get(id_, {}).get(person)))))
        for own in builds.values():
            own.sort(key=lambda one: one["place"])
        return dict(ok=True, nominations=[dict(id=id_, emoji=emoji, own=id_ not in SITES, compared=len(SITES.get(id_, PEOPLE))) for id_, emoji in EMOJI.items()], builds=builds)
