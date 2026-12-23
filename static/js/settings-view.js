// How a person has the table of one build's settings open (issue #752): the tab, the words searched, what is unfolded. The page writes the table anew with
// every record of the board and after every press, and all of this has to be as it was left. One of these a build, kept by its host as long as the page lives.
export class SettingsView {
  constructor() {
    // "" until it is known what the build says; `picked`: a person pressed the tab, and it is theirs from then on.
    this.tab = "";
    this.picked = false;
    this.query = "";
    this.offs = false;
    this.details = false;
    this.command = false;
    // The part a press elsewhere asked for: the next drawing brings it in sight.
    this.sought = "";
    // The row the keyboard stands in and the place it had when the keyboard came: it does not go from under the hand while it is edited.
    this.stays = null;
  }

  get searched() { return this.query.trim().toLowerCase(); }

  /** Whether all the settings stand: the tab says so, or a search goes on, which is of all of them. */
  get all() { return this.tab === "all" || this.searched !== ""; }

  pick(tab) {
    this.tab = tab;
    this.picked = true;
    this.stays = null;
    if (tab !== "all") this.query = "";
  }

  /** The tab the build opens on, once: with nothing to show under «Главное» the short list is no list, and all of them stand at once. */
  settle(rows, main) {
    this.tab ||= rows.some((row) => row.said && !main.has(row.id)) ? "set" : "all";
  }

  /** The build is opened again: the search is over, and a tab nobody picked is chosen anew. */
  again() {
    this.query = "";
    this.stays = null;
    if (!this.picked) this.tab = "";
  }
}
