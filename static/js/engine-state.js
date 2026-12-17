// Where an engine stands over the fleet, in one rule for the list's note and the card's band (issue #227, the second round of mockups,
// chosen by the owner on 2026-11-30): a version installing on a machine, a version whose last trial failed there, a version its package
// names past its pin that no machine holds, a package frozen on its version, a machine whose assemblies start on a version chosen for it
// rather than the package's. The list says the first of them in a word under its figure, the card's band says it in a sentence — both read
// `EngineState.main`, so the two can never tell one engine two ways.
//
// Each part comes from what the page already reads: the machines' versions, their install job and their trials (EngineInstalled.fleet),
// and what the package offers beside its version (the catalog row's `versions`, VersionOffer). Nothing is guessed where it is not said: a
// machine whose scout keeps silent about its installs adds nothing, a trial never run is not a failed one, an install whose job the
// machine does not report has no start time rather than a made-up one.
import { EngineTrialView } from "./engine-trial-view.js";

export class EngineState {
  /** Engine `row` (a row of the catalog) over `fleet` (EngineInstalled.fleet of that engine). */
  static of(row, fleet) {
    return new EngineState(row, Array.isArray(fleet) ? fleet : []);
  }

  /** The state of engine `row` once the machines' installs are read (`read`, EngineInstalled.state) — null while they are not, or for an
   *  engine not added to the caravan: an engine none of whose versions the page knows has no state to say, which is not «nothing to say». */
  static read(row, fleet, read) {
    if (read !== "read" || !row?.added || typeof row.added !== "object") return null;
    return EngineState.of(row, fleet);
  }

  constructor(row, fleet) {
    this.id = String(row?.id ?? "");
    this.pin = row?.version ? String(row.version) : null;
    const offer = row?.versions && typeof row.versions === "object" ? row.versions : null;
    const said = fleet.filter((one) => one?.said);
    this.installing = said.flatMap((one) => one.versions.filter((version) => version.state === "installing")
      .map((version) => ({ hostId: one.hostId, machine: one.machine, version: version.version, startedAt: EngineState.started(one, this.id, version.version) })));
    this.failed = said.flatMap((one) => one.versions.filter((version) => version.state === "installed")
      .filter((version) => EngineTrialView.of(one, this.id, version.version).state === "failed")
      .map((version) => ({ hostId: one.hostId, machine: one.machine, version: version.version,
                           record: EngineTrialView.of(one, this.id, version.version).record })));
    const held = new Set(said.flatMap((one) => one.versions.filter((version) => ["installed", "installing"].includes(version.state))
      .map((version) => version.version)));
    const named = offer?.from === "newer" && Array.isArray(offer.newer) ? offer.newer.filter((one) => one?.version) : [];
    // A version past the pin is news only to a fleet that holds the engine: where it stands nowhere, its first install is the band's.
    this.newer = held.size ? named.filter((one) => !held.has(String(one.version))).map((one) => ({ version: String(one.version),
      released: String(one.released || ""), notes: String(one.notes || ""), installs: one.installs === true })) : [];
    this.frozen = offer?.from === "frozen" ? String(offer.why || "") : null;
    const past = new Set(named.map((one) => String(one.version)));
    this.aside = said.filter((one) => one.use?.state === "chosen" && one.use.version && one.use.version !== this.pin)
      .map((one) => ({ hostId: one.hostId, machine: one.machine, version: one.use.version, newer: past.has(one.use.version) }));
  }

  /** When the install of `engine`'s `version` on machine `one` started, epoch seconds: by the install job its scout reports, when that job
   *  is this version's and runs; null where the machine says no such job — the page says no time rather than a guessed one. */
  static started(one, engine, version) {
    const job = one?.job;
    if (!job || job.running !== true || String(job.tag || "") !== `${engine}@${version}`) return null;
    return Number.isFinite(job.startedAt) ? job.startedAt : null;
  }

  /** The most pressing thing to say of the engine, `{kind, ...}` — the first installing version, the first failed trial, the versions
   *  past its pin (`{kind: "newer", versions}`), the frozen package's reason (`{kind: "frozen", why}`), the first machine aside — or null
   *  when there is none: the engine stands as its package says. */
  main() {
    if (this.installing.length) return { kind: "installing", ...this.installing[0] };
    if (this.failed.length) return { kind: "failed", ...this.failed[0] };
    if (this.newer.length) return { kind: "newer", versions: this.newer };
    if (this.frozen !== null) return { kind: "frozen", why: this.frozen };
    if (this.aside.length) return { kind: "aside", ...this.aside[0] };
    return null;
  }
}
