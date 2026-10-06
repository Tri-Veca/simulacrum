//! LLM request types.
//!
//! A request is a bounded, read-only description of what a character should say.
//! It never carries authoritative state and never mutates anything.

/// Why a bark was requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarkKind {
    Greeting,
    /// The player sent a message and the character is replying.
    PlayerMessage,
    TierChanged,
    ThreadOpened,
    StoryResolved,
}

/// Narrative depth of a request (maps 1:1 to interest tiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DepthLevel {
    Seed,
    Teaser,
    Thread,
    Arc,
}

impl DepthLevel {
    /// Short label, e.g. for the dev HUD.
    pub fn label(self) -> &'static str {
        match self {
            DepthLevel::Seed => "Seed",
            DepthLevel::Teaser => "Teaser",
            DepthLevel::Thread => "Thread",
            DepthLevel::Arc => "Arc",
        }
    }

    /// Maximum spoken turns in a single conversation at this depth.
    pub fn max_lines(self) -> usize {
        match self {
            DepthLevel::Seed => 1,
            DepthLevel::Teaser => 2,
            DepthLevel::Thread => 3,
            DepthLevel::Arc => 4,
        }
    }

    /// Total character budget for an entire response at this depth.
    pub fn total_budget(self) -> usize {
        match self {
            DepthLevel::Seed => 80,
            DepthLevel::Teaser => 140,
            DepthLevel::Thread => 220,
            DepthLevel::Arc => 320,
        }
    }
}

/// Kind of character speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerKind {
    Player,
    Caricature,
    Nuanced,
}

/// One past beat kept in the conversation memory window.
#[derive(Debug, Clone)]
pub struct ConversationBeat {
    pub speaker: String,
    pub text: String,
}

/// Bounded facts about a speaker, derived from simulation and narrative state.
#[derive(Debug, Clone, Default)]
pub struct BarkFacts {
    pub mood: String,
    pub goal: String,
    pub want: Option<String>,
    pub obstacle: Option<String>,
    pub secret: Option<String>,
    /// Names of story links the character may reference in speech, including
    /// unspawned residents. These are intentional gossip hooks.
    pub links: Vec<String>,
}

/// A bounded request for one conversational response (one or more bubbles).
#[derive(Debug, Clone)]
pub struct BarkRequest {
    pub speaker_id: u32,
    pub speaker_name: String,
    pub kind: BarkKind,
    pub depth: DepthLevel,
    pub kind_of_character: SpeakerKind,
    /// Free-form voice/tone descriptors, or empty for the Neutral default.
    pub tone_register: String,
    /// The player's most recent message, if this response is a reply.
    pub player_message: Option<String>,
    pub facts: BarkFacts,
    /// Maximum number of bubbles in the response.
    pub bubbles_cap: usize,
    /// Total character budget for the response.
    pub max_chars: usize,
    /// Which turn this is within the current conversation.
    pub turn_index: u16,
    /// Total turns allowed in the conversation.
    pub turn_cap: u16,
    /// Recent beats from the conversation memory window.
    pub conversation: Vec<ConversationBeat>,
    pub seed: u64,
}

impl BarkRequest {
    /// Rough token estimate for the response, for the sidecar's `n_predict`.
    pub fn total_budget_estimate(&self) -> u32 {
        (self.max_chars as u32).min(200)
    }
}
