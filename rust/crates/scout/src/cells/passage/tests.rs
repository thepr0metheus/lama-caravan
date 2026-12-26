//! Passages between two connections of the test's own, on the machine's clock: what ends one, and what does not (issue #781).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::tests::{HandClock, Soon};
use net::Closing;
use os::clock::SystemClock;
use std::net::TcpListener;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Longer than a test waits: what must not come by itself.
const NEVER: f64 = 600.0;
const MIB: usize = 1 << 20;

/// Two ends of one connection. A read of either that gets nothing for twenty seconds fails: what never comes stops its own test, and does not
/// hold the others.
fn pair() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let far = listener.accept().unwrap().0;
    for end in [&near, &far] {
        end.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    }
    (near, far)
}

/// A passage under way, with the far ends of both its connections in the test's hand.
struct Way {
    asker: TcpStream,
    cell: TcpStream,
    passing: JoinHandle<()>,
}

impl Way {
    /// A passage of this patience.
    fn of(patience: Patience) -> Self {
        Self::by(Arc::new(SystemClock::new()), patience)
    }

    /// The same on a clock of the test's.
    fn by(clock: Arc<dyn Clock>, patience: Patience) -> Self {
        Self::between(pair(), pair(), Vec::new(), clock, patience)
    }

    /// The same over connections the test has made, with `held` of the request read already; answered and closed as the scout's server does it.
    fn between(
        (asker, near_asker): (TcpStream, TcpStream),
        (near_cell, cell): (TcpStream, TcpStream),
        held: Vec<u8>,
        clock: Arc<dyn Clock>,
        patience: Patience,
    ) -> Self {
        let passing = std::thread::spawn(move || {
            Passage::between(&near_asker, &near_cell, held, clock.as_ref(), patience).run();
            drop(near_cell);
            Closing::of(&near_asker);
        });
        Self { asker, cell, passing }
    }

    fn ends(&self, why: &str) {
        Soon::until(why, || self.passing.is_finished());
    }

    /// What `side` takes until it takes nothing for a while: all the room there is on its way.
    fn filled(mut side: &TcpStream, most: usize) -> usize {
        side.set_write_timeout(Some(Duration::from_millis(400))).unwrap();
        let (chunk, mut taken) = (vec![7u8; MIB], 0);
        while taken < most {
            match side.write(&chunk) {
                Ok(count) => taken += count,
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => break,
                Err(error) => panic!("the way broke after {taken} bytes: {error}"),
            }
        }
        taken
    }

    fn rests(seconds: f64) {
        std::thread::sleep(Duration::from_secs_f64(seconds));
    }
}

#[test]
fn an_asker_that_left_a_silent_cell_ends_the_passage() {
    let mut way = Way::of(Patience { grace: 0.2, ..Patience::USUAL });
    way.asker.write_all(b"are you there?").unwrap();
    let mut asked = [0u8; 14];
    way.cell.read_exact(&mut asked).unwrap();
    drop(std::mem::replace(&mut way.asker, pair().0));
    assert_eq!(way.cell.read(&mut asked).unwrap(), 0, "the cell hears the end");
    way.ends("the end of a passage nobody waits for");
    Soon::until("the cell's connection is closed whole", || way.cell.write_all(b"an answer to nobody").is_err());
}

#[test]
fn an_asker_that_is_there_is_waited_for_however_long_both_are_silent() {
    let mut way = Way::of(Patience { grace: 0.05, unheard: 0.05, ..Patience::USUAL });
    way.asker.write_all(b"a long request").unwrap();
    Way::rests(0.6);
    assert!(!way.passing.is_finished(), "twelve graces of silence end nothing while the asker is there");
    let mut heard = [0u8; 14];
    way.cell.read_exact(&mut heard).unwrap();
    way.cell.write_all(b"at last").unwrap();
    Way::rests(0.3);
    // A live talk goes on both ways after a silence, as it did before it.
    way.asker.write_all(b"one word more..").unwrap();
    way.cell.read_exact(&mut heard).unwrap();
    way.cell.write_all(b", and the end").unwrap();
    way.cell.shutdown(Shutdown::Write).unwrap();
    let mut answer = String::new();
    way.asker.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "at last, and the end");
    way.ends("the end of an answered passage");
}

