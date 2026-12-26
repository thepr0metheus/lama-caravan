//! The provider's own sentence, for a reason that the caravan does not know.
//!
//! Programs act on some refusals by their words, and every version of a program on some more: no table here will hold them all (issue #772). So the words go on as
//! they are. A word that is of the operator's account alone is no reason, and is left out.

/// One line that a provider said.
pub(super) struct Sentence;

impl Sentence {
    /// The most letters of it that go on. A phrase may end far: a refusal of the features in `anthropic-beta` names each of them first.
    const LONGEST: usize = 1000;
    /// How the names of an account begin, and of what is in it.
    const NAMES: [&'static str; 6] = ["sk-", "org-", "proj_", "acct_", "req_", "arn:"];
    /// So many letters and digits in a row are no word.
    const NUMBER: usize = 16;
    const LEFT_OUT: &'static str = "…";

    /// The sentence that `words` are. A word alone is none, nor is a page, a beginning after which nothing came, or one of which nothing is left.
    pub(super) fn of(words: &str) -> Option<String> {
        let words = words.trim();
        if words.starts_with('<') || words.ends_with([':', '-', '[']) {
            return None;
        }
        let (mut told, mut letters) = (Vec::new(), 0);
        for word in words.split_whitespace().map(|word| if Self::is_of_the_account(word) { Self::LEFT_OUT } else { word }) {
            letters += usize::from(letters > 0) + word.chars().count();
            if letters > Self::LONGEST {
                break;
            }
            told.push(word);
        }
        (told.len() > 1 && told.iter().any(|word| *word != Self::LEFT_OUT)).then(|| told.join(" "))
    }

    /// Whether `word` holds a name, a number or an address of the account. The name of a model, of a field or of a feature is made of other parts.
    fn is_of_the_account(word: &str) -> bool {
        let is_letter = |letter: char| letter.is_alphanumeric();
        let begins = |name: &&str| {
            word.match_indices(*name).any(|(at, _)| !word.split_at(at).0.ends_with(|before| is_letter(before) || before == '_'))
        };
        // Behind the `@` in the name of a model stands no host.
        let is_mail = word.split('@').skip(1).any(|place| {
            let mut parts = place.split(|letter: char| !is_letter(letter) && !matches!(letter, '.' | '-'));
            parts.next().is_some_and(|host| host.trim_end_matches('.').contains('.'))
        });
        let runs: Vec<&str> = word.split(|letter: char| !letter.is_ascii_alphanumeric()).collect();
        let is_number = |run: &&str| {
            run.len() >= Self::NUMBER && run.contains(|letter: char| letter.is_ascii_digit()) && run.contains(char::is_alphabetic)
        };
        let lengths: Vec<usize> = runs.iter().map(|run| run.len()).collect();
        word.contains("://")
            || is_mail
            || Self::NAMES.iter().any(begins)
            || runs.iter().any(is_number)
            || lengths.windows(5).any(|uuid| uuid == [8, 4, 4, 4, 12])
    }
}
