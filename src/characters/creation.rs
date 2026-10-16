//! Player character creation: the authoring path from player choices to
//! authoritative character state.
//!
//! A [`CharacterConfig`] is the single serializable description of a created
//! character — the same struct the creator UI produces, save files will store,
//! and (later) network sync will carry. It is validated here; the simulation
//! turns it into an authoritative [`Character`] when the player is spawned.
//!
//! This module deliberately knows nothing about regions or world data: it stores
//! a `region_id` string, and the simulation validates it against the loaded
//! [`crate::simulation::region::RegionRegistry`] at spawn time. That keeps the
//! `characters` layer free of simulation imports.

use serde::{Deserialize, Serialize};

use crate::characters::character::{CoreStats, CORE_STAT_MAX};
use crate::characters::personality::{
    DecisionAxis, EnergyAxis, InformationAxis, LifestyleAxis, MyersBriggs,
};
use rand::Rng;

/// Total points a player spends across the six core stats at creation.
pub const CREATION_POINTS: u32 = 18;

/// The highest a single core stat can be raised to at creation.
pub const CREATION_STAT_MAX: u8 = CORE_STAT_MAX;

/// Rolls a random but valid stat spread summing to [`CREATION_POINTS`].
///
/// Used by Hard mode, where the player does not allocate points themselves.
/// Each point is dropped onto a random stat that is still under the cap, so the
/// result always validates.
pub fn roll_stats(rng: &mut impl Rng) -> CoreStats {
    let mut values = [0u8; 6];
    let mut remaining = CREATION_POINTS;
    while remaining > 0 {
        let index = rng.gen_range(0..values.len());
        if values[index] < CREATION_STAT_MAX {
            values[index] += 1;
            remaining -= 1;
        }
    }
    CoreStats::new(
        values[0], values[1], values[2], values[3], values[4], values[5],
    )
}

/// The game mode chosen at creation, which sets the rules for death/recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameMode {
    /// Unlimited lives.
    Story,
    /// Three recoveries after death.
    Easy,
    /// One life.
    Normal,
    /// Start homeless and unemployed, one life, random stats.
    Hard,
}

impl GameMode {
    /// Every mode, in menu order.
    pub const ALL: [GameMode; 4] = [
        GameMode::Story,
        GameMode::Easy,
        GameMode::Normal,
        GameMode::Hard,
    ];

    /// Resolves the mode from a data id key (case-insensitive), if valid.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "story" => Some(GameMode::Story),
            "easy" => Some(GameMode::Easy),
            "normal" => Some(GameMode::Normal),
            "hard" => Some(GameMode::Hard),
            _ => None,
        }
    }

    /// The stable data id for this mode.
    pub fn key(&self) -> &'static str {
        match self {
            GameMode::Story => "story",
            GameMode::Easy => "easy",
            GameMode::Normal => "normal",
            GameMode::Hard => "hard",
        }
    }

    /// The human-facing label for this mode.
    pub fn label(&self) -> &'static str {
        match self {
            GameMode::Story => "Story",
            GameMode::Easy => "Easy",
            GameMode::Normal => "Normal",
            GameMode::Hard => "Hard",
        }
    }
}

/// One entry in a roughness/deformation vector: a named morph target and its
/// 0.0–1.0 weight.
///
/// This mirrors the design contract where every character is the same skinned
/// mesh deformed by morph weights. The authored MakeHuman mesh is not in the
/// repository yet, so the creator drives a placeholder body with the same data;
/// when the mesh lands, these values map straight to `MorphWeights`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MorphValue {
    pub name: String,
    pub value: f32,
}

/// A character's parametric appearance.
///
/// Categorical options (body type, skin, hair, eyes, features, clothes) are
/// stored as option ids from `data/appearance/appearance.json`. The `morphs`
/// vector is the forward-compatible hook for the shared MakeHuman skinned mesh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    /// Named morph-target weights, 0.0–1.0, for the shared skinned mesh.
    pub morphs: Vec<MorphValue>,
    /// Base body colour, linear RGB. Placeholder until the skinned mesh lands.
    pub color: [f32; 3],
    /// Overall body-height scale, 0.5–1.5.
    pub height: f32,
    /// Chosen Body Type option label.
    pub body_type: String,
    /// Chosen Skin option label.
    pub skin: String,
    /// Chosen Hair option label.
    pub hair: String,
    /// Chosen Hair Colour option label.
    pub hair_color: String,
    /// Chosen Eyes option label.
    pub eyes: String,
    /// Chosen Clothes option label.
    pub clothes: String,
    /// Chosen Shoes option label.
    pub shoes: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            morphs: Vec::new(),
            color: [0.72, 0.55, 0.45],
            height: 1.0,
            body_type: "Average".to_string(),
            skin: "Medium".to_string(),
            hair: "Short".to_string(),
            hair_color: "Brown".to_string(),
            eyes: "Brown".to_string(),
            clothes: "Casual".to_string(),
            shoes: "Sneakers".to_string(),
        }
    }
}