#[test]
fn an_asker_that_left_in_the_middle_of_a_long_request_is_heard_over_a_cell_that_takes_none_of_it() {
    let mut way = Way::of(Patience { grace: 0.2, unheard: NEVER, ..Patience::USUAL });
    // Far more than the sockets on the way hold, and the cell reads not a byte.
    way.asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    way.asker.write_all(&vec![7u8; 48 * MIB]).unwrap();
    assert!(!way.passing.is_finished());
    drop(std::mem::replace(&mut way.asker, pair().0));
    way.ends("the end of a passage whose cell stands on the request");
}

#[test]
fn a_cell_that_takes_a_long_request_late_gets_all_of_it() {
    let mut way = Way::of(Patience { grace: 0.2, unheard: NEVER, held: 2 * MIB });
    let sent: Vec<u8> = (0..24 * MIB).map(|at| (at % 251) as u8).collect();
    let (whole, mut asker) = (sent.clone(), way.asker.try_clone().unwrap());
    let sending = std::thread::spawn(move || asker.write_all(&whole).unwrap());
    Way::rests(0.3);
    let mut got = vec![0u8; sent.len()];
    way.cell.read_exact(&mut got).unwrap();
    sending.join().unwrap();
    assert!(got == sent, "every byte, in its order, through a hold smaller than the request");
    way.cell.write_all(b"done").unwrap();
    way.cell.shutdown(Shutdown::Write).unwrap();
    let mut answer = String::new();
    way.asker.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "done");
}

#[test]
fn the_room_of_a_request_is_given_back_once_the_cell_has_taken_it() {
    let ((asker, near_asker), (near_cell, mut cell)) = (pair(), pair());
    for near in [&near_asker, &near_cell] {
        near.set_nonblocking(true).unwrap();
    }
    let clock = SystemClock::new();
    let mut passage = Passage::between(&near_asker, &near_cell, vec![7u8; 8 * MIB], &clock, Patience::USUAL);
    let taking = std::thread::spawn(move || cell.read_exact(&mut vec![0u8; 8 * MIB]).map(|()| cell));
    let mut chunk = vec![0u8; Passage::CHUNK];
    while !passage.to_cell.is_empty() {
        assert!(passage.to_cell.capacity() >= 8 * MIB, "negative: it is held while the cell takes it");
        passage.turn(&mut chunk).unwrap();
    }
    assert_eq!(passage.to_cell.capacity(), 0, "the answer may take an hour yet");
    assert!(passage.goes_on(), "and the asker waits for it");
    drop((taking.join().unwrap().unwrap(), asker));
}

/// The owner's Mac and a machine of the fleet have a few gigabytes to spare: a fast cell and a slow page must not fill them.
#[test]
fn an_answer_is_read_no_faster_than_its_asker_takes_it() {
    let mut way = Way::of(Patience { grace: 0.2, ..Patience::USUAL });
    let most = 192 * MIB;
    let sent = Way::filled(&way.cell, most);
    assert!(sent < most / 2, "the cell stands once the sockets on the way are full, not after {} MiB", sent / MIB);
    way.cell.shutdown(Shutdown::Write).unwrap();
    let mut taken = Vec::new();
    way.asker.read_to_end(&mut taken).unwrap();
    assert_eq!(taken.len(), sent, "and what it said before its end comes whole");
    way.ends("the end of an answered passage");
}

#[test]
fn an_asker_that_left_is_heard_while_neither_side_takes_a_byte() {
    for leaves in [
        // Gone whole, over an answer it has not read.
        (|asker| drop(asker)) as fn(TcpStream),
        // It said its end, and reads nothing: nobody can tell it from the first until it takes a byte.
        |asker| {
            asker.shutdown(Shutdown::Write).unwrap();
            // Its connection stays open past the test's look.
            drop(std::thread::spawn(move || {
                Way::rests(30.0);
                drop(asker);
            }));
        },
    ] {
        let mut way = Way::of(Patience { grace: 0.2, unheard: NEVER, ..Patience::USUAL });
        assert!(Way::filled(&way.cell, 192 * MIB) > 0, "the cell stands on its answer");
        way.asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
        way.asker.write_all(&vec![7u8; 48 * MIB]).unwrap();
        leaves(std::mem::replace(&mut way.asker, pair().0));
        way.ends("the end of a passage that stands on both sides");
    }
}

