//! A line's secrets are dots, whatever their spelling, and the words beside them stay.

use super::ShownLine;
use serde_json::json;

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_string).collect()
}

#[test]
fn a_key_after_its_flag_is_said_by_dots_in_the_words_and_the_text() {
    let line = "llama-server --host 127.0.0.1 --api-key sk-fake-123 --parallel 2";
    let (said, text) = ShownLine::joined(words(line)).masked().unwrap();
    assert_eq!(said, words("llama-server --host 127.0.0.1 --api-key •••• --parallel 2"));
    assert_eq!(text, "llama-server --host 127.0.0.1 --api-key •••• --parallel 2");
}

#[test]
fn a_key_given_with_an_equals_sign_and_a_quoted_key_in_the_shells_spelling_are_masked() {
    let tokens = words("vllm serve m --api-key=k3y-fake --port 1");
    let (said, text) = ShownLine::shell(tokens, 0, "vllm serve m --api-key='k3y-fake' --port 1".into(), false).masked().unwrap();
    assert_eq!(said, words("vllm serve m --api-key=•••• --port 1"));
    assert_eq!(text, "vllm serve m --api-key='••••' --port 1");
}

#[test]
fn a_line_with_no_key_and_a_word_that_only_holds_the_key_stay_as_they_are() {
    let line = "llama-server --api-key-file /keys.txt --alias secret-model";
    let (said, text) = ShownLine::joined(words(line)).masked().unwrap();
    assert_eq!(said, words(line));
    assert_eq!(text, line);
    // The key "abc" is a word of its own only once: inside another word it is that word's letters.
    let line = "run --alias abcdef --api-key abc";
    let (_, text) = ShownLine::joined(words(line)).masked().unwrap();
    assert_eq!(text, "run --alias abcdef --api-key ••••");
}

#[test]
fn keys_are_masked_by_position_even_when_shell_spelling_changes() {
    let line =
        r#"run  --api-key 'a'\''b' --api-ke="c\"d"   --api-k e\\f --api-key same --name same --api- x --api-key-file path"#;
    let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
    let (said, text) = ShownLine::shell(tokens, 0, line.into(), false).masked().unwrap();
    assert_eq!(
        text,
        r#"run  --api-key '••••' --api-ke="••••"   --api-k •••• --api-key •••• --name same --api- x --api-key-file path"#
    );
    assert_eq!(
        said,
        words("run --api-key •••• --api-ke=•••• --api-k •••• --api-key •••• --name same --api- x --api-key-file path")
    );
}

