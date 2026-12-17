// One reader of the launch sets on a page (GET /api/launch-sets, with the engine catalog); the builder and the cell form share it.
import { AliasFavorites } from "./alias-favorites.js";
import { api } from "./utils.js";
import { t } from "./i18n.js";

export class LaunchCatalog {
  constructor(read = LaunchCatalog.get) { this.ask = read; this.pending = null; this.data = null; this.state = ""; }

  get favorites() {
    return this._favorites ??= new AliasFavorites((path, body) => api(path, { method: "POST", body }));
  }

  static async get() {
    const [data, catalog] = await Promise.all([api("/api/launch-sets"), api("/api/engine-catalog")]);
    if (!Array.isArray(catalog?.engines)) throw new Error(t("machineBuildEnginesUnread"));
    return { ...data, engineCatalog: catalog.engines };
  }

  async read(fresh = false) {
    if (this.pending) return this.pending;
    if (this.data && !fresh) return this.data;
    this.state = "asking";
    const revision = this.favorites.revision;
    this.pending = Promise.resolve().then(() => this.ask()).then((data) => {
      if (!Array.isArray(data?.sets)) throw new Error(t("machineBuildSetsUnread"));
      this.favorites.read(data, revision);
      this.data = data; this.state = "read"; return data;
    }).catch((error) => { this.state = "failed"; throw error; }).finally(() => { this.pending = null; });
    return this.pending;
  }
}

export const LAUNCH_CATALOG = new LaunchCatalog();
