// Which of our copies is which file of a repository (issue #772). A repository may keep two files of one name in two folders, `distilled/unet.gguf`
// beside `full/unet.gguf`. The library had one place for both: the second download wrote over the first, and one copy on the disk stood for the two.
// The listing's row of such a file says a folder of its own (`variant`, the controller's word: rust/crates/admin/src/models/hf/namesakes.rs), empty for
// the one at the repository's root and for one whose folder is called by its quant or `default`: every file of the name landed there before, so that folder
// tells none of them. A copy of that name is told by what a check read in it, by where it lies, by its size — never by its name alone.
export class HfCopies {
  /** Whether the repository has more than one file of this one's name. */
  static shares(file) { return file.variant !== undefined; }

  /** What the page and a check call a file by: its name, or its path in the repository where the name is not its own. */
  static key(file) { return HfCopies.shares(file) ? file.path : file.name; }

  /** Which of `files`, the files of its name, a copy {folder, size, sha256} is: {files, sure}. Several that are sure are one content under several paths;
   *  unsure, it is one of them or an older build of one, and no row may say that it is here. The controller's half is Namesakes::origin: both run the one
   *  table of cases, contract/hf_namesakes.json. */
  static origin(files, copy) {
    const contents = [];
    for (const file of files) {
      const same = contents.find((one) => file.oid && one.some((other) => other.oid === file.oid));
      if (same) same.push(file);
      else contents.push([file]);
    }
    const having = (wanted) => contents.filter((same) => same.some(wanted));
    const bySize = having((file) => Number(copy.size) > 0 && Number(file.size) === Number(copy.size));
    const told = [contents, having((file) => copy.sha256 && file.oid === copy.sha256), having((file) => copy.folder && file.variant === copy.folder), bySize]
      .find((found) => found.length === 1);
    return told ? { files: told[0], sure: true } : { files: (bySize.length ? bySize : contents).flat(), sure: false };
  }

  /** The copies of `file` among `copies` {path, size, mtime, sha256} of its name, as {copies, sure}; null for none. `files` are the repository's. A copy
   *  that is surely this file goes before the ones that may be. */
  static of(file, files, copies) {
    if (!copies.length) return null;
    if (!HfCopies.shares(file)) return { copies, sure: true };
    const namesakes = files.filter((other) => other.name === file.name);
    const told = copies.map((copy) => ({ copy, ...HfCopies.origin(namesakes, { ...copy, folder: String(copy.path).split("/").at(-2) || "" }) }))
      .filter((one) => one.files.includes(file));
    const sure = told.filter((one) => one.sure), found = sure.length ? sure : told;
    return found.length ? { copies: found.map((one) => one.copy), sure: sure.length > 0 } : null;
  }

  /** The copy of them a row is held against Hugging Face's by: the one in the file's own folder, else the newest. */
  static shown(file, copies) {
    const own = copies.find((copy) => file.variant && String(copy.path).split("/").at(-2) === file.variant);
    return own || copies.reduce((newest, copy) => ((Number(copy.mtime) || 0) > (Number(newest.mtime) || 0) ? copy : newest));
  }
}
