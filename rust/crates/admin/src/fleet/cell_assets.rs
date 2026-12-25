//! The cell servers themselves, the launchers and HTTP servers a command cell runs. The caravan keeps one copy, and each
//! machine fetches it: the shared files of `cells/`, which the controller reads off its disk, and the files an engine's package keeps
//! in its own folder (`[assets]`, docs/engine-packages.md), compiled into the program with the catalog. A scout lays them all side by
//! side in its `$HOME`: one name is one file, wherever the repository keeps it.

use crate::app::App;
use crate::domain::runner::PackageAssets;
use net::Sha256;
use rules::{AppError, Coerce};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// The assets of this controller.
pub struct CellAssets<'app> {
    app: &'app App,
}

impl<'app> CellAssets<'app> {
    /// The files of `cells/`: what the cells of many engines share (the base of a cell server, the rule of an engine's home), and the
    /// server of the engines next to the cells (Ollama, LM Studio), which have no package. moonshine's launcher, server and table of
    /// models are its package's own since #363 (`engines/moonshine/`, its `[assets]`).
    const ASSETS: [&'static str; 4] = ["cell_base.py", "engine_home.sh", "engine_cell_server.py", "run_engine.sh"];
    /// The groups of the runners whose rows are the program's own; a runner whose row is its package's names its files there. A group here
    /// may name a package's file: a custom command that runs run_tts.sh gets the voice clone's launcher and server, as its cell does.
    const RUNNERS: [(&'static str, &'static [&'static str]); 3] = [
        ("custom", &["run_tts.sh", "engine_home.sh", "cell_base.py", "tts_server.py", "tts_weights.json"]),
        ("ollama", &["run_engine.sh", "cell_base.py", "engine_cell_server.py"]),
        ("lmstudio", &["run_engine.sh", "cell_base.py", "engine_cell_server.py"]),
    ];

    /// The assets of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    fn folder(&self) -> PathBuf {
        self.app.paths.project_root.join("cells")
    }

    fn packages(&self) -> &'app PackageAssets {
        self.app.runners.assets()
    }

    fn hex(raw: &[u8]) -> String {
        Sha256::of(raw)
    }

    /// The bytes of the file a scout knows as `name`: a package's own or a shared one from `cells/`.
    /// None for a name of none of them, or a file of `cells/` the disk does not hold.
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.packages().file(name) {
            return Some(bytes.to_vec());
        }
        Self::ASSETS.contains(&name).then(|| std::fs::read(self.folder().join(name)).ok()).flatten()
    }

