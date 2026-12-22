// Which repository a model of the library answers by (issue #165).

import { t } from "./i18n.js";
import { LibraryPath } from "./library-path.js";

/**
 * The repository a model comes from, asked of the model's own files.
 *
 * A model is a folder, and its files are its builds. The library lays a download out as `<model>/<author>/<quant>/<file>`, so each build names
 * the repository of its own file (`LibraryPath.hfRepo`) — and one folder may hold builds of two authors: `Qwen3-Coder-Next-GGUF` kept unsloth's
 * `Q4_K_XL` beside Qwen's `Q4_K_M`. The page still had to write one repository under the model's name, and it wrote the first cell's that named
 * one: the header of the build running from Qwen's file read «unsloth/…», its 🤗 opened unsloth's page, and «Запущенные» named the very file
 * correctly by its path (issue #165, the owner over a screenshot: «почему справа одно имя, а слева другое»). One model, two sources, and the one
 * word was a guess.
 *
 * So the question is asked of the folder's files, and answered three ways: **one** repository — the model's own, and what the page writes;
 * **several** — the model is none of them, so the page says how many there are and who they are, and names none as «the» repository; **none** —
 * a model the library does not hold, a checkpoint of no author, a whisper size: nothing is invented, and the absence is what is said. The row
 * writes these words (`MachineModels.repoHtml`), the Model node the authors alone (`said`), and the 🤗 opens what the answer allows: the repository where there is
 * one, the model's name where there are several — which is how /hf lists every author's build (`LibraryPath.hfQuery(name)`, the models page's
 * model branch) — and nothing where neither is a name.
 *
 * A build is the narrower question and has one answer: the repository of its own file. Where the page shows a build — the quant picked, an
 * assembly's file — that is what it names (`named`, of a repository the board has already read off the cell's path).
 */
export class ModelSources {
  /** The repositories a model's files answer by, in the order their first build lies in the library. A file of no repository — a build straight
   *  in the library, a folder of the machine's own disk, a name that is no repository (`default`) — names none, and is not a source. */
  static of(paths) {
    return ModelSources.named((paths || []).map((path) => new LibraryPath(path).hfRepo()));
  }

  /** The same set of repositories named outright (a model the library does not list is named by what its cells' paths gave), without a path to
   *  read them off. Empty names and repeats are dropped, spaces around each are taken off: a source is a repository id or nothing. */
  static named(repos) {
    const seen = [];
    for (const repo of repos || []) {
      const one = String(repo ?? "").trim();
      if (one && !seen.includes(one)) seen.push(one);
    }
    return seen;
  }

  /** What the page writes under the model's name: its one repository; of several, how many they are and who (`2 sources: unsloth, Qwen`), since
   *  naming one of them would name the model by a build that is not the one shown; and "" where the model names no repository at all — which is
   *  also the answer for a page that has no set to ask (`words`, `full` and `hf` all read a set that isn't there as no source). */
  static words(sources) {
    const said = sources || [];
    if (said.length === 1) return said[0];
    if (said.length < 2) return "";
    return t("machineModelsSources", { n: said.length, names: said.map((repo) => ModelSources.author(repo)).join(", ") });
  }

  /** Who made the model's files, as the Model node says it (issue #747): each author once, the whole names in the hover. A repository of no
   *  author names nobody, and a model of such ones alone has no author to say: null. */
  static said(sources) {
    const authors = [...new Set((sources || []).filter((repo) => repo.includes("/")).map(ModelSources.author))];
    return authors.length ? { text: authors.join(", "), tip: ModelSources.full(sources), state: "known" } : null;
  }

  /** The repositories in full, for the hover of those words: the small print names authors, and an operator who wants the whole id of each finds
   *  it there, as the size column's hover lists every build by its author and quant (`MachineModels.sizesTitle`). */
  static full(sources) {
    return (sources || []).join(", ");
  }

  /** What /hf the model's 🤗 opens: its repository where it has one; the model's name where it has several — a search that lists every author's
   *  build, which says which there are instead of choosing between them; "" where the model names no repository, or where its folder's name is no
   *  thing /hf can be asked by (`LibraryPath.hfQuery`). */
  static hf(sources, name) {
    const said = sources || [];
    if (said.length === 1) return said[0];
    return said.length > 1 ? LibraryPath.hfQuery(name) : "";
  }

  /** The author a repository id names — the one part two builds of one model differ by, and the part the small print has room for. An id of no
   *  author is said whole. */
  static author(repo) {
    const at = String(repo ?? "").indexOf("/");
    return at > 0 ? String(repo).slice(0, at) : String(repo ?? "");
  }
}