impl Appearance {
    /// Sets (or replaces) a named morph weight, clamped to 0.0–1.0.
    pub fn set_morph(&mut self, name: impl Into<String>, value: f32) {
        let name = name.into();
        let value = value.clamp(0.0, 1.0);
        if let Some(existing) = self.morphs.iter_mut().find(|m| m.name == name) {
            existing.value = value;
        } else {
            self.morphs.push(MorphValue { name, value });
        }
    }

    /// Reads a named morph weight, defaulting to 0.0.
    pub fn morph(&self, name: &str) -> f32 {
        self.morphs
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.value)
            .unwrap_or(0.0)
    }

    /// Reads a categorical option by its canonical category id.
    ///
    /// Ids match `data/appearance/appearance.json`. Unknown ids return `""`.
    pub fn value(&self, category_id: &str) -> &str {
        match category_id {
            "body_type" => &self.body_type,
            "skin" => &self.skin,
            "hair" => &self.hair,
            "hair_color" => &self.hair_color,
            "eyes" => &self.eyes,
            "clothes" => &self.clothes,
            "shoes" => &self.shoes,
            _ => "",
        }
    }

    /// Writes a categorical option by its canonical category id.
    ///
    /// Unknown ids are ignored.
    pub fn set_value(&mut self, category_id: &str, value: impl Into<String>) {
        let value = value.into();
        match category_id {
            "body_type" => self.body_type = value,
            "skin" => self.skin = value,
            "hair" => self.hair = value,
            "hair_color" => self.hair_color = value,
            "eyes" => self.eyes = value,
            "clothes" => self.clothes = value,
            "shoes" => self.shoes = value,
            _ => {}
        }
    }
}

/// The complete, serializable output of character creation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterConfig {
    /// The chosen name. Empty means "roll one" from the name pools at spawn.
    pub name: String,
    /// Core stats, each 0–10, summing to [`CREATION_POINTS`].
    pub stats: CoreStats,
    /// The chosen Myers-Briggs type.
    pub personality: MyersBriggs,
    /// The chosen region id, e.g. `"town"`. Empty means the default region.
    pub region_id: String,
    /// The chosen starting-condition id within the region. Empty means none.
    pub starting_condition_id: String,
    /// The chosen game mode.
    pub mode: GameMode,
    /// The chosen appearance.
    pub appearance: Appearance,
}

impl Default for CharacterConfig {
    /// A balanced, valid starting config: every stat at 3 (18 points total),
    /// the default region, and Normal mode.
    fn default() -> Self {
        Self::balanced()
    }
}

impl CharacterConfig {
    /// A balanced, valid config with an unwritten name and the default region.
    pub fn balanced() -> Self {
        Self {
            name: String::new(),
            stats: CoreStats::new(3, 3, 3, 3, 3, 3),
            personality: MyersBriggs {
                energy: EnergyAxis::Introvert,
                information: InformationAxis::Intuition,
                decision: DecisionAxis::Feeling,
                lifestyle: LifestyleAxis::Perceiving,
            },
            region_id: String::new(),
            starting_condition_id: String::new(),
            mode: GameMode::Normal,
            appearance: Appearance::default(),
        }
    }

    /// Total points currently spent across the six core stats.
    pub fn points_spent(&self) -> u32 {
        self.stats.total()
    }

    /// Points the player can still spend (never negative).
    pub fn points_remaining(&self) -> u32 {
        CREATION_POINTS.saturating_sub(self.points_spent())
    }

    /// Whether the config's point spend is exactly on budget.
    pub fn points_are_valid(&self) -> bool {
        self.points_spent() == CREATION_POINTS
    }

