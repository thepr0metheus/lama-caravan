// Keep the accepted part of a two-request edit, even if the second write fails.
export class NominationEdit {
  constructor(revision, original, post, reload) {
    this.revision = revision;
    this.original = { ...original };
    this.post = post;
    this.reload = reload;
    this.saved = false;
  }

  async send(op, body) {
    try {
      const result = await this.post(op, { revision:this.revision, ...body });
      this.revision = result.revision;
      return result;
    } catch (error) {
      if (error.status === 409) this.revision = await this.reload() ?? this.revision;
      throw error;
    }
  }

  async save(values, tasks) {
    const changes = Object.entries(values).filter(([key, value]) => (this.original[key] ?? null) !== value);
    if (changes.length) {
      const fields = Object.fromEntries(changes);
      if (this.original.id) fields.id = this.original.id;
      const result = await this.send("save", fields);
      Object.assign(this.original, values, { id:result.change.categories[0] });
      this.saved = true;
    }
    if (Object.keys(tasks).length) await this.send("tasks", { nomination:this.original.id, ...tasks });
    return this.original.id;
  }
}
