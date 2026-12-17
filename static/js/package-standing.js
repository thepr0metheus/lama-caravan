// How a machine stands with an engine's package (#229), as the controller says it on the machine's node (`enginePackages`, by the
// engine's id: rust/crates/admin/src/domain/engine_choices.rs EngineChoices::standings): the versions it holds whole, what its
// assemblies start on (`use`: chosen for the machine, the package's version, a chosen version the machine lost, none — the package's
// version not installed whole and no other chosen, so a start is refused (#424) —, or a stored choice that does not read) and the
// package's own version. A machine that holds no version whole is none of this: its node says nothing, and the page draws what its
// report says of before (llama.cpp's build line, PrismML's runtime). The one reading of that node on the page: the board's build chip,
// the standing of /engines' list and the machines' block of its card read it.
export class PackageStanding {
  /** The controller's words (EngineUse::word) and `unreadable`, which EngineChoices::standing says itself:
   *  scripts/test_js_package_standing.py holds the two lists equal. */
  static STATES = ["chosen", "pin", "missing", "none", "unreadable"];

  /** The standing of engine `engine`'s package on machine `node`; null where it holds no version of it whole. */
  static of(node, engine) {
    return PackageStanding.read(node?.enginePackages?.[engine]);
  }

  /** A standing as the controller says it (`{versions, use, pin}`, a route's answer as well as a node's); null for none. */
  static read(said) {
    if (!said || typeof said !== "object" || !Array.isArray(said.versions) || !said.versions.length) return null;
    return new PackageStanding(said);
  }

  constructor(said) {
    const use = said.use && typeof said.use === "object" ? said.use : {};
    this.versions = said.versions.map((one) => String(one));
    // A state the page does not know is not drawn as one it knows: what the machine starts on is then not known.
    this.state = PackageStanding.STATES.includes(use.state) ? use.state : "unreadable";
    this.version = String(use.version ?? "");
    this.chosen = String(use.chosen ?? "");
    this.pin = String(said.pin ?? "");
    this.why = String(use.why ?? "");
  }

  /** Whether the machine's assemblies start on a version of the package. */
  get inUse() {
    return this.state === "chosen" || this.state === "pin";
  }

  /** What the machine's assemblies start on, in words (`t` the page's words): the version and how it came to be in use, a chosen version
   *  the machine lost, none in use and what to do about it, or that it is not known and why. */
  words(t) {
    if (this.state === "chosen") return t("enginePackageInUse", { version: this.version, how: t("enginesVerInUseChosen") });
    if (this.state === "pin") return t("enginePackageInUse", { version: this.version, how: t("enginesVerInUsePin") });
    if (this.state === "missing") return t("enginesVerMissing", { version: this.chosen || "—" });
    if (this.state === "none") return t("enginesVerNone", { version: this.pin || "—" });
    return t("enginePackageUnreadable", { why: this.why || "—" });
  }
}
