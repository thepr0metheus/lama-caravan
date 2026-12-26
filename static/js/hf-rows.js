// The model files of a repository as rows of /hf: a row is a file, not a quant (issue #772). A quant says how the weights are packed, not which model they
// are: a repository with a 26B and a 31B, each a Q4_K_M, had one row for both, one box ticked the two, and one of them on the disk made the row say
// "matches". Which paths are the parts of one file, and what tells two files of one quant apart, quant-file.js says, as for the quant step of a machine.
import { QuantFile } from "./quant-file.js";

export class HfRows {
  /** A row for each of `files`, its parts together in their order: {quant, file, files, size, date, twin, id}. `twin` is what tells a row from another of its
   *  quant: the words their files' names differ by, and the folder where two names are one; "" for the only row of its quant. `id` is the row's name for the
   *  page and its tests: the quant, or the path of the file's first part where the quant has more rows than one. */
  static of(files) {
    const rows = new Map();
    for (const f of files) {
      const file = new QuantFile(f.path);
      if (!rows.has(file.place)) rows.set(file.place, { quant: f.quant, file, files: [] });
      rows.get(file.place).files.push(f);
    }
    return [...rows.values()].map((row, at, all) => {
      row.files.sort((a, b) => String(a.name).localeCompare(String(b.name)));
      const size = row.files.reduce((sum, f) => sum + (Number(f.size) || 0), 0), date = row.files.map((f) => f.date || "").sort().pop() || "";
      return Object.assign(row, { size, date }, HfRows.told(row, all.filter((one) => one.quant === row.quant)));
    });
  }

  static told(row, group) {
    if (group.length < 2) return { twin: "", id: row.quant };
    const { path } = row.files[0], words = QuantFile.apart(group.map((one) => one.file.title))[group.indexOf(row)];
    const folder = group.some((one) => one !== row && one.file.key === row.file.key) ? path.split("/").slice(0, -1).join("/") : "";
    return { twin: [words, folder].filter(Boolean).join(" · "), id: path };
  }

  /** The rows an address asks for (issue #268): the quant's, whatever its case; of them the one that is the file it names, by any of its parts, and all of
   *  them where it names none of theirs — a copy renamed on the machine is a file of no repository. */
  static asked(rows, quant, name) {
    const said = String(quant).toUpperCase(), { key } = new QuantFile(name);
    const own = rows.filter((row) => row.quant.toUpperCase() === said), named = own.filter((row) => row.file.key === key);
    return named.length ? named : own;
  }
}
