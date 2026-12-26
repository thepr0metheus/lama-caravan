//! A refusal of the provider's web pages: the board's words, and after them the provider's.

/// The two refusals that end in the provider's own words, and what is left of them for one who may not read those (#772).
pub struct CabinetRefusal;

impl CabinetRefusal {
    /// How the refusal of a read of the credits begins.
    pub(super) const CREDITS: &'static str = "QwenCloud refused the credits read: ";
    /// How the refusal of the listing with the discounts begins.
    pub(super) const LISTING: &'static str = "QwenCloud refused the model listing: ";

    /// `said` with `mark` in the place of the provider's words, which may repeat what it was sent. A status it answered with is told, and so is any
    /// other refusal: the board wrote it.
    pub fn without_words(said: &str, mark: &str) -> String {
        for before in [Self::CREDITS, Self::LISTING] {
            if let Some(words) = said.strip_prefix(before) {
                let status = words.strip_prefix("HTTP ").is_some_and(|code| code.parse::<u16>().is_ok());
                return if status { said.to_string() } else { format!("{before}{mark}") };
            }
        }
        said.to_string()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_provider_are_left_out_of_a_refusal_and_the_board_s_stay() {
        let told = |said: &str| CabinetRefusal::without_words(said, "—");
        assert_eq!(told("QwenCloud refused the credits read: FAIL::no such key"), "QwenCloud refused the credits read: —");
        assert_eq!(told("QwenCloud refused the model listing: HTTP 401 for a-key"), "QwenCloud refused the model listing: —");
        for own in [
            "QwenCloud refused the credits read: HTTP 503",
            "QwenCloud did not answer: timed out",
            "the cabinet session expired — sign in again",
            "",
        ] {
            assert_eq!(told(own), own);
        }
    }
}
