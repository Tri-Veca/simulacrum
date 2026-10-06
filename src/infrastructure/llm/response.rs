//! LLM response types.
//!
//! A response is voice only: bubbles of text that may be shown, nothing else.
//! It can never change authoritative state.

/// A generated conversational response, split into breath-sized bubbles.
///
/// Each bubble is one breath-sized line (~20–60 chars ideal, capped at 80) so
/// speech reads naturally rather than as a monologue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarkResponse {
    pub bubbles: Vec<String>,
}
