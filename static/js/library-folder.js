// Where the library lies on a machine: asked of the operator, and looked at by the machine's scout before anything turns off (issue #119).
// The owner, 2026-11-15, on a Mac with no library: the box showed "/mnt/models" in grey, Next went on with the box empty, the last question
// showed "/mnt/models" as the path chosen, and only the refusal after it said there was no such folder. Now the box holds what the machine
// already knows, as a value; its placeholder is an example for the machine's system, or none; Next is off while the box is empty and says
// why; and the scout looks at the folder before the dialog lets it go — a folder that is not there keeps the box open, in words.
import { appPrompt } from "./dialogs.js";
import { t } from "./i18n.js";
import { api } from "./utils.js";

export class LibraryFolder {
  /** An example of where a share is mounted, by the system the machine's scout says (`node.platform`). A system this page has no example
   *  for gets none: a Linux path on a Mac read as the path chosen. */
  static EXAMPLES = { darwin: "/Volumes/…", linux: "/mnt/…" };

  /** The controller's way to the scout's look. */
  static LOOK = "/api/topology/client-llama/cache-library";

  static example(platform) {
    const said = String(platform || "");
    return Object.hasOwn(LibraryFolder.EXAMPLES, said) ? LibraryFolder.EXAMPLES[said] : "";
  }

  /** What the page says of the scout's look, and whether the operator goes on with that folder: `{state, lets, words}`. `answer` is the
   *  controller's `{ok, hostId, look}`, `error` what came instead. Not two answers but four: there; not there, or nothing a library can be
   *  (the box stays open); not answering in time (the same); and not looked at — a scout of before, or one that could not be asked — which
   *  says so and lets him go on, for the scout says the last word when the cache turns off. */
  static verdict(host, answer, error = null) {
    const notChecked = (words) => ({ state: "unchecked", lets: true, words: `${words} ${t("libraryLookLater")}` });
    if (error) return notChecked(t("libraryLookFailed", { words: String(error.message || error) }));
    const look = answer?.look;
    if (look === null) return notChecked(t("libraryLookOldScout", { host }));
    const state = String(look?.state || "");
    const refused = { missing: "libraryLookMissing", file: "libraryLookFile", relative: "libraryLookRelative", silent: "libraryLookSilent" };
    if (Object.hasOwn(refused, state)) return { state, lets: false, words: t(refused[state], { host }) };
    if (state !== "folder" || !Number.isInteger(look.models) || look.models < 0) return notChecked(t("libraryLookUnknown", { word: state || "—" }));
    const n = look.more === true ? `${look.models}+` : String(look.models);
    // Empty is what the whole folder said: a count that stopped at its bounds found none so far, which is not none.
    if (look.models === 0 && look.more !== true) return { state: "empty", lets: true, words: t("libraryLookEmpty", { host }) };
    if (look.marked !== true) return { state: "unmarked", lets: true, words: t("libraryLookUnmarked", { host, n }) };
    const name = String(look.name || "").trim();
    return { state: "library", lets: true, words: name ? t("libraryLookNamed", { host, n, name }) : t("libraryLookMarked", { host, n }) };
  }

  /** The scout's look at `path` on the machine `hostId`, as a verdict. */
  static async look(hostId, host, path) {
    try {
      const answer = await api(`${LibraryFolder.LOOK}?hostId=${encodeURIComponent(hostId)}&path=${encodeURIComponent(path)}`);
      return LibraryFolder.verdict(host, answer);
    } catch (error) {
      return LibraryFolder.verdict(host, null, error);
    }
  }

  /** The question where the library lies on the machine of `line` (a ModelCacheLine): the box holds the library its scout knows, as a value;
   *  its placeholder is an example for the machine's system, which Tab does not take; Next is off while the box is empty; and the scout looks
   *  at the folder before the dialog lets it go. Resolves `{path, seen}` — the path as typed, trimmed, and the verdict on it — or null when
   *  the operator stepped back. */
  static async ask(line, confirmLabel) {
    let seen = null;
    const typed = await appPrompt(t("modelCacheOffPrompt", { host: line.name }), {
      value: line.library, placeholder: LibraryFolder.example(line.platform), example: true, confirmLabel,
      needed: t("libraryPathNeeded"), checking: t("libraryLooking", { host: line.name }),
      check: async (value) => {
        seen = await LibraryFolder.look(line.id, line.name, value.trim());
        return { ok: seen.lets, words: seen.words };
      },
    });
    const path = String(typed ?? "").trim();
    return path && seen ? { path, seen } : null;
  }
}
