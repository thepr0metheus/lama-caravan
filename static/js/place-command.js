// «What changes in the command» under a plan of the step «Place» (issue #753): the start line of the build as it is saved and as the plan lays it, each said by
// the controller (POST /api/llama-command-preview), and the words that differ, one name a line — «--n-gpu-layers auto → --n-gpu-layers -1».
//
// Asked only when the person opens it, and once for one plan. An answer that comes after the plan changed is of nothing any more. A line the controller
// refuses says why, and one that did not come is said to be missing: a line nobody read is never drawn as one that does not change.
export class PlaceCommand {
  /** @param preview (config, values, engineId, hostId) → the controller's line; @param draw () → the step drawn again */
  constructor({ preview = async () => null, draw = () => {} } = {}) {
    Object.assign(this, { preview, draw, key: "", said: PlaceCommand.ASKING });
  }

  static ASKING = Object.freeze({ state: "asking", lines: [] });

  /** What differs between the start line of `before` and that of `after` ({config, values, engineId}) on machine `hostId`: {state: "asking" | "said" |
   *  "refused" | "failed", lines: [{name, before, after}], refusal}; a word one of the lines does not have is null there. */
  of(before, after, hostId) {
    const key = JSON.stringify([hostId, before, after]);
    if (key === this.key) return this.said;
    this.key = key;
    this.said = PlaceCommand.ASKING;
    const line = ({ config, values, engineId }) => this.preview(config, values, engineId, hostId);
    const heard = (said) => {
      if (key !== this.key) return;
      this.said = said;
      this.draw();
    };
    Promise.all([line(before), line(after)]).then(([was, now]) => {
      const refusal = [was, now].find((one) => one?.ok === false);
      heard(refusal ? { state: "refused", lines: [], refusal } : { state: "said", lines: PlaceCommand.changes(was.tokens, now.tokens) });
    }).catch(() => heard({ state: "failed", lines: [] }));
    return this.said;
  }

  static changes(was, now) {
    const before = PlaceCommand.named(was), after = PlaceCommand.named(now);
    return [...new Set([...before.keys(), ...after.keys()])].filter((name) => before.get(name) !== after.get(name))
      .map((name) => ({ name, before: before.get(name) ?? null, after: after.get(name) ?? null }));
  }

  /** The words of a line by what each sets: a variable of the environment, which all stand first, and a flag with its values. `--no-x` is the other word of
   *  `--x`. What stands before the first flag, the program, is no setting. */
  static named(tokens) {
    const said = new Map();
    let name = "";
    for (const word of tokens.map(String)) {
      const variable = !name.startsWith("-") && word.match(/^([A-Za-z_]\w*)=/)?.[1];
      if (variable) name = variable;
      else if (/^--?[A-Za-z]/.test(word)) name = word.split("=")[0].replace(/^--no-/, "--");
      else if (!name.startsWith("-")) continue;
      said.set(name, [said.get(name), word].filter(Boolean).join(" "));
    }
    return said;
  }
}