#[test]
fn an_asker_that_said_its_end_is_answered_for_as_long_as_it_takes_the_answer() {
    let clock = HandClock::at(1_000);
    let mut way = Way::by(Arc::clone(&clock) as Arc<dyn Clock>, Patience { grace: 0.5, ..Patience::USUAL });
    way.asker.write_all(b"that is all").unwrap();
    way.asker.shutdown(Shutdown::Write).unwrap();
    let mut heard = String::new();
    way.cell.read_to_string(&mut heard).unwrap();
    assert_eq!(heard, "that is all");
    // Four words, each within the grace after the one before, and all of them well past it. The clock stands but for this: a machine with no
    // time for the test makes none of them late.
    for word in ["one ", "two ", "three ", "four"] {
        clock.sleep(Duration::from_millis(400));
        way.cell.write_all(word.as_bytes()).unwrap();
        let mut taken = vec![0u8; word.len()];
        way.asker.read_exact(&mut taken).unwrap();
        assert_eq!(taken, word.as_bytes());
    }
    assert!(!way.passing.is_finished(), "it took the last word just now");
    way.cell.shutdown(Shutdown::Write).unwrap();
    way.ends("the end of an answered passage");
}

#[test]
fn a_stream_ends_at_its_next_word_once_its_asker_left() {
    let mut way = Way::of(Patience { grace: NEVER, ..Patience::USUAL });
    way.cell.write_all(b"word ").unwrap();
    way.asker.read_exact(&mut [0u8; 5]).unwrap();
    drop(std::mem::replace(&mut way.asker, pair().0));
    let mut cell = way.cell.try_clone().unwrap();
    Soon::until("the cell hears that nobody listens", || cell.write_all(b"word ").is_err());
    way.ends("the end of a stream nobody listens to");
}

#[test]
fn a_cell_that_answers_without_the_request_and_leaves_is_heard() {
    let mut way = Way::of(Patience { grace: 0.2, ..Patience::USUAL });
    way.cell.write_all(b"HTTP/1.1 413 Payload Too Large\r\n\r\n").unwrap();
    // Most of the request is on its way when the cell leaves over it.
    way.asker.write_all(&vec![7u8; 4 * MIB]).unwrap();
    way.cell.read_exact(&mut [0u8; 16]).unwrap();
    drop(std::mem::replace(&mut way.cell, pair().0));
    let mut answer = String::new();
    way.asker.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "HTTP/1.1 413 Payload Too Large\r\n\r\n");
    drop(std::mem::replace(&mut way.asker, pair().0));
    way.ends("the end of a refused request");
}

/// Its way in is closed before it has said a word: the request is over, and the answer is not.
#[test]
fn a_cell_that_takes_no_more_is_heard_to_the_end_of_its_answer() {
    let (near_cell, cell) = pair();
    // Every write to it fails from now on, as to a cell that broke over the request.
    near_cell.shutdown(Shutdown::Write).unwrap();
    let mut way = Way::between(pair(), (near_cell, cell), vec![7u8; 1024], Arc::new(SystemClock::new()), Patience::USUAL);
    Way::rests(0.3);
    assert!(!way.passing.is_finished(), "the cell may answer yet");
    way.cell.write_all(b"HTTP/1.1 413 Payload Too Large\r\n\r\n").unwrap();
    way.cell.shutdown(Shutdown::Write).unwrap();
    let mut answer = String::new();
    way.asker.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "HTTP/1.1 413 Payload Too Large\r\n\r\n");
    way.ends("the end of an answered passage");
}

/// It refuses a request it takes none of, and its connection stays open.
#[test]
fn a_cell_that_answers_over_a_request_it_does_not_take_is_heard_while_it_stays() {
    const REFUSAL: &[u8] = b"HTTP/1.1 413 Payload Too Large\r\n\r\n";
    let mut way = Way::of(Patience { grace: NEVER, unheard: NEVER, ..Patience::USUAL });
    way.asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    way.asker.write_all(&vec![7u8; 48 * MIB]).unwrap();
    way.cell.write_all(REFUSAL).unwrap();
    let mut answer = vec![0u8; REFUSAL.len()];
    way.asker.read_exact(&mut answer).unwrap();
    assert_eq!(answer, REFUSAL);
    assert!(!way.passing.is_finished(), "it may say more");
}

