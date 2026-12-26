import { AliasRoles } from "./alias-roles.js";

// Personal browser state is separate from shared launch sets. Selecting a set never writes a draft. `groups` — the engine groups a
// person once moved engines between — is kept in the stored shape only: the build window draws one grid of engine IDs since issue #720,
// and a browser's stored state with its groups is still read for the drafts and names beside them.
//
// What is kept is read a row at a time, as it is asked for (issue #772): a row nobody can read is not handed out, lies there as it was, and takes no other with
// it. The storage is refused whole only where the whole is not what this page writes.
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
    return data?.version === 1 && Array.isArray(data.order) && ["groups", "drafts", "names"].every(key => LaunchPreferences.object(data[key]))
      && (data.returns === undefined || LaunchPreferences.object(data.returns));
  }

  /** A draft as the build window keeps it (launch-draft.js). A value of it is a word, a number, a switch, or one of these with its place, as the train left it. */
  static readable(draft) {
    return LaunchPreferences.object(draft) && LaunchPreferences.object(draft.values) && LaunchPreferences.object(draft.fields)
      && typeof draft.runner === "string" && typeof draft.baseId === "string"
      && Object.values(draft.values).every(value => ["string", "boolean"].includes(typeof value) || Number.isFinite(value) || AliasRoles.placed(value));
  }

  /** What a person left the page with (machine-build.js `rememberReturn`). */
  static returnable(selection) {
    const steps = ["engine", "quant", "params"];
    return LaunchPreferences.object(selection) && typeof selection.model === "string" && LaunchPreferences.object(selection.picked)
      && steps.every(key => typeof selection.picked[key] === "string") && steps.includes(selection.step);
  }

  pair(model, runner) { return JSON.stringify([String(model), String(runner)]); }

  save() {
    if (!this.key) return true; // A detached builder owns session state only (also used by the isolated tests).
    if (this.state === "failed") return false; // Never overwrite an unread/corrupt draft with an invented empty one.
    try { this.storage.setItem(this.key, JSON.stringify(this.data)); return true; }
    catch { this.state = "failed"; return false; }
  }

  draft(model, runner) {
    const value = this.data.drafts[this.pair(model, runner)];
    return LaunchPreferences.readable(value) ? structuredClone(value) : null;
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
    return LaunchPreferences.returnable(selection) ? structuredClone(selection) : null;
  }
  name(model, key) {
    const name = this.data.names[this.pair(model, key)];
    return typeof name === "string" ? name : "";
  }
  rename(model, key, name) {
    const id = this.pair(model, key);
    if (name.trim()) this.data.names[id] = name.trim(); else delete this.data.names[id];
    return this.save();
  }
}
