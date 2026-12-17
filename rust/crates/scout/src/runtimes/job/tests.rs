use super::*;
use os::clock::SystemClock;

fn job() -> BackgroundJob {
    BackgroundJob::new("test-job", "busy", Arc::new(SystemClock::new()))
}

fn done(job: &BackgroundJob) -> Value {
    for _ in 0..200 {
        if job.status().get("done") == Some(&json!(true)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    job.status()
}

#[test]
fn colours_go_and_an_erase_line_stays() {
    assert_eq!(BackgroundJob::without_colours("\u{1b}[31mred\u{1b}[0m and \u{1b}[2Kerased"), "red and \u{1b}[2Kerased");
    assert_eq!(BackgroundJob::without_colours("plain"), "plain");
    assert_eq!(BackgroundJob::without_colours("\u{1b}["), "\u{1b}[");
}

#[test]
fn a_job_says_what_it_printed_and_how_it_ended_and_refuses_a_second() {
    let job = job();
    let argv = ["sh", "-c", "echo one; sleep 0.3; echo two >&2; exit 3"].map(str::to_string).to_vec();
    let environment: BTreeMap<String, String> = std::env::vars().collect();
    let started = job.start(argv.clone(), "tag", environment.clone()).unwrap();
    assert_eq!(started.get("running"), Some(&json!(true)));
    assert_eq!(job.running_tag().as_deref(), Some("tag"));
    assert_eq!(job.start(argv, "tag", environment).err().map(|error| error.status), Some(409));
    let status = done(&job);
    assert_eq!(status.get("rc"), Some(&json!(3)));
    assert_eq!(status.get("lines"), Some(&json!(["one", "two"])));
    assert_eq!(job.status_slim().get("lastLine"), Some(&json!("two")));
    assert_eq!(job.running_tag(), None, "a job that ended runs no more");
}

#[test]
fn a_command_ended_by_a_signal_says_the_signal_as_a_negative_code_and_the_start_its_moment() {
    let job = BackgroundJob::new("test-job", "busy", crate::tests::HandClock::at(1_795_000_000));
    job.start(["sh", "-c", "kill -9 $$"].map(str::to_string).to_vec(), "killed", std::env::vars().collect()).unwrap();
    let status = done(&job);
    assert_eq!((status.get("rc"), status.get("startedAt")), (Some(&json!(-9)), Some(&json!(1_795_000_000))), "{status}");
}

#[test]
fn a_command_that_cannot_start_says_so() {
    let job = job();
    job.start(vec!["/no/such/program".to_string()], "t", BTreeMap::new()).unwrap();
    let status = done(&job);
    assert_eq!(status.get("rc"), Some(&json!(-1)));
    assert!(status.get("error").and_then(Value::as_str).is_some_and(|words| !words.is_empty()));
}

/// Words of its own, a command in a folder, and an end of its own words.
struct Steps {
    folder: std::path::PathBuf,
}

impl JobWork for Steps {
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd {
        out.say("first, the folder");
        let environment: BTreeMap<String, String> = std::env::vars().collect();
        match out.run(&["sh".to_string(), "-c".to_string(), "pwd".to_string()], Some(&self.folder), &environment) {
            Ok(0) => JobEnd::failed(7, "the second step is not there"),
            Ok(rc) => JobEnd::ran(rc),
            Err(error) => JobEnd::failed(-1, error.to_string()),
        }
    }
}

#[test]
fn a_work_of_steps_says_its_own_words_runs_in_its_folder_and_ends_with_its_own_code() {
    let folder = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let job = job();
    job.start_work(Box::new(Steps { folder: folder.clone() }), "steps").unwrap();
    let status = done(&job);
    assert_eq!(status.get("lines"), Some(&json!(["first, the folder", folder.display().to_string()])));
    assert_eq!((status.get("rc"), status.get("error")), (Some(&json!(7)), Some(&json!("the second step is not there"))));
}

#[test]
fn a_reader_reads_on_from_where_it_stood_and_is_told_what_the_ring_let_go() {
    let job = job();
    let argv = ["sh", "-c", "i=0; while [ $i -lt 650 ]; do echo line$i; i=$((i+1)); done"].map(str::to_string).to_vec();
    job.start(argv, "many", std::env::vars().collect()).unwrap();
    done(&job);
    // 650 lines: the ring let 100 go at its 501st line twice, and keeps lines 200 to 649.
    let from_start = job.status_since(0);
    assert_eq!((from_start.get("next"), from_start.get("dropped")), (Some(&json!(650)), Some(&json!(200))));
    assert_eq!(from_start.get("lines").and_then(Value::as_array).map(Vec::len), Some(450));
    assert_eq!(from_start.pointer("/lines/0"), Some(&json!("line200")), "the oldest kept comes first");
    assert_eq!(job.status_since(150).get("dropped"), Some(&json!(50)), "what fell out past where it stood");
    let on = job.status_since(640);
    assert_eq!(on.get("lines"), Some(&json!((640..650).map(|n| format!("line{n}")).collect::<Vec<_>>())));
    assert_eq!(on.get("dropped"), Some(&json!(0)), "nothing was missed past where it stood");
    let caught_up = job.status_since(650);
    assert_eq!((caught_up.get("lines"), caught_up.get("next")), (Some(&json!([])), Some(&json!(650))));
    assert_eq!(job.status_since(9_999).get("lines"), Some(&json!([])), "a reader ahead of the job reads nothing");
}
