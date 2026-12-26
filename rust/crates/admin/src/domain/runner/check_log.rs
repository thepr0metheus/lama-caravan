//! Decide where a build can write prompts, before a check occupies its card.
use crate::config::shell::ShellSplit;

/// How the machine must handle this launch during a model check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckLog {
    /// The normal output of this build can go to its log.
    Ordinary,
    /// Start a temporary process with both output streams disconnected.
    Quiet,
    /// The engine opens a file on its own. Changing its output streams cannot protect that file.
    OwnFile,
}

impl CheckLog {
    /// ENV is parsed exactly as it is when the command is launched.
    pub(crate) fn with_env(self, config: &super::BuildFields) -> Self {
        use crate::domain::build_fields::Field;
        let mut output = self;
        for (name, _) in rules::EnvField::pairs(config.get(Field::ENV)) {
            match name.as_str() {
                "LLAMA_ARG_LOG_FILE" => return Self::OwnFile,
                "LLAMA_ARG_LOG_VERBOSITY" if output == Self::Ordinary => output = Self::Quiet,
                _ => {}
            }
        }
        output
    }

    pub(super) fn read(line: &str, prints_prompts: bool) -> Self {
        let mut quiet = prints_prompts;
        // Do not let a broken quote in one of the launch fragments turn a verbose build into an ordinary one.
        let Ok(words) = ShellSplit::split(line) else { return Self::Quiet };
        for word in words {
            let flag = word.split_once('=').map_or(word.as_str(), |(flag, _)| flag);
            match flag.replace('_', "-").as_str() {
                "--log-prompts-dir" | "-ld" | "--logdir" | "--log-dir" | "--log-file" | "--logfile" | "--log-path"
                | "--log-filename" | "--log-file-name" | "--log-output-file" | "--log-new" | "--log-append" => {
                    return Self::OwnFile;
                }
                "-v"
                | "-lv"
                | "--verbosity"
                | "--log-verbose"
                | "--verbose"
                | "--log-verbosity"
                | "--enable-log-requests"
                | "--enable-log-outputs" => quiet = true,
                _ => {}
            }
        }
        if quiet { Self::Quiet } else { Self::Ordinary }
    }
}

/// Identity of a temporary process. Quiet with the saved command is distinct from a change to one pass.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CheckRun {
    Passes(u32),
    Quiet(Option<u32>),
}

impl CheckRun {
    pub(crate) fn count(self) -> Option<u32> {
        match self {
            Self::Passes(n) => Some(n),
            Self::Quiet(n) => n,
        }
    }

    /// Keep the numeric marker for a change of passes alone.
    pub(crate) fn marker(self) -> serde_json::Value {
        match self {
            Self::Passes(n) => serde_json::json!(n),
            Self::Quiet(n) => serde_json::json!({"quiet":true,"passes":n}),
        }
    }

    pub(crate) fn read(value: &serde_json::Value) -> Option<Self> {
        let number = |n: &serde_json::Value| u32::try_from(n.as_u64()?).ok();
        if value["quiet"] == true {
            let count = value.get("passes")?;
            return Some(Self::Quiet(if count.is_null() { None } else { Some(number(count)?) }));
        }
        number(value).map(Self::Passes)
    }
}

impl std::fmt::Display for CheckRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Passes(n) => write!(f, "{n} passes"),
            Self::Quiet(Some(n)) => write!(f, "{n} passes and no engine log"),
            Self::Quiet(None) => f.write_str("the saved command and no engine log"),
        }
    }
}
