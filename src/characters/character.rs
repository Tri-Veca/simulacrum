//! The core character data model.
//!
//! This is authoritative data. Only systems in `src/simulation/` may mutate it;
//! presentation reads it to decide what to draw.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::characters::personality::MyersBriggs;

/// Maximum value of a locked core stat.
pub const CORE_STAT_MAX: u8 = 10;

/// Maximum value of a background system.
pub const BACKGROUND_MAX: f32 = 5.0;

/// Maximum health.
pub const HEALTH_MAX: f32 = 100.0;

/// The six core stats, locked at character creation, each on a 0–10 scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreStats {
    pub intelligence: u8,
    pub maturity: u8,
    pub agency: u8,
    pub likability: u8,
    pub cool: u8,
    pub quirky: u8,
}

impl CoreStats {
    /// Creates core stats, clamping each value to the valid 0–10 range.
    pub fn new(
        intelligence: u8,
        maturity: u8,
        agency: u8,
        likability: u8,
        cool: u8,
        quirky: u8,
    ) -> Self {
        Self {
            intelligence: intelligence.min(CORE_STAT_MAX),
            maturity: maturity.min(CORE_STAT_MAX),
            agency: agency.min(CORE_STAT_MAX),
            likability: likability.min(CORE_STAT_MAX),
            cool: cool.min(CORE_STAT_MAX),
            quirky: quirky.min(CORE_STAT_MAX),
        }
    }

    /// Sum of the six stats, on a 0–60 scale.
    pub fn total(&self) -> u32 {
        (self.intelligence
            + self.maturity
            + self.agency
            + self.likability
            + self.cool
            + self.quirky) as u32
    }

    /// Average of the six stats, in the 0.0–10.0 range.
    pub fn average(&self) -> f32 {
        (self.intelligence
            + self.maturity
            + self.agency
            + self.likability
            + self.cool
            + self.quirky) as f32
            / 6.0
    }
}

/// Primary system: health, on a 0.0–100.0 scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Health(pub f32);

impl Health {
    /// Creates health, clamped to the valid range.
    pub fn new(value: f32) -> Self {
        Self(value.clamp(0.0, HEALTH_MAX))
    }

    /// Whether the character is still alive.
    pub fn is_alive(&self) -> bool {
        self.0 > 0.0
    }
}

/// The four background systems, each on a 0.0–5.0 scale.
///
/// `stress` is inverted: a higher value is worse.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BackgroundSystems {
    pub joy: f32,
    pub career: f32,
    pub stress: f32,
    pub relationships: f32,
}

impl BackgroundSystems {
    /// Creates background systems, clamping each value to the valid range.
    pub fn new(joy: f32, career: f32, stress: f32, relationships: f32) -> Self {
        let mut systems = Self {
            joy,
            career,
            stress,
            relationships,
        };
        systems.clamp();
        systems
    }

    /// Clamps every background system into the valid 0.0–5.0 range.
    pub fn clamp(&mut self) {
        self.joy = self.joy.clamp(0.0, BACKGROUND_MAX);
        self.career = self.career.clamp(0.0, BACKGROUND_MAX);
        self.stress = self.stress.clamp(0.0, BACKGROUND_MAX);
        self.relationships = self.relationships.clamp(0.0, BACKGROUND_MAX);
    }

    /// Average of the four systems with stress inverted, in the 0.0–5.0 range.
    ///
    /// Higher is better.
    pub fn average_effective(&self) -> f32 {
        (self.joy + self.career + (BACKGROUND_MAX - self.stress) + self.relationships) / 4.0
    }
}

/// Graduated life tier, from S (best) down to F (worst).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeGrade {
    S,
    A,
    B,
    C,
    D,
    E,
    F,
}

/// Plus/minus modifier applied to a [`LifeGrade`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifeModifier {
    Plus,
    Neutral,
    Minus,
}

/// A character's overall life tier, e.g. `S+` or `C-`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeTier {
    pub grade: LifeGrade,
    pub modifier: LifeModifier,
}

impl LifeTier {
    /// Maps an overall life score on a 0.0–10.0 scale to a tier.
    pub fn from_score(score: f32) -> Self {
        let score = score.clamp(0.0, CORE_STAT_MAX as f32);
        let (grade, band_start, band_width) = if score >= 9.0 {
            (LifeGrade::S, 9.0, 1.0)
        } else if score >= 7.5 {
            (LifeGrade::A, 7.5, 1.5)
        } else if score >= 6.0 {
            (LifeGrade::B, 6.0, 1.5)
        } else if score >= 4.5 {
            (LifeGrade::C, 4.5, 1.5)
        } else if score >= 3.0 {
            (LifeGrade::D, 3.0, 1.5)
        } else if score >= 1.5 {
            (LifeGrade::E, 1.5, 1.5)
        } else {
            (LifeGrade::F, 0.0, 1.5)
        };

        let position = ((score - band_start) / band_width).clamp(0.0, 1.0);
        let modifier = if position >= 0.67 {
            LifeModifier::Plus
        } else if position <= 0.33 {
            LifeModifier::Minus
        } else {
            LifeModifier::Neutral
        };

        Self { grade, modifier }
    }