#[test]
fn the_end_of_a_request_is_said_after_its_last_bytes_however_late_they_are_taken() {
    let mut way = Way::of(Patience { grace: NEVER, ..Patience::USUAL });
    way.asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    way.asker.write_all(&vec![7u8; 24 * MIB]).unwrap();
    way.asker.shutdown(Shutdown::Write).unwrap();
    // The end is seen here long before the cell takes the first byte.
    Way::rests(0.3);
    let mut taken = Vec::new();
    way.cell.read_to_end(&mut taken).unwrap();
    assert_eq!(taken.len(), 24 * MIB, "and then the end");
    way.cell.write_all(b"done").unwrap();
    way.cell.shutdown(Shutdown::Write).unwrap();
    let mut answer = String::new();
    way.asker.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "done");
}

/// The grace is for what the asker takes. What the cell takes of the request says nothing of whether anybody waits for the answer.
#[test]
fn a_cell_that_takes_the_rest_of_a_request_does_not_keep_an_asker_that_left() {
    const LONG: usize = 48 * MIB;
    let clock = HandClock::at(1_000);
    let mut way = Way::by(Arc::clone(&clock) as Arc<dyn Clock>, Patience { grace: 0.5, ..Patience::USUAL });
    way.asker.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    way.asker.write_all(&vec![7u8; LONG]).unwrap();
    drop(std::mem::replace(&mut way.asker, pair().0));
    // Its end is seen here while the cell takes nothing yet.
    Way::rests(0.3);
    let (mut taken, mut chunk) = (0, vec![0u8; MIB]);
    // A tenth of a second for each piece: the grace is over after some of them, and the whole would take ten graces. What a cell takes in one go is handed
    // on in one go, so between two pieces the way has a moment to fill up.
    while let Ok(count @ 1..) = way.cell.read(&mut chunk) {
        taken += count;
        clock.sleep(Duration::from_millis(100 * count as u64 / MIB as u64));
        Way::rests(0.005);
    }
    assert!(taken < LONG, "the cell was let take all of it, for nobody");
    way.ends("the end of a passage nobody waits for");
}

/// Nothing moves, so nothing is done: the wait is the system's.
#[test]
fn a_silent_passage_spends_no_processor() {
    let ((asker, near_asker), (near_cell, cell)) = (pair(), pair());
    let clock = SystemClock::new();
    let passage = Passage::between(&near_asker, &near_cell, Vec::new(), &clock, Patience { grace: 0.05, ..Patience::USUAL });
    let leaving = std::thread::spawn(move || {
        Way::rests(1.0);
        drop(asker);
    });
    let before = clock.thread_cpu().unwrap();
    passage.run();
    let spent = clock.thread_cpu().unwrap() - before;
    assert!(spent < 0.02, "a second of silence took {spent} s of the processor");
    leaving.join().unwrap();
    drop(cell);
}

/// A request past what is held here: the asker cannot be read on, so its end cannot be seen.
#[test]
fn an_asker_past_the_hold_is_let_go_once_nothing_moved_for_long_enough() {
    let clock = HandClock::at(1_000);
    let patience = Patience { grace: NEVER, held: 64 << 10, unheard: 1.0 };
    let mut way = Way::by(Arc::clone(&clock) as Arc<dyn Clock>, patience);
    let mut sent = Way::filled(&way.asker, 192 * MIB);
    assert!(sent < 96 * MIB, "no more is held than was said: {} MiB went", sent / MIB);
    // The cell takes all that was sent, and nothing more, again and again, for longer than it may take nothing: a byte that moves is a passage
    // that goes on. The clock stands but for this: a machine with no time for the test makes no step longer.
    for _ in 0..4 {
        clock.sleep(Duration::from_millis(700));
        way.cell.read_exact(&mut vec![0u8; sent]).unwrap();
        sent = Way::filled(&way.asker, 192 * MIB);
        assert!(!way.passing.is_finished(), "a cell that takes the request, slowly though it does, is waited for");
    }
    // Its way is full to the last byte, so its end stands behind what is not read.
    while Way::filled(&way.asker, MIB) > 0 {}
    drop(std::mem::replace(&mut way.asker, pair().0));
    Way::rests(0.3);
    assert!(!way.passing.is_finished(), "negative: nobody sees that it left");
    clock.pass(1);
    way.ends("the end of a passage whose asker cannot be heard");
}
