//! Who has a place and who sees it. The machines, the models and what they came to are made up.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a town of the test's own, and answers it compares itself")]

use super::super::{Book, Builds};
use super::Places;
use serde_json::{Value, json};

/// The builds of a machine, what they came to at our tasks, and what a site says of their models. A build and its participant have one ID here, the name of the model.
struct Town {
    book: Value,
    builds: Value,
    models: Value,
    sources: Value,
}

impl Town {
    /// One category of ours, «code», and one with a site alone, «front».
    fn new() -> Self {
        Self { book: Book::initial(), builds: json!({}), models: json!({}), sources: json!({}) }
    }

    /// Builds that stand in cells of their own, `c-<name>`.
    fn with(names: &[&str]) -> Self {
        let mut town = Self::new();
        for name in names {
            town.build(name, name, 0);
        }
        town
    }

    /// The build `id` of the model `file`, repeating its layers `passes` times.
    fn build(&mut self, id: &str, file: &str, passes: u64) {
        let cell = format!("c-{id}");
        self.builds[&cell] = json!({"cell": cell, "id": id, "file": file, "name": file, "engine": "toy", "passes": passes, "builtIn": false,
            "thinking": null, "version": "2", "auto": true, "buildGone": false});
    }

    /// A build of the one file «ash» in the cell `c-<cell>`, with the ID the controller gives it. No `passes`: the file loops by itself, and nobody knows how often.
    fn ash(cell: &str, passes: Option<u64>) -> Value {
        let mut build = json!({"cell": format!("c-{cell}"), "file": "ash", "name": "ash", "engine": "toy", "passes": passes, "builtIn": passes.is_none(),
            "thinking": null, "version": "2", "auto": true, "buildGone": false});
        build["id"] = json!(Builds::key(&build));
        build
    }

    /// What `person` came to in `category`: a mark a task, in the order of the tasks.
    fn marks(&mut self, category: &str, person: &str, marks: &[&str], seconds: f64) {
        for (at, mark) in marks.iter().enumerate() {
            let id = format!("{category}-{at}");
            self.book["tasks"][&id] = json!({"id": id, "nomination": category});
            self.book["results"][person][&id] = json!({"mark": mark, "seconds": seconds, "version": "2"});
        }
    }

    /// Ten tasks of `category`, of which each of these solved so many. Eight are enough.
    fn solved(&mut self, category: &str, people: &[(&str, usize)]) {
        for (person, solved) in people {
            let marks: Vec<_> = (0..10).map(|at| if at < *solved { "yes" } else { "no" }).collect();
            self.marks(category, person, &marks, 1.0);
        }
    }

    /// The numbers of a site for `category`, each of a model of its own.
    fn site(&mut self, category: &str, numbers: &[(&str, f64)]) {
        let source = self.book["nominations"][category]["source"].as_str().unwrap().to_owned();
        for (person, number) in numbers {
            self.sources[&source]["numbers"][person] = json!(number);
            if self.models.get(person).is_none() {
                self.models[person] = json!(self.models.as_object().unwrap().len() + 1);
            }
        }
    }

    fn page(&self) -> Value {
        let mut page = Book::page(&self.book, &self.builds, false);
        page["models"] = self.models.clone();
        page["sources"] = self.sources.clone();
        page
    }

    /// The places in `category` as the list of builds is told them, best first, each `<cell without c->:<place>`.
    fn told(&self, category: &str) -> String {
        let answer = Places::of(&self.page()).answer();
        let mut rows: Vec<(u64, String)> = Vec::new();
        for (cell, own) in answer["builds"].as_object().unwrap() {
            for row in own.as_array().unwrap().iter().filter(|row| row["nomination"] == category) {
                let place = row["place"].as_u64().unwrap();
                rows.push((place, format!("{}:{place}", cell.trim_start_matches("c-"))));
            }
        }
        rows.sort();
        rows.into_iter().map(|(_, row)| row).collect::<Vec<_>>().join(" ")
    }

