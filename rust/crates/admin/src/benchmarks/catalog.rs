//! The benchmarks page's catalogue: ONE table of what a benchmark is, which group it belongs to,
//! which kinds of work it shows, which source publishes it, and where a person reads more. The page's explanations and anchors
//! are words of the shared dictionary (static/js/i18n), named here by key — the table holds the
//! facts, the dictionary holds the languages, and `scripts/check_bench_catalog.py` holds them to
//! each other. Values are NOT here: they come from the sources, each with its own version and
//! snapshot, because two versions of one benchmark are two different measurements.

use serde_json::{Value, json};

/// One benchmark as the catalogue names it.
pub struct Bench {
    /// The key a value carries.
    pub key: &'static str,
    /// The group it stands in.
    pub group: &'static str,
    /// Its name as people write it.
    pub name: &'static str,
    /// The version the source publishes now; "" when the source names none.
    pub version: &'static str,
    /// When this row's version and address were last checked against the source.
    pub snapshot: &'static str,
    /// The source that publishes it.
    pub source: &'static str,
    /// Where a person reads the benchmark itself.
    pub url: &'static str,
    /// The dictionary key of its plain-language explanation.
    pub desc_key: &'static str,
    /// The dictionary key of its human/expert anchors.
    pub anchors_key: &'static str,
    /// What a number of it is: "%", "Elo", "index" or "pass^1".
    pub unit: &'static str,
    /// The kinds of work a high score of it says the model is good at, by [`Kind::id`], the main
    /// one first (issue #331).
    pub shows: &'static [&'static str],
}

/// One kind of work, named in plain words: the answer to «what is this model good at — the back
/// end, the front end, planning?» (the owner, 2026-11-30). A benchmark shows one or more of them.
/// A kind no benchmark shows stays in the table all the same: the page then says that nothing on
/// it measures that work — dropped from the table, the work would read as forgotten, not as unmeasured.
pub struct Kind {
    /// Its key.
    pub id: &'static str,
    /// The dictionary key of its short name.
    pub label_key: &'static str,
    /// The dictionary key of its one plain sentence: what a model good at it does.
    pub desc_key: &'static str,
}

/// One skill group.
pub struct Group {
    /// Its key.
    pub id: &'static str,
    /// The dictionary key of its name.
    pub label_key: &'static str,
    /// The dictionary key of what it gathers.
    pub desc_key: &'static str,
}

/// One outside source of values.
pub struct Source {
    /// Its key.
    pub id: &'static str,
    /// Its name as people write it.
    pub name: &'static str,
    /// Its home page.
    pub url: &'static str,
    /// The dictionary key of what it measures and how.
    pub desc_key: &'static str,
}

/// The catalogue.
pub struct BenchCatalog;

impl BenchCatalog {
    /// The day every row's version and address were checked against its source.
    pub const CHECKED: &'static str = "2026-11-12";

    /// The groups, in the order the page shows them.
    pub const GROUPS: [Group; 5] = [
        Group { id: "agentic", label_key: "benchGroupAgentic", desc_key: "benchGroupAgenticDesc" },
        Group { id: "knowledge", label_key: "benchGroupKnowledge2", desc_key: "benchGroupKnowledge2Desc" },
        Group { id: "code", label_key: "benchGroupCode2", desc_key: "benchGroupCode2Desc" },
        Group { id: "preference", label_key: "benchGroupPreference", desc_key: "benchGroupPreferenceDesc" },
        Group { id: "composite", label_key: "benchGroupComposite", desc_key: "benchGroupCompositeDesc" },
    ];

    /// The kinds of work, in the order the page names them: code first, then thinking, then the rest.
    pub const KINDS: [Kind; 10] = [
        Kind { id: "front", label_key: "benchKindFront", desc_key: "benchKindFrontDesc" },
        Kind { id: "back", label_key: "benchKindBack", desc_key: "benchKindBackDesc" },
        Kind { id: "planning", label_key: "benchKindPlanning", desc_key: "benchKindPlanningDesc" },
        Kind { id: "algorithms", label_key: "benchKindAlgorithms", desc_key: "benchKindAlgorithmsDesc" },
        Kind { id: "reasoning", label_key: "benchKindReasoning", desc_key: "benchKindReasoningDesc" },
        Kind { id: "knowledge", label_key: "benchKindKnowledge", desc_key: "benchKindKnowledgeDesc" },
        Kind { id: "reliability", label_key: "benchKindReliability", desc_key: "benchKindReliabilityDesc" },
        Kind { id: "computer_use", label_key: "benchKindComputerUse", desc_key: "benchKindComputerUseDesc" },
        Kind { id: "people_choice", label_key: "benchKindPeopleChoice", desc_key: "benchKindPeopleChoiceDesc" },
        Kind { id: "overall", label_key: "benchKindOverall", desc_key: "benchKindOverallDesc" },
    ];

