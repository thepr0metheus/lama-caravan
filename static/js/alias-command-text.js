// A command of an alias as the person types it, and as the controller stores it (#649). The field «Command» holds one line of words
// (`--ctx-size {v}`); the controller keeps a list of words, because a word may hold a space. This class turns one into the other, the way
// a shell reads quotes: `--flag "a b"` is two words. A boolean command has two lines (on, off); a list command has a line and its choices.
// The class also builds the example line a person sees under the field, with the same rule the controller uses (`{v}` replaced whole).
// It decides nothing about what is allowed — the controller checks that (POST /api/aliases/preview).

export class AliasCommandText {
  static V = "{v}";
  /** The places a command may have a variant for (`places`), as the controller names them (`Destination`), and how a page says each: a
   *  word, or the key of its word in the dictionaries. */
  static PLACES = [{ place: "card", word: "GPU" }, { place: "ram", key: "partPlaceRam" }, { place: "ssd", word: "SSD" }];

  /** `line` → words, by shell quoting: spaces split, single and double quotes keep a word whole, a backslash escapes in double quotes. */
  static split(line) {
    const words = []; let word = null, quote = "";
    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      if (quote) {
        if (ch === quote) quote = "";
        else if (quote === '"' && ch === "\\" && i + 1 < line.length && '"\\$`'.includes(line[i + 1])) word += line[++i];
        else word += ch;
      } else if (ch === "\\" && i + 1 < line.length) { word = (word ?? "") + line[++i]; }
      else if (ch === '"' || ch === "'") { quote = ch; word = word ?? ""; }
      else if (/\s/.test(ch)) { if (word !== null) { words.push(word); word = null; } }
      else word = (word ?? "") + ch;
    }
    if (word !== null) words.push(word);
    return words;
  }

  /** words → one line: a word with a space or a quote is quoted, so `split(join(w))` gives `w` back. */
  static join(words) {
    return (words || []).map((word) => (word === "" ? "''" : /^[A-Za-z0-9_\-=.,/:+{}@%]+$/.test(word) ? word : `'${word.replace(/'/g, `'\\''`)}'`)).join(" ");
  }

  /** The words of a typed line with every `{v}` as the controller will read it. */
  static placed(command, value) {
    const words = command.places?.[value.place];
    if (!words?.length) return { words: null, why: "bvNoCommand" };
    const vars = { v: value.value, layers: value.layers, card: value.card };
    return { words: words.map((word) => word.replace(/\{(v|card|layers)\}/g, (whole, key) => vars[key] ?? whole)) };
  }

  static hasValue(words) { return words.some((word) => word.includes(AliasCommandText.V)); }

  /** The flag a word says, as the controller reads it (`AliasCommandRule::flag_of`): `--fit` of `--fit` and of `--fit=on`; "" for a word
   *  that is no flag — a value, `-` alone, a negative number, a head that holds `{v}`. */
  static flag(word) {
    const text = String(word ?? "");
    const head = text.split("=")[0];
    return text.startsWith("-") && text !== "-" && !/^-\d/.test(text) && !head.includes(AliasCommandText.V) ? head : "";
  }

  /**
   * The command object to send for `type` from what is typed: `{words}`, `{on, off}` for a boolean, `{words, choices}` for a list.
   * Returns null while the field is empty (no command yet).
   */
  static store(type, typed) {
    if (type === "boolean") {
      const on = AliasCommandText.split(typed.on || "");
      return on.length ? { on, off: AliasCommandText.split(typed.off || "") } : null;
    }
    const words = AliasCommandText.split(typed.line || "");
    // Keep alternatives even on a blank base line so validation can name the error.
    const places = type !== "text" && typed.places;
    if (!words.length && !places) return null;
    const command = type === "list" ? { words, choices: (typed.choices || []).map((one) => one.trim()).filter(Boolean) } : { words };   // a blank row of the variants is no variant
    if (places) command.places = places;
    return command;
  }

  /** The typed fields of a stored command: the other way of `store`. */
  static typed(type, command) {
    if (!command) return type === "boolean" ? { on: "", off: "" } : type === "list" ? { line: "", choices: [] } : { line: "" };
    if (type === "boolean") return { on: AliasCommandText.join(command.on), off: AliasCommandText.join(command.off) };
    const typed = { line: AliasCommandText.join(command.words) };
    if (type === "list") typed.choices = [...(command.choices || [])];
    if (command.places) typed.places = JSON.parse(JSON.stringify(command.places));
    return typed;
  }

  /** The words one sample value makes: every `{v}` replaced whole, as the controller does it. */
  static render(words, value) { return words.map((word) => word.split(AliasCommandText.V).join(value)); }

  /** What a person's line says in words they can check: the line a start would hold for `value`, or the on and off lines. */
  static example(type, command, value) {
    if (!command) return null;
    if (type === "boolean") return { on: AliasCommandText.join(command.on), off: AliasCommandText.join(command.off) };
    return AliasCommandText.join(AliasCommandText.render(command.words, value));
  }

  /** `{v}` put into `line` at `at` (where the caret stands), or at the end, one space apart from its neighbours. */
  static insertValue(line, at) {
    const at2 = Number.isInteger(at) ? Math.max(0, Math.min(at, line.length)) : line.length;
    const before = line.slice(0, at2), after = line.slice(at2);
    const left = before && !/\s$/.test(before) ? " " : "", right = after && !/^\s/.test(after) ? " " : "";
    return { line: `${before}${left}${AliasCommandText.V}${right}${after}`, caret: before.length + left.length + AliasCommandText.V.length };
  }
}
