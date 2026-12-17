//! The licence a repository's licence file is, by its words (#224): a plain matching of what each licence's text says of itself — MIT,
//! Apache-2.0, the two BSD ones, MPL-2.0, GPL and AGPL —, and «not recognized» for any other text. A licence guessed would be agreed to
//! as the engine's: a text this does not know is said so, and the person writes the licence himself.

/// The matching.
pub struct LicenseGuess;

impl LicenseGuess {
    /// The SPDX id of the licence `text` is; none for a text that is none of those known. A GPL's file does not say whether later versions
    /// are allowed — the project's own notices do —, so a GPL is said as its version alone (`-only`), and the draft says so as a gap.
    pub fn of(text: &str) -> Option<&'static str> {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        let has = |phrase: &str| words.contains(phrase);
        if has("gnu affero general public license") {
            return has("version 3").then_some("AGPL-3.0-only");
        }
        // Lesser and Library GPLs say «GNU General Public License» in their text too, and are none of the licences known here.
        if has("gnu lesser general public license") || has("gnu library general public license") {
            return None;
        }
        if has("gnu general public license") {
            return if has("version 3, 29 june 2007") {
                Some("GPL-3.0-only")
            } else if has("version 2, june 1991") {
                Some("GPL-2.0-only")
            } else {
                None
            };
        }
        if has("mozilla public license version 2.0") || has("mozilla public license, v. 2.0") {
            return Some("MPL-2.0");
        }
        if has("apache license") && has("version 2.0") {
            return Some("Apache-2.0");
        }
        if has("permission is hereby granted, free of charge") {
            return Some("MIT");
        }
        if has("redistribution and use in source and binary forms") {
            return Some(if has("neither the name") || has("endorse or promote") { "BSD-3-Clause" } else { "BSD-2-Clause" });
        }
        None
    }

    /// Whether `spdx` is a licence a person must hear of before an install beyond its name: a GPL runs as a process of its own beside the
    /// caravan (the epic's decision), and its file does not say whether later versions are allowed.
    pub fn copyleft(spdx: &str) -> bool {
        spdx.contains("GPL")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_licence_is_known_by_its_own_words_and_any_other_is_not_guessed() {
        let mit = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy";
        assert_eq!(LicenseGuess::of(mit), Some("MIT"));
        assert_eq!(
            LicenseGuess::of("Apache License\n  Version 2.0, January 2004\n http://www.apache.org/licenses/"),
            Some("Apache-2.0")
        );
        let bsd = "Redistribution and use in source and binary forms, with or without modification, are permitted";
        assert_eq!(LicenseGuess::of(bsd), Some("BSD-2-Clause"));
        assert_eq!(LicenseGuess::of(&format!("{bsd}\n3. Neither the name of the copyright holder")), Some("BSD-3-Clause"));
        assert_eq!(LicenseGuess::of("Mozilla Public License Version 2.0\n=================="), Some("MPL-2.0"));
        let gpl3 = "GNU GENERAL PUBLIC LICENSE\n Version 3, 29 June 2007";
        assert_eq!(LicenseGuess::of(gpl3), Some("GPL-3.0-only"));
        assert_eq!(LicenseGuess::of("GNU GENERAL PUBLIC LICENSE\n Version 2, June 1991"), Some("GPL-2.0-only"));
        let agpl = "GNU AFFERO GENERAL PUBLIC LICENSE\n Version 3, 19 November 2007 ... the GNU General Public License";
        assert_eq!(LicenseGuess::of(agpl), Some("AGPL-3.0-only"), "the Affero GPL names the GPL too, and is not it");
        let lgpl = "GNU LESSER GENERAL PUBLIC LICENSE\n Version 3, 29 June 2007 ... the GNU General Public License";
        assert_eq!(LicenseGuess::of(lgpl), None, "a lesser GPL is none of those known: not guessed to be the GPL");
        assert_eq!(LicenseGuess::of("All rights reserved."), None, "negative: a text of no known licence");
        assert_eq!(LicenseGuess::of(""), None);
        assert!(LicenseGuess::copyleft("AGPL-3.0-only") && !LicenseGuess::copyleft("MIT"));
    }
}