    /// The sources that publish values. `hf` and `openllm` are read by the existing quality
    /// machinery (model cards, the Open LLM Leaderboard); the rest by this page's own readers.
    pub const SOURCES: [Source; 10] = [
        Source {
            id: "aa",
            name: "Artificial Analysis",
            url: "https://artificialanalysis.ai/leaderboards/models",
            desc_key: "benchSourceAa",
        },
        Source {
            id: "aa-coding",
            name: "AA Coding Agents",
            url: "https://artificialanalysis.ai/agents/coding-agents",
            desc_key: "benchSourceAaCoding",
        },
        Source { id: "livebench", name: "LiveBench", url: "https://livebench.ai", desc_key: "benchSourceLivebench" },
        Source { id: "lmarena", name: "LMArena", url: "https://lmarena.ai/leaderboard", desc_key: "benchSourceLmarena" },
        Source { id: "swebench", name: "SWE-bench", url: "https://www.swebench.com", desc_key: "benchSourceSwebench" },
        Source { id: "tbench", name: "Terminal-Bench", url: "https://www.tbench.ai", desc_key: "benchSourceTbench" },
        Source { id: "tau", name: "τ-bench", url: "https://taubench.com", desc_key: "benchSourceTau" },
        Source { id: "osworld", name: "OSWorld", url: "https://os-world.github.io", desc_key: "benchSourceOsworld" },
        Source { id: "hf", name: "HF model cards", url: "https://huggingface.co", desc_key: "benchSourceHf" },
        Source {
            id: "openllm",
            name: "Open LLM Leaderboard",
            url: "https://huggingface.co/open-llm-leaderboard",
            desc_key: "benchSourceOpenllm",
        },
    ];

    /// The permanent resource list the page shows: where the comparisons already exist.
    pub const RESOURCES: [(&'static str, &'static str); 7] = [
        ("LiveBench", "https://livebench.ai"),
        ("Terminal-Bench", "https://www.tbench.ai"),
        ("SWE-bench", "https://www.swebench.com"),
        ("LMArena", "https://lmarena.ai"),
        ("Artificial Analysis", "https://artificialanalysis.ai"),
        ("Vals AI", "https://www.vals.ai"),
        ("Hugging Face", "https://huggingface.co"),
    ];

    /// Every benchmark row, in the page's order. The rows stand in `benches.rs`: the table is
    /// long, and it changes for one reason — a source publishes something new.
    pub fn all() -> Vec<&'static Bench> {
        super::benches::BENCHES.iter().collect()
    }

    /// The row of a key; `None` for a key the catalogue does not name.
    pub fn of(key: &str) -> Option<&'static Bench> {
        Self::all().into_iter().find(|bench| bench.key == key)
    }

    /// The catalogue as the page reads it: groups, kinds of work, benchmarks, sources, resources.
    pub fn json() -> Value {
        let groups: Vec<Value> = Self::GROUPS
            .iter()
            .map(|group| json!({"id": group.id, "labelKey": group.label_key, "descKey": group.desc_key}))
            .collect();
        let kinds: Vec<Value> =
            Self::KINDS.iter().map(|kind| json!({"id": kind.id, "labelKey": kind.label_key, "descKey": kind.desc_key})).collect();
        let benches: Vec<Value> = Self::all()
            .into_iter()
            .map(|bench| {
                json!({"key": bench.key, "group": bench.group, "name": bench.name, "version": bench.version,
                       "snapshot": bench.snapshot, "source": bench.source, "url": bench.url,
                       "descKey": bench.desc_key, "anchorsKey": bench.anchors_key, "unit": bench.unit,
                       "shows": bench.shows})
            })
            .collect();
        let sources: Vec<Value> = Self::SOURCES
            .iter()
            .map(|source| json!({"id": source.id, "name": source.name, "url": source.url, "descKey": source.desc_key}))
            .collect();
        let resources: Vec<Value> = Self::RESOURCES.iter().map(|(name, url)| json!({"name": name, "url": url})).collect();
        json!({"groups": groups, "kinds": kinds, "benches": benches, "sources": sources, "resources": resources,
               "checked": Self::CHECKED})
    }
}
