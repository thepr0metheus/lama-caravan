// What the pieces of a build that takes its card's free memory say of their weights, on the rack of a machine's page (machine-head.js
// MachineRack.note). Cut out of the head, which may only shrink (#677), when #661 gave Basalt words of its own.
import { t } from "./i18n.js";

export class FreeWords {
  /** The words of the piece of a "free" build that lies on more than one lane, or null for a piece that is no such thing. `fit` is the
   *  build's facts (CellFit.facts), `ram` whether the piece lies in the RAM, `server` the cell as the topology says it, `coming` whether
   *  the piece is a plan's and not yet a cell's.
   *  Strata's pieces are no parts of a whole: the card keeps the weights used most, and all of them stay in RAM, where the processor
   *  computes those the card does not hold. A build whose package keeps a RAM budget of experts (`fit.fileSide`: Basalt's) promises no such
   *  thing: the experts that do not fit in RAM are read from its file, and its RAM piece says how many lie on the disk now (#661). */
  static of(fit, ram, server, coming) {
    if (fit?.how !== "free") return null;
    if (!fit.fileSide) return [t(ram ? "machineNoteAllRam" : "machineNoteHot")];
    return ram ? FreeWords.fileWords(server, coming) : [t("machineNoteHot")];
  }

  /** What the RAM's piece of a build that reads part of its experts from a file says of them: where they lie, and — of a cell that runs —
   *  how many of the experts the engine sampled lie on the disk now, as the engine said it (`expertCells`: `{total, onDisk}`). A pair
   *  that is no count is the engine saying none: «not measured», never a nought, which says the map was read and none lay there. A piece
   *  to come has no figure of the moment to say. */
  static fileWords(server, coming) {
    const said = server?.expertCells;
    const count = (n) => Number.isInteger(n) && n >= 0;
    const told = !!said && count(said.total) && said.total > 0 && count(said.onDisk) && said.onDisk <= said.total;
    const now = coming ? "" : told ? t("machineNoteExpertsOnDisk", { on: said.onDisk, total: said.total }) : t("machineNoteExpertsUnmeasured");
    return [t("machineNoteExpertsFile"), now].filter(Boolean);
  }
}
