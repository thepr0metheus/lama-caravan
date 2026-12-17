//! The words a person gives any agent to finish a package (#224, «Дописать с агентом»): the link, the format field by field, the caravan's
//! parameters an engine's flags carry, the ways a model is given, how the package is checked — and the draft so far. The agent answers
//! with the TOML, which the person pastes back. Written from the program's own tables (the format's, the parameters', the jobs'), so the
//! words cannot say a field the format does not take. English, the language agents read code in.

use crate::common::model_jobs::ModelJobs;
use crate::domain::runner::LinkSeen;
use serde_json::Value;

/// The words.
pub struct AgentBrief;

impl AgentBrief {
    /// The format's one table: the fields a package says, each with its kind.
    const FORMAT: &'static str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../contract/engine_package.json"));

    /// What the package says of the memory a start takes and of the cards it lands on (#409, #410, #411).
    const MEMORY: [&'static str; 12] = [
        "- [memory] rule is fixed (with fixed_mib, who and why for the reservation), free (the engine sizes itself to what is free on",
        "  its card: floor_mib, the least a start needs free there, the field of vram-reserve adds what it leaves to others; reserve_mib,",
        "  what the engine leaves free itself), share (the engine takes a share of each card at its start, whatever its model: share,",
        "  0.01 to 1, stands for the field of gpu-memory where a start says none) or measure (weighed at the trial).",
        "  cell.llama_config = true implies gguf.",
        "  A package whose rule is not gguf or measure can say ram = nothing, resident, free-less (with ram_reserve_mib) or offload (the GiB",
        "  the field of cpu-offload says stay in memory, of each card the field of tensor-parallel counts).",
        "- [devices] cards_by = \"visible-gpus\" with cards_field: the cards of a start are the ones that field names (CUDA0,CUDA1),",
        "  every card where it names none. No meaning carries that field: it is the placement's, and a portable set never copies it.",
        "  cards_by = \"tensor-parallel\", with no cards_field: as many cards as the field of the meaning tensor-parallel counts, the",
        "  first of the machine; one card, the one the ENV pins, where it counts one.",
        "  Such a package says no one_card.",
    ];

    /// The words for the package of the repository `link` looked at, and the text `toml` it stands at now.
    pub fn of(link: &LinkSeen, toml: &str) -> String {
        let mut lines = vec![
            "Write the package of an engine for LAMA CARAVAN: one TOML file, caravan-engine.toml (format 1, TOML 1.0). It tells the".to_string(),
            "caravan how to install the engine on a machine and how to start its server. Answer with the whole file and nothing else.".to_string(),
            String::new(),
            format!("The engine's repository: {}, tag {}, commit {}.", link.url, link.tag, link.commit),
            "Read its README, its build files and, once it is built, its server's --help: the flags come from there.".to_string(),
            String::new(),
            "Rules:".to_string(),
            "- A field the format does not know is refused. An empty word, list or table is refused too: leave the field out instead.".to_string(),
            "- Keep [source.git] as it is below: it is the repository, tag and commit the caravan looked at, and installs.".to_string(),
            "- Say [words.name]. You may add [words.about], [words.benefits] (advantages), [words.minus] (limits), [words.needs]".to_string(),
            "  (what the engine needs). [words.fields.FIELD] explains a field in models.model_field, models.model_files,".to_string(),
            "  start.fields or page.field.".to_string(),
            "  Each table you say needs English (en); add zh, es, de, ru, ar where you can.".to_string(),
            "  Never write a field ending in _key: those are words of the caravan's own dictionary.".to_string(),
            format!("- engine.jobs is what the engine does, words of: {}.", ModelJobs::JOBS.join(", ")),
            "- [[install]] steps run with sh -c in the version's folder, ~/engines/<id>/<version>, as the machine's user, never as root:".to_string(),
            "  no sudo. What needs root (a compiler, CUDA, system libraries) is [needs]: tools, cuda, python, notes.".to_string(),
        ];
        lines.extend(Self::start());
        lines.push("- In [start] declare user substitutions in fields and conditions in switches. Use every declared field once or more. Do not declare model, placement or service fields.".to_string());
        lines.push(
            "- [models] give is how the engine takes a model of the library: file (one file) or folder (a folder). The engine is kept"
                .to_string(),
        );
        lines.push("  offline: it never downloads, the caravan does.".to_string());
        lines.push("- [models] checkpoint_folders names the folders of a checkpoint the engine reads beside its weights, as token2wav of".to_string());
        lines.push(
            "  Step-Audio 2: the /hf page downloads each whole with the weights, .pt and .onnx files included.".to_string(),
        );
        lines.extend(Self::MEMORY.map(str::to_string));
        lines.push(String::new());
        lines.push("Every field of the format, by its place and kind:".to_string());
        lines.extend(Self::fields());
        lines.push(String::new());
        lines.push(
            "How it is checked: the person pastes the file into the caravan's editor (/engines, Add by link, Description); every refusal"
                .to_string(),
        );
        lines.push("names its place and why. The licence is agreed to before an install, so say the true one.".to_string());
        lines.push(String::new());
        lines.push("The package so far:".to_string());
        lines.push(String::new());
        lines.push(toml.trim_end().to_string());
        lines.join("\n") + "\n"
    }

