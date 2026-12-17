/**
 * The words of engines the board's card of a cell keeps (issue #687): which runner a cell is, by its id, and the name its chip shows.
 * One fact in one place: the files of the card ask this class, none of them spells an engine id. The guard `check_engine_names.py`
 * holds these ids in one row (the node reads the package's words and line, the format has no field for these; PrismML's binary
 * of before stays by the owner's word of 07.12.2026).
 */
export class BoardEngines {
  static LLAMA = "llama-server";
  static VLLM = "vllm";
  static PRISM = "prism";

  // The name a chip shows for a runner the package gives no words of its own (EngineWords.label takes this one as its last word).
  static NAMES = { "llama-server": "llama.cpp", "vllm": "vLLM", "seamless": "seamless", "translate": "nllb", "custom": "command" };

  /** The name a runner's chip shows, or undefined for a runner the table does not know. */
  static name(runnerId) {
    return BoardEngines.NAMES[runnerId];
  }

  /** The runner of a cell that names none: the llama.cpp server. */
  static defaultRunner() {
    return BoardEngines.LLAMA;
  }

  static isVllm(runnerId) {
    return runnerId === BoardEngines.VLLM;
  }

  static isPrism(runnerId) {
    return runnerId === BoardEngines.PRISM;
  }
}
