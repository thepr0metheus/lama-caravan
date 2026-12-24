// What a press on the strip of /engines or in one of its windows was answered with (issue #760): a refusal, the builds that did not go back. It is said while
// what the caravan says of the engine stays as it was: «wait for the end» has nothing to say once the end has come. After a refusal the page reads the engine
// again by itself, and that reading takes no answer away: it is the next news that does.
export class PressAnswer {
  /** `said`: `{error}` or `{skipped}`. */
  constructor(said) { Object.assign(this, said); this.fingerprint = null; }

  /** The page has read what it reads after the press; `ages`: the engine as it stands by that (EngineAges). */
  settle(ages) { this.fingerprint = ages?.fingerprint; return this; }

  stands(ages) { return !this.fingerprint || this.fingerprint === ages.fingerprint; }
}
