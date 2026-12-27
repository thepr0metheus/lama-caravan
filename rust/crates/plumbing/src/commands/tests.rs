//! What becomes of the machine's tools when the program that asked them ends (issue #787).

#![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

/// The tools of one test: each leaves its number in a file of the test's folder.
struct Tools {
    folder: PathBuf,
    commands: Arc<SystemCommands>,
}

impl Tools {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("caravan-commands-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self { folder, commands: Arc::new(SystemCommands::default()) }
    }

    /// Asks a tool that runs for so many seconds, from a thread of its own.
    fn ask(&self, name: &str, seconds: f64, through: bool) -> JoinHandle<Result<Ran, NoAnswer>> {
        let line = format!("echo $$ > '{0}.new' && mv '{0}.new' '{0}' && exec sleep {seconds}", self.folder.join(name).display());
        let commands = Arc::clone(&self.commands);
        std::thread::spawn(move || {
            let (argv, long) = (["sh", "-c", line.as_str()], Duration::from_secs(300));
            if through { commands.run_through(&argv, long) } else { commands.run(&argv, long) }
        })
    }

    /// The number of that tool, once it runs.
    fn number(&self, name: &str) -> String {
        let since = Instant::now();
        while !self.folder.join(name).exists() {
            assert!(since.elapsed() < Duration::from_secs(30), "{name} did not start");
            std::thread::sleep(Duration::from_millis(5));
        }
        fs::read_to_string(self.folder.join(name)).unwrap().trim().to_string()
    }

    /// Whether the process of this number is there.
    fn lives(number: &str) -> bool {
        Command::new("sh").args(["-c", &format!("kill -0 {number}")]).stderr(Stdio::null()).status().unwrap().success()
    }

    /// The last word to them, and how long it took.
    fn end(&self) -> Duration {
        let since = Instant::now();
        self.commands.end();
        since.elapsed()
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).unwrap();
    }
}

/// An engine that hung on the question of its version stayed in the machine's memory for good: the scout, which ends it in 5 s, had gone. Its asker hears
/// nothing in the program's last moment, and none is asked any more: an answer that was cut would be taken for the machine's.
#[test]
fn the_end_of_the_program_leaves_no_question_to_a_tool_behind_it() {
    let tools = Tools::new("cut");
    let askers = [tools.ask("one", 60.0, false), tools.ask("two", 60.0, false)];
    let numbers = ["one", "two"].map(|name| tools.number(name));
    assert!(numbers.iter().all(|number| Tools::lives(number)));
    assert!(tools.end() < Duration::from_secs(1), "nobody waits for their minute");
    assert_eq!(numbers.each_ref().map(|number| Tools::lives(number)), [false, false]);
    let commands = Arc::clone(&tools.commands);
    let late = std::thread::spawn(move || drop(commands.question()));
    std::thread::sleep(Duration::from_millis(200));
    assert!(!late.is_finished(), "none is asked any more: the program would be gone before it cut that one");
    assert!(askers.iter().all(|asker| !asker.is_finished()), "and nobody hears an answer that no tool gave");
}

/// What starts a server of models is no question: it ends its work, and whoever waits for it hears so.
#[test]
fn what_is_run_through_is_not_cut() {
    let tools = Tools::new("through");
    let asker = tools.ask("starts", 1.0, true);
    let number = tools.number("starts");
    tools.end();
    assert!(Tools::lives(&number));
    assert_eq!(asker.join().unwrap().map(|ran| ran.code), Ok(Some(0)));
}

/// With no question under way there is nothing to wait for, however the questions before ended; and one the kernel does not let go is waited for a second.
#[test]
fn the_end_waits_for_the_questions_under_way_alone() {
    let tools = Tools::new("none");
    let commands = &tools.commands;
    assert_eq!(commands.run(&["true"], Duration::from_secs(30)).map(|ran| ran.code), Ok(Some(0)));
    assert_eq!(commands.run(&["no-such-tool-of-the-caravan"], Duration::from_secs(30)), Err(NoAnswer::NotFound));
    assert_eq!(commands.run(&["sleep", "30"], Duration::from_millis(40)), Err(NoAnswer::TimedOut));
    assert!(tools.end() < Duration::from_millis(500));
    let tools = Tools::new("held");
    let _held = tools.commands.question();
    let waited = tools.end();
    assert!((Duration::from_secs(1)..Duration::from_secs(5)).contains(&waited), "{waited:?}");
}
