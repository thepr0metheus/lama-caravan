// The scout protects a requested group even on a shelf where no process has opened it.
// Keep inUse for deletion checks. Only file facts identify the running copy.
export class ShelfGroup {
  constructor(row) {
    Object.assign(this, row);
    const facts = Array.isArray(row.fileFacts) ? row.fileFacts : null;
    this.byFile = facts && new Map(facts.map(fact => [fact?.file, fact]));
    this.used = this.activity();
  }

  /** The copy as it stands: its files, whether it is whole and who holds it. How far one on its way has come is not told. */
  get standing() {
    return [this.name, this.files, this.complete, this.loading, this.inUse, this.held];
  }

  activity() {
    if (!this.byFile) return this.inUse;
    const flags = this.files.map(file => this.byFile.get(file)?.inUse);
    if (flags.includes(true)) return true;
    return flags.length && flags.every(flag => flag === false) ? false : null;
  }
}
