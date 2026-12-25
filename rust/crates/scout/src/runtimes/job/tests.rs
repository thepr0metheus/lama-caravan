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
    assert_eq!(job.start(argv, "tag", environment).err().map(|error| error.status), Some(409));
    let status = done(&job);
    assert_eq!(status.get("rc"), Some(&json!(3)));
    assert_eq!(status.get("lines"), Some(&json!(["one", "two"])));
    assert_eq!(job.status_slim().get("lastLine"), Some(&json!("two")));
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

#[test]
fn a_long_output_keeps_its_last_lines_and_the_status_carries_the_newest_of_them() {
    let job = job();
    let argv = ["sh", "-c", "i=0; while [ $i -lt 650 ]; do echo line$i; i=$((i+1)); done"].map(str::to_string).to_vec();
    job.start(argv, "many", std::env::vars().collect()).unwrap();
    let status = done(&job);
    // 650 lines: the ring let 100 go at its 501st line twice, and keeps lines 200 to 649.
    let kept = BackgroundJob::record_of(&job.record).lines.clone();
    assert_eq!((kept.len(), kept.first().map(String::as_str)), (450, Some("line200")), "the oldest go first");
    assert_eq!(status.get("lines"), Some(&json!((450..650).map(|n| format!("line{n}")).collect::<Vec<_>>())));
}
