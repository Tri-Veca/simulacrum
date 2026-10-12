//! Data-driven character traits: moods, goals, and story secrets.
//!
//! All trait content — the arrays a character's random traits are drawn from,
//! their display labels, and the voice/tone descriptors the dialogue harness
//! uses — lives in one authored file, `data/personalities/traits.json`. The
//! typed enums (`Mood`, `Goal`) remain the contract for authoritative character
//! state; this table defines which values exist and how every layer renders or
//! speaks them. A load failure is fatal, with no hard-coded fallback (ADR 0003).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use bevy::prelude::*;
use rand::Rng;
use serde::Deserialize;

use crate::characters::character::{Goal, Mood};

/// Directory (relative to the working directory) that holds trait content.
pub const TRAITS_DATA_DIR: &str = "data/personalities";

/// Every authored mood must map back to a known typed variant.
const MOOD_KEYS: [(&str, Mood); 7] = [
    ("playful", Mood::Playful),
    ("brooding", Mood::Brooding),
    ("sad", Mood::Sad),
    ("anxious", Mood::Anxious),
    ("content", Mood::Content),
    ("joyful", Mood::Joyful),
    ("aggressive", Mood::Aggressive),
];

/// Every authored goal must map back to a known typed variant.
const GOAL_KEYS: [(&str, Goal); 10] = [
    ("revenge", Goal::Revenge),
    ("fame", Goal::Fame),
    ("escape", Goal::Escape),
    ("belonging", Goal::Belonging),
    ("redemption", Goal::Redemption),
    ("curiosity", Goal::Curiosity),
    ("survival", Goal::Survival),
    ("protection", Goal::Protection),
    ("legacy", Goal::Legacy),
    ("love", Goal::Love),
];

/// All trait arrays, loaded once at startup and read by every layer.
#[derive(Resource, Debug, Clone)]
pub struct CharacterTraits {
    /// The full authored mood set, in file order (used for random selection).
    moods: Vec<Mood>,
    /// The full authored goal set, in file order (used for random selection).
    goals: Vec<Goal>,
    /// Lowercased data ids to their typed mood.
    mood_keys: HashMap<String, Mood>,
    /// Lowercased data ids to their typed goal.
    goal_keys: HashMap<String, Goal>,
    /// Display labels for moods.
    mood_labels: HashMap<Mood, String>,
    /// Display labels for goals.
    goal_labels: HashMap<Goal, String>,
    /// Voice/tone descriptors for the dialogue harness.
    mood_tones: HashMap<Mood, String>,
    /// Authored story secrets a character can be generated with.
    secrets: Vec<String>,
}

/// Error returned when trait content cannot be loaded or is invalid.
///
/// This is never silently replaced with hard-coded defaults.
#[derive(Debug)]
pub struct TraitDataError(String);

impl std::fmt::Display for TraitDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for TraitDataError {}

fn error(message: impl Into<String>) -> TraitDataError {
    TraitDataError(message.into())
}

#[derive(Deserialize)]
struct RawTraits {
    moods: Vec<RawMood>,
    goals: Vec<RawGoal>,
    secrets: Vec<RawSecret>,
}

#[derive(Deserialize)]
struct RawMood {
    id: String,
    label: String,
    tone: String,
}

#[derive(Deserialize)]
struct RawGoal {
    id: String,
    label: String,
}

#[derive(Deserialize)]
struct RawSecret {
    id: String,
    text: String,
}

impl CharacterTraits {
    /// Loads and validates all trait content from `dir`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, TraitDataError> {
        let dir = dir.as_ref();
        let contents = std::fs::read_to_string(dir.join("traits.json"))
            .map_err(|err| error(format!("failed to read {}: {err}", dir.join("traits.json").display())))?;
        let raw: RawTraits = serde_json::from_str(&contents)
            .map_err(|err| error(format!("failed to parse {}: {err}", dir.join("traits.json").display())))?;

        if raw.moods.is_empty() || raw.goals.is_empty() || raw.secrets.is_empty() {
            return Err(error(
                "traits.json: moods, goals, and secrets must all be non-empty",
            ));
        }

        let mut moods = Vec::with_capacity(raw.moods.len());
        let mut mood_keys = HashMap::new();
        let mut mood_labels = HashMap::new();
        let mut mood_tones = HashMap::new();
        for raw_mood in &raw.moods {
            let mood = Mood::from_key(&raw_mood.id).ok_or_else(|| {
                error(format!(
                    "traits.json: unknown mood '{}'",
                    raw_mood.id
                ))
            })?;
            let key = raw_mood.id.to_ascii_lowercase();
            if mood_keys.contains_key(&key) {
                return Err(error(format!(
                    "traits.json: duplicate mood '{}'",
                    raw_mood.id
                )));
            }
            if raw_mood.label.trim().is_empty() {
                return Err(error(format!(
                    "traits.json: mood '{}' has an empty label",
                    raw_mood.id
                )));
            }
            if raw_mood.tone.trim().is_empty() {
                return Err(error(format!(
                    "traits.json: mood '{}' has an empty tone",
                    raw_mood.id
                )));
            }
            mood_keys.insert(key, mood);
            mood_labels.insert(mood, raw_mood.label.clone());
            mood_tones.insert(mood, raw_mood.tone.clone());
            moods.push(mood);
        }
        for (key, _) in MOOD_KEYS {
            if !mood_keys.contains_key(key) {
                return Err(error(format!(
                    "traits.json: missing authored entry for mood '{key}'"
                )));
            }
        }

