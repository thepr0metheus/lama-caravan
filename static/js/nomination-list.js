// Keep server order and scores. Only the set of visible participants changes here.
export class NominationList {
  constructor(data, mode) {
    this.data = data;
    this.mode = mode;
    this.people = Object.values(data.participants).filter(p => !p.hidden && this.includes(p));
    this.ids = new Set(this.people.map(p => p.id));
    this.checked = new Set((data.scores.all?.scores || []).filter(s => s.asked > 0).map(s => s.participant));
    const ordered = Object.values(data.nominations).sort((a, b) => a.order - b.order);
    this.hidden = ordered.filter(n => n.hidden);
    const visible = ordered.filter(n => !n.hidden);
    this.rows = visible.map(n => this.row(n.id)).filter(r =>
      !["repeat", "pairs"].includes(mode) || r.total + r.fresh);
    this.omitted = visible.length - this.rows.length;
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
    const same = tested.slice(1).filter(s => s.solved === best.solved).length;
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

  isEasy(q) { return !q.removed && q.asked >= 5 && q.asked === q.solved; }
  easy(id) { return this.tasks(id).filter(q => this.isEasy(q)); }
}
