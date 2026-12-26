//! What a cell that starts by itself starts with. A cell's settings are the controller's: the scout asks it for the request of the settings as they are saved now, and a start by the watchdog or at the machine's boot
//! goes by that. Before this a cell that failed at its start was tried again with what it had failed with, whatever the operator had saved since (2026-11-01), and a machine that was off while settings changed came
//! up with the old ones.
//!
//! A controller that does not answer still has its last word (issue #355): each answer to a heartbeat says, of every cell of this machine,
//! whether its start is refused now (`KnownCells`), and the scout keeps that across its restarts and its machine's boots. A start the
//! controller's last word refused is not made while the controller is silent: the cards of an on-demand group switched on stay the group's
//! when the controller is the thing being mended. The rule is the controller's alone — which cards a start lands on is its runners' to
//! read, and the scout has none of them: the scout keeps the controller's words, it does not decide. A cell past the cut of a list
//! longer than the scout keeps (`LastWord::PastTheCut`, the review's I2 on !1149) has no last word here, and is not started while the
//! controller is silent either: what the scout does not know is not taken for a start let through. The list and the mark of its cut are
//! read once for the whole decision (`KnownCells::last_list`, the review's I5 on 03f2ef762).

use crate::config::ScoutConfig;
use crate::entry::known::{KnownCells, LastList, LastWord};
use crate::http_client::HttpClient;
use rules::Coerce;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;
use wire::Percent;

/// Why the controller refuses a start: its words, and the key the pages say them by in the reader's language, with its params, where it gave one.
#[derive(Debug, Clone, PartialEq)]
pub struct StartRefused {
    /// The words.
    pub words: String,
    key: Value,
    params: Value,
}

impl StartRefused {
    /// The words a journal and a page have room for.
    const LETTERS: usize = 300;

    /// The refusal the answer `said` gives.
    pub fn of(said: &Value) -> Self {
        let word = |key: &str| said.get(key).cloned().unwrap_or(Value::Null);
        Self { words: Coerce::text(said.get("error")), key: word("key"), params: word("params") }
    }

    /// The same, of these words alone.
    fn words(words: String) -> Self {
        Self { words, key: Value::Null, params: Value::Null }
    }

    /// `{error, key, params}`: the last two where the controller gave them.
    pub fn json(&self) -> Value {
        let mut out = json!({"error": Coerce::first_letters(&self.words, Self::LETTERS)});
        for (key, said) in [("key", &self.key), ("params", &self.params)] {
            if !said.is_null() {
                Coerce::put(&mut out, key, said.clone());
            }
        }
        out
    }
}

/// What the controller says of a cell's start.
#[derive(Debug, PartialEq)]
pub enum SavedStart {
    /// The request of its settings as they are now.
    Request(Map<String, Value>),
    /// It has no such cell.
    NoCell,
    /// The controller explicitly deleted the cell or assigned it to a different machine (#680).
    Forget,
    /// It refuses the start, in these words: the cards of an on-demand group switched on are the group's (issue #344). Nothing starts —
    /// the request kept here neither. A controller that does not answer refuses it too where its last word on the cell was a refusal
    /// (issue #355), and the words say so.
    Refused(StartRefused),
    /// It did not say: it does not answer and its last word let the start through or named no such thing, or the cell cannot be started
    /// as it stands. The machine goes by what it has.
    NotKnown,
}

/// How long the controller is waited for.
#[derive(Debug, Clone, Copy)]
struct Waits {
    /// Until it takes the question, and for its answer at the machine's boot. A start must not wait long for a controller that is not there:
    /// the machine boots, or a cell is down.
    taken: Duration,
    /// For its answer about a cell that fell, once it took the question. It is there, and what it is busy with may be the change of models on
    /// that very card: a stop takes up to 40 s. Its silence of 5 s was read as its absence, and the fallen model came up on a card another
    /// one had by then: both ran out of its memory (#772).
    after_fall: Duration,
}

/// The asking.
pub struct SavedStarts {
    config: Arc<ScoutConfig>,
    http: Arc<HttpClient>,
    known: KnownCells,
    waits: Waits,
}

