// Keep server order and scores. Only the set of visible participants changes here.
export class NominationList {
  /** `open` is the task that is open on the page, none where there is no such one, and `before` the list the page was drawn with last. */
  constructor(data, mode, open, before) {
    this.data = data;
    this.mode = mode;
    this.people = Object.values(data.participants).filter(p => !p.hidden && this.includes(p));
    this.ids = new Set(this.people.map(p => p.id));
    this.checked = new Set((data.scores.all?.scores || []).filter(s => s.asked > 0).map(s => s.participant));
    // Whoever of these has an answer that is checked, and of them those that gave it on another version of their engine.
    const tried = (data.scores.all?.scores || Object.values(data.scores).flatMap(row => row.scores)).filter(s => s.asked && this.ids.has(s.participant));
    const named = scores => [...new Set(scores.map(s => s.participant))];
    this.tried = named(tried);
    this.stale = named(tried.filter(s => s.stale));
    this.ordered = Object.values(data.nominations).sort((a, b) => a.order - b.order);
    this.hidden = this.ordered.filter(n => n.hidden);
    const visible = this.ordered.filter(n => !n.hidden);
    this.rows = visible.map(n => this.row(n.id)).filter(r =>
      !["repeat", "pairs"].includes(mode) || r.total + r.fresh);
    this.omitted = visible.length - this.rows.length;
    // Somebody reads the open task: the tasks stand as they did when it was opened (id → place), until it is shut or taken off.
    const reads = open && data.tasks[open];
    this.stood = !reads || reads.removed ? null
      : before.stood ?? new Map(this.all().flatMap(({ tasks }) => tasks).map((task, i) => [task.id, i]));
  }

  includes(p) {
    if (this.mode === "plain") return p.passes === 0 && !p.builtIn;
    if (this.mode === "repeat") return p.builtIn || p.passes > 1;
    return true;
  }

  available() {
    const { participants, builds } = this.data;
    const named = new Set(Object.values(participants)
      .filter(p => p.builtIn && p.passes > 0 && !p.reasoning && !p.buildGone).map(p => p.cell));
    return Object.values(builds).filter(b => !b.auto && !participants[b.id] && (b.passes > 0 || !named.has(b.cell)));
  }

  row(id) {
    const n = this.data.nominations[id], scores = this.data.scores[id];
    const people = scores.scores.filter(s => this.ids.has(s.participant));
    // Whose answers all wait for judges has neither solved nor failed: it is counted there (`NominationJudges`), and stands in no list here.
    const tested = people.filter(s => !["none", "wait"].includes(s.state)), best = tested[0];
    // By what the rows go: judges' means that are read alike are equal, and only the time tells these participants apart.
    const same = tested.slice(1).filter(s => s.solved === best.solved && s.mean === best.mean).length;
    const passed = tested.filter(s => s.state === "yes").length;
    const untested = people.filter(s => s.state === "none"), waits = people.some(s => s.state === "wait");
    const source = this.data.sources[n.source];
    return { ...n, ...scores, tested, best, passed, same, untested, waits, site: source, external: this.external(source) };
  }

  external(site) {
    const rows = new Map();
    for (const [id, number] of Object.entries(site?.numbers || {})) {
      if (!this.ids.has(id)) continue;
      const key = this.data.models[id];
      if (!key) continue;
      const first = rows.get(key);
      if (!first || (!this.checked.has(first.id) && this.checked.has(id))) {
        rows.set(key, { id, number, rating: site.ratings?.[id] });
      }
    }
    return [...rows.values()].sort((a, b) => b.number - a.number);
  }

  tasks(id) {
    return Object.values(this.data.tasks).filter(task => task.nomination === id);
  }

  /** The tasks of category `id` that stand, the new ones first. While one is open each keeps the place it `stood` at, and whatever has come since goes after them all. */
  live(id) {
    const { stood } = this, place = task => stood ? stood.get(task.id) ?? stood.size : Number(!task.fresh);
    return this.tasks(id).filter(task => !task.removed).sort((a, b) => place(a) - place(b));
  }

  /** The same by category, for the overall row: of every one that has any, a hidden one too, for so the controller counts the overall scores (`Scores::page`). */
  all() { return this.ordered.map(n => ({ n, tasks:this.live(n.id) })).filter(({ tasks }) => tasks.length); }

  /** Everybody who was asked has solved it, and they are five at least and half of the participants at least. What the strong ones alone were asked tells nothing yet. */
  isEasy(q) {
    const people = Object.values(this.data.participants).filter(p => !p.hidden).length;
    return !q.removed && q.asked >= Math.max(5,people/2) && q.asked === q.solved;
  }
  easy(id) { return this.tasks(id).filter(q => this.isEasy(q)); }
}
