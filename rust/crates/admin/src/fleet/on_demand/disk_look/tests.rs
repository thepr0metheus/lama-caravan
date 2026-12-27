use super::*;
use crate::tests::{HandClock, TestApp, TestFolder};
use std::sync::Arc;

fn controller(name: &str) -> (TestFolder, Arc<HandClock>, Arc<App>) {
    let folder = TestFolder::new(&format!("disk-look-{name}"));
    let clock = HandClock::at(1_000);
    let app = TestApp::with_clock(&folder.path, &[], clock.clone());
    (folder, clock, app)
}

/// A disk that does not answer: whoever asks goes on, and it is asked nothing more. What it said at last is told once, to whoever asks the same.
#[test]
fn a_look_a_disk_does_not_answer_holds_nobody_up_and_is_the_only_one() {
    let (_folder, clock, app) = controller("hangs");
    let looks: DiskLook<u32> = DiskLook { patience: Duration::from_millis(20), ..DiskLook::default() };
    let (disk, answers) = mpsc::channel::<()>();
    let hung = move |_: &App| {
        answers.recv_timeout(Duration::from_secs(60)).unwrap();
        1
    };
    let never = |_: &App| -> u32 { panic!("a second look at a disk that has yet to answer the first") };
    assert_eq!(looks.take(&app, "one", hung), Looked::UnderWay(1_000.0));
    clock.pass(7);
    assert_eq!(looks.take(&app, "one", never), Looked::UnderWay(1_000.0));
    assert_eq!(looks.take(&app, "two", never), Looked::UnderWay(1_000.0));
    disk.send(()).unwrap();
    let until = std::time::Instant::now() + Duration::from_secs(60);
    let seen = loop {
        match looks.take(&app, "one", never) {
            Looked::UnderWay(_) => assert!(std::time::Instant::now() < until, "the disk answered"),
            seen => break seen,
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(seen, Looked::Seen(1));
}

/// What a look came to is no word on something else, nor on the same a while later; and one that broke off is no answer.
#[test]
fn a_look_answers_what_it_was_asked_and_for_a_moment() {
    let (_folder, _clock, app) = controller("answers");
    let looks: DiskLook<u32> = DiskLook::default();
    let after = |at: &str, when: f64| {
        looks.hangs(at, 900.0).send((1, when)).unwrap();
        looks.take(&app, "one", |_| 2)
    };
    assert_eq!(after("one", 995.0), Looked::Seen(1));
    assert_eq!(after("one", 994.0), Looked::Seen(2), "of six seconds ago");
    assert_eq!(after("two", 1_000.0), Looked::Seen(2), "of something else");
    drop(looks.hangs("one", 900.0));
    assert_eq!(looks.take(&app, "one", |_| 3), Looked::Seen(3), "the one before broke off");
    assert_eq!(looks.take(&app, "one", |_| -> u32 { panic!("this look breaks off") }), Looked::Broken);
    assert_eq!(looks.take(&app, "one", |_| 4), Looked::Seen(4));
}
