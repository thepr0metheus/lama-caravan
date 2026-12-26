//! A person writes on a machine's page while a check of the nominations has the card (#778): a message is a request of somebody who works with the
//! models, and the run with the check's passes answers none.

use super::*;
use crate::fleet::on_demand::Wishes;

impl Page {
    /// The check's model stands on the card: NEXT with three passes.
    fn checked(name: &str) -> Self {
        let page = Self::new(name);
        Wishes::ask(&page.stand.app, NEXT, Some(OtherPasses { run: CheckRun::Passes(3), words: None })).unwrap();
        page.until("the check's model is asked to start", |page| page.hands().last() == Some(&format!("start {NEXT} x3")));
        page.machine.runs(&[NEXT]);
        page.stand.ready();
        page.until("the check may ask it", |page| page.stand.may_ask(NEXT) == Ok(true));
        page.seconds(5);
        // The machine is read again as the start ends, in the middle of a pass whose views know of no run of it yet.
        assert_eq!(page.hands().last(), Some(&format!("start {NEXT} x3")), "nobody stopped it");
        page
    }
}

#[test]
fn a_message_to_the_build_a_check_runs_is_answered_by_its_saved_line() {
    let page = Page::checked("checked");
    let refused = page.desk().at_once(Page::body(NEXT, "Hello")).unwrap_err().answer();
    assert_eq!(refused["key"], "cellTalkNotOnCard", "the door of before sends the page to the queue");
    let id = page.ask(NEXT, "Hello");
    page.second();
    assert_eq!(page.stand.may_ask(NEXT), Ok(false));
    page.until("its saved line is asked to start", |page| page.hands().last() == Some(&format!("start {NEXT}")));
    assert_eq!((page.machine.asked(), page.state(&id)), (vec![], "waiting".to_string()), "the check's run was asked nothing");
    page.machine.runs(&[NEXT]);
    page.until("the message went", |page| page.state(&id) != "waiting");
    let said = page.over_with(&id);
    assert_eq!((&said["state"], &said["answer"]["text"]), (&json!("done"), &json!(format!("Hello from {NEXT}"))));
}

/// Its group is deleted, and the run with the check's passes stands there until the sweep stops it: neither door of the page's talk goes to it.
#[test]
fn a_check_s_run_of_a_build_in_no_group_answers_no_page() {
    let page = Page::checked("checked-no-group");
    let group = page.stand.group();
    page.stand.app.admin.saving(|doc| {
        drop(doc["topology"]["onDemandGroups"].as_object_mut().unwrap().shift_remove(&group));
    });
    let refused = page.desk().at_once(Page::body(NEXT, "Hello")).unwrap_err().answer();
    assert_eq!(refused["key"], "cellTalkStopped");
    assert!(page.desk().ask(Page::body(NEXT, "Hello")).is_err());
    assert_eq!(page.machine.asked(), []);
}
