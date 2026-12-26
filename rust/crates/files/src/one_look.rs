//! A look that one asker takes at a time, and what it saw, for the others to go by.
//!
//! On a disk that answers a look is over at once, and each asker waits for the one that goes on and takes its own after it. On one that does not, that was a
//! line: every request to the entry read the same file again behind the one before it, and the eighth waited eight times as long as the disk was silent
//! (issue #772). There one looks, and the others go by what was seen last.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What was seen last, and whether somebody looks now.
struct State<T> {
    last: Option<T>,
    looking: bool,
    /// The look that goes on has taken longer than an asker waits: whoever comes during it does not wait at all.
    slow: bool,
}

/// Looks at one thing, one at a time.
pub struct OneLook<T> {
    state: Mutex<State<T>>,
    over: Condvar,
}

impl<T> Default for OneLook<T> {
    fn default() -> Self {
        Self { state: Mutex::new(State { last: None, looking: false, slow: false }), over: Condvar::new() }
    }
}

/// The turn of the one who looks. It ends when this goes, a panic in the look included: nobody waits for a look that is not taken.
struct Turn<'a, T>(&'a OneLook<T>);

impl<T> Drop for Turn<'_, T> {
    fn drop(&mut self) {
        let mut state = self.0.locked();
        (state.looking, state.slow) = (false, false);
        drop(state);
        self.0.over.notify_all();
    }
}

impl<T: Clone> OneLook<T> {
    /// The asker's own look, after the one that goes on. `look` is given what was seen last, and no lock is held meanwhile.
    pub fn now(&self, look: impl FnOnce(Option<T>) -> T) -> T {
        let free = self.over.wait_while(self.locked(), |state| state.looking).unwrap_or_else(PoisonError::into_inner);
        self.taken(free, look)
    }

    /// The same for an asker that is not to wait for a disk: when the look of another takes longer than `PATIENCE`, it goes by what was seen last. Before
    /// the first look is over nothing has been seen, and that one is waited for.
    pub fn soon(&self, look: impl FnOnce(Option<T>) -> T) -> T {
        let waits = |state: &mut State<T>| state.looking && !state.slow;
        let waited = self.over.wait_timeout_while(self.locked(), Self::PATIENCE, waits);
        let (mut state, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if state.looking {
            state.slow = true;
            if let Some(last) = &state.last {
                return last.clone();
            }
        }
        let free = self.over.wait_while(state, |state| state.looking).unwrap_or_else(PoisonError::into_inner);
        self.taken(free, look)
    }

    fn taken(&self, mut free: MutexGuard<'_, State<T>>, look: impl FnOnce(Option<T>) -> T) -> T {
        free.looking = true;
        let last = free.last.clone();
        drop(free);
        let turn = Turn(self);
        let seen = look(last);
        self.locked().last = Some(seen.clone());
        drop(turn);
        seen
    }
}

impl<T> OneLook<T> {
    /// How long an asker waits for the look of another: many times what a look takes on a disk that answers.
    const PATIENCE: Duration = Duration::from_millis(250);

    /// What was seen last, for a test to look at.
    #[cfg(test)]
    pub fn last(&self) -> Option<T>
    where
        T: Clone,
    {
        self.locked().last.clone()
    }

    fn locked(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    /// Looks that count: each sees one more than the last.
    fn next(last: Option<u32>) -> u32 {
        last.unwrap_or(0) + 1
    }

    /// `asked` while a look that sees 100 goes on, and whether it was still going on when the answer came.
    fn during_a_look(looks: &OneLook<u32>, asked: impl Fn() -> u32 + Sync) -> (u32, bool) {
        let ((began, begun), (end, ended)) = (mpsc::channel(), mpsc::channel::<()>());
        std::thread::scope(|scope| {
            let long = scope.spawn(move || {
                looks.now(|_| {
                    began.send(()).unwrap();
                    ended.recv_timeout(Duration::from_secs(3)).unwrap_err();
                    100
                })
            });
            begun.recv().unwrap();
            let said = asked();
            let goes_on = !long.is_finished();
            drop(end);
            assert_eq!(long.join().unwrap(), 100);
            (said, goes_on)
        })
    }

    #[test]
    fn whoever_comes_during_a_long_look_goes_by_the_last_one_and_the_next_look_is_new() {
        let looks = OneLook::default();
        assert_eq!((looks.soon(next), looks.now(next)), (1, 2));
        assert_eq!(during_a_look(&looks, || looks.soon(next)), (2, true));
        assert_eq!(looks.soon(next), 101, "over, it is what the next one starts from");
    }

    /// The patience is one asker's: those who come after it do not wait again.
    #[test]
    fn a_look_that_has_proved_long_is_waited_for_by_nobody() {
        let looks = OneLook::default();
        looks.now(next);
        let (said, goes_on) = during_a_look(&looks, || {
            looks.soon(next);
            let began = Instant::now();
            let said: u32 = (0..20).map(|_| looks.soon(next)).sum();
            assert!(began.elapsed() < OneLook::<u32>::PATIENCE * 4, "twenty askers, one after another: {:?}", began.elapsed());
            said
        });
        assert_eq!((said, goes_on), (20, true));
    }

    #[test]
    fn a_first_look_and_an_exact_one_are_waited_for() {
        let looks = OneLook::default();
        assert_eq!(during_a_look(&looks, || looks.soon(next)), (101, false), "nothing was seen before it");
        assert_eq!(during_a_look(&looks, || looks.now(next)), (101, false), "asked for what the thing is now");
    }

    #[test]
    fn a_look_that_panics_ends_its_turn() {
        let looks = OneLook::default();
        looks.now(next);
        let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| looks.now(|_| panic!("a look that breaks off"))));
        assert!(broke.is_err());
        assert_eq!((looks.soon(next), looks.now(next)), (2, 3));
    }
}
