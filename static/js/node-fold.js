
/**
 * Which machines stand folded on the board: kept in the browser, toggled by the click on a machine's head.
 */
export class NodeFold {
  static viewOn = true;  // node view is the only mode (flat list retired)

  static collapsed = new Set(
    (() => { try { return JSON.parse(localStorage.getItem("topologyCollapsedNodes") || "[]"); } catch { return []; } })()
  );

  static persistCollapsedNodes() {
    localStorage.setItem("topologyCollapsedNodes", JSON.stringify([...NodeFold.collapsed]));
  }
}
