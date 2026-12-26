//! Which kernel the next boot starts, as GRUB keeps its choice (#768). The first line of its menu is the newest kernel of `/boot`, and a
//! machine may be held on another one: the scout took the newest for the next all the same, and the board warned of a kernel that was
//! not going to start. The menu itself (`grub.cfg`) is root's alone on Ubuntu, so the choice is read where it is made: in GRUB's settings
//! and in its block of variables, which anybody reads.

use crate::driver::DriverFacts;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// GRUB's settings and its variables, as this machine's files say them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootPick {
    /// The settings in the order GRUB's own tool reads them, where a later word wins; none where a file of them does not read.
    settings: Option<String>,
    /// The block of variables, empty where GRUB has written none; none where it does not read.
    variables: Option<String>,
}

impl BootPick {
    const SETTINGS: &'static str = "etc/default/grub";
    const MORE_SETTINGS: &'static str = "etc/default/grub.d";
    /// The block of variables, on Debian's systems and on Fedora's.
    const VARIABLES: [&'static str; 2] = ["boot/grub/grubenv", "boot/grub2/grubenv"];
    /// The settings that put another kernel on the menu's first line than the newest: GRUB moves the one named here to the top, and
    /// Ubuntu sorts them by their kinds first (`grub-sort-version`).
    const FIRST_LINE: [&'static str; 2] = ["GRUB_TOP_LEVEL", "GRUB_FLAVOUR_ORDER"];

    /// The choice of the machine whose files lie under `root`; none where GRUB has no settings: that machine starts by another loader.
    pub fn read(root: &Path) -> Option<Self> {
        if ![Self::SETTINGS, Self::MORE_SETTINGS].iter().any(|path| root.join(path).exists()) {
            return None;
        }
        let variables: Option<Vec<String>> = Self::VARIABLES.iter().map(|path| Self::text(&root.join(path))).collect();
        Some(Self { settings: Self::settings(root), variables: variables.map(|texts| texts.concat()) })
    }

    fn settings(root: &Path) -> Option<String> {
        let mut more: Vec<_> = match fs::read_dir(root.join(Self::MORE_SETTINGS)) {
            Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
            Err(error) => (error.kind() == ErrorKind::NotFound).then(Vec::new)?,
        };
        more.retain(|path| path.extension().is_some_and(|end| end == "cfg"));
        more.sort();
        more.insert(0, root.join(Self::SETTINGS));
        let texts: Option<Vec<String>> = more.iter().map(|path| Self::text(path)).collect();
        texts.map(|texts| texts.join("\n"))
    }

    /// The words of a file, empty where there is none; none where it does not read.
    fn text(path: &Path) -> Option<String> {
        match fs::read(path) {
            Ok(raw) => Some(String::from_utf8_lossy(&raw).into_owned()),
            Err(error) => (error.kind() == ErrorKind::NotFound).then(String::new),
        }
    }

    /// The last value `text` gives `name`, without its quotes; empty where it gives none.
    fn value<'text>(text: &'text str, name: &str) -> &'text str {
        let said = |line: &'text str| line.trim().strip_prefix(name)?.strip_prefix('=');
        let value = text.lines().filter_map(said).next_back().unwrap_or_default().trim(); // absent-ok: a variable not set is empty, as GRUB reads it
        ['"', '\''].iter().find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote)).unwrap_or(value)
    }

    /// The line of the menu GRUB takes: the one asked for the next boot alone, else the one its settings name or keep. Empty is its first.
    fn line(&self) -> Option<&str> {
        let (settings, variables) = (self.settings.as_deref()?, self.variables.as_deref()?);
        let once = Self::value(variables, "next_entry");
        let named = Self::value(settings, "GRUB_DEFAULT");
        Some(match (once, named) {
            ("", "saved") => Self::value(variables, "saved_entry"),
            ("", named) => named,
            (once, _) => once,
        })
    }

    /// Which of `kernels` the next boot starts. None where the choice does not say it: a file that does not read, a line by its number in
    /// a menu only root reads, another system, a first line that is not the newest kernel.
    pub fn kernel(&self, kernels: &[String]) -> Option<String> {
        let (line, settings) = (self.line()?, self.settings.as_deref()?);
        let moved = Self::FIRST_LINE.iter().any(|name| !Self::value(settings, name).is_empty());
        let newest = || DriverFacts::newest(kernels.iter().map(String::as_str)).filter(|_| !moved);
        if line.is_empty() || line == "0" {
            return newest();
        }
        // The kernels lie in a submenu, and a line of it is found by both names; `GRUB_DISABLE_SUBMENU` puts them all in one menu. A line
        // GRUB does not find is its first.
        let flat = matches!(Self::value(settings, "GRUB_DISABLE_SUBMENU"), "y" | "true");
        let (inside, last) = line.rsplit_once('>').map_or((false, line), |(_, last)| (true, last));
        let named = kernels.iter().filter(|kernel| Self::names(last, kernel)).max_by_key(|kernel| kernel.len());
        match named {
            Some(kernel) if inside != flat => Some(kernel.clone()),
            Some(_) => newest(),
            None if last.starts_with("gnulinux-") || last.contains("with Linux ") => newest(),
            None => None,
        }
    }

    /// Whether a line of the menu names `kernel`: its name stands there whole, and no longer number ends with it.
    fn names(line: &str, kernel: &str) -> bool {
        line.match_indices(kernel).any(|(at, _)| {
            let before = line.get(..at).and_then(|head| head.chars().next_back());
            let after = line.get(at + kernel.len()..).and_then(|tail| tail.chars().next());
            !before.is_some_and(|letter| letter.is_ascii_digit() || letter == '.') && !after.is_some_and(char::is_alphanumeric)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;

    const HELD: &str = "gnulinux-advanced-u1>gnulinux-7.0.0-40-generic-advanced-u1";

    fn kernels() -> Vec<String> {
        ["7.0.0-4-generic", "7.0.0-40-generic", "7.0.0-44-generic"].map(str::to_string).to_vec()
    }

    fn pick(settings: &str, variables: &str) -> Option<String> {
        BootPick { settings: Some(settings.to_string()), variables: Some(variables.to_string()) }.kernel(&kernels())
    }

    #[test]
    fn the_next_kernel_is_the_one_grub_keeps_and_the_newest_where_it_keeps_its_first_line() {
        let saved = |entry: &str| pick("GRUB_DEFAULT=saved\n", &format!("# GRUB Environment Block\n{entry}\n####"));
        for (said, picked) in [
            ("GRUB_DEFAULT=0\n", "the first line"),
            ("GRUB_TIMEOUT=5\n", "no choice in its settings"),
            ("#GRUB_DEFAULT=saved\n", "a choice taken back"),
        ] {
            assert_eq!(pick(said, &format!("saved_entry={HELD}\n")).as_deref(), Some("7.0.0-44-generic"), "{picked}");
        }
        for first in ["saved_entry=0", "saved_entry=", "", "saved_entry=gnulinux-simple-u1"] {
            assert_eq!(saved(first).as_deref(), Some("7.0.0-44-generic"), "{first:?} is the first line");
        }
        let held = Some("7.0.0-40-generic");
        assert_eq!(saved(&format!("saved_entry={HELD}")).as_deref(), held, "the negative: not the newest");
        assert_eq!(
            saved(&format!("saved_entry=0\nnext_entry={HELD}")).as_deref(),
            held,
            "the line asked for the next boot alone"
        );
        assert_eq!(
            pick(&format!("GRUB_DEFAULT=0\nGRUB_DEFAULT=\"{HELD}\"\n"), "").as_deref(),
            held,
            "a later word of the settings wins"
        );
        let title = "GRUB_DEFAULT='Advanced options for Ubuntu>Ubuntu, with Linux 7.0.0-40-generic'\n";
        assert_eq!(pick(title, "").as_deref(), held, "a line by its title");
        let recovery = "saved_entry=gnulinux-advanced-u1>gnulinux-7.0.0-40-generic-recovery-u1";
        assert_eq!(saved(recovery).as_deref(), held);
        assert_eq!(
            saved("saved_entry=gnulinux-advanced-u1>gnulinux-7.0.0-4-generic-advanced-u1").as_deref(),
            Some("7.0.0-4-generic")
        );
    }

    /// GRUB takes its first line where it does not find the one it keeps: a kernel taken off the machine, a name without its submenu.
    #[test]
    fn a_line_grub_does_not_find_is_its_first() {
        let newest = Some("7.0.0-44-generic");
        let gone = HELD.replace("7.0.0-40", "7.0.0-39");
        assert_eq!(pick("GRUB_DEFAULT=saved", &format!("saved_entry={gone}")).as_deref(), newest);
        let bare = "gnulinux-7.0.0-40-generic-advanced-u1";
        assert_eq!(pick(&format!("GRUB_DEFAULT={bare}"), "").as_deref(), newest, "the menu has it in a submenu");
        assert_eq!(pick(&format!("GRUB_DISABLE_SUBMENU=y\nGRUB_DEFAULT={bare}"), "").as_deref(), Some("7.0.0-40-generic"));
        assert_eq!(
            pick(&format!("GRUB_DISABLE_SUBMENU=true\nGRUB_DEFAULT={HELD}"), "").as_deref(),
            newest,
            "the menu has no submenu"
        );
    }

    #[test]
    fn what_the_choice_does_not_say_is_not_guessed() {
        for line in ["2", "1>2", "osprober-efi-1234", "Memory test"] {
            assert_eq!(pick(&format!("GRUB_DEFAULT='{line}'"), ""), None, "{line}");
        }
        for moved in ["GRUB_TOP_LEVEL=/boot/vmlinuz-7.0.0-40-generic", "GRUB_FLAVOUR_ORDER='lowlatency generic'"] {
            assert_eq!(pick(&format!("{moved}\nGRUB_DEFAULT=0"), ""), None, "another kernel may stand first: {moved}");
            let kept = pick(&format!("{moved}\nGRUB_DEFAULT={HELD}"), "");
            assert_eq!(kept.as_deref(), Some("7.0.0-40-generic"), "a line by its name is where it was: {moved}");
        }
        assert_eq!(pick("GRUB_TOP_LEVEL=\"\"\n", "").as_deref(), Some("7.0.0-44-generic"), "an empty word moves nothing");
        let unread = |settings: Option<&str>, variables: Option<&str>| {
            BootPick { settings: settings.map(str::to_string), variables: variables.map(str::to_string) }.kernel(&kernels())
        };
        assert_eq!(unread(None, Some("saved_entry=0")), None);
        assert_eq!(unread(Some("GRUB_DEFAULT=saved"), None), None);
        assert_eq!(unread(Some("GRUB_DEFAULT=0"), None), None, "a line for the next boot alone may stand there");
        assert_eq!(
            BootPick { settings: Some(String::new()), variables: Some(String::new()) }.kernel(&[]),
            None,
            "no kernel lies in /boot"
        );
    }

    #[test]
    fn the_choice_is_read_from_the_files_of_grub_the_later_ones_last() {
        let folder = TestFolder::new("boot-pick");
        let root = folder.path.as_path();
        assert_eq!(BootPick::read(root), None, "a machine with another loader has no choice of GRUB's");
        for (path, text) in [
            ("etc/default/grub", "GRUB_DEFAULT=0\n"),
            ("etc/default/grub.d/50-hold.cfg", "GRUB_DEFAULT=saved\n"),
            ("etc/default/grub.d/90-old.cfg.bak", "GRUB_DEFAULT=2\n"),
        ] {
            fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            fs::write(root.join(path), text).unwrap();
        }
        assert_eq!(
            BootPick::read(root).unwrap().kernel(&kernels()).as_deref(),
            Some("7.0.0-44-generic"),
            "GRUB has written no variables"
        );
        fs::create_dir_all(root.join("boot/grub")).unwrap();
        fs::write(root.join("boot/grub/grubenv"), format!("saved_entry={HELD}\n")).unwrap();
        assert_eq!(BootPick::read(root).unwrap().kernel(&kernels()).as_deref(), Some("7.0.0-40-generic"));
        fs::remove_file(root.join("boot/grub/grubenv")).unwrap();
        fs::create_dir_all(root.join("boot/grub/grubenv")).unwrap();
        assert_eq!(BootPick::read(root).unwrap().kernel(&kernels()), None, "a block that does not read says nothing");
    }
}
