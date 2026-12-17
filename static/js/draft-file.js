// Which speculative type a draft file is for, read from its path — the browser's copy of
// rust/crates/admin/src/config/draft_file.rs; contract/draft_file.json holds both to
// ONE table of cases. The cell editor names a draft's type here when a model is
// picked or speculation is switched on, and the board's command preview names
// it for a cell whose type is left empty. The server's builder, which launches
// the cell, reads the program's copy: two copies that drifted once already (the
// scanner offered a file in a model's mtp/ folder as its draft, and this rule
// named it draft-simple).
export class DraftFile {
  // Sidecar prefix → speculative type: upstream's own convention, matched on
  // the FIRST word of the name only, so "my-dflash-lookalike.gguf" is no sidecar.
  static PREFIXES = [
    ["dflash", "draft-dflash"],
    ["dspark", "draft-dspark"],
    ["eagle3", "draft-eagle3"],
    ["mtp", "draft-mtp"],
  ];
  // The layout before upstream's `mtp-` names: <model>/mtp/<file>. A prefix in
  // the name still outranks it.
  static MTP_FOLDER = "mtp";
  // No sidecar: a plain second model, drafted autoregressively. Not draft-mtp —
  // that aborts outright on a model with no MTP head.
  static PLAIN = "draft-simple";
  // No file at all: the model's own MTP head, inside the model's file.
  static HEAD = "draft-mtp";

  constructor(path) {
    this.path = String(path || "");
  }

  // The type the file is a sidecar for, or "" when it is none: said, not guessed.
  get sidecarType() {
    const folders = this.path.split("/");
    const name = folders.pop().toLowerCase();
    const types = new Map(DraftFile.PREFIXES);
    const head = name.split(/[-_.]/)[0];
    if (types.has(head)) return types.get(head);
    return folders.some((folder) => folder.toLowerCase() === DraftFile.MTP_FOLDER)
      ? types.get(DraftFile.MTP_FOLDER) : "";
  }

  // The type a cell with no type of its own launches the file with.
  get launchType() {
    return this.sidecarType || DraftFile.PLAIN;
  }

  // The type the cell editor writes for a cell's draft: the file's own, or —
  // with no file, for a model with an MTP head inside — draft-mtp. Picking a
  // model and switching speculation on both write it: the switch wrote the
  // family's type over a DFlash sidecar until 2026-10-11, and the family's type
  // left the page with the family's fields (#651): it is an advice in flags now.
  static cellType(draft) {
    return draft ? new DraftFile(draft).launchType : DraftFile.HEAD;
  }
}
