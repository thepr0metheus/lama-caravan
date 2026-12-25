//! The packages added by link, as the registry takes them (#224): the texts the controller's data holds (`EngineAdds`), each read once,
//! and read again only when those texts change. Each is an engine of the catalog's list, with its words, its jobs, its licence and its
//! plan, so /params gives it a column and a machine installs it. A package a runner starts is a runner too — a tab of the cell form, a
//! start —, by the rule a package of the catalog no class takes goes by (`PackageRunners::of`): one whose cells are llama.cpp's
//! (`cell.llama_config`, #322) is a fork of llama.cpp, started as llama.cpp's own server is, from its version folder (`LlamaForkRunner`);
//! one that says its start line (`[start]`, #398) starts by that line, which runs what its install laid in its version folder
//! (`PackageRunner`). A package of neither starts nothing. A stored package that no longer reads (a format the release after it holds
//! otherwise) is kept with its refusal, named, never dropped.

use super::package::{LinkRules, PackageFacts, PackageRefusal};
use super::package_runner::PackageRunners;
use super::{Runner, RunnerRegistry};
use crate::common::model_jobs::ModelJobs;
use rules::EnginePlan;
use std::sync::{Arc, Mutex, PoisonError};

/// One package added by link, as it reads now.
#[derive(Debug, Clone)]
pub struct LinkedPackage {
    /// The engine's id.
    pub id: String,
    /// What it says, or why it does not read.
    pub reading: Result<PackageFacts, PackageRefusal>,
}

/// Every package added by link, in the order the data keeps them, and the runners of those a runner starts (#322, #398).
#[derive(Default)]
pub struct LinkedPackages {
    packages: Vec<LinkedPackage>,
    /// The runners of the packages that read and that a runner starts (`PackageRunners::of`). Each is made once per reading of the texts
    /// and kept for the program's life, as its row's words are (forever.rs): the texts change when a person adds or takes away an engine,
    /// rarely.
    runners: Vec<&'static dyn Runner>,
}

impl std::fmt::Debug for LinkedPackages {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let runners: Vec<&str> = self.runners.iter().map(|runner| runner.row().id).collect();
        out.debug_struct("LinkedPackages").field("packages", &self.packages).field("runners", &runners).finish()
    }
}

impl LinkedPackages {
    /// The packages of `texts`, (id, text) each, held to the rules of a package added by link, and the runner of each that reads and that
    /// a runner starts. A package that reads was held to the line's grammar already: its runner is made of the same text.
    fn read(texts: &[(String, String)]) -> Self {
        let packages: Vec<LinkedPackage> =
            texts.iter().map(|(id, text)| LinkedPackage { id: id.clone(), reading: LinkRules::hold(id, text, None) }).collect();
        let runners = texts
            .iter()
            .zip(&packages)
            .filter(|(_, package)| package.reading.is_ok())
            .filter_map(|((id, text), _)| LinkRules::row(id, text).ok())
            .filter_map(|row| PackageRunners::of(row).ok().flatten())
            .map(|runner| -> &'static dyn Runner { Box::leak(runner) })
            .collect();
        Self { packages, runners }
    }

    /// The runner of the package `id`: a fork of llama.cpp or a package with its start line, added by link; none for any other id.
    pub fn runner(&self, id: &str) -> Option<&'static dyn Runner> {
        self.runners.iter().copied().find(|runner| runner.row().id == id)
    }

    /// The runners of the packages added by link, in the data's order.
    pub fn runners(&self) -> &[&'static dyn Runner] {
        &self.runners
    }

    /// The package of the engine `id`, or none.
    pub fn get(&self, id: &str) -> Option<&LinkedPackage> {
        self.packages.iter().find(|package| package.id == id)
    }

    /// Only a failed reading of this engine's own linked package blocks a saved build (#688).
    /// A built-in runner takes precedence over a stored link of the same name.
    pub(crate) fn assembly_refusal(&self, registry: &RunnerRegistry, engine: &str) -> Option<String> {
        if registry.own(engine) {
            return None;
        }
        self.get(engine)?.reading.as_ref().err().map(PackageRefusal::assembly_message)
    }

    /// Every one of them.
    pub fn all(&self) -> impl Iterator<Item = &LinkedPackage> {
        self.packages.iter()
    }

    /// The plan a scout installs the engine `id` from: its package's, when it reads.
    pub fn plan(&self, id: &str) -> Option<&EnginePlan> {
        self.get(id).and_then(|package| package.reading.as_ref().ok()).and_then(|facts| facts.plan.as_ref())
    }
}

/// The texts of the packages added by link, (id, text) each, in the data's order.
type Texts = Vec<(String, String)>;

/// The registry's memory of them: the texts last read, and what they read into.
#[derive(Default)]
pub(super) struct LinkedMemory {
    held: Mutex<(Texts, Arc<LinkedPackages>)>,
}

