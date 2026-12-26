#!/usr/bin/env python3
"""Exercise the Rust lock graph with small source fragments, without a Rust build."""
import unittest

from lock_graph import Graph

SAMPLE = '''
pub struct Doc { doc: Mutex<Map> }
impl Doc {
    fn locked(&self) -> MutexGuard<'_, Map> { self.doc.lock().unwrap_or_else(PoisonError::into_inner) }
    pub fn read<R>(&self, look: impl FnOnce(&Map) -> R) -> R { look(&self.locked()) }
}
#[derive(Default)] pub struct Kept { n: u32 }
pub struct Pages { kept: Mutex<Kept>, other: Mutex<u8>, trait_side: Mutex<u8>, lone: Mutex<u8>, spare: Mutex<u8>, cond: Mutex<u8>, late: Mutex<u8>, value: Mutex<u8>, mapped: Mutex<u8>, tried: Mutex<u8>, cells: Mutex<BTreeMap<String, Weak<Mutex<()>>>> }
impl Pages {
    fn kept(&self) -> MutexGuard<'_, Kept> { self.kept.lock().unwrap() }
    pub fn take(&self, open: impl FnOnce() -> bool) -> Option<u8> { let mut kept = self.kept(); if !open() { return None; } kept.n = 1; None }
    pub fn demand(&self) -> u32 { let kept = self.kept(); kept.n }
    pub fn for_cell(&self) -> Arc<Mutex<()>> { let cells = self.cells.lock().unwrap(); Arc::new(Mutex::new(())) }
}
pub trait Hands { fn start(&self) -> bool; }
pub struct Real<'a> { app: &'a App }
impl Hands for Real<'_> { fn start(&self) -> bool { self.app.admin.read(|_| true) } }
pub struct Mark<'a> { app: &'a App }
impl Drop for Mark<'_> { fn drop(&mut self) { *self.app.pages.late.lock().unwrap() = 1; } }
pub struct Turns { taken: Mutex<BTreeSet<u32>>, freed: Condvar }
pub struct Turn<'t> { turns: &'t Turns }
impl Turns {
    pub fn take(&self, n: &u32) -> Turn<'_> { let mut taken = self.freed.wait_while(self.taken.lock().unwrap(), |taken| taken.contains(n)).unwrap(); taken.insert(1); Turn { turns: self } }
}
impl Drop for Turn<'_> { fn drop(&mut self) { self.turns.taken.lock().unwrap().remove(&1); self.turns.freed.notify_all(); } }
pub struct Places { taken: Mutex<BTreeSet<u32>>, freed: Condvar }
pub struct Place<'t> { places: &'t Places }
impl Places {
    pub fn take(&self) -> Place<'_> { let mut taken = self.freed.wait_while(self.taken.lock().unwrap(), |taken| taken.contains(&1)).unwrap(); taken.insert(1); Place { places: self } }
    pub fn try_take(&self) -> Option<Place<'_>> { self.taken.lock().unwrap().insert(1).then(|| Place { places: self }) }
    fn let_go(&self) { self.taken.lock().unwrap().remove(&1); self.freed.notify_one(); }
}
impl Drop for Place<'_> { fn drop(&mut self) { self.places.let_go(); } }
pub struct App { pub admin: Doc, pub pages: Arc<Pages>, pub turns: Turns, pub places: Places }
pub struct Talk<'a> { app: &'a App, hands: Box<dyn Hands + 'a> }
impl<'a> Talk<'a> {
    fn messages(&self) -> &'a Arc<Pages> { &self.app.pages }
    fn on_card(&self) -> bool { self.app.admin.read(|_| true) }
    fn by_result(&self) { self.messages().take(|| self.on_card()); }
    fn list(&self) -> u32 { self.app.admin.read(|doc| self.said()) }
    fn said(&self) -> u32 { self.app.pages.demand() }
    fn by_variable(&self) { let open = || self.app.admin.read(|_| true); let held = self.app.pages.other.lock().unwrap(); let x = open(); }
    fn other_back(&self) { self.app.admin.read(|_| { *self.app.pages.other.lock().unwrap() = 1; }) }
    fn by_trait(&self) { let held = self.app.pages.trait_side.lock().unwrap(); self.hands.start(); }
    fn trait_back(&self) { self.app.admin.read(|_| { let g = self.app.pages.trait_side.lock(); }) }
    fn by_drop(&self) { self.app.admin.read(|_| { let mark = Mark::of(self.app); 1 }); }
    fn drop_back(&self) { let held = self.app.pages.late.lock().unwrap(); self.on_card(); }
    fn by_action(&self) { let lock = Some(self.app.pages.for_cell()); let _action = lock.as_ref().map(|one| one.lock().unwrap_or_else(PoisonError::into_inner)); self.on_card(); }
    fn action_back(&self) { self.app.admin.read(|_| { let one = self.app.pages.for_cell(); let g = one.lock().unwrap(); 1 }); }
    fn by_turn(&self) { let turn = self.app.turns.take(&1); self.on_card(); }
    fn turn_back(&self) { self.app.admin.read(|_| { let told = |n: &u32| self.taken_in_turn(&self.app.turns.take(n)); [1].iter().map(told).count() }); }
    fn taken_in_turn(&self, turn: &Turn<'_>) -> u32 { 1 }
    fn by_mapped(&self) { let told = |n: &u32| self.on_card(); let held = self.app.pages.mapped.lock().unwrap(); [1].iter().map(told).count(); }
    fn mapped_back(&self) { self.app.admin.read(|_| { *self.app.pages.mapped.lock().unwrap() = 1; }) }
    fn no_ring_place(&self) { let place = self.app.places.take(); self.on_card(); }
    fn no_ring_place_back(&self) { self.app.admin.read(|_| { if let Some(place) = self.app.places.try_take() { 1 } else { 2 } }); }
    fn no_ring_tried(&self) { let held = self.app.pages.tried.lock().unwrap(); self.on_card(); }
    fn no_ring_tried_back(&self) { self.app.admin.read(|_| { let held = self.app.pages.tried.try_lock(); 1 }); }
    fn no_ring_temporary(&self) { let n = *self.app.pages.lone.lock().unwrap(); self.on_card(); }
    fn no_ring_back(&self) { self.app.admin.read(|_| { *self.app.pages.lone.lock().unwrap() = 1; }) }
    fn no_ring_thread(&self) { let held = self.app.pages.spare.lock().unwrap(); std::thread::spawn(move || self.on_card()); }
    fn no_ring_thread_back(&self) { self.app.admin.read(|_| { *self.app.pages.spare.lock().unwrap() = 1; }) }
    fn no_ring_condition(&self) { if *self.app.pages.cond.lock().unwrap() == 1 { self.on_card(); } }
    fn no_ring_condition_back(&self) { self.app.admin.read(|_| { *self.app.pages.cond.lock().unwrap() = 1; }) }
    fn no_ring_dropped(&self) { let held = self.app.pages.value.lock().unwrap(); drop(held); self.on_card(); }
    fn no_ring_dropped_back(&self) { self.app.admin.read(|_| { *self.app.pages.value.lock().unwrap() = 1; }) }
}
impl<'a> Mark<'a> { pub fn of(app: &'a App) -> Self { Self { app } } }
'''