    /// The places on the page of the nominations itself: the participants of `category` that have one.
    fn shown(&self, category: &str) -> String {
        let mut page = self.page();
        Places::mark(&mut page);
        let rows = page["scores"][category]["scores"].as_array().unwrap().iter();
        let rows = rows.filter(|row| row.get("place").is_some());
        rows.map(|row| format!("{}:{}", row["participant"].as_str().unwrap(), row["place"])).collect::<Vec<_>>().join(" ")
    }

    fn category(&self, id: &str) -> Value {
        let answer = Places::of(&self.page()).answer();
        answer["nominations"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap_or(Value::Null)
    }
}

#[test]
fn the_last_of_the_compared_gets_no_place_and_nobody_a_fourth() {
    let all = ["ash", "birch", "cedar", "dogwood", "elm"];
    for (count, places) in
        [(0, ""), (1, ""), (2, "ash:1"), (3, "ash:1 birch:2"), (4, "ash:1 birch:2 cedar:3"), (5, "ash:1 birch:2 cedar:3")]
    {
        let mut town = Town::with(&all);
        let people: Vec<_> = all.iter().copied().zip([10, 9, 9, 8, 8]).take(count).collect();
        town.solved("code", &people);
        assert_eq!(town.shown("code"), places, "{count} were asked");
        assert_eq!(town.told("code"), places, "{count} were asked");
        assert_eq!(town.told("all"), places, "{count} were asked");

        let mut town = Town::with(&all);
        let people: Vec<_> = all.iter().copied().zip([61.0, 55.0, 47.5, 47.0, 3.0]).take(count).collect();
        town.site("front", &people);
        assert_eq!(town.told("front"), places, "a site has {count} of them");
    }
}

#[test]
fn a_place_at_our_tasks_is_for_whoever_passed() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.solved("code", &[("ash", 8), ("birch", 7), ("cedar", 1)]);
    assert_eq!(town.told("code"), "ash:1", "the second of three has not passed");
    town.book["nominations"]["code"]["threshold"] = json!(9);
    assert_eq!((town.told("code"), town.shown("code")), (String::new(), String::new()), "nobody has passed");
    let row = town.category("code");
    assert_eq!((&row["own"], &row["compared"]), (&json!(true), &json!(3)));
}

/// The page shows no number of a site at the head of a category with tasks, and there are no places by one.
#[test]
fn a_site_gives_no_place_where_we_have_tasks() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.site("code", &[("ash", 60.0), ("birch", 50.0), ("cedar", 40.0)]);
    assert_eq!(town.told("code"), "ash:1 birch:2");
    assert_eq!((&town.category("code")["own"], &town.category("code")["compared"]), (&json!(false), &json!(3)));
    town.book["tasks"]["new"] = json!({"id": "new", "nomination": "code"});
    assert_eq!(town.told("code"), "", "a task nobody was asked yet");
    assert_eq!((&town.category("code")["own"], &town.category("code")["compared"]), (&json!(true), &json!(0)));
    town.book["tasks"]["new"]["removed"] = json!(true);
    assert_eq!(town.told("code"), "ash:1 birch:2", "and it was taken off");
    town.solved("code", &[("cedar", 9), ("birch", 8)]);
    assert_eq!(town.told("code"), "cedar:1", "our own come first");
}

#[test]
fn an_answer_judges_have_not_scored_is_not_compared() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.solved("code", &[("ash", 9), ("birch", 8)]);
    town.marks("code", "cedar", &["pending"; 10], 1.0);
    assert_eq!(town.told("code"), "ash:1");
    assert_eq!(town.category("code")["compared"], 2);
}

