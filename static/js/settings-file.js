// The settings file of the caravan as the page /system tells of it (#768): what goes into it, counted from the file itself, and what loading one changes, section by section as
// the controller answers. The page of before showed the file after it was made, by the names of its sections and their lengths in characters.
//
// No screen and no questions here: a bundle of the controller's `/api/settings/export` goes in, lines in words come out.
import { t } from "./i18n.js";

export class SettingsFile {
  /** What each section of the file holds, in the order it is told; the first is four lines of the list, since nearly everything the board changes lives in it. */
  static ADMIN = "admin-state";
  static CREDENTIALS = ["provider-secrets", "auth-db"];

  constructor(bundle) { this.sections = bundle?.files || {}; }

  static name(now) {
    const at = new Date(now), two = (figure) => String(figure).padStart(2, "0");
    return `caravan-settings-${at.getFullYear()}${two(at.getMonth() + 1)}${two(at.getDate())}-${two(at.getHours())}${two(at.getMinutes())}.json`;
  }

  /** What a section holds; null for one the file is without. */
  content(section) { return this.sections[section]?.content ?? null; }

  static count(kept) { return Array.isArray(kept) ? kept.length : Object.keys(kept || {}).length; }

  /** A section in words, a line for each thing in it; none for a section the file is without. */
  lines(section) {
    const it = this.content(section), n = SettingsFile.count;
    if (it === null) return [];
    const topology = it.topology || {};
    return {
      [SettingsFile.ADMIN]: () => [t("sysFileMachines", { builds: n(topology.serverSlots), groups: n(topology.onDemandGroups) }), t("sysFileParams", { aliases: n(it.paramEntries), sets: n(it.launchSets) }),
        t("sysFileEngines"), t("sysFileTexts", { n: n(topology.modelNotes) })],
      "agent-proxies": () => [t("sysFileRoutes", { n: n(it.routes) })], "cloud-providers": () => [t("sysFileClouds", { n: n(it.pools) })], "model-catalog": () => [t("sysFileCatalog")],
      "controller-config": () => [t("sysFileStart")], "provider-secrets": () => [t("sysFileKeys")], "auth-db": () => [t("sysFilePeople")],
    }[section]?.() || [t("sysFileOther", { name: section })];
  }

  /** What is in the file, a line for each thing: its keys and its accounts apart, they are asked for by a switch of their own. */
  get parts() { return [SettingsFile.ADMIN, "agent-proxies", "cloud-providers", "model-catalog", "controller-config"].flatMap((section) => this.lines(section)); }

  /** What loading the file changes, from the controller's own trial of it: [{ name, action, words }]. A section the file is without is no line: nothing happens to it. One the
   *  caravan has no more is told to be left out. */
  changes(said) {
    return said.filter((one) => this.content(one.name) !== null).map(({ name, action }) => ({ name, action, words: this.lines(name).join(" · ") }));
  }
}