#[test]
fn keys_in_environment_assignments_keep_their_names_and_the_neighbours() {
    let tokens = words(r#"LLAMA_API_KEY="fake" SERVE_LIB="fake" run OTHER_API_KEY=abc=x X_API_KEY_FILE=path"#);
    let (said, text) = ShownLine::joined(tokens).masked().unwrap();
    assert_eq!(text, r#"LLAMA_API_KEY="••••" SERVE_LIB="fake" run OTHER_API_KEY=•••• X_API_KEY_FILE=path"#);
    assert_eq!(said, words(&text));
}

#[test]
fn a_mismatch_never_reports_the_original_words() {
    for line in ["run --api-key different", "run --api-key", "run --api-key fake extra", "run --api-key 'fake"] {
        let error = ShownLine::shell(words("run --api-key fake"), 0, line.into(), false).masked().unwrap_err();
        assert_eq!(error.message, "Cannot safely show the launch command: its text and arguments disagree");
    }
}

#[test]
fn bare_key_names_and_export_are_assignments_too() {
    let tokens = vec!["API_KEY=\"fake\"".into(), "export API_KEY=\"two words\"".into(), "export x_API_KEY=fake".into()];
    let (words, text) = ShownLine::joined(tokens).masked().unwrap();
    assert_eq!(words, [r#"API_KEY="••••""#, r#"export API_KEY="••••""#, "export x_API_KEY=••••"]);
    assert_eq!(text, words.join(" "));
}

#[test]
fn a_path_to_a_key_is_no_key_and_a_name_no_shell_would_take_still_says_one() {
    let line = "MONKEY=x --api_key_file same --api-key-file same --api_ same --max-tokens 5 --tokenizer same HF_TOKEN_PATH=same";
    assert_eq!(ShownLine::joined(words(line)).masked().unwrap(), (words(line), line.into()));
    let line = "1_API_KEY=fake BAD-NAME_API_KEY=fake NOTAPI_KEY=x";
    assert_eq!(ShownLine::joined(words(line)).masked().unwrap().1, "1_API_KEY=•••• BAD-NAME_API_KEY=•••• NOTAPI_KEY=••••");
}

/// Issue #772: only `--api-key` and the names that end with `_API_KEY` were dots, and the line showed the other keys as they are.
#[test]
fn every_secret_of_a_line_is_dots_and_its_neighbours_stay() {
    for (line, said) in [
        ("run --hf-token fake --port 1", "run --hf-token •••• --port 1"),
        ("run -hft fake -ngl 9", "run -hft •••• -ngl 9"),
        ("run --admin-key=fake --auth fake next", "run --admin-key=•••• --auth •••• next"),
        ("run --enable-auth --port 1", "run --enable-auth --port 1"),
        ("HF_TOKEN=fake PGPASSWORD='f ake' run", "HF_TOKEN=•••• PGPASSWORD='••••' run"),
        ("export HF_TOKEN=fake && exec run -e DB_PASSWORD=fake", "export HF_TOKEN=•••• && exec run -e DB_PASSWORD=••••"),
        ("run --env=HF_TOKEN=fake --env='SECRET=f ake'", "run --env=HF_TOKEN=•••• --env='SECRET=••••'"),
        ("run --proxy http://me:fake@proxy:1/x", "run --proxy http://me:••••@proxy:1/x"),
        ("run --url 'https://host/?token=fake&a=1'", "run --url 'https://host/?token=••••&a=1'"),
        ("run --url 'https://host/?a=1&token=fake'", "run --url 'https://host/?a=1&token=••••'"),
        ("run X?API_KEY=fake X?.API_KEY=fake", "run X?API_KEY=•••• X?.API_KEY=••••"),
        ("curl -H 'Authorization: Bearer fake' host", "curl -H 'Authorization: ••••' host"),
        ("curl -H X-Api-Key:fake host", "curl -H X-Api-Key:•••• host"),
        // A header in words of their own has no end: every word after its name may be the key.
        ("curl host -H Authorization: Bearer fake", "curl host -H Authorization: •••• ••••"),
        ("curl -H X-Api-Key: fake host --port 1", "curl -H X-Api-Key: •••• •••• •••• ••••"),
        ("curl -H Accept: text/plain host", "curl -H Accept: text/plain host"),
        ("run hf_fakefake sk-fakefake ok", "run •••• •••• ok"),
        ("run --kw '{\"api_key\": \"fake\", \"n\": 1}'", "run --kw '{\"api_key\": \"••••\", \"n\": 1}'"),
        ("bash -c \"HF_TOKEN=fake run --api-key fake\" x", "bash -c \"HF_TOKEN=•••• run --api-key ••••\" x"),
        ("/bin/sh -euo pipefail -lc 'A=1 run --auth fake' x", "/bin/sh -euo pipefail -lc 'A=1 run --auth ••••' x"),
        ("bash -c HF_TOKEN=fake", "bash -c HF_TOKEN=••••"),
        ("bash run.sh -c 'HF_TOKEN=two words' x", "bash run.sh -c 'HF_TOKEN=••••' x"),
        ("run --args=\"--api-key fake\" x", "run '--args=--api-key ••••' x"),
        ("ARGS='-x --hf-token fake' run", "'ARGS=-x --hf-token ••••' run"),
        ("run --note \"it's a note\" x", "run --note \"it's a note\" x"),
        ("run --note \"it's a token\" x", "run --note \"••••\" x"),
        ("run --api-key= --hf-token= TOKEN= x", "run --api-key= --hf-token= TOKEN= x"),
    ] {
        assert_eq!(ShownLine::text(line), said, "{line}");
        let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
        let (words, text) = ShownLine::shell(tokens, 0, line.into(), false).masked().unwrap();
        assert_eq!(text, said, "the words of a build too: {line}");
        assert_eq!(words, crate::config::shell::ShellSplit::split(said).unwrap(), "{line}");
    }
}

#[test]
fn the_words_of_an_alias_lose_their_secrets_and_keep_the_place_of_its_value() {
    for (line, said) in [
        ("--ctx-size {v}", "--ctx-size {v}"),
        ("--api-key {v}", "--api-key {v}"),
        ("--api-key fake {v} --port 1", "--api-key •••• {v} --port 1"),
        ("--hf-token=fake --size={v}", "--hf-token=•••• --size={v}"),
        ("--env=HF_TOKEN={v} --hf-token {v}", "--env=HF_TOKEN={v} --hf-token {v}"),
        ("--header=X-Api-Key:fake{v}", "--header=X-Api-Key:••••"),
        ("--api-key --port {v}", "•••• •••• {v}"),
        ("", ""),
    ] {
        assert_eq!(ShownLine::words(&words(line)), words(said), "{line}");
    }
}

#[test]
fn a_line_that_cannot_be_read_is_hidden_whole() {
    for line in ["run 'fake", "run --api-key --port 1", "run fake\\"] {
        assert_eq!(ShownLine::text(line), "••••", "{line}");
    }
    assert_eq!(ShownLine::text(""), "", "negative: no line is no secret");
    let deep = (0..8).fold("--api-key fake".to_string(), |line, _| format!("a={}", rules::ShellWord::quote(&line)));
    assert!(!ShownLine::text(&deep).contains("fake"), "however deep it stands");
}

#[test]
fn nested_assignments_mask_only_the_value_in_both_spellings() {
    let line =
        r#"run --env=OTHER_API_KEY="abc\"d" --env=API_KEY='x'\''y' --env=LABEL=xyz --env=1_API_KEY=abc --env=API_KEY=a\\b"#;
    let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
    let (said, text) = ShownLine::shell(tokens, 0, line.into(), false).masked().unwrap();
    assert_eq!(
        said,
        words("run --env=OTHER_API_KEY=•••• --env=API_KEY=•••• --env=LABEL=xyz --env=1_API_KEY=•••• --env=API_KEY=••••")
    );
    assert_eq!(
        text,
        r#"run --env=OTHER_API_KEY="••••" --env=API_KEY='••••' --env=LABEL=xyz --env=1_API_KEY=•••• --env=API_KEY=••••"#
    );
}

#[test]
fn only_key_flag_names_are_normalized_and_only_for_comparison() {
    for flag in ["--api_key", "--api_ke", "--api_k"] {
        let line = format!("run {flag} same positional {flag}=key_two --name same");
        let (said, text) = ShownLine::shell(words(&line), 0, line, false).masked().unwrap();
        assert_eq!(text, format!("run {flag} •••• positional {flag}=•••• --name same"));
        assert_eq!(said, words(&text));
    }
}

#[test]
fn ambiguous_repeated_flags_do_not_disclose_the_following_value() {
    let line = "run --api-key --api-key fake";
    assert!(ShownLine::joined(words(line)).masked().is_err());
    assert!(ShownLine::shell(words(line), 0, line.into(), false).masked().is_err());
}

#[test]
fn a_malformed_export_prefix_cannot_consume_the_program_name() {
    assert!(ShownLine::shell(words("--api-key run"), 1, "run".into(), false).masked().is_err());
}

#[test]
fn a_quoted_environment_pair_keeps_its_wrapper() {
    let line = r#"run --env="API_KEY=x\"y" --env='NAME_API_KEY=two words'"#;
    let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
    let (said, text) = ShownLine::shell(tokens, 0, line.into(), false).masked().unwrap();
    assert_eq!(said, ["run", "--env=API_KEY=••••", "--env=NAME_API_KEY=••••"]);
    assert_eq!(text, r#"run --env="API_KEY=••••" --env='NAME_API_KEY=••••'"#);
}

#[test]
fn assignment_names_ignore_case_but_keep_their_spelling() {
    for name in ["api_key", "Api_kEY", "my_api_key", "My_Api_Key"] {
        let tokens = vec![format!("{name}=first"), format!("export {name}=\"two words\"")];
        let (said, text) = ShownLine::joined(tokens).masked().unwrap();
        assert_eq!(said, [format!("{name}=••••"), format!("export {name}=\"••••\"")]);
        assert_eq!(text, said.join(" "));
        let line = format!("run --env='{name}=two words' --env={name}_file=ok");
        let tokens = crate::config::shell::ShellSplit::split(&line).unwrap();
        let (said, text) = ShownLine::shell(tokens, 0, line, false).masked().unwrap();
        assert_eq!(text, format!("run --env='{name}=••••' --env={name}_file=ok"));
        assert_eq!(said, crate::config::shell::ShellSplit::split(&text).unwrap());
    }
}

#[test]
fn a_negative_number_and_a_dash_are_both_keys_inside_a_list() {
    let line = "run --api-key a -5 - b -n public";
    let (said, text) = ShownLine::shell(words(line), 0, line.into(), true).masked().unwrap();
    assert_eq!(text, "run --api-key •••• •••• •••• •••• -n public");
    assert_eq!(said, words(&text));
}

#[test]
fn a_numeric_prefix_or_a_negative_float_keeps_the_key_list_open() {
    for word in ["-1_000", "-1x", "-.5x", "-٣", "-inf", "-1e3", "-1__0", "-١x"] {
        let line = format!("run --api-key a {word} b -n public");
        let (said, text) = ShownLine::shell(words(&line), 0, line, true).masked().unwrap();
        assert_eq!(text, "run --api-key •••• •••• •••• -n public", "{word}");
        assert_eq!(said, words(&text), "{word}");
    }
}

#[test]
fn a_word_with_spaces_cannot_end_an_open_key_list() {
    for (line, expected) in [
        ("run --api-key a '--zz=x y' b -n public", "run --api-key •••• '••••' •••• -n public"),
        ("run --api-key '--zz=x y' b -n public", "run --api-key '••••' •••• -n public"),
        ("run --api-key --api-key='c d' b -n public", "run --api-key •••• •••• -n public"),
        ("run --api-key='c d' public", "run --api-key='••••' public"),
    ] {
        let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
        let (said, text) = ShownLine::shell(tokens, 0, line.into(), true).masked().unwrap();
        assert_eq!(text, expected);
        assert_eq!(said, crate::config::shell::ShellSplit::split(expected).unwrap());
    }
}

#[test]
fn key_lists_treat_quoted_option_values_with_spaces_as_whole_words() {
    let line = r#"run --api_key a b --api-key='c d' --api-ke first second --name='two words' -n public"#;
    let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
    let (said, text) = ShownLine::shell(tokens, 0, line.into(), true).masked().unwrap();
    assert_eq!(text, r#"run --api_key •••• •••• •••• --api-ke •••• •••• •••• -n public"#);
    assert_eq!(said, crate::config::shell::ShellSplit::split(&text).unwrap());
    let missing = "run --api-key --name public";
    assert!(ShownLine::shell(words(missing), 0, missing.into(), true).masked().is_err());
}

/// Issue #772: the words of an alias's commands, as an agent that may not change the alias reads them.
#[test]
fn an_alias_s_commands_lose_the_keys_in_them_and_the_choices_of_a_key() {
    let plain = json!({"words": ["--size", "{v}"], "choices": ["s", "m"], "places": {"ram": ["--ram", "{v}"]}});
    assert_eq!(ShownLine::commands(&plain, true), plain, "negative: nothing of it is a key");
    let hidden = json!(["••••", "••••"]);
    assert_eq!(ShownLine::commands(&plain, false)["choices"], hidden, "the values of the alias are closed");
    let all = json!({"E1": plain, "E2": {"words": ["--api-key", "{v}"], "choices": ["fake", "other"]}, "E3": {"on": ["--auth=fake"], "off": []}});
    let told = json!({"E1": {"words": ["--size", "{v}"], "choices": hidden, "places": {"ram": ["--ram", "{v}"]}},
                      "E2": {"words": ["--api-key", "{v}"], "choices": hidden}, "E3": {"on": ["--auth=••••"], "off": []}});
    assert_eq!(ShownLine::commands(&all, true), told, "a word beside the choices names a key");
    assert_eq!(
        ShownLine::dots(&json!([{"value": "fake", "note": "", "size": 3}])),
        json!([{"value": "••••", "note": "", "size": 3}])
    );
}

/// Issue #772: of a command that only starts a machine names the first letters of its line in the place of a model.
#[test]
fn what_a_machine_names_as_a_model_is_a_piece_of_a_line_unless_it_is_a_path_for_sure() {
    let as_long = |tail: &str| format!("{}{tail}", "x".repeat(ShownLine::CUT - tail.len()));
    let cut = as_long("");
    for piece in [
        "serve --port 1",
        "a/fake ",
        "HF_TOKEN=fake",
        "KEY=\"fake",
        "KEY='fa",
        "export\tKEY",
        "http://me:fake@host",
        "/opt/serve?api_key=fake",
        "sk-fakefake",
        "hf_long_name",
        "a;b",
        "a|b",
        "a&b",
        "a>b",
        "$KEY",
        "`key`",
        "••••",
        &cut,
    ] {
        assert!(ShownLine::may_be_line(piece), "{piece}");
    }
    let file = as_long(".gguf");
    for path in [
        "",
        "maker/hf_long_name.gguf",
        "maker/hf_long_name",
        "hf_long_name.GGUF",
        "/srv/models/maker/Name-7B.v2",
        "maker/model-Q4=x.gguf",
        "model-Q4=x.gguf",
        "whisper-large-v3",
        "qwen3:8b",
        &file,
        &cut[1..],
    ] {
        assert!(!ShownLine::may_be_line(path), "negative: {path}");
        assert_eq!(ShownLine::model(path.to_string()), path, "and it is told as it is");
    }
}

/// Issue #772: a machine cuts the line wherever its eightieth letter falls, in the middle of a key as well.
#[test]
fn a_value_a_cut_line_ends_in_is_hidden_to_its_end() {
    let filled = |head: &str| format!("{head}{}", "x".repeat(ShownLine::CUT - head.chars().count()));
    for (head, told) in [
        ("HF_TOKEN=", "HF_TOKEN=••••"),
        ("MY=", "MY=••••"),
        ("KEY=\"", "KEY=••••"),
        ("ПУТЬ=", "ПУТЬ=••••"),
        ("serve --label=", "serve --label=••••"),
        ("http://me:", "http://me:••••"),
        ("HTTP_PROXY=http://me:", "HTTP_PROXY=••••"),
        ("serve --proxy http://me:", "serve --proxy http://me:••••"),
        ("http://host/run?x=", "http://host/run?x=••••"),
        ("serve --api-key '", "••••"),
    ] {
        assert_eq!(ShownLine::model(filled(head)), told, "{head}");
    }
    for line in
        [filled("serve --label x"), filled("serve http://me@host/"), "MY=fake serve".to_string(), "http://me:fake".to_string()]
    {
        assert_eq!(ShownLine::model(line.clone()), line, "negative: no value is cut there");
    }
    let scout = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../scout/src/starts/command.rs"));
    for line in ["&command", "&self.command"] {
        let cut = format!("Coerce::first_letters({line}, {})", ShownLine::CUT);
        assert!(scout.contains(&cut), "a machine tells so many letters of a line: {cut}");
    }
}