class LockOrderTests(unittest.TestCase):
    def test_only_the_known_cycles(self):
        graph = Graph({"admin/src/sample.rs": SAMPLE})
        expected = {"Pages.kept", "Pages.other", "Pages.trait_side", "Pages.late", "Pages::for_cell()", "Turn (queue)", "Pages.mapped"}
        pairs = {frozenset((a, b)) for a, b in graph.edges if a != b and (b, a) in graph.edges}
        self.assertEqual(pairs, {frozenset(("Doc.doc", lock)) for lock in expected})
        self.assertEqual(graph.rings(), [sorted(expected | {"Doc.doc"})])
        # Each negative control has a real edge in one direction. Losing the lock entirely would also hide an inversion.
        for lock in ("Pages.lone", "Pages.spare", "Pages.cond", "Pages.value", "Place (queue)", "Pages.tried"):
            with self.subTest(lock=lock):
                self.assertNotEqual(("Doc.doc", lock) in graph.edges, (lock, "Doc.doc") in graph.edges)

    def test_both_paths_are_readable(self):
        from check_lock_order import LockOrder

        graph = Graph({"admin/src/sample.rs": SAMPLE})
        report = "\n".join(LockOrder("scout", graph).problems())
        for words in ("holds Doc.doc", "waits for Pages.kept", "holds Pages.kept", "waits for Doc.doc",
                      "Talk::list", "Talk::said", "Pages::demand", "Talk::by_result", "Talk::on_card"):
            self.assertIn(words, report)
        self.assertRegex(report, r"sample\.rs:\d+")

    DOCUMENTS = """
    struct Store { doc: Mutex<u8>, held: Mutex<u8> }
    impl Store {
        fn edit(&self, change: impl FnOnce()) {
            let writer = self.held.lock().unwrap();
            let lock = self.doc.lock().unwrap();
            change();
        }
    }
    struct AdminStore { store: Store }
    impl AdminStore { fn saving(&self, change: impl FnOnce()) { self.store.edit(change); } }
    struct AgentAccess { doc: Mutex<u8> }
    impl AgentAccess {
        fn with_current(&self, use_it: impl FnOnce()) { let guard = self.doc.lock().unwrap(); use_it(); }
    }
    struct App { admin: AdminStore, nominations: Store, agent_access: AgentAccess }
    struct Book;
    impl Book { fn edit(store: &Store) { store.edit(|| {}); } }
    fn recheck(app: &App) { app.admin.saving(|| app.agent_access.with_current(|| {})); }
    fn write(app: &App, other: &Store) { app.agent_access.with_current(|| Book::edit(DOCUMENT)); }
    """

    def documents(self, source):
        return Graph({"admin/src/documents.rs": self.DOCUMENTS.replace("DOCUMENT", source)})

    def test_agent_rights_between_distinct_documents(self):
        graph = self.documents("&app.nominations")
        self.assertIn(("Store.doc", "AgentAccess.doc"), graph.edges)
        self.assertIn(("AgentAccess.doc", "Store.doc@app.nominations"), graph.edges)
        self.assertIn(("AgentAccess.doc", "Store.held@app.nominations"), graph.edges)
        self.assertEqual(graph.rings(), [])

    def test_admin_under_agent_rights_is_still_a_cycle(self):
        direct = self.DOCUMENTS.replace("Book::edit(DOCUMENT)", "app.admin.saving(|| {})")
        self.assertTrue(Graph({"admin/src/direct.rs": direct}).rings())
        for source in ("&app.admin.store", "other"):
            with self.subTest(source=source):
                graph = self.documents(source)
                self.assertIn(("AgentAccess.doc", "Store.doc"), graph.edges)
                self.assertTrue(any({"Store.doc", "AgentAccess.doc"} <= set(ring) for ring in graph.rings()))

    def test_scout_cell_is_not_a_standard_wrapper(self):
        from check_lock_order import LockOrder

        source = """
        pub struct Cell { facts: Mutex<CellFacts>, restart: Mutex<Restart> }
        impl Cell {
            fn observe(cell: &Cell) {
                let facts = cell.facts.lock().unwrap();
                let restart = cell.restart.lock().unwrap();
            }
            pub fn facts(&self) -> MutexGuard<'_, CellFacts> { self.facts.lock().unwrap() }
            pub fn restart(&self) -> MutexGuard<'_, Restart> { self.restart.lock().unwrap() }
        }
        """
        graph = Graph({
            "scout/src/cells/table.rs": source,
            "scout/src/cells/actions.rs": """
            fn resume(cell: &Arc<Cell>) { let restart = cell.restart(); let facts = cell.facts(); }
            """,
        })
        self.assertEqual(graph.rings(), [["Cell.facts", "Cell.restart"]])
        report = "\n".join(LockOrder("scout", graph).problems())
        for name in ("observe", "resume", "Cell.facts", "Cell.restart"):
            self.assertIn(name, report)

    def test_three_way_cycle(self):
        from check_lock_order import LockOrder

        source = """struct Three { x: Mutex<u8>, y: Mutex<u8>, z: Mutex<u8> }
        impl Three {
            fn xy(&self) { let x = self.x.lock(); let y = self.y.lock(); }
            fn yz(&self) { let y = self.y.lock(); let z = self.z.lock(); }
            fn zx(&self) { let z = self.z.lock(); let x = self.x.lock(); }
        }"""
        report = "\n".join(LockOrder("proxy", Graph({"proxy/src/main.rs": source})).problems())
        for name in ("Three::xy", "Three::yz", "Three::zx"):
            self.assertIn(name, report)

    def test_stale_exceptions_fail_only_in_their_program(self):
        from check_lock_order import LockOrder

        graph = Graph({"admin/src/no_locks.rs": "fn main() {}"})
        self.assertEqual(list(LockOrder("proxy", graph).problems()), [])
        stale = list(LockOrder("admin", graph).problems())
        self.assertEqual(len(stale), 2)
        self.assertTrue(all("stale" in problem for problem in stale))


if __name__ == "__main__":
    unittest.main()
