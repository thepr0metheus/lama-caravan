// Who looks at a page: what GET /api/auth/me says of the account, asked until the controller answers.
//
// The board, a machine's page, Routing, /models and /hf asked it once, as they opened, and one lost answer took an administrator for a viewer until the page was
// reloaded (issue #753). A refusal is no answer either: a busy controller says nothing of who looks. What a page draws until the answer comes is the page's own.
import { PollPace } from "./poll-pace.js";
import { api } from "./utils.js";

export class WhoLooks {
  // The beat of the pages that read again and again (polling.js LIVE_REFRESH_MS): after a failure the question waits twice as long, 3 s, then 6, 12, 24 and 30 s.
  static BEAT_MS = 1500;

  // How long one answer is waited for. The readings of the beat are given up after 4 s; this one is asked while the page opens, beside everything else it reads.
  static GIVE_UP_MS = 15_000;

  /** The controller's answer: `{ enabled, authenticated, user, role }`, `enabled` false where the caravan keeps no accounts. It comes once, and never as a failure. */
  static async answer(pace = new PollPace(WhoLooks.BEAT_MS)) {
    for (;;) {
      const me = await pace.poll(() => api("/api/auth/me", { signal: AbortSignal.timeout(WhoLooks.GIVE_UP_MS) })).catch(() => PollPace.SKIPPED);
      if (me !== PollPace.SKIPPED) return me;
      await new Promise((again) => { setTimeout(again, pace.delay()); });
    }
  }
}
