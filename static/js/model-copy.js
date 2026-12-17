// How far the copy of a cell's model onto its machine has got — said for the WHOLE model, in the units the rest of these pages use.
//
// The scout reports the WHOLE volume the start must bring — every part of a split model, the projector and the draft — and how much of it is here
// (issue #262). Before, it reported only the file it was on: a model of two parts read "28.5/29.6 GB · 96%" for its first part and began again at 0 for the
// second, and the owner (2026-10-17) asked whether the other part was as big or there was only one. The page once added the parts up from the model list,
// which failed whenever the list disagreed with the scout; now it shows the scout's whole figures as they are. The figures are binary
// gigabytes (2 ** 30), as the model list, the memory estimate and /hf count them and call them "GB" too. Both the card as it is drawn and as it is patched
// live (topology-nodes.js, topology-render.js) ask this class, so the two cannot say it differently.
import { MachineSize } from "./machine-size.js";
import { t } from "./i18n.js";
import { Pace } from "./pace.js";
import { state } from "./state.js";

const PART = /^(.*)-(\d{5})-of-(\d{5})\.gguf$/i;

export class ModelCopy {
  // A part of a split GGUF by its name: its number, how many parts the name says, and the first part's path — the one an engine is
  // given for the whole model — or null for a whole file. The picker offers first parts only by it (form.js ModelChoices), and
  // /models gives a later part what its first part says (model-facts.js): a later part's header names nothing of its own.
  static part(path) {
    const named = PART.exec(String(path || ""));
    return named ? { index: Number(named[2]), count: Number(named[3]), first: `${named[1]}-00001-of-${named[3]}.gguf` } : null;
  }

  // "GB" of these pages: 2 ** 30 bytes.
  static gb(bytes) {
    return (Number(bytes || 0) / 2 ** 30).toFixed(1);
  }

  // The copy of a cell's server record. The scout says the WHOLE volume the start must bring — every part of a split model, the projector and the draft —
  // and how much of it is here (issue #262): the page shows those figures as they are and adds nothing of its own, so the bar never falls back at a file's
  // turn and never depends on the model list agreeing with the scout. `rate` is how fast the scout copies, bytes a second over its last seconds
  // (scout 2.42, `downloadBytesPerSec`), null while it is not measured.
  static of(slot) {
    const here = Number(slot.downloadedBytes || 0);
    const own = Number(slot.totalBytes || 0);
    const rate = Number(slot.downloadBytesPerSec);
    return ModelCopy.said(here, own, rate);
  }

  // The copy of a cell's server record, as the page holds it now. The two places that draw the line (the card as it is built, the card as it is patched live)
  // ask THIS, with the record and nothing else, so neither can pass another list.
  static now(slot) {
    return ModelCopy.of(slot);
  }

  /** The time left of a copy or a load at its pace, in words (Pace); "" while its pace is not measured or its whole is not known. The line
   *  under a card (`line`) and the power switch of the machine's page (launch-switch-state.js) word one wait alike. */
  static left(copy) {
    return copy?.rate > 0 && copy.total > 0 ? Pace.eta((copy.total - copy.done) / copy.rate) : "";
  }

  static said(done, total, rate = null) {
    return { done, total, pct: total > 0 ? Math.round((done / total) * 100) : null,
             rate: Number.isFinite(rate) && rate > 0 ? rate : null };
  }

  // The line under the card's bar: the file the scout is on (or `label` when it names none), the figures of `copy`, and — while
  // the scout measures it — how fast it goes and how long the rest of the model takes at that pace (the owner, 2026-10-26: "show
  // at what speed it downloads"). The speed and the time left are worded as every progress of these pages words them (Pace).
  static line(copy, label) {
    const pace = copy.rate > 0 ? [Pace.speed(copy.rate, MachineSize.pageUnit), ModelCopy.left(copy)].filter(Boolean) : [];
    // A whole not known is not said: "1.5 GB", not "1.5/0.0 GB".
    const figures = copy.total > 0 ? `${ModelCopy.gb(copy.done)}/${ModelCopy.gb(copy.total)} ${MachineSize.pageUnit}` : `${ModelCopy.gb(copy.done)} ${MachineSize.pageUnit}`;
    return `${label} · ${figures}${copy.pct != null ? ` · ${copy.pct}%` : ""}` + pace.map((words) => ` · ${words}`).join("");
  }
}

/**
 * How far a loading cell has read its model, as its scout measures it (scout 2.43; the owner, 2026-10-26: "and at what speed it
 * loads into memory — do it, I want it to work"). The scout says what the cell's processes have read (`readBytes`: the kernel's
 * count of what they read by calls or fetched from storage), how fast (`readBytesPerSec`) and what its files weigh (`modelBytes`,
 * measured by its start). Said in the copy's own words (ModelCopy.line): the bytes of the whole, the share, the speed, the time
 * left. The card, its folded line, its window and the machine's page ask this class, as they are drawn and as they are patched.
 */
export class ModelLoad {
  /** Below this share of the model, a reading that does not move is not the model's: a mapped model already in memory costs no
   *  read, and what its libraries took is a sliver — said, it would read as a load stuck at 0 %. */
  static SHOWN = 0.01;
  /** The phases in which a cell's line says its load: starting, loading, warming up — its process reads its model. */
  static ON_ITS_WAY = ["starting", "loading", "warming", "resolving"];

  /** {done, total, pct, rate} of the load, or null while there is nothing to say: no reading told, or too little that does not
   *  move. The read is capped at the whole: the libraries' bytes are not more of the model. */
  static now(server) {
    const done = Number(server?.readBytes);
    const total = Number(server?.modelBytes) > 0 ? Number(server.modelBytes) : 0;
    const rate = Number(server?.readBytesPerSec);
    if (!(done > 0)) return null;
    if (!(rate > 0) && !(total > 0 && done >= total * ModelLoad.SHOWN)) return null;
    return ModelCopy.said(total > 0 ? Math.min(done, total) : done, total, rate);
  }

  /** Whether a cell of this config loads its model into RAM: it pins no layer to a card, or its runner's registry row says its package
   *  runs on the processor alone (`cpuOnly`, from `devices.cpu_only`) — read off the row, whatever the runner is called. */
  static onProcessor(config) {
    if (String(config?.N_GPU_LAYERS ?? "").trim() === "0") return true;
    const runner = String(config?.RUNNER || "").toLowerCase();
    return (Array.isArray(state?.runners) ? state.runners : []).some((row) => row?.id === runner && row.cpuOnly === true);
  }

  /** What a cell on its way says it does, by its phase: loading its weights into the cards or into RAM (a CPU cell), loading,
   *  or starting — with what its start's log says of where it is. */
  static label(server, phase) {
    if (phase === "warming") {
      return t(ModelLoad.onProcessor(server?.slotConfig) ? "topologyRemoteWarmingRam" : "topologyRemoteWarming");
    }
    const note = server?.status?.progressNote ? ` · ${server.status.progressNote}` : "";
    return t(phase === "loading" ? "topologyRemoteLoading" : "topologyRemoteStarting") + note;
  }

  /** The words of a cell on its way: its label, and the load's figures while the scout measures them. */
  static words(server, phase) {
    const load = ModelLoad.now(server);
    const label = ModelLoad.label(server, phase);
    return load ? ModelCopy.line(load, label) : label;
  }
}
