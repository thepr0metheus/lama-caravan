// Shared mutable frontend state.
//
// `state` and `topology` are live bindings: importers see updates, but only
// this module may rebind them — writers go through setState()/setTopology().
// `ui` holds the flags historically rebound from several features (mostly the
// big delegated click router); property writes need no setters.
import { fieldWords } from "./engine-words.js";

export let state = null;
export let topology = null;

// A reading of the topology travels while the page goes on, so it can land after a newer one or after the answer to a write,
// and it then draws what was: on Routing, which reads on a beat since 1.3.691, a row just carried would jump back to where it stood
// until the next beat. Each reading is numbered as it sets out, and one older than what the page holds is dropped.
class TopologyReadings {
  constructor() {
    this.asked = 0;   // the number of the reading that set out last
    this.held = 0;    // the newest reading the page holds, or one a write's answer has outdated
  }

  setOut() {
    this.asked += 1;
    return this.asked;
  }

  // The reading lands, and the page holds it from now on; false when it is older than what the page holds.
  land(number, value) {
    if (number <= this.held) return false;
    this.held = number;
    topology = value;
    return true;
  }

  // A write's answer is the controller's word after that write: the readings on their way may have left before it.
  answered() {
    this.held = this.asked;
  }
}

export const TOPOLOGY_READINGS = new TopologyReadings();

// The controller's answer is also where the registry's rows come from, and the words a package says of its fields (#447) are read from them
// by every page that asks fieldHelp: the rows are handed over with each answer, so the words of a field are never older than the answer.
export function setState(value) {
  state = value;
  fieldWords.register(value?.runners);
}
export function setTopology(value) {
  topology = value;
  TOPOLOGY_READINGS.answered();
}

export const ui = {
  topologyCloudModalOpen: false,
  topologyCloudPickerOpen: false,
  topologyCloudForm: null,
  usageStatsModalOpen: false,
  usageStatsScope: "overview",
  usageStatsExpanded: "",
  usageStatsRateEdit: null,
  upstreamErrorsOpen: new Set(), // the accounts whose 24h cloud-error list is unfolded (issue #9): the compact line is the default
  subBannerOpen: new Set(), // the accounts whose red plan-limit banner is unfolded (issue #24): the compact line is the default
  usageStatsDays: 30,
  pendingConfirm: null,
  latestSystemMonitor: null,
  // The groups of assemblies that share a machine's cards by turns, as `GET /api/on-demand/groups` answered last, and when it
  // answered. The machine's group list and the queue on Routing read this answer.
  latestOnDemand: null,
  routeErrHour: null,
  // Who looks at the page (who-looks.js): "admin", which is everybody of a caravan with no accounts, "viewer", or "" — nobody is signed in. null: not known.
  accountRole: null,
  _lastActivityFingerprint: "",
};
