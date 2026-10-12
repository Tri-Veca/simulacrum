//! Background-system drift over simulated time.
//!
//! This is authoritative: it is the only place that changes a character's
//! background systems and health while the simulation runs.

use bevy::prelude::*;

use crate::characters::character::{Character, HEALTH_MAX};
use crate::simulation::time::GameTime;

/// Per-tick rates at which background systems drift.
#[derive(Resource, Debug, Clone)]
pub struct NeedsRules {
    pub joy_decay: f32,
    pub career_gain: f32,
    pub stress_gain: f32,
    pub relationships_decay: f32,
    pub health_regen: f32,
    pub health_decay: f32,
    /// Effective-background level below which health starts to decay.
    pub health_balance_threshold: f32,
}

impl Default for NeedsRules {
    fn default() -> Self {
        Self {
            joy_decay: 0.05,
            career_gain: 0.02,
            stress_gain: 0.04,
            relationships_decay: 0.03,
            health_regen: 0.2,
            health_decay: 0.5,
            health_balance_threshold: 2.0,
        }
    }
}

/// Applies one tick of needs drift to every character.
pub fn update_needs(
    game_time: Res<GameTime>,
    rules: Res<NeedsRules>,
    mut last_tick: Local<u64>,
    mut characters: Query<&mut Character>,
) {
    let ticks = game_time.tick.saturating_sub(*last_tick);
    if ticks == 0 {
        return;
    }
    *last_tick = game_time.tick;

    // Bound catch-up so a long stall cannot empty every need in one frame.
    let ticks = ticks.min(crate::simulation::time::MAX_TICKS_PER_FRAME);

    for mut character in &mut characters {
        for _ in 0..ticks {
            apply_needs_tick(&mut character, &rules);
        }
    }
}

/// Pure single-tick needs step, separated for testability.
pub fn apply_needs_tick(character: &mut Character, rules: &NeedsRules) {
    {
        let background = &mut character.background;
        background.joy -= rules.joy_decay;
        background.career += rules.career_gain;
        background.stress += rules.stress_gain;
        background.relationships -= rules.relationships_decay;
        background.clamp();
    }

    let effective = character.background.average_effective();
    let health = &mut character.health.0;
    if effective < rules.health_balance_threshold {
        *health = (*health - rules.health_decay).clamp(0.0, HEALTH_MAX);
    } else {
        *health = (*health + rules.health_regen).clamp(0.0, HEALTH_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::generation::{generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn test_character() -> Character {
        let mut rng = StdRng::seed_from_u64(3);
        generate_player(0, &mut rng, &test_rules(), &test_traits())
    }

    #[test]
    fn background_stays_in_range_over_time() {
        let rules = NeedsRules::default();
        let mut character = test_character();
        for _ in 0..10_000 {
            apply_needs_tick(&mut character, &rules);
        }
        assert!((0.0..=5.0).contains(&character.background.joy));
        assert!((0.0..=5.0).contains(&character.background.career));
        assert!((0.0..=5.0).contains(&character.background.stress));
        assert!((0.0..=5.0).contains(&character.background.relationships));
        assert!((0.0..=HEALTH_MAX).contains(&character.health.0));
    }

    #[test]
    fn joy_falls_and_stress_rises_each_tick() {
        let rules = NeedsRules::default();
        let mut character = test_character();
        let joy = character.background.joy;
        let stress = character.background.stress;

        apply_needs_tick(&mut character, &rules);

        assert!(character.background.joy < joy);
        assert!(character.background.stress > stress);
    }
}
