//! Situation assessment: how much narrative pressure a character's state creates.
//!
//! Narrative reads simulation state here to decide which characters are
//! interesting right now. This module never mutates anything.

use crate::characters::character::{Character, Mood, BACKGROUND_MAX};

/// A 0.0–1.0 measure of how much story a character's current state suggests.
///
/// Stress and low joy create tension; intense moods raise it further.
pub fn story_pressure(character: &Character) -> f32 {
    let background = &character.background;
    let stress = background.stress / BACKGROUND_MAX;
    let low_joy = 1.0 - background.joy / BACKGROUND_MAX;

    let mood_weight = match character.mood {
        Mood::Aggressive => 1.0,
        Mood::Brooding => 0.9,
        Mood::Anxious => 0.8,
        Mood::Sad => 0.8,
        Mood::Playful => 0.4,
        Mood::Content => 0.25,
        Mood::Joyful => 0.15,
    };

    (stress * 0.5 + low_joy * 0.3 + mood_weight * 0.2).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::character::BackgroundSystems;
    use crate::characters::generation::{generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn character_with(stress: f32, joy: f32, mood: Mood) -> Character {
        let mut rng = StdRng::seed_from_u64(9);
        let mut character = generate_player(0, &mut rng, &test_rules(), &test_traits());
        character.background = BackgroundSystems::new(joy, 3.0, stress, 3.0);
        character.mood = mood;
        character
    }

    #[test]
    fn pressure_stays_in_unit_range() {
        for stress in [0.0, 2.5, 5.0] {
            for joy in [0.0, 2.5, 5.0] {
                let pressure = story_pressure(&character_with(stress, joy, Mood::Aggressive));
                assert!((0.0..=1.0).contains(&pressure));
            }
        }
    }

    #[test]
    fn stressed_characters_have_more_pressure() {
        let calm = story_pressure(&character_with(0.0, 5.0, Mood::Joyful));
        let stressed = story_pressure(&character_with(5.0, 0.0, Mood::Aggressive));
        assert!(stressed > calm);
    }
}
