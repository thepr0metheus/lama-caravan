// The «?» beside the heads of the board's columns and of its nvidia-smi monitor: which place says which help.
import { helpTip } from "./i18n.js";
import { $ } from "./utils.js";

export class BoardTips {
  /** The place's id → the key of its help. */
  static HELP = { topologyMachinesTip: "topologyMachinesHelp", topologyClientsTip: "topologyClientsHelp", nvidiaMonitorTip: "nvidiaMonitorHelp", nvidiaIntervalTip: "monitorIntervalHelp" };

  /** Draws them in the language of the page. A machine's page is the board's too and has none of the heads. */
  static show() {
    for (const [id, key] of Object.entries(BoardTips.HELP)) {
      const el = $(id);
      if (el) el.innerHTML = helpTip(key);
    }
  }
}