impl LinkedMemory {
    /// What `texts` read into: the reading kept, when they are the texts it was made of; read anew, and kept, when they changed.
    fn of(&self, texts: Texts) -> Arc<LinkedPackages> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.0 != texts {
            let read = Arc::new(LinkedPackages::read(&texts));
            *held = (texts, read);
        }
        Arc::clone(&held.1)
    }

    /// The reading last made: what the registry answers by between two readings of the controller's data.
    pub(super) fn last(&self) -> Arc<LinkedPackages> {
        Arc::clone(&self.held.lock().unwrap_or_else(PoisonError::into_inner).1)
    }
}

impl RunnerRegistry {
    /// The packages added by link, for the texts the controller's data holds now: (id, text) each, in the data's order.
    pub fn linked(&self, texts: Texts) -> Arc<LinkedPackages> {
        self.linked.of(texts)
    }

    /// What the engine `id` does (`engine.jobs`), as the vocabulary words it: its package's in the catalog (#363), else the package added
    /// by link's, by the reading last made; none for a runner of no package — a typed command does what its cell says, or nothing named.
    pub fn package_jobs(&self, id: &str) -> Vec<&'static str> {
        let id = rules::Coerce::strip(id).to_lowercase();
        let linked = self.linked.last();
        self.package_facts(&linked, &id).map_or_else(Vec::new, |facts| ModelJobs::of_words(&facts.jobs))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    const SAMPLE: &str = "format = 1\n\n[engine]\nid = \"sample\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Sample\"\n\n\
                          [source.git]\nurl = \"https://example.org/sample.git\"\ntag = \"v1\"\n\
                          commit = \"0123456789abcdef0123456789abcdef01234567\"\n\n[license]\nspdx = \"MIT\"\n";

    #[cfg(not(feature = "half_two"))]
    #[test]
    fn the_same_texts_are_read_once_and_new_ones_again() {
        let memory = LinkedMemory::default();
        let texts = vec![("sample".to_string(), SAMPLE.to_string())];
        let first = memory.of(texts.clone());
        assert!(Arc::ptr_eq(&first, &memory.of(texts.clone())), "the same texts: the reading kept");
        let changed = vec![("sample".to_string(), SAMPLE.replace("v1", "v2"))];
        let second = memory.of(changed);
        assert!(!Arc::ptr_eq(&first, &second), "negative: new texts are read anew");
        assert_eq!(second.plan("sample").map(EnginePlan::version), Some("v2"));
        assert!(memory.of(Vec::new()).all().next().is_none(), "none added: none read");
    }

    #[cfg(not(feature = "half_two"))]
    #[test]
    fn a_stored_package_that_does_not_read_is_kept_with_its_refusal() {
        let memory = LinkedMemory::default();
        let broken = SAMPLE.replace("[license]\nspdx = \"MIT\"\n", "");
        let read = memory.of(vec![("sample".to_string(), broken)]);
        let package = read.get("sample").unwrap();
        let refusal = package.reading.as_ref().unwrap_err();
        assert_eq!(refusal.at, "license.spdx", "{refusal}");
        assert_eq!(read.plan("sample"), None, "a package that does not read installs nothing");
    }

    /// A fork of llama.cpp added by link, by a neutral name: its cells llama.cpp's, its version folder llama.cpp's tree.
    pub(crate) const FORK: &str = "format = 1\n\n[engine]\nid = \"sierra-fork\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Sierra fork\"\n\n\
                                   [models]\nartifacts = [\"llm-gguf\"]\nformats = [\"gguf\"]\nmodel_field = \"MODEL_FILE\"\n\
                                   model_files = [\"MODEL_FILE\"]\ngive = \"file\"\n\n[server]\nhealth = \"/health\"\napi = \"openai\"\n\
                                   token_context = true\n\n[cell]\nllama_config = true\n\n[source.git]\n\
                                   url = \"https://example.org/sierra-fork.git\"\ntag = \"v1\"\n\
                                   commit = \"0123456789abcdef0123456789abcdef01234567\"\n\n[license]\nspdx = \"MIT\"\n";

    /// The fork of `FORK` whose package names a projector among the files it reads: one that sees pictures (#758).
    pub(crate) fn seeing_fork() -> String {
        FORK.replace("model_files = [\"MODEL_FILE\"]", "model_files = [\"MODEL_FILE\", \"MMPROJ_FILE\"]")
    }

    /// The package `text` of the fork `id`, held by the controller of `app` as one added by link, with an engine ID of its own.
    pub(crate) fn hold_fork(app: &crate::app::App, id: &str, text: &str) {
        let link = serde_json::json!({"url": "https://example.org/fork.git", "tag": "v1", "commit": "0123456789abcdef0123456789abcdef01234567"});
        let entry = serde_json::json!({"from": "link", "by": "admin", "at": 900, "agreed": [], "link": link, "package": text});
        app.admin.change(|doc| {
            doc.insert("addedEngines".to_string(), serde_json::json!({id: entry}));
        });
        app.admin.saving(|doc| crate::domain::engine_ids::EngineIds::ensure_for_engine(doc, &app.runners, id).unwrap());
    }