    /// The lines of the start line (#397, #398): its head and its holes, its groups and their rules, a field's hole, no files of its own,
    /// and the path its server answers on once it is ready.
    fn start() -> Vec<String> {
        vec![
            "- [start] command is the head of the line that starts the server, and it always stands: one command, no ; && | $( ) or >.".to_string(),
            "  Holes: {port} and {host} (both required in the command: listen on {host}, never 0.0.0.0), {model} (the model, as the".to_string(),
            "  library gives it) and {home} (the version's folder). Never put a hole in quotes: the caravan quotes its value itself.".to_string(),
            "- [[start.args]] are groups of words after the head, in their order: words = [\"--flag\", \"{FIELD}\"]. A group stands only".to_string(),
            "  where each of its holes has a value; unless = [\"auto\"] leaves it out at those values of its one field (the engine's own".to_string(),
            "  default), when = \"FIELD\" puts it in only while that switch is on. {name} (the model's name) and {extra} (the operator's".to_string(),
            "  own words, as a word of their own) stand in a group only; a package that takes no words of the operator writes no {extra}.".to_string(),
            "- A hole of a config field: {FIELD}; {FIELD=word}, the word where the cell leaves the field unset or empty; or".to_string(),
            "  {FIELD=unset|empty}, a word for each. Only a field the package names itself: models.model_field, models.model_files,".to_string(),
            "  start.fields, page.field. [start.env] takes the holes of the head.".to_string(),
            "- No [assets]: the caravan holds no file of this package, so the line runs what [[install]] laid in {home}.".to_string(),
            "- [server] health and default_health_path: the path the started server answers on once it is ready, both the same. A start".to_string(),
            "  and its trial wait for it; the trial of a package that says no default_health_path is refused.".to_string(),
        ]
    }

    /// `  place — kind[, required]` of each field of the format.
    fn fields() -> Vec<String> {
        let table: Value = serde_json::from_str(Self::FORMAT).unwrap_or(Value::Null);
        let mut out = Vec::new();
        Self::walk(table.get("fields"), "", &mut out);
        out
    }

    fn walk(fields: Option<&Value>, at: &str, out: &mut Vec<String>) {
        for field in fields.and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = field.get("name").and_then(Value::as_str) else { continue };
            let place = if at.is_empty() { name.to_string() } else { format!("{at}.{name}") };
            let kind = field.get("type").and_then(Value::as_str).unwrap_or("");
            let holds_tables = kind == "table" || kind == "tables" || field.get("value").and_then(Value::as_str) == Some("table");
            if holds_tables {
                let place = if kind == "map" { format!("{place}.<id>") } else { place };
                Self::walk(field.get("fields"), &place, out);
                continue;
            }
            let required = if field.get("required") == Some(&Value::Bool(true)) { ", required" } else { "" };
            let choices: Vec<&str> =
                field.get("choices").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            let choices = if choices.is_empty() { String::new() } else { format!(": {}", choices.join(", ")) };
            out.push(format!("  {place} — {kind}{required}{choices}"));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    #[test]
    fn the_words_name_every_field_of_the_format_the_link_and_the_draft() {
        let link = LinkSeen { url: "https://example.org/forge/fast".into(), tag: "v2".into(), commit: "0".repeat(40) };
        let brief = AgentBrief::of(&link, "format = 1\n");
        assert!(brief.contains("https://example.org/forge/fast, tag v2"), "{brief}");
        for place in [
            "engine.id — id, required",
            "words.name.en — text, required",
            "words.benefits.en — text, required",
            "words.fields.<id>.en — text, required",
            "start.command — text, required",
            "start.args.words — words, required",
            "start.folder_rule — word: picked, entry",
            "models.choices — words",
            "start.fields — config-fields",
        ] {
            assert!(brief.contains(place), "{place}: {brief}");
        }
        assert!(
            brief.contains("{port} and {host}") && brief.contains("No [assets]"),
            "what a package of the engine's own says of its start (#397): its address, and no files of its own"
        );
        for said in [
            "[[start.args]] are groups of words",
            "unless = [\"auto\"]",
            "when = \"FIELD\"",
            "{extra} (the operator's",
            "{FIELD=word}",
        ] {
            assert!(
                brief.contains(said),
                "#398: the line its reader builds — groups, their rules, the operator's words, a field's hole: {said}"
            );
        }
        assert!(brief.contains("declare user substitutions in fields") && brief.contains("conditions in switches"));
        assert!(
            brief.contains("[server] health and default_health_path"),
            "#398: a start of the line waits for the path its package says the server answers on"
        );
        assert!(brief.contains("start.switches — config-fields"));
        assert!(brief.contains("models give") || brief.contains("[models] give"), "the ways a model is given");
        assert!(
            brief.contains("[models] checkpoint_folders names the folders"),
            "and the folders a checkpoint is downloaded with (#338)"
        );
        assert!(brief.contains("file (one file) or folder (a folder)"), "the two ways a model is given");
        assert!(
            brief.contains("share (the engine takes a share of each card") && brief.contains("cards_by = \"tensor-parallel\""),
            "#411: the share of a card, the weights kept in memory and the cards a tensor parallel counts"
        );
        assert!(!brief.contains("hf-cache"), "negative: no hub cache, a way the format takes no more (#436)");
        assert!(brief.trim_end().ends_with("format = 1"), "the draft so far closes the words");
    }
}
