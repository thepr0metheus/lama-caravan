//! The preview keeps the launch words intact until their owners and sources are known. Only its answer hides keys (#650, #670).

use super::shell::ShellSplit;
use rules::AppError;

/// The preview's words, including the exports (and custom script lines) that stand before its command.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownLine {
    /// The original words for the field ownership comparison.
    pub tokens: Vec<String>,
    spelling: Spelling,
}

/// llama.cpp displays its words literally. Other engines display a shell command after the exports. A custom script uses whole
/// lines before its exec, also one token each. Keep that boundary from the builder: splitting an export would lose its quotes.
#[derive(Debug, Clone, PartialEq)]
enum Spelling {
    Joined,
    Shell { before: usize, text: String, multiple_keys: bool },
    Custom { before: usize, text: String },
}

impl ShownLine {
    /// A literal line, joined with single spaces.
    pub fn joined(tokens: Vec<String>) -> Self {
        Self { tokens, spelling: Spelling::Joined }
    }

    /// A command after the first `before` environment tokens.
    pub fn shell(tokens: Vec<String>, before: usize, text: String, multiple_keys: bool) -> Self {
        Self { tokens, spelling: Spelling::Shell { before, text, multiple_keys } }
    }

    /// A custom command following `before` whole script lines.
    pub fn custom(tokens: Vec<String>, before: usize, text: String) -> Self {
        Self { tokens, spelling: Spelling::Custom { before, text } }
    }

    /// No raw command, even in the error, if the two representations disagree.
    pub fn masked(mut self) -> Result<(Vec<String>, String), AppError> {
        let mismatch = || AppError::new("Cannot safely show the launch command: its text and arguments disagree");
        let mut keys = KeyMask::default();
        let ambiguous = || AppError::new("Cannot safely show the launch command: ambiguous API key arguments");
        let custom = matches!(self.spelling, Spelling::Custom { .. });
        let multiple = custom || matches!(self.spelling, Spelling::Shell { multiple_keys: true, .. });
        let command = match self.spelling {
            Spelling::Joined => {
                keys.literal(&mut self.tokens);
                self.tokens.join(" ")
            }
            Spelling::Shell { before, text, .. } | Spelling::Custom { before, text } => {
                let (prefix, args) = self.tokens.split_at_mut_checked(before).ok_or_else(mismatch)?;
                keys.literal(prefix);
                if !matches!(keys.state, KeyState::Ordinary) {
                    return Err(ambiguous());
                }
                keys.multiple = multiple;
                let line = keys.shell(args, &text).ok_or_else(mismatch)?;
                if custom {
                    format!("{}\nexec {line}", prefix.join("\n"))
                } else {
                    prefix.iter().map(String::as_str).chain(std::iter::once(line.as_str())).collect::<Vec<_>>().join(" ")
                }
            }
        };
        if matches!(keys.state, KeyState::Ambiguous) {
            return Err(ambiguous());
        }
        Ok((self.tokens, command))
    }
}

/// The one rule for both representations. Abbreviations are protected whether or not an engine accepts them.
#[derive(Default)]
struct KeyMask {
    state: KeyState,
    multiple: bool,
}

#[derive(Default)]
enum KeyState {
    #[default]
    Ordinary,
    First,
    More,
    Ambiguous,
}