/// The order is that of the rows of the page: the solved, the judges' mean, the time.
#[test]
fn places_go_as_the_rows_of_the_page_go() {
    let mut town = Town::with(&["ash", "birch", "cedar", "dogwood", "elm"]);
    town.solved("code", &[("ash", 9), ("birch", 9), ("cedar", 9), ("dogwood", 10), ("elm", 1)]);
    for (person, seconds) in [("ash", 3.0), ("birch", 2.0), ("cedar", 5.0)] {
        for at in 0..10 {
            town.book["results"][person][format!("code-{at}")]["seconds"] = json!(seconds);
        }
    }
    assert_eq!(town.told("code"), "dogwood:1 birch:2 ash:3", "of those who solved as many the faster is higher");
    town.book["nominations"]["code"]["check"] = json!("judges");
    town.book["results"]["cedar"]["code-0"]["mean"] = json!(9.5);
    town.book["results"]["ash"]["code-0"]["mean"] = json!(8.0);
    assert_eq!(town.told("code"), "dogwood:1 cedar:2 ash:3", "the judges' mean goes before the time");
    let ash = Places::of(&town.page()).answer()["builds"]["c-ash"].clone();
    assert_eq!((&ash[0]["nomination"], &ash[0]["mean"]), (&json!("all"), &Value::Null), "the overall row knows no mean");
    assert_eq!(
        (&ash[1]["nomination"], &ash[1]["solved"], &ash[1]["asked"], &ash[1]["mean"]),
        (&json!("code"), &json!(9), &json!(10), &json!(8.0))
    );
}

#[test]
fn whoever_is_hidden_is_not_counted_and_a_hidden_category_is_not_told() {
    let mut town = Town::with(&["ash", "birch", "cedar", "dogwood"]);
    town.solved("code", &[("ash", 10), ("birch", 9), ("cedar", 9), ("dogwood", 8)]);
    assert_eq!(town.told("code"), "ash:1 birch:2 cedar:3");
    town.book["participants"]["ash"] = town.builds["c-ash"].clone();
    town.book["participants"]["ash"]["hidden"] = json!(true);
    assert_eq!((town.told("code"), town.shown("code")), ("birch:1 cedar:2".to_owned(), "birch:1 cedar:2".to_owned()));
    assert_eq!(town.category("code")["compared"], 3);
    town.book["nominations"]["code"]["hidden"] = json!(true);
    assert_eq!((town.told("code"), town.category("code")), (String::new(), Value::Null));
    assert_eq!(town.told("all"), "birch:1 cedar:2", "the overall row counts its tasks as it did");
}

#[test]
fn a_category_without_an_emoji_is_not_told() {
    let mut town = Town::with(&["ash", "birch"]);
    town.solved("code", &[("ash", 10), ("birch", 9)]);
    town.book["nominations"]["n1"] = json!({"id": "n1", "name": "Sewing", "order": 12, "threshold": null});
    town.solved("n1", &[("birch", 10), ("ash", 9)]);
    assert_eq!((town.told("n1"), town.category("n1")), (String::new(), Value::Null), "one of a person's own has none yet");
    town.book["nominations"]["n1"]["emoji"] = json!("🪡");
    assert_eq!(town.told("n1"), "birch:1");
    assert_eq!(town.category("n1"), json!({"id": "n1", "emoji": "🪡", "name": "Sewing", "own": true, "compared": 2}));
    town.book["nominations"]["code"]["emoji"] = json!("");
    assert_eq!((town.told("code"), town.category("code")), (String::new(), Value::Null), "it was taken away");
    assert_eq!(town.shown("code"), "ash:1", "the page of the nominations has the place all the same");
}

/// An older answer of another version of the engine is a result all the same.
#[test]
fn a_result_of_an_older_engine_keeps_its_place() {
    let mut town = Town::with(&["ash", "birch"]);
    town.solved("code", &[("ash", 10), ("birch", 9)]);
    town.builds["c-ash"]["version"] = json!("3");
    assert_eq!(town.page()["scores"]["code"]["scores"][0]["stale"], true);
    assert_eq!((town.told("code"), town.shown("code")), ("ash:1".to_owned(), "ash:1".to_owned()));
}

/// The place stays with the participant, and nobody moves up. Its cell may be another build's by now, and that one gets nothing for it.
#[test]
fn a_build_that_is_gone_has_its_place_on_the_page_alone() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.solved("code", &[("ash", 10), ("birch", 9), ("cedar", 8)]);
    town.book["participants"]["ash"] = town.builds["c-ash"].clone();
    town.builds["c-ash"]["file"] = json!("another");
    town.builds["c-ash"]["id"] = json!("another");
    assert_eq!(town.page()["participants"]["ash"]["cell"], "c-ash", "the page still says its former cell");
    assert_eq!(town.shown("code"), "ash:1 birch:2");
    assert_eq!(town.told("code"), "birch:2");
}

