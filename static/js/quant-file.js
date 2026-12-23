// A model's file by its name (issue #749): the one reading of which file it is, of what tells two files of one quant apart, and of its format.
// The quant step draws a bar a file. The machine calls a file by its folder («Q4_K_XL») and Hugging Face by the word in its name
// («UD-Q4_K_XL»), so a quant's name says nothing of whether two files are one: the file's own name does.

export class QuantFile {
  /** A file's ending: a dot and a word that begins with a letter («.gguf»). A model that is a folder has none («AWQ», «8.0bpw»). */
  static ENDING = /\.([a-z][a-z0-9]*)$/i;
  /** The tail a part of a split file carries before its ending: «-00001-of-00003». */
  static PART = /-(\d{5})-of-(\d{5})$/;

  /** @param path the file's path, in the library or in its repository. */
  constructor(path) {
    this.name = String(path ?? "").split("/").pop();
    const ending = QuantFile.ENDING.exec(this.name);
    const whole = ending ? this.name.slice(0, ending.index) : this.name;
    const part = QuantFile.PART.exec(whole);
    this.format = ending ? ending[1].toLowerCase() : "";
    this.part = part ? Number(part[1]) : 1;
    this.parts = part ? Number(part[2]) : 1;
    /** The name with neither the ending nor the part's number. */
    this.title = part ? whole.slice(0, part.index) : whole;
    /** Two paths of one key are one file, wherever they lie; two of one place, that file in one folder: its parts. */
    this.key = this.title.toLowerCase();
    this.place = String(path ?? "").slice(0, -this.name.length || undefined) + this.key;
  }

  /** What tells files of one quant apart, a phrase a title in their order: the words, split by «-», between those all the titles begin with and
   *  those all of them end with. "" for a title that is the shared words alone. */
  static apart(titles) {
    const words = titles.map((title) => title.split("-")), said = titles.map((title) => title.toLowerCase().split("-"));
    const least = Math.min(...said.map((one) => one.length)), shared = (at) => said.every((one) => one.at(at) === said[0].at(at));
    let head = 0, tail = 0;
    while (head < least && shared(head)) head += 1;
    while (tail < least - head && shared(-1 - tail)) tail += 1;
    return words.map((one) => one.slice(head, one.length - tail).join("-"));
  }
}