impl KeyMask {
    const FLAGS: [&'static str; 3] = ["--api-key", "--api-ke", "--api-k"];
    const SUFFIX: &'static str = "_API_KEY";
    const ENV: &'static str = "--env=";
    const MASK: &'static str = "••••";

    /// vLLM 0.30.0: argparse_utils.py:320–340 normalizes option names, not values. Only compare the agreed spellings.
    fn flag(name: &str) -> bool {
        name.starts_with("--") && Self::FLAGS.contains(&name.replace('_', "-").as_str())
    }

    fn variable(name: &str) -> bool {
        let name = name.to_ascii_uppercase();
        (name.ends_with(Self::SUFFIX) || Some(name.as_str()) == Self::SUFFIX.strip_prefix('_'))
            && !name.starts_with(|letter: char| letter.is_ascii_digit())
            && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_')
    }

    /// argparse 3.14 tests only a numeric prefix after "-" or "-.". Cover Unicode decimal digits conservatively
    /// with is_numeric and keep negative floats such as -inf protected too.
    fn option(word: &str) -> bool {
        let Some(rest) = word.strip_prefix('-') else { return false };
        let number = rest.strip_prefix('.').unwrap_or(rest);
        !rest.is_empty() && !rest.contains(' ') && !number.starts_with(char::is_numeric) && word.parse::<f64>().is_err()
    }

    /// For a key, the prefix to keep (empty for a separate argument); otherwise no replacement.
    fn prefix<'a>(&mut self, word: &'a str) -> Option<&'a str> {
        let name = word.split_once('=').map_or(word, |(name, _)| name);
        let flag = Self::flag(name);
        // In an open list even "--unknown=a b" can be a key. Only the entire decoded word can end the list.
        let option = self.multiple && Self::option(word);
        match self.state {
            KeyState::Ambiguous => return None,
            KeyState::First if option || (!self.multiple && flag) => {
                self.state = KeyState::Ambiguous;
                return None;
            }
            KeyState::First => {
                // An explicit --flag=value instead supplies just one argument.
                self.state = if self.multiple { KeyState::More } else { KeyState::Ordinary };
                return Some("");
            }
            KeyState::More if !option => return Some(""),
            _ => self.state = KeyState::Ordinary,
        }
        if flag && name == word {
            self.state = KeyState::First;
            return None;
        }
        let assignment = word.strip_prefix("export ").or_else(|| word.strip_prefix(Self::ENV)).unwrap_or(word);
        let (variable, value) = assignment.split_once('=')?;
        if flag || Self::variable(variable) { word.get(..word.len() - value.len()) } else { None }
    }

    /// Preserve the wrapper of a quoted word or assignment. The shell may spell one value as several adjacent quoted fragments.
    fn replacement(raw: &str, prefix: &str) -> String {
        let mask = Self::MASK;
        for quote in ['\'', '"'] {
            if let Some(value) = raw.strip_prefix(prefix)
                && value.starts_with(quote)
                && value.ends_with(quote)
            {
                return format!("{prefix}{quote}{mask}{quote}");
            }
            if let (Some(pair), Some(name)) = (raw.strip_prefix(Self::ENV), prefix.strip_prefix(Self::ENV))
                && pair.starts_with(quote)
                && pair.ends_with(quote)
            {
                return format!("{}{quote}{name}{mask}{quote}", Self::ENV);
            }
            if raw.starts_with(quote) && raw.ends_with(quote) {
                return format!("{quote}{prefix}{mask}{quote}");
            }
        }
        format!("{prefix}{mask}")
    }

    fn literal(&mut self, words: &mut [String]) {
        for word in words {
            if let Some(prefix) = self.prefix(word) {
                *word = Self::replacement(word, prefix);
            }
        }
    }

    /// Validate every position, including ordinary words. Copy unchanged spans literally, so whitespace and quoting stay intact.
    fn shell(&mut self, words: &mut [String], text: &str) -> Option<String> {
        let mut out = String::with_capacity(text.len());
        let mut rest = 0;
        let mut args = words.iter_mut();
        let mut aligned = true;
        ShellSplit::scan(text, |decoded, span| {
            let Some(word) = args.next().filter(|word| **word == decoded) else {
                aligned = false;
                return;
            };
            if let Some(prefix) = self.prefix(&decoded) {
                out.push_str(&text[rest..span.start]);
                out.push_str(&Self::replacement(&text[span.clone()], prefix));
                rest = span.end;
                *word = format!("{prefix}{}", Self::MASK);
            }
        })
        .ok()?;
        out.push_str(&text[rest..]);
        (aligned && args.next().is_none()).then_some(out)
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::ShownLine;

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
        let (said, text) =
            ShownLine::shell(tokens, 0, "vllm serve m --api-key='k3y-fake' --port 1".into(), false).masked().unwrap();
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
    fn an_invalid_variable_name_and_paths_are_not_keys() {
        let line = "1_API_KEY=fake BAD-NAME_API_KEY=fake NOTAPI_KEY=x --api_key_file same --api-key-file same --api_ same";
        assert_eq!(ShownLine::joined(words(line)).masked().unwrap(), (words(line), line.into()));
    }

    #[test]
    fn nested_assignments_mask_only_the_value_in_both_spellings() {
        let line =
            r#"run --env=OTHER_API_KEY="abc\"d" --env=API_KEY='x'\''y' --env=LABEL=xyz --env=1_API_KEY=abc --env=API_KEY=a\\b"#;
        let tokens = crate::config::shell::ShellSplit::split(line).unwrap();
        let (said, text) = ShownLine::shell(tokens, 0, line.into(), false).masked().unwrap();
        assert_eq!(
            said,
            words("run --env=OTHER_API_KEY=•••• --env=API_KEY=•••• --env=LABEL=xyz --env=1_API_KEY=abc --env=API_KEY=••••")
        );
        assert_eq!(
            text,
            r#"run --env=OTHER_API_KEY="••••" --env=API_KEY='••••' --env=LABEL=xyz --env=1_API_KEY=abc --env=API_KEY=••••"#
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
            let line = format!("run --env='{name}=two words' --env=1_{name}=ok --env=not-a_{name}=ok");
            let tokens = crate::config::shell::ShellSplit::split(&line).unwrap();
            let (said, text) = ShownLine::shell(tokens, 0, line, false).masked().unwrap();
            assert_eq!(text, format!("run --env='{name}=••••' --env=1_{name}=ok --env=not-a_{name}=ok"));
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
}
