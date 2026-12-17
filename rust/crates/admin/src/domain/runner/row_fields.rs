//! Every field of a runner's row as JSON: the browser's half (`row_json.rs`) and the program's alike. What a package is held to field for
//! field (docs/engine-packages.md): the catalog's rows are compared with their frozen form by this.

use super::{CardsBy, FieldsLine, LiveSpec, ModelGive, PageSpec, RunnerRow, StartGroup, StartSpec, TalkSpec};
use rules::Coerce;
use serde_json::{Value, json};

impl RunnerRow {
    /// Every field, each under its Rust name. Each struct is taken apart whole, with no `..`: a field added to any of them is a field said
    /// here, or this does not compile.
    pub fn every_field(&self) -> Value {
        let Self {
            id,
            icon,
            label_key,
            benefits_key,
            minus_key,
            needs_key,
            note_key,
            artifacts,
            formats,
            health,
            api,
            gpu_only,
            cpu_only,
            one_card,
            auto_device,
            cards_by,
            format_requirements,
            model_field,
            model_table,
            table: _,
            model_choices,
            shared_picker,
            gguf_archs,
            st_archs,
            model_files,
            own_companions,
            give,
            checkpoint_folders,
            min_scout,
            work_folder,
            token_context,
            command_path,
            llama_config,
            free_form_command,
            default_health_path,
            needs_models_dir,
            editor_tab,
            engine_cell,
            talk,
            live,
            page,
            launcher,
            memory_fields: _, // The page reads these in roleFields.
            memory,
            start,
        } = *self;
        json!({
            "id": id, "icon": icon, "label_key": label_key, "benefits_key": benefits_key, "minus_key": minus_key, "needs_key": needs_key,
            "note_key": note_key, "artifacts": artifacts, "formats": formats, "health": health, "api": api, "gpu_only": gpu_only,
            "cpu_only": cpu_only, "one_card": one_card, "auto_device": auto_device, "cards_by": cards_by.map(CardsBy::fields),
            "format_requirements": format_requirements, "model_field": model_field, "model_table": model_table, "model_choices": model_choices,
            "shared_picker": shared_picker, "gguf_archs": gguf_archs, "st_archs": st_archs, "model_files": model_files, "own_companions": own_companions,
            "give": give.map(ModelGive::word), "checkpoint_folders": checkpoint_folders, "min_scout": min_scout, "work_folder": work_folder,
            "token_context": token_context,
            "command_path": command_path, "llama_config": llama_config, "free_form_command": free_form_command,
            "default_health_path": default_health_path, "needs_models_dir": needs_models_dir, "editor_tab": editor_tab, "engine_cell": engine_cell,
            "talk": Self::talk_fields(&talk), "live": Self::live_fields(&live), "page": Self::page_fields(&page),
            "launcher": launcher.map(|spec| memory.launcher_fields(spec)), "memory": memory.fields(), "start": start.as_ref().map(Self::start_fields),
        })
    }

    fn start_fields(spec: &StartSpec) -> Value {
        let StartSpec { fields: _, command, display_name, args, env, folder_rule, fields_line } = *spec;
        let args: Vec<Value> = args.iter().map(Self::group_fields).collect();
        let mut fields = json!({"command": command, "args": args, "env": env, "folder_rule": folder_rule.word()});
        if let Some(name) = display_name {
            Coerce::put(&mut fields, "display_name", json!(name));
        }
        if let Some(FieldsLine { command, args }) = fields_line {
            let args: Vec<Value> = args.iter().map(Self::group_fields).collect();
            Coerce::put(&mut fields, "fields_line", json!({"command": command, "args": args}));
        }
        fields
    }

    fn group_fields(group: &StartGroup) -> Value {
        let StartGroup { words, unless, when } = *group;
        json!({"words": words, "unless": unless, "when": when})
    }

    fn talk_fields(talk: &TalkSpec) -> Value {
        let TalkSpec { modes, system, voices, voice_field, turns, answer_cue, text_noise, voices_path, clone } = *talk;
        json!({"modes": modes, "system": system, "voices": voices, "voice_field": voice_field, "turns": turns, "answer_cue": answer_cue,
            "text_noise": text_noise, "voices_path": voices_path, "clone": clone})
    }

    fn live_fields(live: &LiveSpec) -> Value {
        let LiveSpec { path, protocol } = *live;
        json!({"path": path, "protocol": protocol})
    }

    fn page_fields(page: &PageSpec) -> Value {
        let PageSpec { field } = *page;
        json!({"field": field})
    }
}
