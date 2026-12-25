// Why a copy of a model stays on a machine: a sentence for each word a machine says it by (KeptCopies in the controller's and the scout's rules), with the models it is
// about. The line after a clearing and the refusal to leave a folder read the same sentences here. This module imports nothing: i18n.js reads it, and hands it the words.
export class CopyReasons {
  /** The refusal of a machine to leave a folder with such copies in it: by each word, the names of the models that stay for it. */
  static FOLDER_KEEPS = "modelFolderKeepsCopies";

  /** The sentence of each word, in the order they are read: the worst first. */
  static KEYS = { none: "modelCopiesNone", itself: "modelCopiesItself", other: "modelCopiesOther", written: "modelCopiesWritten", unknown: "modelCopiesUnknown" };

  /** The word `pair` as this page knows it. One it does not know tells it nothing of the library. */
  static word(pair) {
    return Object.hasOwn(CopyReasons.KEYS, pair) ? pair : "unknown";
  }

  /** The sentences for `names`, one for each word that has any; "" when none has. `t`: the page's words. */
  static said(names, t) {
    const told = Object.entries(CopyReasons.KEYS).filter(([word]) => names?.[word]);
    return told.map(([word, key]) => t(key, { models: names[word] })).join(" ");
  }
}
