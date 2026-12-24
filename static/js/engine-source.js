// Where a version of an engine came from, as an address a person can open (issue #760). A scout says it as the plan of the install did: a repository, an archive or
// packages of PyPI. An archive of GitHub is shown by its repository: a press on the link opens a page, and brings no gigabyte. None is drawn for what is no address of
// the web: the page invents no scheme.
export class EngineSource {
  static REPOSITORY = /^https?:\/\/github\.com\/[^/]+\/[^/]+(?=\/)/i;

  /** `{ url, words }` of what a machine says of a version, or null. */
  static of(said) {
    if (said?.git) return EngineSource.at(said.git.url.replace(/\.git$/, ""));
    if (said?.archive) return EngineSource.at(EngineSource.REPOSITORY.exec(said.archive.url)?.[0] ?? said.archive.url);
    const [name] = /^[\w.-]+/.exec(said?.pip?.packages?.[0] ?? "") || [];
    return name ? EngineSource.at(`https://pypi.org/project/${name}`) : null;
  }

  static at(url) { return /^https?:\/\//i.test(url ?? "") ? { url, words: url.replace(/^https?:\/\//i, "") } : null; }
}