    /// Validates the config, returning a clear error on the first problem.
    pub fn validate(&self) -> Result<(), CreationError> {
        let stats = [
            ("intelligence", self.stats.intelligence),
            ("maturity", self.stats.maturity),
            ("agency", self.stats.agency),
            ("likability", self.stats.likability),
            ("cool", self.stats.cool),
            ("quirky", self.stats.quirky),
        ];
        for (name, value) in stats {
            if value > CREATION_STAT_MAX {
                return Err(error(format!(
                    "core stat '{name}' is {value}, above the creation maximum {CREATION_STAT_MAX}"
                )));
            }
        }

        let spent = self.points_spent();
        if spent != CREATION_POINTS {
            return Err(error(format!(
                "core stats spend {spent} points; exactly {CREATION_POINTS} are required"
            )));
        }

        if self.appearance.height <= 0.0 {
            return Err(error("appearance height must be greater than 0"));
        }

        for morph in &self.appearance.morphs {
            if !(0.0..=1.0).contains(&morph.value) {
                return Err(error(format!(
                    "morph '{}' is {}, outside the 0.0–1.0 range",
                    morph.name, morph.value
                )));
            }
        }

        Ok(())
    }
}

/// Error returned when a character config is invalid.
#[derive(Debug)]
pub struct CreationError(String);

impl std::fmt::Display for CreationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for CreationError {}

fn error(message: impl Into<String>) -> CreationError {
    CreationError(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_config_is_valid_on_budget() {
        let config = CharacterConfig::balanced();
        assert_eq!(config.points_spent(), CREATION_POINTS);
        assert_eq!(config.points_remaining(), 0);
        assert!(config.points_are_valid());
        assert!(config.validate().is_ok());
    }

    #[test]
    fn oversized_point_spend_is_rejected() {
        let mut config = CharacterConfig::balanced();
        config.stats.intelligence = 10;
        // Still 18 total would require reshaping; 10 + 3*5 = 25.
        config.stats.maturity = 5;
        config.stats.agency = 5;
        config.stats.likability = 5;
        assert!(config.points_spent() > CREATION_POINTS);
        assert!(config.validate().is_err());
    }

    #[test]
    fn underspend_is_rejected() {
        let mut config = CharacterConfig::balanced();
        config.stats.quirky = 0;
        assert_eq!(config.points_spent(), CREATION_POINTS - 3);
        assert_eq!(config.points_remaining(), 3);
        assert!(config.validate().is_err());
    }

    #[test]
    fn stat_above_creation_max_is_rejected() {
        let mut config = CharacterConfig::balanced();
        // Force a valid total but an impossible single value.
        config.stats.intelligence = 11;
        assert!(config.validate().is_err());
    }

    #[test]
    fn morph_weights_are_clamped_and_read_back() {
        let mut appearance = Appearance::default();
        appearance.set_morph("muscle", 2.0);
        assert_eq!(appearance.morph("muscle"), 1.0);
        appearance.set_morph("muscle", -1.0);
        assert_eq!(appearance.morph("muscle"), 0.0);
        assert_eq!(appearance.morph("missing"), 0.0);
        assert_eq!(appearance.morphs.len(), 1);
    }

    #[test]
    fn game_mode_keys_round_trip() {
        for mode in GameMode::ALL {
            assert_eq!(GameMode::from_key(mode.key()), Some(mode));
        }
        assert_eq!(GameMode::from_key("NORMAL"), Some(GameMode::Normal));
        assert_eq!(GameMode::from_key("nightmare"), None);
    }

    #[test]
    fn rolled_stats_are_always_valid() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;
        let mut rng = StdRng::seed_from_u64(5);
        for _ in 0..200 {
            let stats = roll_stats(&mut rng);
            assert_eq!(stats.total(), CREATION_POINTS);
            let config = CharacterConfig {
                stats,
                ..CharacterConfig::balanced()
            };
            assert!(config.validate().is_ok());
        }
    }

    #[test]
    fn appearance_categories_round_trip() {
        let mut appearance = Appearance::default();
        appearance.set_value("hair", "Bob");
        assert_eq!(appearance.value("hair"), "Bob");
        assert_eq!(appearance.value("unknown_category"), "");
        // Unknown ids are ignored rather than panicking.
        appearance.set_value("unknown_category", "x");
        assert_eq!(appearance.value("skin"), "Medium");
    }
}