    /// Issue #322: a package added by link whose cells are llama.cpp's is a runner — the registry finds it by its id, the cell form gets
    /// its row, a start runs its server from its version folder laid out as llama.cpp's tree; a package of no such cells starts
    /// nothing yet, and an engine taken away leaves no runner behind.
    #[cfg(not(feature = "half_two"))]
    #[test]
    fn a_package_added_by_link_whose_cells_are_llama_cpp_s_is_a_runner_of_its_own() {
        let registry =
            RunnerRegistry::new(&super::super::RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() }).unwrap();
        assert!(!registry.knows("sierra-fork"), "negative: nothing added, no runner");
        let read =
            registry.linked(vec![("sierra-fork".to_string(), FORK.to_string()), ("sample".to_string(), SAMPLE.to_string())]);
        assert!(read.get("sierra-fork").unwrap().reading.is_ok(), "{:?}", read.get("sierra-fork"));
        let runner = registry.get("sierra-fork");
        assert_eq!(runner.row().id, "sierra-fork", "found by its id, not the stand-in");
        assert!(runner.row().llama_config, "its cells are llama.cpp's");
        assert_eq!(
            runner.server_binary(""),
            Some("$CARAVAN_ENGINE_HOME/build/bin/llama-server".to_string()),
            "llama.cpp's tree in its version folder"
        );
        assert_eq!(
            runner.row().min_scout,
            Some(super::super::llama::LlamaForkRunner::RUNS_FORKS),
            "held to the scout that runs it"
        );
        let own = runner.own_switches();
        assert!(!own.adds("ENABLE_JINJA") && !own.adds("ENABLE_WEBUI"), "#324: its package names no such field: {own:?}");
        let old = format!("meanings.jinja.fields = [\"ENABLE_JINJA\"]\n{FORK}");
        let read = registry.linked(vec![("sierra-fork".to_string(), old)]);
        assert!(read.get("sierra-fork").unwrap().reading.is_err(), "an old fork needs a package update");
        assert!(registry.get("llama-server").own_switches().adds("ENABLE_WEBUI"), "llama.cpp's own server adds every one");
        registry.linked(vec![("sierra-fork".to_string(), FORK.to_string()), ("sample".to_string(), SAMPLE.to_string())]);
        let rows = registry.registry_json();
        assert!(
            rows.as_array().unwrap().iter().any(|row| row["id"] == "sierra-fork" && row["llamaConfig"] == true),
            "the form's row"
        );
        let on: Vec<_> = rows.as_array().unwrap().iter().filter_map(|row| Some((&row["id"], row.get("optionalOn")?))).collect();
        assert_eq!(
            on,
            [(&serde_json::json!("sierra-fork"), &serde_json::json!(["OFFLOAD_MMPROJ"]))],
            "#758: its server has the projector on a card where a build says nothing of it; no engine of the program does"
        );
        assert!(!registry.knows("sample"), "negative: a package of no llama.cpp cells and no start line starts nothing");
        assert!(
            registry.all().all(|runner| runner.row().id != "sierra-fork"),
            "negative: the program's list stays the program's"
        );
        registry.linked(Vec::new());
        assert!(!registry.knows("sierra-fork"), "negative: taken away, no runner left to find");
    }

    /// A package added by link that says its start line (#398), by a neutral name: the crate's tests add it as a person would.
    pub(crate) const SERVE: &str = concat!(
        "format = 1\n\n[engine]\nid = \"sierra-serve\"\njobs = [\"llm\"]\n\n[words.name]\nen = \"Sierra serve\"\n\n",
        "[models]\nartifacts = [\"llm-gguf\"]\nformats = [\"gguf\"]\nmodel_field = \"MODEL_FILE\"\nmodel_files = [\"MODEL_FILE\"]\n",
        "give = \"file\"\n\n[server]\nhealth = \"/health\"\ndefault_health_path = \"/health\"\napi = \"openai\"\ntoken_context = true\n\n",
        "[start]\nfields = [\"CTX_SIZE\"]\ncommand = \"{home}/bin/serve --host {host} --port {port} --model {model}\"\n\n",
        "[[start.args]]\nwords = [\"--ctx\", \"{CTX_SIZE}\"]\n\n[[start.args]]\nwords = [\"{extra}\"]\n\n",
        "[start.env]\nSERVE_LIB = \"{home}/lib\"\n\n",
        "[source.git]\nurl = \"https://example.org/sierra-serve.git\"\ntag = \"v1\"\n",
        "commit = \"0123456789abcdef0123456789abcdef01234567\"\n\n[license]\nspdx = \"MIT\"\n"
    );

    /// Issue #398: a package added by link that says its start line is a runner of that line — the registry finds it by its id, the
    /// cell form gets its row with the fields its line names, its line runs what its install laid in its version's folder and takes
    /// the operator's words where it says so; the same package with no start line starts nothing, and none is left once it is taken away.
    #[cfg(not(feature = "half_two"))]
    #[test]
    fn a_package_added_by_link_that_says_its_start_line_starts_by_that_line() {
        let registry =
            RunnerRegistry::new(&super::super::RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() }).unwrap();
        let read = registry.linked(vec![("sierra-serve".to_string(), SERVE.to_string())]);
        assert!(read.get("sierra-serve").unwrap().reading.is_ok(), "{:?}", read.get("sierra-serve"));
        let runner = registry.get("sierra-serve");
        assert_eq!(runner.row().id, "sierra-serve", "found by its id, not the stand-in");
        assert!(runner.row().command_path && !runner.row().llama_config, "a cell of a command line, not llama.cpp's start");
        let config: crate::domain::build_fields::BuildFields = serde_json::from_value(serde_json::json!(
            {"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192", "EXTRA_ARGS": "--verbose"}
        ))
        .unwrap();
        assert_eq!(
            runner.command(&config).unwrap(),
            "\"$CARAVAN_ENGINE_HOME\"/bin/serve --host 127.0.0.1 --port \"$PORT\" \
             --model \"${LLAMA_MODELS_DIR:-$HOME/llama-model-cache}\"/m/q.gguf --ctx 8192 --verbose"
        );
        assert_eq!(runner.start_env(&config).unwrap(), [("SERVE_LIB".to_string(), "$CARAVAN_ENGINE_HOME/lib".to_string())]);
        assert!(runner.takes_extra_args() && runner.reads_home(), "its line says {{extra}} and {{home}}");
        assert_eq!(runner.asked_window(&config, Some(9)), Some(8192), "the window its line passes");
        let rows = registry.registry_json();
        let row = rows.as_array().unwrap().iter().find(|row| row["id"] == "sierra-serve").unwrap().clone();
        assert_eq!(row["start"], serde_json::json!({"fields": ["CTX_SIZE"], "extra": true}), "the form's row says its line");
        assert_eq!(row["words"]["name"]["en"], "Sierra serve", "in its own words");
        assert!(
            registry.all().all(|runner| runner.row().id != "sierra-serve"),
            "negative: the program's list stays the program's"
        );
        let (words, rest) = SERVE.split_once("[start]").unwrap();
        let silent = format!("{words}[source.git]{}", rest.split_once("[source.git]").unwrap().1);
        registry.linked(vec![("sierra-serve".to_string(), silent)]);
        assert!(!registry.knows("sierra-serve"), "negative: the same package with no start line starts nothing");
        registry.linked(Vec::new());
        assert!(!registry.knows("sierra-serve"), "negative: taken away, no runner left to find");
    }

    /// Issue #760: a package a link once added may still say `[trial]`, the section the format had while the caravan tried versions. It is
    /// the same engine as without it, whatever the section says: its facts, its row and its line. One letter off, the section is one the
    /// format never knew, and the package does not read.
    #[cfg(not(feature = "half_two"))]
    #[test]
    fn a_stored_package_that_still_says_a_trial_is_the_same_engine() {
        let engine = |section: &str| {
            let registry =
                RunnerRegistry::new(&super::super::RunnerDefaults { models_dir: "/m".into(), home: "/home/u".into() }).unwrap();
            let text = SERVE.replace("[start]\n", &format!("{section}[start]\n"));
            let facts = registry.linked(vec![("sierra-serve".to_string(), text)]).get("sierra-serve").unwrap().reading.clone()?;
            let runner = registry.get("sierra-serve");
            let config: crate::domain::build_fields::BuildFields = serde_json::from_value(
                serde_json::json!({"RUNNER": "sierra-serve", "MODEL_FILE": "m/q.gguf", "CTX_SIZE": "8192"}),
            )
            .unwrap();
            Ok::<_, PackageRefusal>((facts, runner.as_json(), runner.command(&config).unwrap()))
        };
        let plain = engine("").unwrap();
        for section in [
            "[trial]\ncontext_field = \"CTX_SIZE\"\nparallel_field = \"PARALLEL\"\n\n",
            "[trial]\ncontext_field = 7\nseconds = 900\n\n",
            "[trial]\n\n",
        ] {
            assert_eq!(engine(section).unwrap(), plain, "{section}");
        }
        let refused = engine("[trials]\n\n").unwrap_err();
        assert_eq!(refused.at, "trials", "negative: a section the format never knew: {refused}");
    }
}