/// The same build, plain and repeating its layers: two participants and one row of the list.
#[test]
fn a_build_with_two_of_the_three_places_is_told_the_better_one() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.book["participants"]["ash-3"] = town.builds["c-ash"].clone();
    town.book["participants"]["ash-3"]["id"] = json!("ash-3");
    town.book["participants"]["ash-3"]["passes"] = json!(3);
    town.solved("code", &[("ash-3", 10), ("ash", 9), ("birch", 9), ("cedar", 8)]);
    town.solved("logic", &[("ash-3", 9), ("ash", 10), ("birch", 8), ("cedar", 8)]);
    assert_eq!(town.shown("code"), "ash-3:1 ash:2 birch:3");
    assert_eq!(town.told("code"), "ash:1 birch:3");
    assert_eq!(town.told("logic"), "ash:1 birch:3");
    let answer = Places::of(&town.page()).answer();
    let passes = |id: &str| {
        answer["builds"]["c-ash"].as_array().unwrap().iter().find(|row| row["nomination"] == id).unwrap()["passes"].clone()
    };
    assert_eq!((passes("code"), passes("logic")), (json!(3), json!(0)), "and whose it is");
}

/// Two builds of one model on one engine are one participant: the page names one of them, and that one has the place.
#[test]
fn of_two_builds_alike_the_one_the_page_names_has_the_place() {
    let mut town = Town::with(&["ash", "birch"]);
    town.builds["c-twin"] = town.builds["c-ash"].clone();
    town.builds["c-twin"]["cell"] = json!("c-twin");
    town.solved("code", &[("ash", 10), ("birch", 9)]);
    town.book["participants"]["ash"] = town.builds["c-twin"].clone();
    assert_eq!(town.page()["participants"]["ash"]["cell"], "c-twin");
    assert_eq!(town.told("code"), "twin:1");
}

/// One file may be in several builds, and the one that was tested may have been given another loop since. The place, and the engine a result is out of date by, are of the
/// build that runs as the participant did. Of several such, and where there is none, they are of the one in its former cell.
#[test]
fn a_place_is_of_the_build_that_runs_as_the_participant_did() {
    for (what, (passes, built_in), former, old, new) in [
        ("it was given a loop, and a plain one was made after it", (0, false), "old", Some(3), Some(0)),
        ("it was deleted and made anew beside an older plain one", (3, false), "gone", Some(0), Some(3)),
        ("a person named its loop, and a build that has it was made after it", (3, false), "old", Some(0), Some(3)),
        ("none of the two runs so", (3, false), "new", Some(0), Some(5)),
        ("both of them run so", (3, false), "new", Some(3), Some(3)),
        ("the file loops by itself, and a person said how often", (3, true), "new", None, None),
        ("the other one has that loop in its settings", (3, true), "new", Some(3), None),
    ] {
        let mut town = Town::with(&["birch"]);
        town.builds["c-old"] = Town::ash("old", old);
        town.builds["c-new"] = Town::ash("new", new);
        let mut person = Town::ash(former, Some(passes));
        person["builtIn"] = json!(built_in);
        let id = person["id"].as_str().unwrap().to_owned();
        town.book["participants"][&id] = person;
        town.solved("code", &[(&id, 10), ("birch", 9)]);
        for (version, other, stale) in [("2", "3", false), ("3", "2", true)] {
            town.builds["c-new"]["version"] = json!(version);
            town.builds["c-old"]["version"] = json!(other);
            let page = town.page();
            let first = &page["scores"]["code"]["scores"][0];
            assert_eq!((&first["participant"], &page["participants"][&id]["cell"]), (&json!(id), &json!("c-new")), "{what}");
            assert_eq!(town.told("code"), "new:1", "{what}");
            assert_eq!(first["stale"], stale, "{what}: its engine is {version} now");
        }
    }
}

