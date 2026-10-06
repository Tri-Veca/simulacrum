//! Windowed per-character conversation memory.
//!
//! Dialogue owns a small memory window per character so successive messages with
//! the same character continue a conversation. The window mixes player beats and
//! character beats; a depth change or a new character starts a fresh window.
//! Conversations never persist across sessions.

use std::collections::{HashMap, VecDeque};

use bevy::prelude::*;

use crate::infrastructure::llm::request::{ConversationBeat, DepthLevel};

/// Hard cap on stored beats per conversation window.
const HISTORY_CAP: usize = 16;

/// A per-character conversation window bounded by tier turn caps.
#[derive(Debug, Clone)]
pub struct Conversation {
    pub character_id: u32,
    pub speaker_name: String,
    pub depth: DepthLevel,
    history: VecDeque<ConversationBeat>,
    npc_turns: u16,
    /// Whether this conversation has ever reached Arc depth. Once set, the
    /// window never drops below Arc even if interest decays mid-conversation.
    has_reached_arc: bool,
}

impl Conversation {
    fn new(character_id: u32, depth: DepthLevel, speaker_name: String) -> Self {
        Self {
            character_id,
            speaker_name,
            depth,
            history: VecDeque::new(),
            npc_turns: 0,
            has_reached_arc: false,
        }
    }

    /// Whether the conversation has ever reached Arc depth.
    pub fn has_reached_arc(&self) -> bool {
        self.has_reached_arc
    }

    /// Marks the conversation as having reached Arc depth (monotonic).
    pub fn mark_arc(&mut self) {
        self.has_reached_arc = true;
        self.depth = DepthLevel::Arc;
    }

    /// How many times the character has spoken (0-based next turn).
    pub fn turn_index(&self) -> u16 {
        self.npc_turns
    }

    /// Whether the window is at its tier turn cap.
    pub fn is_at_cap(&self) -> bool {
        self.npc_turns >= self.depth.max_lines() as u16
    }

    /// Clears the window (a new conversation).
    pub fn reset(&mut self) {
        self.history.clear();
        self.npc_turns = 0;
    }

    /// Records a player message.
    pub fn push_player(&mut self, text: String) {
        self.push_beat("Player", text);
    }

    /// Records a character response and advances the turn count.
    pub fn push_response(&mut self, bubbles: &[String]) {
        let name = self.speaker_name.clone();
        for bubble in bubbles {
            self.push_beat(&name, bubble.clone());
        }
        let cap = self.depth.max_lines() as u16;
        self.npc_turns = self.npc_turns.saturating_add(1).min(cap);
    }

    fn push_beat(&mut self, speaker: &str, text: String) {
        self.history.push_back(ConversationBeat {
            speaker: speaker.to_string(),
            text,
        });
        self.trim();
    }

    fn trim(&mut self) {
        while self.history.len() > HISTORY_CAP {
            self.history.pop_front();
        }
    }

    /// The most recent turn groups for the next request, oldest first.
    ///
    /// A turn is a player message plus the character beats that follow it, so a
    /// multi-bubble reply counts as one turn rather than many beats. At most
    /// `max_turns` turn groups are returned.
    pub fn memory_beats(&self, max_turns: usize) -> Vec<ConversationBeat> {
        if max_turns == 0 {
            return Vec::new();
        }

        // Each player beat starts a turn; take back from the newest one.
        let turn_starts: Vec<usize> = self
            .history
            .iter()
            .enumerate()
            .filter(|(_, beat)| beat.speaker == "Player")
            .map(|(index, _)| index)
            .collect();

        let start = if turn_starts.len() > max_turns {
            turn_starts[turn_starts.len() - max_turns]
        } else {
            0
        };

        self.history.iter().skip(start).cloned().collect()
    }
}

/// All active conversation windows, keyed by character id.
#[derive(Resource, Default)]
pub struct Conversations {
    map: HashMap<u32, Conversation>,
}

