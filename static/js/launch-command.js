// The command a value of a model's parameters begins with (issue #747, step 3): the Model step of the launch block lays it on a plate with a press
// that copies it (model-text.js). Nothing marks a command in the text a person wrote, so it is known by how it begins — a program with the word it
// is run by (`docker run`), with a flag or a file (`python app.py`), a server started by `serve` whatever it is called, a name no phrase has with a
// flag (`llama-server -m`) — and it ends where the sentence goes on: at a bracket, at a sign between sentences, at a word of another alphabet. A
// command named inside a phrase is a part of that phrase, and so is a program named with no word after it. Words of the same alphabet that go on
// with no sign before them cannot be told from the command's own.
export class LaunchCommand {
  /** The programs known by name, and the words one of which has to follow: with none of them, a flag or a file. */
  static PROGRAMS = new Map(Object.entries({
    llama: "cli run", ollama: "run pull serve create", hf: "download upload auth",
    "huggingface-cli": "download upload login", pip: "install uninstall download", uv: "run pip sync venv tool add", conda: "create install activate run env",
    npm: "install run ci", cargo: "build run install", brew: "install", apt: "install update", "apt-get": "install update", systemctl: "start stop restart status enable",
    git: "clone pull checkout switch lfs submodule fetch", docker: "run pull build compose exec start stop rm",
    python: "", bash: "", sh: "", node: "", curl: "", wget: "", cmake: "", make: "", ffmpeg: "", torchrun: "", source: "", cd: "",
  }).map(([program, words]) => [program, words ? words.split(" ") : []]));

  /** A name that is no word of a phrase: of several parts (`llama-server`), or a path — `./run.sh`, `build/bin/llama-cli`. `owner/name` is a
   *  repository, not a path. */
  static NAME = /^(?:[.~]{0,2}\/(?:[\w.-]+\/)*|(?:[\w.-]+\/){2,}|(?=[^/]*-))[a-z][a-z0-9_+-]*(?:\.(?:sh|py))?$/;
  /** A flag; one with a comma after it is a flag of a list («--jinja, --mmproj и -c»). */
  static FLAG = /^--?[A-Za-z](?:.*[^,])?$/;
  static FILE = /\/|\.[A-Za-z]\w*$/;
  /** What stands before a command and is of it: `sudo`, `CUDA_VISIBLE_DEVICES=0`, `DIR=$(mktemp -d);`. */
  static BEFORE = /^(?:sudo|[A-Z_][A-Z0-9_]*=.*)$/;

  /** A word of a command: what stands in quotes, in `$(…)` or in `<…>` is of one word, spaces and signs and all. A lone quote is a sign like another. */
  static HELD = /"[^"]*"|'[^']*'|\$\([^()]*\)|<[^<>\n]*>/g;
  static WORD = new RegExp(`(?:${LaunchCommand.HELD.source}|\\S)+`, "g");
  /** A sign a sentence goes on or ends with. A full stop after a slash or after another one is of a path: `moshi/.`, `..`. */
  static SIGN = /[,;:…]$|[^./]\.$/;

  /** `value` told apart: its command, letter for letter as it is kept (`text`), and what is said after it (`after`). Null where none begins it. */
  static at(value) {
    const words = [...value.matchAll(LaunchCommand.WORD)].map((found) => ({ text: found[0], from: found.index, to: found.index + found[0].length }));
    const known = LaunchCommand.known(words, 0);
    if (!known) return null;
    const end = LaunchCommand.end(words, known), text = value.slice(0, end).trimEnd(), after = value.slice(end).replace(/^(?:[\s.,;:…—–]|-\s)+/, "");
    // «vllm serve не нужен»: a phrase goes on after the two words that name a program.
    const named = end <= words[known].to && LaunchCommand.phrase(words, known + 1) && !/^[(—–-]/.test(words[known + 1].text);
    return named ? null : { text, after };
  }

  /** The word a command that begins at word `at` is known by — the one after its program —, or 0: none begins there. */
  static known(words, at) {
    while (LaunchCommand.BEFORE.test(words[at]?.text)) at += 1;
    const [program = "", next = "", third = "", fourth = ""] = words.slice(at, at + 4).map((word) => word.text.replace(/[.;:…]+$/, ""));
    const { FLAG, FILE, NAME } = LaunchCommand, word = next.replace(/,$/, "");
    const runs = LaunchCommand.PROGRAMS.get(program.split("/").pop().replace(/[\d.]+$/, "")), plain = runs?.length === 0, name = !runs && NAME.test(program);
    // What a server is told to serve: a file or a repository, `<model>`, `"$MODEL"`, or a name with a flag after it.
    const serves = next === "serve" && /^[a-z][\w.-]*$/.test(program) && (FILE.test(third) || /^[<"'$]/.test(third) || FLAG.test(third) || FLAG.test(fourth));
    const is = serves || runs?.includes(word) || ((plain || name) && FLAG.test(next)) || ((plain || (name && FLAG.test(third))) && FILE.test(word));
    return is ? at + 1 : 0;
  }

  /** Where the command known by word `at` ends in the value. */
  static end(words, at) {
    for (let end = 0; ; at += 1) {
      const word = words[at];
      if (!word || (end && LaunchCommand.phrase(words, at))) return end;
      if (/^(?:&&|\|\|?)$/.test(word.text) && !/^[\w.~/$-][!-~]*$/.test(words[at + 1]?.text)) return end;
      const next = word.text.endsWith(";") && LaunchCommand.known(words, at + 1);
      if (!next && LaunchCommand.SIGN.test(word.text)) return word.to - 1;
      end = word.to;
      if (next) at = next - 1;
    }
  }

  /** Whether the words of a phrase begin at word `at`: a bracket, a dash, a word of another alphabet that is not a file's. */
  static phrase(words, at) {
    const text = words[at]?.text ?? "";
    if (text === "-") return LaunchCommand.phrase(words, at + 1);
    return text.startsWith("(") || (/[^\x00-\x7f]/.test(text.replace(LaunchCommand.HELD, "")) && !/^[.~]{0,2}\/|\.[A-Za-z]\w*$/.test(text));
  }
}
