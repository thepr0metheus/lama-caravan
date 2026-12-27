//! The judges' mean in the rows of a category (#779): whom the rows tell it to, and whom neither they nor their order do.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a stand of the tests' own, and answers it compares itself")]

use super::stand::{PASSWORD, RULE, Stand};
use serde_json::{Value, json};

/// How long each answer to the first task took. Whoever has a lower mean is often the faster one.
const SECONDS: [(&str, f64); 8] = [
    ("amber", 5.5),
    ("birch", 19.0),
    ("cedar", 8.0),
    ("dune", 2.2),
    ("ember", 3.7),
    ("fjord", 3.0),
    ("grove", 1.6),
    ("heath", 19.0),
];

fn names(s: &Stand) {
    let (status, told) = s.owner("judges/names", json!({"nomination": "review", "password": PASSWORD}));
    assert_eq!(status, 200, "{told}");
}

/// The rows of a category as `page` has them: the participants in their order, and the mean of each where it is told one.
fn rows<'page>(page: &'page Value, category: &str) -> Vec<(&'page str, Option<f64>)> {
    let scores = page["scores"][category]["scores"].as_array().unwrap();
    scores.iter().map(|row| (row["participant"].as_str().unwrap(), row["mean"].as_f64())).collect()
}

/// The trial of 25.12.2026. A person reads who told the best tale; an agent, which may judge tomorrow, reads the order of the time, as if no judge had
/// given a score, and finds the mean neither in a row nor in who is the best.
#[test]
fn a_person_reads_the_order_of_the_means_and_an_agent_that_of_the_time() {
    let s = Stand::answered("judges-means");
    s.book(|book| {
        for (person, seconds) in SECONDS {
            book["results"][person][&s.task]["seconds"] = json!(seconds);
        }
    });
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
    }
    names(&s);
    let people = ["amber", "cedar", "birch", "dune", "ember", "fjord", "grove", "heath"];
    let means = [8.7, 8.0, 8.0, 7.0, 6.3, 4.7, 3.0, 1.0].map(Some);
    let by_time = ["dune", "amber", "cedar", "birch", "grove", "fjord", "ember", "heath"].map(|person| (person, None));
    for (who, whom) in [(&s.admin, "the owner"), (&s.viewer, "a viewer")] {
        let page = s.page(who);
        assert_eq!(rows(&page, "review"), people.into_iter().zip(means).collect::<Vec<_>>(), "{whom}");
        assert_eq!(page["scores"]["review"]["best"], "amber", "{whom}");
        assert_eq!(rows(&page, "all"), by_time, "{whom}: the overall row has no mean");
    }
    let page = s.page(&s.agent);
    assert_eq!((rows(&page, "review"), &page["scores"]["review"]["best"]), (by_time.to_vec(), &json!("dune")));
    assert_eq!(
        page["scores"]["review"]["scores"], page["scores"]["all"]["scores"],
        "row for row what a category without judges says"
    );
    assert!(!page.to_string().contains("mean\""), "{page}");
}