impl SavedStarts {
    /// As long as the controller is waited for (`Waits`).
    const WAITS: Waits = Waits { taken: Duration::from_secs(5), after_fall: Duration::from_secs(45) };

    /// The asking of this scout's controller.
    pub fn new(config: Arc<ScoutConfig>, http: Arc<HttpClient>, known: KnownCells) -> Self {
        Self { config, http, known, waits: Self::WAITS }
    }

    /// What the controller says of the cell `id`, which its machine starts at its boot.
    pub fn of(&self, id: &str) -> SavedStart {
        self.asked(id, "", self.waits.taken)
    }

    /// What it says of the cell `id`, which fell and which the watchdog would bring back: said to it, for a card of a group may be another
    /// assembly's by now, and a boot finds it empty (issue #755).
    pub fn after_fall(&self, id: &str) -> SavedStart {
        self.asked(id, "&fell=1", self.waits.after_fall)
    }

    fn asked(&self, id: &str, why: &str, patience: Duration) -> SavedStart {
        let controller = self.config.text("controllerUrl");
        let controller = controller.trim_end_matches('/');
        if controller.is_empty() {
            return SavedStart::NotKnown;
        }
        let url = format!(
            "{controller}/api/fleet/cell-start?hostId={}&cell={}{why}",
            Percent::encode(&self.config.text("hostId")),
            Percent::encode(id)
        );
        let token = self.config.token();
        let mut fields = vec![(rules::AutostartRecovery::HEADER, "1".to_string())];
        if !token.is_empty() {
            fields.push(("X-Caravan-Token", token));
        }
        let Ok(said) = self.http.json_patiently(&url, &fields, self.waits.taken, patience) else {
            return self.unheard(id);
        };
        if said.get("refused") == Some(&Value::Bool(true)) {
            return SavedStart::Refused(StartRefused::of(&said));
        }
        if !Coerce::truthy(said.get("ok")) {
            return SavedStart::NotKnown;
        }
        match said.get("request") {
            Some(Value::Object(request)) => SavedStart::Request(request.clone()),
            Some(Value::Null)
                if said.get("ok") == Some(&Value::Bool(true))
                    && said.get(rules::AutostartRecovery::FORGET) == Some(&Value::Bool(true)) =>
            {
                SavedStart::Forget
            }
            Some(Value::Null) => SavedStart::NoCell,
            _ => SavedStart::NotKnown,
        }
    }

    /// What a controller that does not answer says of the cell `id`: its last word (issue #355), of one reading of its last list
    /// (`KnownCells::last_list`, the review's I5 on 03f2ef762).
    fn unheard(&self, id: &str) -> SavedStart {
        Self::last_word(&self.known.last_list(), id)
    }