    /// Returns a short label such as `"S+"` or `"C"`.
    pub fn label(&self) -> String {
        let grade = match self.grade {
            LifeGrade::S => 'S',
            LifeGrade::A => 'A',
            LifeGrade::B => 'B',
            LifeGrade::C => 'C',
            LifeGrade::D => 'D',
            LifeGrade::E => 'E',
            LifeGrade::F => 'F',
        };
        let modifier = match self.modifier {
            LifeModifier::Plus => "+",
            LifeModifier::Neutral => "",
            LifeModifier::Minus => "-",
        };
        format!("{grade}{modifier}")
    }
}

/// Short-term emotional state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mood {
    Playful,
    Brooding,
    Sad,
    Anxious,
    Content,
    Joyful,
    Aggressive,
}

impl Mood {
    /// Resolves the mood from an id key (case-insensitive), if valid.
    ///
    /// Keys mirror the ids authored in `data/personalities/traits.json`.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "playful" => Some(Mood::Playful),
            "brooding" => Some(Mood::Brooding),
            "sad" => Some(Mood::Sad),
            "anxious" => Some(Mood::Anxious),
            "content" => Some(Mood::Content),
            "joyful" => Some(Mood::Joyful),
            "aggressive" => Some(Mood::Aggressive),
            _ => None,
        }
    }
}

/// Long-term personal goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Goal {
    Revenge,
    Fame,
    Escape,
    Belonging,
    Redemption,
    Curiosity,
    Survival,
    Protection,
    Legacy,
    Love,
}

impl Goal {
    /// Resolves the goal from an id key (case-insensitive), if valid.
    ///
    /// Keys mirror the ids authored in `data/personalities/traits.json`.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "revenge" => Some(Goal::Revenge),
            "fame" => Some(Goal::Fame),
            "escape" => Some(Goal::Escape),
            "belonging" => Some(Goal::Belonging),
            "redemption" => Some(Goal::Redemption),
            "curiosity" => Some(Goal::Curiosity),
            "survival" => Some(Goal::Survival),
            "protection" => Some(Goal::Protection),
            "legacy" => Some(Goal::Legacy),
            "love" => Some(Goal::Love),
            _ => None,
        }
    }
}

/// How detailed a character's generated identity is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterKind {
    /// The player-controlled character.
    Player,
    /// A shallow caricature NPC.
    Caricature,
    /// A nuanced NPC using the full stat range.
    Nuanced,
}

/// The authoritative data behind every character entity.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: u32,
    pub name: String,
    pub kind: CharacterKind,
    pub stats: CoreStats,
    pub health: Health,
    pub background: BackgroundSystems,
    pub mood: Mood,
    pub goal: Goal,
    pub personality: MyersBriggs,
}

impl Character {
    /// Overall life score, 0.0–10.0, combining core stats and background systems.
    pub fn life_score(&self) -> f32 {
        let core = self.stats.average();
        let background =
            self.background.average_effective() * (CORE_STAT_MAX as f32 / BACKGROUND_MAX);
        (core + background) / 2.0
    }

    /// The character's current life tier.
    pub fn life_tier(&self) -> LifeTier {
        LifeTier::from_score(self.life_score())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_stats_clamp_to_max() {
        let stats = CoreStats::new(200, 11, 10, 9, 8, 7);
        assert_eq!(stats.intelligence, CORE_STAT_MAX);
        assert_eq!(stats.maturity, CORE_STAT_MAX);
        assert_eq!(stats.quirky, 7);
    }

    #[test]
    fn health_clamps_to_valid_range() {
        assert_eq!(Health::new(250.0).0, HEALTH_MAX);
        assert_eq!(Health::new(-5.0).0, 0.0);
    }

    #[test]
    fn life_tier_maps_extremes() {
        assert_eq!(LifeTier::from_score(10.0).grade, LifeGrade::S);
        assert_eq!(LifeTier::from_score(0.0).grade, LifeGrade::F);
    }

    #[test]
    fn stress_lowers_effective_background() {
        let calm = BackgroundSystems::new(5.0, 5.0, 0.0, 5.0);
        let stressed = BackgroundSystems::new(5.0, 5.0, 5.0, 5.0);
        assert!(calm.average_effective() > stressed.average_effective());
    }
}
