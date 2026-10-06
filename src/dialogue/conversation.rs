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
}

impl Conversation {
    fn new(character_id: u32, depth: DepthLevel, speaker_name: String) -> Self {
        Self {
            character_id,
            speaker_name,
            depth,
            history: VecDeque::new(),
            npc_turns: 0,
        }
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

    /// The most recent beats for the next request, oldest first.
    pub fn memory_beats(&self, limit: usize) -> Vec<ConversationBeat> {
        let mut beats: Vec<ConversationBeat> = self
            .history
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect();
        beats.reverse();
        beats
    }
}

/// All active conversation windows, keyed by character id.
#[derive(Resource, Default)]
pub struct Conversations {
    map: HashMap<u32, Conversation>,
}

impl Conversations {
    /// Returns the conversation for a character, (re)initializing it if absent
    /// or if its narrative depth changed.
    pub fn get_or_init(
        &mut self,
        character_id: u32,
        depth: DepthLevel,
        speaker_name: String,
    ) -> &mut Conversation {
        if self
            .map
            .get(&character_id)
            .is_some_and(|existing| existing.depth == depth)
        {
            return self.map.get_mut(&character_id).unwrap();
        }

        self.map.insert(
            character_id,
            Conversation::new(character_id, depth, speaker_name),
        );
        self.map.get_mut(&character_id).unwrap()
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
}