    /// What reading `list` of the controller's last list says of the start of cell `id`, the list and the mark of its cut read together:
    /// a refusal holds, and so does a last word not kept — the cell is past the cut of the list (the review's I2 on !1149); anything else
    /// leaves the machine what it has, as before.
    fn last_word(list: &LastList, id: &str) -> SavedStart {
        match list.word(id) {
            LastWord::Refused(words) => SavedStart::Refused(StartRefused::words(format!(
                "the controller does not answer, and its last word refused this start: {words} — the start waits for the controller"
            ))),
            LastWord::PastTheCut => SavedStart::Refused(StartRefused::words(format!(
                "the controller does not answer, and its last list of this machine's cells was longer than the {} this scout keeps: \
                 its last word on this cell is not kept — the start waits for the controller",
                KnownCells::MAX
            ))),
            LastWord::Unsaid => SavedStart::NotKnown,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a helper of a test may stop where it found something wrong")]

    use super::*;
    use crate::tests::{StandIn, TestFolder};
    use std::fs;

    fn asking(folder: &TestFolder, controller: &str) -> SavedStarts {
        asking_on(folder, controller, Arc::new(crate::state::ScoutState::load(&folder.path.join("state.json"), 0)))
    }

    /// `asking`, on a state the test holds too.
    fn asking_on(folder: &TestFolder, controller: &str, state: Arc<crate::state::ScoutState>) -> SavedStarts {
        fs::write(
            folder.path.join("config.json"),
            json!({"controllerUrl": controller, "controllerToken": "fleet", "hostId": "the box"}).to_string(),
        )
        .unwrap();
        let config = Arc::new(ScoutConfig::load(&folder.path.join("config.json")).unwrap());
        SavedStarts::new(config, Arc::new(HttpClient::new()), KnownCells::new(state))
    }

    /// The controller's answer to a heartbeat, kept as the scout keeps it: `cells` with each one's word on its start.
    fn heard(folder: &TestFolder, cells: Value) {
        let state = Arc::new(crate::state::ScoutState::load(&folder.path.join("state.json"), 0));
        KnownCells::new(state).take(&json!({"ok": true, "cells": cells}));
    }

    /// Issue #355: a controller that does not answer still refuses a start its last answer to a heartbeat refused — the machine does
    /// not go by the request it kept. A last word that let the start through, or none at all, leaves the machine what it has, as before.
    #[test]
    fn a_silent_controller_s_last_refusal_holds_and_nothing_else_of_it_does() {
        let words = "c3f9a02b1 would start on GPU 1, which the on-demand group g1 holds while it is on";
        let folder = TestFolder::new("saved-last-word");
        heard(&folder, json!([{"id": "c3f9a02b1", "startRefused": words}, {"id": "c3f9a02b2", "startRefused": null}]));
        let nobody = asking(&folder, "http://127.0.0.1:9");
        let SavedStart::Refused(StartRefused { words: said, .. }) = nobody.of("c3f9a02b1") else {
            panic!("a silent controller's last refusal holds");
        };
        assert!(said.contains(words) && said.contains("does not answer"), "its words, and that they are its last: {said}");
        assert_eq!(nobody.of("c3f9a02b2"), SavedStart::NotKnown, "negative: a last word that let the start through");
        assert_eq!(nobody.of("c3f9a02b3"), SavedStart::NotKnown, "negative: no last word of the cell");
        let answering = StandIn::serving(|_| {
            StandIn::answer("200 OK", json!({"ok": true, "request": {"modelPath": "m"}}).to_string().as_bytes())
        });
        assert!(
            matches!(asking(&folder, answering.address()).of("c3f9a02b1"), SavedStart::Request(_)),
            "negative: a controller that answers says anew — its last word is no rule of the scout's own"
        );
    }

    /// The review's I2 on !1149: a scout keeps the first 500 cells of its controller's list (`KnownCells::MAX`), and a cell past them is no
    /// cell its controller let through. A machine of 501 cells, the only refusal at place 501: a new process reads `state.json`, the
    /// controller does not answer, and the start of the cell is refused — its last word is not kept, and the start waits for the
    /// controller. Refusals at places 1 and 500 hold in their own words, as before; a cell of the list its last word let through is not
    /// known, as before; and a list that was not cut refuses no cell it does not say.
    #[test]
    fn a_silent_controller_s_list_cut_at_500_refuses_a_cell_past_the_cut() {
        let words = crate::tests::RECORD_WAITS;
        let folder = TestFolder::new("saved-past-the-cut");
        heard(&folder, crate::tests::cells_past_the_cut("c3f9a02b1", &[(501, words)]));
        let nobody = asking(&folder, "http://127.0.0.1:9");
        let SavedStart::Refused(StartRefused { words: said, .. }) = nobody.of("c3f9a02b1") else {
            panic!("the cell past the cut is refused");
        };
        assert!(said.contains("500") && said.contains("does not answer"), "why, and that the controller is silent: {said}");
        assert_eq!(nobody.of("c00000002"), SavedStart::NotKnown, "negative: a cell of the list its last word let through");
        let folder = TestFolder::new("saved-cut-ends");
        heard(&folder, crate::tests::cells_past_the_cut("c3f9a02b1", &[(1, words), (500, words), (501, words)]));
        let nobody = asking(&folder, "http://127.0.0.1:9");
        for id in ["c00000001", "c000001f4"] {
            let SavedStart::Refused(StartRefused { words: said, .. }) = nobody.of(id) else {
                panic!("{id}: its refusal holds");
            };
            assert!(said.contains(words), "{id}: in its own words: {said}");
        }
        heard(&folder, json!([{"id": "c00000001", "startRefused": null}]));
        assert_eq!(
            asking(&folder, "http://127.0.0.1:9").of("c3f9a02b1"),
            SavedStart::NotKnown,
            "negative: a list that was not cut refuses no cell it does not say"
        );
    }

    /// The review's I5 on 03f2ef762 (the coordinator's boundary): the decision on a cell while the controller is silent reads the list and
    /// the mark of its cut in one reading of the state. The review's two answers differ by their first cell deleted: 501 cells, the only
    /// refusal at place 501 (`c000001f5`), past the cut; 500 cells, the same refusal at place 500, kept. Each refuses the start of that
    /// cell. The decision is its reading's alone: a list taken after the reading changes nothing of it.
    #[test]
    fn a_silent_controller_s_word_on_a_cell_is_one_reading_of_its_last_list() {
        let words = crate::tests::RECORD_WAITS;
        let long = crate::tests::cells_past_the_cut("c000001f5", &[(501, words)]);
        let short = json!(long.as_array().unwrap()[1..].to_vec());
        let held = TestFolder::new("saved-one-reading-state");
        let known = KnownCells::new(Arc::new(crate::state::ScoutState::load(&held.path.join("state.json"), 0)));
        for (answer, what) in [(&long, "501 cells: past the cut"), (&short, "500 cells: kept, with its refusal")] {
            known.take(&json!({"ok": true, "cells": answer}));
            let decided = SavedStarts::last_word(&known.last_list(), "c000001f5");
            assert!(matches!(decided, SavedStart::Refused(_)), "{what}: {decided:?}");
            let folder = TestFolder::new("saved-one-reading");
            heard(&folder, answer.clone());
            let nobody = asking(&folder, "http://127.0.0.1:9");
            assert!(
                matches!(nobody.of("c000001f5"), SavedStart::Refused(_)),
                "{what}: a scout of its state.json, its controller silent"
            );
        }
        known.take(&json!({"ok": true, "cells": long}));
        let reading = known.last_list();
        known.take(&json!({"ok": true, "cells": [{"id": "c000001f5", "startRefused": null}]}));
        let SavedStart::Refused(StartRefused { words: said, .. }) = SavedStarts::last_word(&reading, "c000001f5") else {
            panic!("the reading decides alone: a list taken after it changes nothing of it");
        };
        assert!(said.contains("500"), "past the cut of the list it read: {said}");
        assert_eq!(
            SavedStarts::last_word(&known.last_list(), "c000001f5"),
            SavedStart::NotKnown,
            "negative: a new reading lets it through"
        );
    }

    /// The review's I5 on 03f2ef762, held by the count of the state's holds: what a silent controller says of a cell is one reading of its
    /// last list. Two readings decide alike where nothing changes between them, and a test changes nothing inside one call: their count
    /// alone tells the one from the other, without a race of time.
    #[test]
    fn a_silent_controller_s_word_on_a_cell_holds_the_state_once() {
        let folder = TestFolder::new("saved-one-hold");
        heard(&folder, crate::tests::cells_past_the_cut("c000001f5", &[(501, crate::tests::RECORD_WAITS)]));
        let state = Arc::new(crate::state::ScoutState::load(&folder.path.join("state.json"), 0));
        let nobody = asking_on(&folder, "http://127.0.0.1:9", Arc::clone(&state));
        for (id, what) in [("c000001f5", "past the cut"), ("c00000001", "kept, unrefused")] {
            let before = state.holds();
            let decided = nobody.unheard(id);
            assert_eq!(state.holds() - before, 1, "{id}, {what}: one hold of the state decides, and it decided {decided:?}");
        }
    }

    /// Issue #772 (Н065): the controller was busy with a stop on the group's card for up to 40 s, and the machine waited 5 s for its word on a
    /// fallen model: unheard, the model came up on the card given to another one. A controller that took the question is heard out; one that
    /// is not there is not waited for, and a machine that boots waits for neither.
    #[test]
    fn a_controller_busy_with_a_change_of_models_is_heard_out_after_a_fall() {
        assert_eq!(SavedStarts::WAITS.taken, Duration::from_secs(5));
        assert_eq!(SavedStarts::WAITS.after_fall, Duration::from_secs(45));
        let folder = TestFolder::new("saved-busy");
        let taken = "this card has another assembly";
        let busy = StandIn::serving(move |_| {
            std::thread::sleep(Duration::from_millis(600));
            StandIn::answer("200 OK", json!({"ok": false, "refused": true, "error": taken}).to_string().as_bytes())
        });
        let waits = Waits { taken: Duration::from_millis(150), after_fall: Duration::from_secs(20) };
        let asking = |controller: &str| SavedStarts { waits, ..asking(&folder, controller) };
        assert_eq!(
            asking(busy.address()).after_fall("c3f9a02b1"),
            SavedStart::Refused(StartRefused::words(taken.to_string())),
            "its word came late, and it is its word"
        );
        assert_eq!(asking(busy.address()).of("c3f9a02b1"), SavedStart::NotKnown, "negative: a boot does not wait for it");
        let nobody = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap();
        assert_eq!(asking(&format!("http://{nobody}")).after_fall("c3f9a02b1"), SavedStart::NotKnown, "negative: nobody there");
    }

    #[test]
    fn the_controller_is_asked_for_the_cell_by_its_name_with_the_fleet_s_token() {
        let folder = TestFolder::new("saved-asks");
        let said = json!({"ok": true, "request": {"cellId": "c3f9a02b1", "modelPath": "m"}});
        let controller = StandIn::serving(move |_| StandIn::answer("200 OK", said.to_string().as_bytes()));
        let got = asking(&folder, controller.address()).of("c3f9a02b1");
        assert_eq!(
            got,
            SavedStart::Request(Map::from_iter([
                ("cellId".to_string(), json!("c3f9a02b1")),
                ("modelPath".to_string(), json!("m"))
            ]))
        );
        assert_eq!(controller.targets(), ["/api/fleet/cell-start?hostId=the%20box&cell=c3f9a02b1"], "by its name, never a port");
        assert!(controller.asked()[0].contains("X-Caravan-Token: fleet"));
    }

    #[test]
    fn no_such_cell_is_said_and_every_other_silence_is_not_known() {
        let folder = TestFolder::new("saved-silence");
        let answering = |body: Value| StandIn::serving(move |_| StandIn::answer("200 OK", body.to_string().as_bytes()));
        let none = answering(json!({"ok": true, "request": null}));
        assert_eq!(asking(&folder, none.address()).of("c3f9a02b1"), SavedStart::NoCell);
        let cannot = answering(json!({"ok": false, "error": "cell has no saved model"}));
        assert_eq!(
            asking(&folder, cannot.address()).of("c3f9a02b1"),
            SavedStart::NotKnown,
            "it cannot be started as it stands: the machine goes by what it has"
        );
        let old = StandIn::serving(|_| StandIn::answer("404 Not Found", b"nothing here"));
        assert_eq!(
            asking(&folder, old.address()).of("c3f9a02b1"),
            SavedStart::NotKnown,
            "a controller of before this asks nothing of anybody"
        );
        let refused = answering(
            json!({"ok": false, "refused": true, "error": "c3f9a02b1 would start on GPU 1, which the on-demand group g1 holds while it is on"}),
        );
        assert_eq!(
            asking(&folder, refused.address()).of("c3f9a02b1"),
            SavedStart::Refused(StartRefused::words(
                "c3f9a02b1 would start on GPU 1, which the on-demand group g1 holds while it is on".to_string()
            )),
            "issue #344: a start the controller refuses is no silence — the machine does not go by what it has"
        );
        let strange = answering(json!({"ok": true}));
        assert_eq!(asking(&folder, strange.address()).of("c3f9a02b1"), SavedStart::NotKnown);
        assert_eq!(asking(&folder, "").of("c3f9a02b1"), SavedStart::NotKnown, "no controller named");
        assert_eq!(asking(&folder, "http://127.0.0.1:9").of("c3f9a02b1"), SavedStart::NotKnown, "nobody there");
    }
}