    /// Every name a scout may fetch: the files of `cells/` and the packages' folders.
    fn names(&self) -> Vec<&'static str> {
        Self::ASSETS.iter().copied().chain(self.packages().files().map(|(name, _)| name)).collect()
    }

    /// Each runner's group, as a scout asks for it: the program's own lists, then each package's.
    fn groups(&self) -> Vec<(&'app str, &'app [&'static str])> {
        Self::RUNNERS.iter().map(|(runner, names)| (*runner, *names)).chain(self.packages().groups()).collect()
    }

    /// `{assets, runners}`: what a scout compares its own copies against.
    pub fn manifest(&self) -> Value {
        let mut assets = Map::new();
        for name in self.names() {
            if let Some(raw) = self.read(name) {
                assets.insert(
                    name.to_string(),
                    json!({"sha256": Self::hex(&raw), "size": raw.len(), "executable": name.ends_with(".sh")}),
                );
            }
        }
        let runners: Map<String, Value> =
            self.groups().into_iter().map(|(runner, names)| (runner.to_string(), json!(names))).collect();
        json!({"assets": assets, "runners": runners})
    }

    /// One asset's bytes.
    pub fn bytes(&self, name: &str) -> Result<Vec<u8>, AppError> {
        if !self.names().contains(&name) {
            return Err(AppError::with_status(format!("unknown cell asset: {name}"), 404));
        }
        self.read(name).ok_or_else(|| AppError::with_status(format!("cell asset missing on controller: {name}"), 500))
    }

    fn assets_for(&self, runner: &str) -> &'app [&'static str] {
        let word = Coerce::strip(runner).to_lowercase();
        self.groups().into_iter().find(|(id, _)| *id == word).map_or(&[], |(_, names)| names)
    }

    /// The asset group whose launcher a command names; empty when it names none of the caravan's.
    fn group_for_command(&self, command: &str) -> &'app str {
        let launcher =
            command.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_' || letter == '.')).find(|word| {
                word.strip_prefix("run_").and_then(|rest| rest.strip_suffix(".sh")).is_some_and(|middle| !middle.is_empty())
            });
        let Some(launcher) = launcher else {
            return "";
        };
        self.groups().into_iter().find(|(_, names)| names.contains(&launcher)).map_or("", |(group, _)| group)
    }

    /// What a cell of this runner says in `/health` when it runs the version the caravan ships: the first 12 of the server's sha256.
    pub fn server_stamp(&self, runner: &str) -> String {
        let mut names: Vec<&str> = self.assets_for(runner).iter().copied().filter(|name| name.ends_with(".py")).collect();
        if names.is_empty() {
            return String::new();
        }
        names.sort_unstable();
        let mut parts = Vec::new();
        for name in names {
            match self.read(name) {
                Some(raw) => parts.push(raw),
                None => return String::new(),
            }
        }
        let hex = Self::hex(&parts.join(&b'\n'));
        hex.chars().take(12).collect()
    }

    /// What a running cell says it loaded against what the caravan ships: current, stale or unknown.
    pub fn source_state(&self, runner: &str, reported: &str, command: &str) -> &'static str {
        let group = self.group_for_command(command);
        let want = self.server_stamp(if group.is_empty() { runner } else { group });
        let got = Coerce::strip(reported);
        if want.is_empty() || got.is_empty() {
            return "unknown";
        }
        if got == want { "current" } else { "stale" }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{TestApp, TestFolder};

    #[test]
    fn a_command_names_its_group_by_its_launcher() {
        let folder = TestFolder::new("cell-assets-groups");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        assert_eq!(assets.group_for_command("bash ~/run_whisper.sh --x"), "whisper");
        assert_eq!(assets.group_for_command("run_tts.sh"), "custom");
        assert_eq!(assets.group_for_command("bash $HOME/run_basalt.sh \"$PORT\" x.basalt"), "basalt", "a package's launcher");
        assert_eq!(
            assets.group_for_command("bash $HOME/run_strata.sh \"$PORT\" x.gguf --family deepseek41"),
            "strata",
            "a DeepSeek cell runs Strata's launcher: the group of the package that lists it"
        );
        assert_eq!(assets.group_for_command("python server.py"), "");
        assert_eq!(assets.group_for_command("run_unknown.sh"), "");
    }

    #[test]
    fn a_runner_names_its_assets() {
        let folder = TestFolder::new("cell-assets-names");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        assert_eq!(
            assets.assets_for(" STRATA "),
            ["run_strata.sh", "engine_home.sh", "strata_launch.py", "qwen4_files.json"],
            "its package's list, the table of the Qwen4 builds among it (#529)"
        );
        assert_eq!(assets.assets_for("basalt"), ["run_basalt.sh", "engine_home.sh", "basalt_launch.py"], "its package's list");
        assert!(assets.assets_for("strata-ds").is_empty(), "a package that lists no files names no group of its own");
        assert!(assets.assets_for("llama-server").is_empty());
    }

    /// Issue #229: whisper's launcher and server live in its package's folder, and its table of sizes too (`[models] table`, #437), handed
    /// out by the name its server reads beside itself; a whisper cell is stamped by the server and the base the package names.
    #[test]
    fn whisper_s_files_and_its_table_of_sizes_are_its_package_s() {
        let folder = TestFolder::new("cell-assets-whisper");
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(folder.path.join("cells")).unwrap();
        std::fs::write(folder.path.join("cells/cell_base.py"), "class CellServer: pass\n").unwrap();
        let assets = CellAssets::of(&app);
        let server = include_bytes!("../../../../../engines/whisper/whisper_server.py");
        assert_eq!(assets.bytes("whisper_server.py").unwrap(), server, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("run_whisper.sh").unwrap(), include_bytes!("../../../../../engines/whisper/run_whisper.sh"));
        assert_eq!(
            assets.bytes("whisper_models.json").unwrap(),
            include_bytes!("../../../../../engines/whisper/whisper_models.json"),
            "the table of sizes its package declares"
        );
        let group = ["run_whisper.sh", "engine_home.sh", "cell_base.py", "whisper_models.json", "whisper_server.py"];
        assert_eq!(assets.assets_for("whisper"), group, "its package's list");
        let manifest = assets.manifest();
        assert_eq!(manifest["runners"]["whisper"], json!(group));
        assert_eq!(manifest["assets"]["whisper_models.json"]["executable"], json!(false), "offered, as a file to read");
        let stamp = &Sha256::of(&[b"class CellServer: pass\n".as_slice(), server.as_slice()].join(&b'\n'))[..12];
        let line = "env HF_HUB_OFFLINE=1 bash \"$HOME/run_whisper.sh\" \"$PORT\" large-v3 x";
        assert_eq!(assets.source_state("whisper", stamp, line), "current", "the server the package hands out, and the base");
        assert_eq!(assets.source_state("whisper", "0123456789ab", line), "stale", "negative: another server's stamp");
        assert_eq!(
            assets.bytes("nope.json").map_err(|error| error.status),
            Err(404),
            "negative: a name neither the program, nor cells/, nor a package holds"
        );
    }

    /// Issue #229: transcribe.cpp's launcher and server live in its package's folder, beside the shared files of `cells/` it names; a
    /// transcribe cell's line finds its group by the launcher, as before.
    #[test]
    fn transcribe_s_files_are_its_package_s() {
        let folder = TestFolder::new("cell-assets-transcribe");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let server = include_bytes!("../../../../../engines/transcribe/transcribe_server.py");
        assert_eq!(assets.bytes("transcribe_server.py").unwrap(), server, "the package's own file, as its folder holds it");
        assert_eq!(
            assets.bytes("run_transcribe.sh").unwrap(),
            include_bytes!("../../../../../engines/transcribe/run_transcribe.sh")
        );
        assert_eq!(
            assets.assets_for("transcribe"),
            ["run_transcribe.sh", "engine_home.sh", "cell_base.py", "transcribe_server.py"],
            "its package's list"
        );
        assert_eq!(assets.group_for_command("bash $HOME/run_transcribe.sh \"$PORT\" \"$LLAMA_MODELS_DIR/x.gguf\""), "transcribe");
        assert!(!CellAssets::ASSETS.contains(&"transcribe_server.py"), "negative: no file of cells/ any more");
    }

    /// Issue #229: SeamlessM4T's and NLLB's launchers and servers live in their packages' folders, each beside the shared files of `cells/`
    /// it names; a line finds its group by its launcher, as before.
    #[test]
    fn seamless_s_and_translate_s_files_are_their_packages() {
        let folder = TestFolder::new("cell-assets-seamless-translate");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let seamless = include_bytes!("../../../../../engines/seamless/seamless_server.py");
        let translate = include_bytes!("../../../../../engines/translate/translate_server.py");
        assert_eq!(assets.bytes("seamless_server.py").unwrap(), seamless, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("translate_server.py").unwrap(), translate, "the package's own file, as its folder holds it");
        assert_eq!(assets.assets_for("seamless"), ["run_seamless.sh", "engine_home.sh", "cell_base.py", "seamless_server.py"]);
        let group = ["run_translate.sh", "engine_home.sh", "cell_base.py", "nllb_models.json", "translate_server.py"];
        assert_eq!(assets.assets_for("translate"), group, "with the table its server finds its checkpoint by (#228)");
        assert_eq!(
            assets.bytes("nllb_models.json").unwrap(),
            include_bytes!("../../../../../engines/translate/nllb_models.json"),
            "the table its package declares, as its folder holds it (#437)"
        );
        assert_eq!(assets.manifest()["assets"]["nllb_models.json"]["executable"], json!(false), "offered, as a file to read");
        assert_eq!(assets.group_for_command("bash $HOME/run_seamless.sh \"$PORT\" \"/m/s\" rus"), "seamless");
        let line = "env HUGGINGFACE_HUB_CACHE=/m/translate bash $HOME/run_translate.sh \"$PORT\" facebook/nllb eng_Latn rus_Cyrl";
        assert_eq!(assets.group_for_command(line), "translate", "a line saved before #228");
        let line = "env HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 HUGGINGFACE_HUB_CACHE=/m/translate bash \"$HOME/run_translate.sh\" \"$PORT\" a/b x y /m/b/a/default";
        assert_eq!(assets.group_for_command(line), "translate", "a line saved before #436");
        let line = "env HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 bash \"$HOME/run_translate.sh\" \"$PORT\" a/b x y /m/b/a/default";
        assert_eq!(assets.group_for_command(line), "translate", "and the line of now");
        assert!(
            !CellAssets::ASSETS.iter().any(|name| name.contains("seamless") || name.contains("translate")),
            "negative: no copy of them is left in cells/"
        );
    }

    /// Issue #310: moonshine's table of each language's model rides with its cell's files — the server reads the library by it, and a
    /// cell without it would have no way to its model but the downloader it no longer calls.
    #[test]
    fn moonshine_s_table_of_models_rides_with_its_cell() {
        let folder = TestFolder::new("cell-assets-moonshine");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        assert!(assets.assets_for("moonshine").contains(&"moonshine_models.json"), "in its group");
        assert!(!CellAssets::ASSETS.contains(&"moonshine_models.json"), "negative: no file of cells/ any more (#363)");
        assert!(app.runners.assets().file("moonshine_models.json").is_some(), "its package's own file, compiled in");
    }

    /// Issue #229: the voice clone's launcher and server live in its package's folder; a custom command that runs the same launcher gets the
    /// same files, by the program's own group.
    #[test]
    fn the_voice_clone_s_files_are_its_package_s_and_a_custom_command_s_too() {
        let folder = TestFolder::new("cell-assets-voice-clone");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let server = include_bytes!("../../../../../engines/voice-clone/tts_server.py");
        assert_eq!(assets.bytes("tts_server.py").unwrap(), server, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("run_tts.sh").unwrap(), include_bytes!("../../../../../engines/voice-clone/run_tts.sh"));
        // The table of each engine's weights in the library (#310) rides along: the server reads its folders by it.
        let group = ["run_tts.sh", "engine_home.sh", "cell_base.py", "tts_server.py", "tts_weights.json"];
        assert_eq!(
            assets.bytes("tts_weights.json").unwrap(),
            include_bytes!("../../../../../engines/voice-clone/tts_weights.json")
        );
        assert_eq!(assets.assets_for("voice-clone"), group, "its package's list");
        assert_eq!(assets.assets_for("custom"), group, "the program's group of a custom command, the same names");
        assert_eq!(
            assets.group_for_command("bash $HOME/run_tts.sh \"$PORT\" cosyvoice"),
            "custom",
            "the first group that lists it"
        );
        assert!(
            !CellAssets::ASSETS.iter().any(|name| *name == "tts_server.py" || *name == "run_tts.sh"),
            "negative: no copy of them is left in cells/"
        );
    }

    /// Issue #229: Strata's launcher and wrapper live in its package's folder; a DeepSeek cell, whose line names the same launcher, is
    /// stamped by the wrapper the package `strata` hands out — the one its scout fetched.
    #[test]
    fn strata_s_files_are_its_package_s_and_a_deepseek_cell_is_stamped_by_them() {
        let folder = TestFolder::new("cell-assets-strata");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let wrapper = include_bytes!("../../../../../engines/strata/strata_launch.py");
        assert_eq!(assets.bytes("strata_launch.py").unwrap(), wrapper, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("run_strata.sh").unwrap(), include_bytes!("../../../../../engines/strata/run_strata.sh"));
        let stamp = &Sha256::of(wrapper)[..12];
        let deepseek = "bash $HOME/run_strata.sh \"$PORT\" x.gguf --family deepseek41";
        assert_eq!(assets.source_state("strata-ds", stamp, deepseek), "current");
        assert_eq!(assets.source_state("strata-ds", "0123456789ab", deepseek), "stale", "negative: another wrapper's stamp");
        assert_eq!(
            assets.source_state("strata-ds", stamp, "python other.py"),
            "unknown",
            "negative: a line of no launcher of ours"
        );
    }

    /// Issue #229: the launcher of vLLM-Omni's three recipes lives in Qwen3-Omni's package; a scout asks for it by name, for a cell of any
    /// recipe, and gets the package's bytes, named once in the manifest.
    #[test]
    fn the_vllm_omni_launcher_is_qwen3_omni_s_package_s_file() {
        let folder = TestFolder::new("cell-assets-vllm-omni");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let launcher = include_bytes!("../../../../../engines/qwen3-omni/run_vllm_omni.sh");
        assert_eq!(assets.bytes("run_vllm_omni.sh").unwrap(), launcher, "the package's own file, as its folder holds it");
        assert_eq!(assets.assets_for("qwen3-omni"), ["run_vllm_omni.sh", "engine_home.sh"], "its package's list");
        assert!(!CellAssets::ASSETS.contains(&"run_vllm_omni.sh"), "negative: no copy of it is left among the files of cells/");
        assert_eq!(
            assets.manifest()["assets"]["run_vllm_omni.sh"],
            json!({"sha256": Sha256::of(launcher), "size": launcher.len(), "executable": true})
        );
    }

    /// Issue #229: GR00T's launcher and its cell server live in its package's folder; the server's stamp is made of the same two
    /// files as before the move — the package's server and the base of `cells/`.
    #[test]
    fn the_gr00t_launcher_and_server_are_its_package_s_files() {
        let folder = TestFolder::new("cell-assets-gr00t");
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(folder.path.join("cells")).unwrap();
        std::fs::write(folder.path.join("cells/cell_base.py"), "base\n").unwrap();
        let assets = CellAssets::of(&app);
        let server = include_bytes!("../../../../../engines/gr00t/gr00t_server.py");
        assert_eq!(assets.bytes("gr00t_server.py").unwrap(), server, "the package's own file, as its folder holds it");
        assert_eq!(
            assets.assets_for("gr00t"),
            ["run_gr00t.sh", "engine_home.sh", "cell_base.py", "gr00t_server.py"],
            "its package's list"
        );
        for moved in ["run_gr00t.sh", "gr00t_server.py"] {
            assert!(!CellAssets::ASSETS.contains(&moved), "negative: no copy of {moved} is left among the files of cells/");
        }
        let stamp = CellAssets::hex(&[b"base\n".as_slice(), server.as_slice()].join(&b'\n'));
        assert_eq!(assets.server_stamp("gr00t"), stamp.chars().take(12).collect::<String>(), "cell_base.py, then the server");
    }

    /// Issue #229: MiniCPM-o's launcher lives in its package's folder; a scout asks for it by name and gets the package's bytes.
    #[test]
    fn the_minicpm_omni_launcher_is_its_package_s_file() {
        let folder = TestFolder::new("cell-assets-minicpm-omni");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let launcher = include_bytes!("../../../../../engines/minicpm-omni/run_minicpm_omni.sh");
        assert_eq!(assets.bytes("run_minicpm_omni.sh").unwrap(), launcher, "the package's own file, as its folder holds it");
        assert_eq!(assets.assets_for("minicpm-omni"), ["run_minicpm_omni.sh", "engine_home.sh"], "its package's list");
        assert!(
            !CellAssets::ASSETS.contains(&"run_minicpm_omni.sh"),
            "negative: no copy of it is left among the files of cells/"
        );
    }

    /// Issue #229: Step-Audio 2 and Qwen3-TTS keep no file of their own; their cells run Qwen3-Omni's launcher, and a start finds the
    /// group of the package that lists it by the launcher its line names.
    #[test]
    fn a_recipe_of_vllm_omni_takes_the_group_of_qwen3_omni_s_package() {
        let folder = TestFolder::new("cell-assets-vllm-omni-recipes");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        for recipe in ["step-audio2", "qwen3-tts"] {
            let line = format!("bash $HOME/run_vllm_omni.sh \"$PORT\" {recipe} x");
            assert_eq!(assets.group_for_command(&line), "qwen3-omni", "{recipe}: the group that lists its launcher");
            assert!(assets.assets_for(recipe).is_empty(), "negative: {recipe} has no group of its own");
        }
    }

    /// Issue #229: PersonaPlex's launcher lives in its package's folder; a scout asks for it by name and gets the package's bytes.
    #[test]
    fn the_personaplex_launcher_is_its_package_s_file() {
        let folder = TestFolder::new("cell-assets-personaplex");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let launcher = include_bytes!("../../../../../engines/personaplex/run_personaplex.sh");
        assert_eq!(assets.bytes("run_personaplex.sh").unwrap(), launcher, "the package's own file, as its folder holds it");
        assert_eq!(assets.assets_for("personaplex"), ["run_personaplex.sh", "engine_home.sh"], "its package's list");
        assert!(!CellAssets::ASSETS.contains(&"run_personaplex.sh"), "negative: no copy of it is left among the files of cells/");
        assert_eq!(
            assets.group_for_command("bash $HOME/run_personaplex.sh \"$PORT\" x"),
            "personaplex",
            "a start finds its group"
        );
    }

    /// Issue #229: LFM2.5-Audio's launcher and its cell server live in its package's folder; the server's stamp is made of the same two
    /// files as before the move — the package's server and the base of `cells/` — so a running cell reads current, not stale.
    #[test]
    fn the_lfm_audio_launcher_and_server_are_its_package_s_files() {
        let folder = TestFolder::new("cell-assets-lfm-audio");
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(folder.path.join("cells")).unwrap();
        std::fs::write(folder.path.join("cells/cell_base.py"), "base\n").unwrap();
        let assets = CellAssets::of(&app);
        let server = include_bytes!("../../../../../engines/lfm-audio/lfm_audio_server.py");
        assert_eq!(assets.bytes("lfm_audio_server.py").unwrap(), server, "the package's own file, as its folder holds it");
        assert_eq!(
            assets.assets_for("lfm-audio"),
            ["run_lfm_audio.sh", "engine_home.sh", "cell_base.py", "lfm_audio_server.py"],
            "its package's list"
        );
        for moved in ["run_lfm_audio.sh", "lfm_audio_server.py"] {
            assert!(!CellAssets::ASSETS.contains(&moved), "negative: no copy of {moved} is left among the files of cells/");
        }
        let stamp = CellAssets::hex(&[b"base\n".as_slice(), server.as_slice()].join(&b'\n'));
        assert_eq!(assets.server_stamp("lfm-audio"), stamp.chars().take(12).collect::<String>(), "cell_base.py, then the server");
    }

    /// Issue #229: Basalt's launcher and its server's adapter live in its package's folder, compiled into the program; the scout asks for
    /// them as it always has, by name, and gets the package's bytes — and the shared file of `cells/` the package names beside them.
    #[test]
    fn a_package_s_own_files_are_handed_out_by_name_beside_those_of_cells() {
        let folder = TestFolder::new("cell-assets-package");
        let app = TestApp::over(&folder.path, &[]);
        std::fs::create_dir_all(folder.path.join("cells")).unwrap();
        std::fs::write(folder.path.join("cells/engine_home.sh"), "engine_home() { :; }\n").unwrap();
        let assets = CellAssets::of(&app);
        let launcher = include_bytes!("../../../../../engines/basalt/run_basalt.sh");
        assert_eq!(assets.bytes("run_basalt.sh").unwrap(), launcher, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("engine_home.sh").unwrap(), b"engine_home() { :; }\n", "the shared one, off the disk");
        let manifest = assets.manifest();
        assert_eq!(manifest["runners"]["basalt"], json!(["run_basalt.sh", "engine_home.sh", "basalt_launch.py"]));
        assert_eq!(
            manifest["assets"]["run_basalt.sh"],
            json!({"sha256": Sha256::of(launcher), "size": launcher.len(), "executable": true})
        );
        assert_eq!(manifest["assets"]["basalt_launch.py"]["executable"], json!(false));
        assert_eq!(
            manifest["assets"].get("cell_base.py"),
            None,
            "negative: a file of cells/ the disk does not hold is not offered"
        );
        assert_eq!(
            assets.bytes("engine.toml").map_err(|error| error.status),
            Err(404),
            "negative: the description is no cell's file"
        );
        assert_eq!(assets.bytes("cell_base.py").map_err(|error| error.status), Err(500), "a file of cells/ gone from the disk");
        assert_eq!(
            assets.server_stamp("basalt"),
            Sha256::of(include_bytes!("../../../../../engines/basalt/basalt_launch.py"))[..12]
        );
    }

    /// Issue #229: InferSSD's launcher and the wrapper of its typed launch live in its package's folder, compiled into the program; a
    /// cell of it is stamped by that wrapper, and `cells/` no longer holds either.
    #[test]
    fn inferssd_s_files_are_its_package_s() {
        let folder = TestFolder::new("cell-assets-inferssd");
        let app = TestApp::over(&folder.path, &[]);
        let assets = CellAssets::of(&app);
        let wrapper = include_bytes!("../../../../../engines/inferssd/inferssd_launch.py");
        assert_eq!(assets.bytes("inferssd_launch.py").unwrap(), wrapper, "the package's own file, as its folder holds it");
        assert_eq!(assets.bytes("run_inferssd.sh").unwrap(), include_bytes!("../../../../../engines/inferssd/run_inferssd.sh"));
        assert_eq!(
            assets.assets_for("inferssd"),
            ["run_inferssd.sh", "engine_home.sh", "inferssd_launch.py"],
            "its package's list"
        );
        let line = "bash $HOME/run_inferssd.sh \"$PORT\" --context 32768 --batch 1024 --ubatch 1024 x-00001-of-00002.gguf";
        assert_eq!(assets.group_for_command(line), "inferssd");
        assert_eq!(assets.source_state("inferssd", &Sha256::of(wrapper)[..12], line), "current");
        assert!(!CellAssets::ASSETS.iter().any(|name| name.contains("inferssd")), "negative: no copy of them is left in cells/");
    }

    /// Every name a package of the catalog lists is a file its folder or `cells/` holds: a scout
    /// asking for any other would keep whatever its `$HOME` had, and the cell would start on it.
    #[test]
    fn every_file_the_catalog_lists_is_one_the_controller_can_hand_out() {
        let folder = TestFolder::new("cell-assets-catalog");
        let app = TestApp::over(&folder.path, &[]);
        let packages = app.runners.assets();
        let mut listed = 0;
        for (engine, names) in packages.groups() {
            for name in names {
                listed += 1;
                let places = [packages.file(name).is_some(), CellAssets::ASSETS.contains(name)];
                assert_eq!(
                    places.iter().filter(|here| **here).count(),
                    1,
                    "{engine}: {name} is one file from its package or cells/ (folder, cells/: {places:?})"
                );
            }
        }
        assert!(listed > 0, "a catalog that lists no file holds nothing to this");
    }
}
