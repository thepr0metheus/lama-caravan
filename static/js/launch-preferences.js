// Personal browser state is separate from shared launch sets. Selecting a set never writes a draft.
export class LaunchPreferences {
  constructor() {
    this.data = { version: 1, order: [], groups: {}, drafts: {}, names: {} };
    this.storage = null;
    this.key = "";
    this.state = "session";
  }

  attach(owner, source = () => globalThis.localStorage) {
    if (!owner) return false;
    const key = "caravan.launch.v1:" + owner;
    if (key === this.key) return this.state === "read";
    this.key = key;
    this.data = { version: 1, order: [], groups: {}, drafts: {}, names: {} };
    try {
      this.storage = source();
      const raw = this.storage.getItem(key);
      const data = raw === null ? { version: 1, order: [], groups: {}, drafts: {}, names: {} } : JSON.parse(raw);
      if (!LaunchPreferences.valid(data)) throw new Error("invalid launch preferences");
      this.data = data;
      this.state = "read";
      return true;
    } catch {
      this.state = "failed";
      return false;
    }
  }

  static object(value) { return !!value && typeof value === "object" && !Array.isArray(value); }

  static valid(data) {
    return data?.version === 1 && Array.isArray(data.order) && data.order.every(id => typeof id === "string")
      && (data.returns === undefined || LaunchPreferences.object(data.returns)
        && Object.values(data.returns).every(item => LaunchPreferences.object(item) && typeof item.model === "string"
          && LaunchPreferences.object(item.picked) && ["engine", "quant", "params"].every(key => typeof item.picked[key] === "string")
          && ["engine", "quant", "params"].includes(item.step)))
      && ["groups", "drafts", "names"].every(key => LaunchPreferences.object(data[key]))
      && Object.values(data.groups).every(group => group === "main" || group === "other")
      && Object.values(data.names).every(name => typeof name === "string")
      && Object.values(data.drafts).every(draft => LaunchPreferences.object(draft) && LaunchPreferences.object(draft.values)
        && LaunchPreferences.object(draft.fields) && typeof draft.runner === "string" && typeof draft.baseId === "string"
        && Object.values(draft.values).every(value => ["string", "boolean"].includes(typeof value) || typeof value === "number" && Number.isFinite(value)));
  }

  pair(model, runner) { return JSON.stringify([String(model), String(runner)]); }

  save() {
    if (!this.key) return true; // A detached builder owns session state only (also used by the isolated tests).
    if (this.state === "failed") return false; // Never overwrite an unread/corrupt draft with an invented empty one.
    try { this.storage.setItem(this.key, JSON.stringify(this.data)); return true; }
    catch { this.state = "failed"; return false; }
  }

  group(model, runner, automatic) { return this.data.groups[this.pair(model, runner)] || automatic; }
  move(model, runner, group) {
    const key = this.pair(model, runner);
    if (group === "auto") delete this.data.groups[key]; else this.data.groups[key] = group;
    return this.save();
  }
  draft(model, runner) {
    const value = this.data.drafts[this.pair(model, runner)];
    return value ? structuredClone(value) : null;
  }
  remember(model, runner, snapshot) {
    this.data.drafts[this.pair(model, runner)] = structuredClone(snapshot);
    return this.save();
  }
  forget(model, runner) { delete this.data.drafts[this.pair(model, runner)]; return this.save(); }
  returnTo(host, selection) {
    this.data.returns = { ...this.data.returns, [String(host)]: structuredClone(selection) };
    return this.save();
  }
  takeReturn(host) {
    const selection = this.data.returns?.[String(host)];
    if (!selection) return null;
    delete this.data.returns[String(host)];
    this.save();
    return structuredClone(selection);
  }
  name(model, key) { return this.data.names[this.pair(model, key)] || ""; }
  rename(model, key, name) {
    const id = this.pair(model, key);
    if (name.trim()) this.data.names[id] = name.trim(); else delete this.data.names[id];
    return this.save();
  }
}
