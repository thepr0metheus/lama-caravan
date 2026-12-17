// The board's picture put together from the copy the page holds and what changed since (issue #85, stage 4) — in this one place,
// so the renderers get the same full picture a whole read gives and never learn there were changes. The controller sends the
// machines, cells and scouts' reports whose items changed, every other part that changed, the parts that went and the order of what
// there is: what went is what the order no longer names (rust/crates/admin/src/topology/changes.rs).
export class TopologyMerge {
  /** The full picture: `held` with `changes` laid over it. Null when the changes are not reckoned from the version the page holds (a
   *  read that crossed another), or name an item the page does not hold: the page then reads the whole picture. */
  static apply(held, changes) {
    if (!held || !changes || changes.changesSince !== held.stateVersion) return null;
    const out = { ...held };
    for (const [key, value] of Object.entries(changes.parts || {})) out[key] = value;
    for (const key of changes.removedParts || []) delete out[key];
    const order = changes.order || {};
    const heldNodes = TopologyMerge.byId(held.nodes, "id");
    const movedNodes = TopologyMerge.byId(changes.nodes, "id");
    const nodes = [];
    for (const id of order.nodes || []) {
      const was = heldNodes.get(String(id));
      const base = movedNodes.get(String(id)) || (was ? TopologyMerge.bare(was) : null);
      const servers = TopologyMerge.cells(was, (changes.cells || {})[id], (order.cells || {})[id]);
      if (!base || !servers) return null;
      nodes.push({ ...base, servers });
    }
    const heldHosts = TopologyMerge.byId(held.hosts, "id");
    const movedHosts = TopologyMerge.byId(changes.hosts, "id");
    const hosts = (order.hosts || []).map((id) => movedHosts.get(String(id)) || heldHosts.get(String(id)));
    if (hosts.some((row) => !row)) return null;
    return { ...out, nodes, hosts, stateVersion: changes.stateVersion, time: changes.time };
  }

  static byId(rows, key) {
    return new Map((rows || []).map((row) => [String(row?.[key]), row]));
  }

  /** A machine without its cells: they are items of their own. */
  static bare(node) {
    const { servers: _servers, ...rest } = node;
    return rest;
  }

  /** A machine's cells in the order given, each the changed row or the held one; with no order (its cells came whole), the rows sent,
   *  or the held ones when they did not change. Null for a cell neither sent nor held. */
  static cells(was, moved, order) {
    if (order === null || order === undefined) return moved || was?.servers || [];
    const held = TopologyMerge.byId(was?.servers, "cellId");
    const changed = TopologyMerge.byId(moved, "cellId");
    const rows = order.map((id) => changed.get(String(id)) || held.get(String(id)));
    return rows.some((row) => !row) ? null : rows;
  }
}
