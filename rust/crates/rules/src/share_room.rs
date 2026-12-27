//! Whether a model goes into the share of a card its engine takes (vLLM, issues #147, #753). The engine takes its share whatever the model weighs, so a
//! card with room for the share can still be too small for the model in it. The page's estimate reads the same rule (`CardShare`,
//! static/js/memory.js); `contract/card_share.json` holds the two copies together.

/// One card of such a start, in GiB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShareRoom {
    /// What the engine takes of the card.
    pub budget: f64,
    /// The card's cut of the model's weights.
    pub weights: f64,
    /// How much of that cut stays in the machine's memory and comes to the card for every pass.
    pub offload: f64,
    /// The cache of one request of the longest length; nought where the model does not say what a token weighs.
    pub cache: f64,
}

impl ShareRoom {
    /// What a card keeps for the activations and the CUDA graphs.
    pub const MARGIN: f64 = 1.0;

    /// The cache of a request of `window` tokens on each of `cards`, `token_bytes` a token in the model's own numbers. A cache held in 8 bits
    /// (`fp8` and its kinds) takes half of that.
    pub fn cache_gib(window: f64, token_bytes: f64, cache_type: &str, cards: f64) -> f64 {
        let is_eight_bit = cache_type.trim().to_lowercase().starts_with("fp8");
        window * token_bytes / if is_eight_bit { 2.0 } else { 1.0 } / cards / (1024.0 * 1024.0 * 1024.0)
    }

    /// What the model needs of the share: the weights that come to the card, the cache and the margin.
    pub fn needs(&self) -> f64 {
        (self.weights - self.offload).max(0.0) + self.cache + Self::MARGIN
    }

    /// Whether the share is too small for it: its engine refuses such a start in its own words, after minutes of loading.
    pub fn is_over(&self) -> bool {
        self.needs() > self.budget
    }

    /// How much of the cut must stay in the machine's memory for the rest of the weights to go in, by half gibibytes.
    pub fn least_offload(&self) -> f64 {
        let over = self.weights + Self::MARGIN - self.budget;
        if over > 0.0 { (over * 2.0).ceil() / 2.0 } else { 0.0 }
    }
}
