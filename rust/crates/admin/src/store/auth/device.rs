//! What made a sign-in (#768): the device a person's browser says it runs on, or what a script is written with. It is read from the line the browser
//! sent when it signed in (`User-Agent`), which the accounts' file keeps up to 160 letters; the answer to the page cut it to 60, and no device could be
//! named from that. The line is the browser's own word: an iPad that asks for desktop pages calls itself a Mac, and is said to be one.

use serde_json::{Value, json};

/// What a sign-in's line says of who made it.
pub(super) struct SignInDevice;

impl SignInDevice {
    /// What a script's line begins with, in small letters, and what the script is written with.
    const SCRIPTS: [(&'static str, &'static str); 5] =
        [("python", "Python"), ("curl/", "curl"), ("wget/", "Wget"), ("go-http-client/", "Go"), ("node", "Node.js")];
    /// The word of a browser's line that says its device, and the device's name. The order matters: an iPhone's line says "like Mac OS X", and Android's
    /// says Linux.
    const BROWSERS: [(&'static str, &'static str); 7] = [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Macintosh", "Mac"),
        ("CrOS", "Chromebook"),
        ("Linux", "Linux"),
    ];

    /// `{kind, name}`: `kind` is "browser" or "script". `null` where the line names no device this table knows: a name is never guessed.
    pub(super) fn of(line: &str) -> Value {
        let small = line.to_ascii_lowercase();
        if let Some((_, name)) = Self::SCRIPTS.iter().find(|(start, _)| small.starts_with(start)) {
            return json!({"kind": "script", "name": name});
        }
        Self::BROWSERS
            .iter()
            .find(|(word, _)| line.contains(word))
            .map_or(Value::Null, |(_, name)| json!({"kind": "browser", "name": name}))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    /// Lines as the browsers and the libraries send them.
    #[test]
    fn a_line_says_the_device_it_came_from() {
        let browsers = [
            (
                "Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Mobile/15E148 Safari/604.1",
                "iPhone",
            ),
            (
                "Mozilla/5.0 (iPad; CPU OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
                "iPad",
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36",
                "Mac",
            ),
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:145.0) Gecko/20100101 Firefox/145.0", "Mac"),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0",
                "Windows",
            ),
            (
                "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36",
                "Android",
            ),
            ("Mozilla/5.0 (Android 15; Mobile; rv:145.0) Gecko/145.0 Firefox/145.0", "Android"),
            (
                "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36",
                "Chromebook",
            ),
            ("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36", "Linux"),
        ];
        for (line, name) in browsers {
            assert_eq!(SignInDevice::of(line), json!({"kind": "browser", "name": name}), "{line}");
        }
        let scripts = [
            ("python-requests/2.32.3", "Python"),
            ("Python-urllib/3.12", "Python"),
            ("Python/3.12 aiohttp/3.11.0", "Python"),
            ("curl/8.7.1", "curl"),
            ("Wget/1.24.5 (linux-gnu)", "Wget"),
            ("Go-http-client/2.0", "Go"),
            ("node", "Node.js"),
        ];
        for (line, name) in scripts {
            assert_eq!(SignInDevice::of(line), json!({"kind": "script", "name": name}), "{line}");
        }
    }

    #[test]
    fn a_line_that_names_no_device_is_not_guessed_at() {
        for line in ["", " ", "Mozilla/5.0", "Mozilla/5.0 (compatible; SomethingNew/1.0)", "curling", "a python"] {
            assert_eq!(SignInDevice::of(line), Value::Null, "{line:?}");
        }
    }

    /// A browser writes its device with the capital letters of the table. A program's own line may name a system in small ones: that is no browser's word.
    #[test]
    fn a_device_in_small_letters_is_no_browser_s_word() {
        for line in ["okhttp/4.12 (linux; android 15)", "my-agent/1.0 (windows)", "something (macintosh)"] {
            assert_eq!(SignInDevice::of(line), Value::Null, "{line:?}");
        }
    }
}