/// A round that judges a task anew closes its names: until they open again, no row says a mean of that task or goes by one. A task the round did not take keeps its own.
#[test]
fn a_mean_is_closed_with_the_names_it_stands_under() {
    let s = Stand::answered("judges-means-closed");
    let door = json!({"nomination": "review", "add": [{"text": "Tell of the door.", "rule": RULE}]});
    let door = s.edit("tasks", door)["ids"][0].as_str().unwrap().to_string();
    // The judges give a text the scores of whoever told the first tale that way.
    for (person, way) in [("amber", 5), ("birch", 1), ("dune", 0)] {
        s.answers(person, &door, &format!("A tale of a door, told the {way}th way."));
    }
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!((judge.judge(at).0, judge.judge(at).0), (200, 200), "a task at a time");
    }
    names(&s);
    let whole = [
        ("birch", 8.0),
        ("dune", 7.8),
        ("cedar", 8.0),
        ("amber", 6.7),
        ("ember", 6.3),
        ("fjord", 4.7),
        ("grove", 3.0),
        ("heath", 1.0),
    ];
    assert_eq!(
        rows(&s.page(&s.admin), "review"),
        whole.map(|(person, mean)| (person, Some(mean))),
        "two solved, then one, then none"
    );

    // No text is left but a new one of the first task: only that one is given to a judge anew.
    let lock = s.page(&s.admin)["answers"]["lock"].clone();
    assert_eq!(s.owner("answers/forget", json!({"lock": lock})).0, 200);
    assert_eq!(s.owner("answers/make", json!({"password": PASSWORD})).0, 200);
    s.answers("amber", &s.task, "A tale of a lamp, told the 0th way once more.");
    let mut order = Stand::order(&["Dot"]);
    order["kind"] = json!("again");
    s.give(order);
    let page = s.page(&s.admin);
    let closed = rows(&page, "review");
    assert_eq!(
        closed[..3],
        [("dune", Some(8.7)), ("birch", Some(8.0)), ("amber", Some(4.7))],
        "the means of the second task alone"
    );
    assert!(closed[3..].iter().all(|(_, mean)| mean.is_none()), "{closed:?}");
    assert_eq!(page["scores"]["review"]["best"], "dune");
    assert_eq!(s.revoke(0).0, 200);
    let page = s.page(&s.admin);
    let back = rows(&page, "review");
    assert_eq!(
        back[..3],
        [("birch", Some(8.0)), ("dune", Some(7.8)), ("cedar", Some(8.0))],
        "the keys are taken back, and the scores are as they were"
    );
}

/// The list of builds is told who is the first when the names are open, and nothing before: neither by the scores that are in nor by the round that is over (#792).
#[test]
fn the_builds_have_their_places_when_the_names_open() {
    let s = Stand::answered("judges-places");
    let people = SECONDS.map(|(person, _)| person);
    let cells = ["c12345671", "c12345672", "c12345673", "c12345674"];
    let mut slots = json!({});
    for (cell, person) in cells.iter().zip(people) {
        slots[cell] = json!({"config":{"RUNNER":"llama-server","MODEL_FILE":format!("Lake-{person}/default/{person}.gguf")}});
    }
    s.app.admin.change(|doc| {
        doc.insert("topology".into(), json!({"onDemandGroups":{"g":{"hostId":"test","cellIds":cells}},"serverSlots":slots}));
    });
    let builds = s.page(&s.admin)["builds"].clone();
    s.book(|book| {
        for (person, seconds) in SECONDS {
            book["results"][person][&s.task]["seconds"] = json!(seconds);
        }
        for (cell, person) in cells.iter().zip(people) {
            for field in ["file", "engine", "thinking"] {
                book["participants"][person][field] = builds[cell][field].clone();
            }
        }
    });
    let told = || {
        let (status, places) = s.call(&s.viewer, "GET", "/api/nominations/places", None);
        assert_eq!(status, 200, "{places}");
        places
    };
    let before = told();
    assert_eq!(before["builds"], json!({}), "every answer waits for the judges");
    for (at, judge) in s.trial().iter().enumerate() {
        assert_eq!(judge.judge(at).0, 200);
        assert_eq!(told(), before, "{} done, and the names are shut", at + 1);
    }
    names(&s);
    let after = told();
    let places = |cell: &str| -> Vec<(&str, u64)> {
        let rows = after["builds"][cell].as_array().unwrap();
        rows.iter().map(|row| (row["nomination"].as_str().unwrap(), row["place"].as_u64().unwrap())).collect()
    };
    let [amber, birch, cedar, dune] = cells.map(places);
    assert_eq!(amber, [("review", 1), ("all", 2)], "by the judges it is the first, and overall another was faster");
    assert_eq!((birch, cedar), (vec![("review", 3)], vec![("review", 2), ("all", 3)]));
    assert_eq!(dune, [("all", 1)]);
    assert_eq!(after["builds"][cells[0]][0]["mean"].as_f64().map(|mean| (mean * 10.0).round()), Some(87.0));
    for private in ["Ada", "Star 6", "says of", "said", "score"] {
        assert!(!after.to_string().contains(private), "{private}: {after}");
    }
}
