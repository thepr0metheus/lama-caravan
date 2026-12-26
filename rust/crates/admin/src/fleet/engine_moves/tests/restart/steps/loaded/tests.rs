//! A settings file loaded over the queue (#772). It says what ran on the day it was saved; the queue goes by what the machines said last.
use super::super::super::told::reported;
use super::*;
use crate::settings::SettingsBundle;

fn down() -> Value {
    json!({"running": false})
}

impl Yard {
    /// The settings of a day when the build was on engine ID `number` and its machine said `then` of it. Now it runs on E1, and its restart on E2 is at `phase`.
    fn with_a_file(name: &str, (number, then): (&str, Value), phase: &str) -> (Self, Value) {
        let yard = Yard::new(name);
        yard.put_on(NIGHT, number);
        heard(&yard, NIGHT, then);
        let file = SettingsBundle::of(&yard.app).export(false).unwrap();
        yard.stopped();
        yard.put_on(NIGHT, "E1");
        heard(&yard, NIGHT, ready(41, 95));
        yard.moved(&[NIGHT]);
        yard.phase(phase);
        (yard, file)
    }

    fn load(&self, file: &Value) {
        SettingsBundle::of(&self.app).apply(file, "").unwrap();
    }

    /// The builds whose process runs on `version`, and whose next start takes another.
    fn runs_on(&self, version: &str) -> Vec<String> {
        self.version(version)["runs"].as_array().unwrap().iter().map(|build| Coerce::text(build.get("cellId"))).collect()
    }
}

/// The restart waits on where the file has its build on the new version, whatever the build did on that day, and goes by the machine's next word.
#[test]
fn a_settings_file_says_nothing_of_what_runs_now() {
    // What the file says of the build; whether it runs now; whether its restart waits on till the machine answers, and what is ordered then.
    for (at, (file, runs, waits, ordered)) in [
        (("E2", down()), true, true, (1, 1)),
        (("E2", ready(77, 60)), true, true, (1, 1)),
        (("E2", down()), false, true, (0, 0)),
        (("E1", down()), true, false, (0, 0)),
    ]
    .into_iter()
    .enumerate()
    {
        for phase in ["queued", "draining"] {
            let why = format!("{phase}, {} in the file with {}, runs: {runs}", file.0, file.1);
            let (yard, file) = Yard::with_a_file(&format!("loaded-{at}-{phase}"), file.clone(), phase);
            yard.load(&file);
            assert_eq!(yard.runs_on("0.8.0").len(), usize::from(waits), "{why}: the table names the version it runs on");
            let mut machine = Machine::new();
            machine.online = false;
            for _ in 0..3 {
                for (engine, job) in yard.moves().jobs() {
                    yard.moves().step(&engine, &job, &mut BTreeMap::new(), &machine).unwrap();
                }
                yard.clock.pass(1);
            }
            assert_eq!((yard.moves().jobs().len(), machine.count()), (usize::from(waits), (0, 0)), "{why}");
            heard(&yard, NIGHT, if runs { ready(41, 95) } else { down() });
            assert_eq!(yard.to_the_end(&mut Machine::new()), ordered, "{why}");
            assert!(yard.told()["restarts"].is_null(), "{why}");
        }
    }
}

/// And the reason a build stayed on its version stays on the strip till the machine says that it stands, though a run of that day got ready on the new one.
#[test]
fn a_settings_file_does_not_take_a_refusal_off_the_strip() {
    for (at, then) in [down(), ready(77, 60)].into_iter().enumerate() {
        let (yard, file) = Yard::with_a_file(&format!("loaded-refusal-{at}"), ("E2", then), "queued");
        yard.moves().refused("sierra", &yard.job(), AppError::new("no file"), true).unwrap();
        yard.load(&file);
        assert_eq!(yard.told()["restarts"][0]["why"]["error"], "no file", "{at}");
        yard.stopped();
        assert!(yard.told()["restarts"].is_null(), "negative: its machine says that it stands, {at}");
    }
}

/// The file of the very same move, saved while both its builds waited. One was restarted since: it is in the queue no more, and the table does not call it a build
/// that runs on the version of before, as it calls the one that waits on.
#[test]
fn a_file_of_the_same_move_holds_the_build_that_waits_and_not_the_one_restarted_since() {
    let yard = Yard::new("loaded-same-move");
    let says = |day: i64| reported(&yard, vec![(NIGHT, ready(41, 95)), (DAY, ready(day, 96))]);
    says(51);
    yard.moved(&[NIGHT, DAY]);
    let file = SettingsBundle::of(&yard.app).export(false).unwrap();
    let jobs = || yard.moves().jobs().into_iter().map(|(_, job)| job.cell).collect::<Vec<_>>();
    assert_eq!((jobs(), yard.runs_on("0.8.0")), (vec![NIGHT.to_string(), DAY.to_string()], jobs()), "the condition");
    let restarted = yard.moves().jobs().pop().unwrap().1;
    yard.moves().advance("sierra", &restarted, None).unwrap();
    says(52);
    yard.load(&file);
    says(52);
    assert_eq!((jobs(), yard.runs_on("0.8.0")), (vec![NIGHT.to_string()], vec![NIGHT.to_string()]));
}

/// A file of this moment changes nothing, and the look at it says so, with a restart in the queue too.
#[test]
fn a_file_of_this_moment_is_the_same_as_what_stands() {
    let yard = Yard::new("loaded-same");
    reported(&yard, vec![(NIGHT, ready(41, 95)), (DAY, down())]);
    yard.moved(&[NIGHT]);
    let settings = SettingsBundle::of(&yard.app);
    let looked = settings.preview_import(&settings.export(false).unwrap()).unwrap();
    let row = looked["changes"].as_array().unwrap().iter().find(|row| row["name"] == "admin-state").unwrap();
    assert_eq!(row["action"], "same");
}