        let mut goals = Vec::with_capacity(raw.goals.len());
        let mut goal_keys = HashMap::new();
        let mut goal_labels = HashMap::new();
        for raw_goal in &raw.goals {
            let goal = Goal::from_key(&raw_goal.id).ok_or_else(|| {
                error(format!("traits.json: unknown goal '{}'", raw_goal.id))
            })?;
            let key = raw_goal.id.to_ascii_lowercase();
            if goal_keys.contains_key(&key) {
                return Err(error(format!(
                    "traits.json: duplicate goal '{}'",
                    raw_goal.id
                )));
            }
            if raw_goal.label.trim().is_empty() {
                return Err(error(format!(
                    "traits.json: goal '{}' has an empty label",
                    raw_goal.id
                )));
            }
            goal_keys.insert(key, goal);
            goal_labels.insert(goal, raw_goal.label.clone());
            goals.push(goal);
        }
        for (_, goal) in GOAL_KEYS {
            if !goals.contains(&goal) {
                return Err(error(format!(
                    "traits.json: missing authored entry for goal '{goal:?}'"
                )));
            }
        }

        let mut secret_ids = HashSet::new();
        let mut secrets = Vec::with_capacity(raw.secrets.len());
        for raw in raw.secrets {
            let key = raw.id.to_ascii_lowercase();
            if key.trim().is_empty() {
                return Err(error("traits.json: secret ids must be non-empty"));
            }
            if !secret_ids.insert(key) {
                return Err(error(format!(
                    "traits.json: duplicate secret '{}'",
                    raw.id
                )));
            }
            if raw.text.trim().is_empty() {
                return Err(error(format!(
                    "traits.json: secret '{}' has empty text",
                    raw.id
                )));
            }
            secrets.push(raw.text);
        }

        Ok(Self {
            moods,
            goals,
            mood_keys,
            goal_keys,
            mood_labels,
            goal_labels,
            mood_tones,
            secrets,
        })
    }

    /// The authored mood set, in file order.
    pub fn moods(&self) -> &[Mood] {
        &self.moods
    }

    /// The authored goal set, in file order.
    pub fn goals(&self) -> &[Goal] {
        &self.goals
    }

    /// A uniformly random mood from the authored set.
    pub fn random_mood(&self, rng: &mut impl Rng) -> Mood {
        self.moods[rng.gen_range(0..self.moods.len())]
    }

    /// A uniformly random goal from the authored set.
    pub fn random_goal(&self, rng: &mut impl Rng) -> Goal {
        self.goals[rng.gen_range(0..self.goals.len())]
    }

    /// A uniformly random secret from the authored set.
    pub fn random_secret(&self, rng: &mut impl Rng) -> String {
        self.secrets[rng.gen_range(0..self.secrets.len())].clone()
    }

    /// The authored story secrets, in file order.
    pub fn secrets(&self) -> &[String] {
        &self.secrets
    }

    /// Parses a mood by its data id (case-insensitive), if valid.
    pub fn parse_mood(&self, key: &str) -> Option<Mood> {
        self.mood_keys.get(&key.to_ascii_lowercase()).copied()
    }

    /// Parses a goal by its data id (case-insensitive), if valid.
    pub fn parse_goal(&self, key: &str) -> Option<Goal> {
        self.goal_keys.get(&key.to_ascii_lowercase()).copied()
    }

    /// Display label for a mood.
    pub fn mood_label(&self, mood: Mood) -> &str {
        self.mood_labels.get(&mood).map(String::as_str).unwrap_or("Unknown")
    }

    /// Display label for a goal.
    pub fn goal_label(&self, goal: Goal) -> &str {
        self.goal_labels.get(&goal).map(String::as_str).unwrap_or("Unknown")
    }

    /// Voice/tone descriptor for a mood, used by the dialogue harness.
    pub fn mood_tone(&self, mood: Mood) -> &str {
        self.mood_tones.get(&mood).map(String::as_str).unwrap_or("")
    }
}

/// Loads the real trait content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_traits() -> CharacterTraits {
    CharacterTraits::load_from_dir(TRAITS_DATA_DIR)
        .expect("test trait data in data/personalities should load")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn traits_load_with_full_sets() {
        let traits = test_traits();
        assert_eq!(traits.moods().len(), 7);
        assert_eq!(traits.goals().len(), 10);
        assert!(!traits.secrets().is_empty());
    }

    #[test]
    fn parse_is_case_insensitive() {
        let traits = test_traits();
        assert_eq!(traits.parse_mood("Anxious"), Some(Mood::Anxious));
        assert_eq!(traits.parse_goal("Fame"), Some(Goal::Fame));
        assert_eq!(traits.parse_mood("Serious"), None);
        assert_eq!(traits.parse_mood("nonexistent"), None);
    }

    #[test]
    fn random_draws_are_within_the_authored_sets() {
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(4);
        for _ in 0..100 {
            assert!(traits.moods().contains(&traits.random_mood(&mut rng)));
            assert!(traits.goals().contains(&traits.random_goal(&mut rng)));
        }
    }

    #[test]
    fn every_variant_has_a_label_and_tone() {
        let traits = test_traits();
        for mood in &MOOD_KEYS {
            assert!(!traits.mood_label(mood.1).is_empty());
            assert!(!traits.mood_tone(mood.1).is_empty());
        }
        for goal in &GOAL_KEYS {
            assert!(!traits.goal_label(goal.1).is_empty());
        }
    }

    #[test]
    fn missing_data_directory_is_an_error() {
        assert!(CharacterTraits::load_from_dir("data/definitely_missing").is_err());
    }
}