impl Conversations {
    /// Returns the conversation for a character, creating it on first contact.
    ///
    /// A depth change updates the existing window in place: history, turn count,
    /// and accumulated beats survive a tier promotion or demotion, so a character
    /// remembers what was said at a shallower depth. Only an explicit reset (or a
    /// first contact with a different character) starts a fresh window.
    pub fn get_or_init(
        &mut self,
        character_id: u32,
        depth: DepthLevel,
        speaker_name: String,
    ) -> &mut Conversation {
        if !self.map.contains_key(&character_id) {
            self.map.insert(
                character_id,
                Conversation::new(character_id, depth, speaker_name.clone()),
            );
        }

        let conversation = self.map.get_mut(&character_id).unwrap();
        if conversation.has_reached_arc {
            conversation.depth = DepthLevel::Arc;
        } else {
            conversation.depth = depth;
        }
        conversation.speaker_name = speaker_name;
        conversation
    }

    pub fn get_mut(&mut self, character_id: u32) -> Option<&mut Conversation> {
        self.map.get_mut(&character_id)
    }

    /// Immutable access for tests/inspection.
    pub fn get(&self, character_id: u32) -> Option<&Conversation> {
        self.map.get(&character_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conversation() -> Conversation {
        Conversation::new(1, DepthLevel::Thread, "Alra".to_string())
    }

    #[test]
    fn turns_are_capped_by_depth() {
        let mut c = conversation();
        for i in 0..3 {
            c.push_response(&[format!("a{i}")]);
        }
        assert_eq!(c.turn_index(), 3);
        assert!(c.is_at_cap());
        c.push_response(&["d".to_string()]);
        assert_eq!(c.turn_index(), 3);
    }

    #[test]
    fn memory_window_mixes_player_and_character_beats() {
        let mut c = conversation();
        c.push_player("hello there".to_string());
        c.push_response(&["hey.".to_string(), "you made it.".to_string()]);
        let beats = c.memory_beats(3);
        assert_eq!(beats.len(), 3);
        assert_eq!(beats[0].speaker, "Player");
        assert_eq!(beats[0].text, "hello there");
        assert_eq!(beats[2].text, "you made it.");
    }

    #[test]
    fn reaching_arc_is_monotonic_when_interest_decays() {
        let mut conversations = Conversations::default();
        conversations.get_or_init(1, DepthLevel::Teaser, "Alra".to_string());
        conversations.get_mut(1).unwrap().mark_arc();

        // Interest decays back to Seed, but the window must stay at Arc.
        let conversation = conversations.get_or_init(1, DepthLevel::Seed, "Alra".to_string());
        assert!(conversation.has_reached_arc());
        assert_eq!(conversation.depth, DepthLevel::Arc);
    }

    #[test]
    fn depth_promotion_keeps_history_and_turns() {
        let mut conversations = Conversations::default();
        {
            let c = conversations.get_or_init(1, DepthLevel::Teaser, "Alra".to_string());
            c.push_player("hello".to_string());
            c.push_response(&["hi there.".to_string()]);
        }

        // Interest promotes the tier: the same window is kept.
        let c = conversations.get_or_init(1, DepthLevel::Arc, "Alra".to_string());
        assert_eq!(c.depth, DepthLevel::Arc);
        assert_eq!(c.turn_index(), 1);
        assert_eq!(c.memory_beats(4).len(), 2);
    }

    #[test]
    fn memory_groups_by_turn_not_bubbles() {
        let mut c = Conversation::new(1, DepthLevel::Arc, "Alra".to_string());
        c.push_player("first question".to_string());
        c.push_response(&[
            "a.".to_string(),
            "b.".to_string(),
            "c.".to_string(),
            "d.".to_string(),
        ]);
        c.push_player("second question".to_string());
        c.push_response(&["e.".to_string()]);

        // A four-bubble reply is one turn, so the last turn is player + reply.
        let last_turn = c.memory_beats(1);
        assert_eq!(last_turn.len(), 2);
        assert_eq!(last_turn[0].text, "second question");
        assert_eq!(last_turn[1].text, "e.");

        // Everything is two turns (2 player beats + 5 bubbles).
        assert_eq!(c.memory_beats(4).len(), 7);
    }
}