/// A site knows the model and not our builds of it.
#[test]
fn a_model_has_one_place_by_a_site_and_its_best_build_has_it() {
    let mut town = Town::with(&["ash", "ash-small", "ash-new", "birch", "cedar"]);
    for person in ["ash", "ash-small", "ash-new"] {
        town.models[person] = json!(1);
    }
    let all = [("ash", 61.0), ("ash-small", 61.0), ("ash-new", 61.0), ("birch", 55.0), ("cedar", 47.0)];
    town.site("front", &all);
    assert_eq!(town.category("front")["compared"], 3, "models are compared, not builds");
    assert_eq!(town.told("front"), "ash:1 birch:2", "nobody was asked our tasks: by the ID");
    town.solved("logic", &[("ash-small", 3), ("ash-new", 7)]);
    assert_eq!(town.told("front"), "ash-new:1 birch:2", "the one that is higher at our tasks");
    town.book["participants"]["ash-new"] = town.builds["c-ash-new"].clone();
    town.builds.as_object_mut().unwrap().remove("c-ash-new");
    assert_eq!(town.told("front"), "ash-small:1 birch:2", "a build that is gone shows nothing: the next one of the model does");
    let mut page = town.page();
    Places::mark(&mut page);
    assert_eq!(page["sources"]["arena_webdev"]["order"], json!(["ash-small", "birch", "cedar"]), "the page names the same one");
}

#[test]
fn models_with_one_number_have_places_in_the_order_of_the_page() {
    let mut town = Town::with(&["ash", "birch", "cedar", "dogwood"]);
    town.site("front", &[("ash", 50.0), ("birch", 50.0), ("cedar", 50.0), ("dogwood", 50.0)]);
    assert_eq!(town.told("front"), "ash:1 birch:2 cedar:3");
    town.solved("logic", &[("dogwood", 9), ("cedar", 3)]);
    assert_eq!(town.told("front"), "dogwood:1 cedar:2 ash:3", "the one that is higher at our tasks");
    let mut page = town.page();
    Places::mark(&mut page);
    assert_eq!(page["sources"]["arena_webdev"]["order"], json!(["dogwood", "cedar", "ash", "birch"]));
}

/// First places first, then as the categories of the page go.
#[test]
fn the_places_of_a_build_begin_with_the_first() {
    let mut town = Town::with(&["ash", "birch", "cedar"]);
    town.solved("code", &[("ash", 8), ("birch", 10), ("cedar", 8)]);
    town.solved("count", &[("ash", 10), ("birch", 8), ("cedar", 8)]);
    town.site("front", &[("ash", 61.0), ("birch", 55.0), ("cedar", 12.5)]);
    let answer = Places::of(&town.page()).answer();
    let own = |cell: &str| {
        let rows = answer["builds"][cell].as_array().unwrap().iter();
        rows.map(|row| format!("{}:{}", row["nomination"].as_str().unwrap(), row["place"])).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(own("c-ash"), "all:1 count:1 front:1 code:2");
    assert_eq!(own("c-birch"), "code:1 all:2 count:2 front:2");
    assert!(answer["builds"].get("c-cedar").is_none(), "a build without a place is not told");
    let first = |cell: &str, id: &str| {
        answer["builds"][cell].as_array().unwrap().iter().find(|row| row["nomination"] == id).cloned().unwrap()
    };
    assert_eq!(
        first("c-ash", "front"),
        json!({"nomination": "front", "place": 1, "passes": 0, "builtIn": false, "number": 61.0})
    );
    assert_eq!(
        first("c-ash", "count"),
        json!({"nomination": "count", "place": 1, "passes": 0, "builtIn": false, "solved": 10, "asked": 10})
    );
    let ids: Vec<_> = answer["nominations"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 12);
    assert_eq!(ids[..3], ["all", "count", "logic"], "the categories are in the order of the page");
}

#[test]
fn nothing_is_known_and_there_are_no_places() {
    let answer = Places::of(&Town::new().page()).answer();
    assert_eq!(answer["builds"], json!({}));
    assert!(answer["nominations"].as_array().unwrap().iter().all(|n| n["compared"] == 0 && n["own"] == false), "{answer}");
}
