//! Character actions and their simulated effects.
//!
//! Actions are chosen by simple rules from the character's current state and
//! resolved over a number of simulation ticks. All effects on authoritative
//! state happen here.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::characters::character::{Character, HEALTH_MAX};
use crate::simulation::relationships::Relationships;
use crate::simulation::state::Population;
use crate::simulation::time::{GameTime, MAX_TICKS_PER_FRAME};

/// Something a character can be doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Idle,
    Rest,
    Work,
    Exercise,
    Socialize { target: u32 },
}

impl Action {
    /// How many ticks the action takes to resolve.
    pub fn duration_ticks(&self) -> u64 {
        match self {
            Action::Idle => 1,
            Action::Rest => 3,
            Action::Work => 4,
            Action::Exercise => 3,
            Action::Socialize { .. } => 2,
        }
    }

    /// A short human-readable label.
    pub fn label(&self) -> &'static str {
        match self {
            Action::Idle => "Idle",
            Action::Rest => "Rest",
            Action::Work => "Work",
            Action::Exercise => "Exercise",
            Action::Socialize { .. } => "Socialize",
        }
    }
}

/// The action a character is currently performing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurrentAction {
    pub action: Action,
    pub remaining_ticks: u64,
}

impl Default for CurrentAction {
    fn default() -> Self {
        Self {
            action: Action::Idle,
            remaining_ticks: 0,
        }
    }
}

/// Magnitude of each action's effects, applied once when the action resolves.
#[derive(Resource, Debug, Clone)]
pub struct ActionRules {
    pub rest_stress_relief: f32,
    pub work_career_gain: f32,
    pub work_stress_cost: f32,
    pub exercise_health_gain: f32,
    pub exercise_stress_cost: f32,
    pub socialize_joy_gain: f32,
    pub socialize_relationship_gain: f32,
    pub socialize_affinity_gain: f32,
    pub socialize_familiarity_gain: f32,
}

impl Default for ActionRules {
    fn default() -> Self {
        Self {
            rest_stress_relief: 1.0,
            work_career_gain: 0.6,
            work_stress_cost: 0.4,
            exercise_health_gain: 5.0,
            exercise_stress_cost: 0.3,
            socialize_joy_gain: 0.5,
            socialize_relationship_gain: 0.4,
            socialize_affinity_gain: 3.0,
            socialize_familiarity_gain: 5.0,
        }
    }
}

/// Thresholds that drive rule-based action selection.
#[derive(Resource, Debug, Clone)]
pub struct ActionBalance {
    pub stress_high: f32,
    pub joy_low: f32,
    pub relationships_low: f32,
    pub career_low: f32,
    pub health_low: f32,
}

impl Default for ActionBalance {
    fn default() -> Self {
        Self {
            stress_high: 3.0,
            joy_low: 2.0,
            relationships_low: 2.0,
            career_low: 2.0,
            health_low: 60.0,
        }
    }
}

/// Progresses every character's action by the elapsed ticks and resolves effects.
pub fn advance_actions(
    game_time: Res<GameTime>,
    population: Res<Population>,
    rules: Res<ActionRules>,
    balance: Res<ActionBalance>,
    mut relationships: ResMut<Relationships>,
    mut last_tick: Local<u64>,
    mut characters: Query<(&mut Character, &mut CurrentAction)>,
) {
    let ticks = game_time.tick.saturating_sub(*last_tick);
    if ticks == 0 {
        return;
    }
    *last_tick = game_time.tick;
    let steps = ticks.min(MAX_TICKS_PER_FRAME);

    for _ in 0..steps {
        for (mut character, mut current) in &mut characters {
            if current.remaining_ticks == 0 {
                current.action = choose_action(&character, &population, &balance);
                current.remaining_ticks = current.action.duration_ticks();
            }

            current.remaining_ticks -= 1;

            if current.remaining_ticks == 0 {
                apply_action(&mut character, current.action, &mut relationships, &rules);
            }
        }
    }
}

/// Picks the next action from the character's most pressing state.
pub fn choose_action(
    character: &Character,
    population: &Population,
    balance: &ActionBalance,
) -> Action {
    let background = &character.background;

    if character.health.0 < balance.health_low || background.stress > balance.stress_high {
        return Action::Rest;
    }

    if background.joy < balance.joy_low || background.relationships < balance.relationships_low {
        return Action::Socialize {
            target: socialize_target(character, population),
        };
    }

    if background.career < balance.career_low {
        return Action::Work;
    }

    Action::Exercise
}

/// Applies a resolved action's effects to authoritative state.
pub fn apply_action(
    character: &mut Character,
    action: Action,
    relationships: &mut Relationships,
    rules: &ActionRules,
) {
    match action {
        Action::Idle => {}
        Action::Rest => {
            let background = &mut character.background;
            background.stress -= rules.rest_stress_relief;
            background.clamp();
        }
        Action::Work => {
            let background = &mut character.background;
            background.career += rules.work_career_gain;
            background.stress += rules.work_stress_cost;
            background.clamp();
        }
        Action::Exercise => {
            character.health.0 =
                (character.health.0 + rules.exercise_health_gain).clamp(0.0, HEALTH_MAX);
            let background = &mut character.background;
            background.stress += rules.exercise_stress_cost;
            background.clamp();
        }
        Action::Socialize { target } => {
            let id = character.id;
            {
                let background = &mut character.background;
                background.joy += rules.socialize_joy_gain;
                background.relationships += rules.socialize_relationship_gain;
                background.clamp();
            }
            if target != id {
                relationships.adjust_affinity(id, target, rules.socialize_affinity_gain);
                relationships.adjust_familiarity(id, target, rules.socialize_familiarity_gain);
            }
        }
    }
}

fn socialize_target(character: &Character, population: &Population) -> u32 {
    let mut others: Vec<u32> = population
        .ids
        .iter()
        .copied()
        .filter(|id| *id != character.id)
        .collect();
    if others.is_empty() {
        return character.id;
    }
    others.sort_unstable();
    others[(character.id as usize) % others.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::character::BACKGROUND_MAX;
    use crate::characters::generation::{generate_player, test_rules};
    use crate::characters::traits::test_traits;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn test_character() -> Character {
        let mut rng = StdRng::seed_from_u64(11);
        generate_player(0, &mut rng, &test_rules(), &test_traits())
    }

    #[test]
    fn rest_relieves_stress() {
        let rules = ActionRules::default();
        let mut character = test_character();
        character.background.stress = BACKGROUND_MAX;
        let mut relationships = Relationships::default();

        apply_action(&mut character, Action::Rest, &mut relationships, &rules);

        assert!(character.background.stress < BACKGROUND_MAX);
    }

    #[test]
    fn socialize_builds_affinity() {
        let rules = ActionRules::default();
        let mut character = test_character();
        let mut relationships = Relationships::default();

        apply_action(
            &mut character,
            Action::Socialize { target: 5 },
            &mut relationships,
            &rules,
        );

        assert_eq!(
            relationships.get(character.id, 5).affinity,
            rules.socialize_affinity_gain
        );
    }

    #[test]
    fn high_stress_chooses_rest() {
        let balance = ActionBalance::default();
        let mut character = test_character();
        character.background.stress = BACKGROUND_MAX;
        let population = Population::default();

        assert_eq!(
            choose_action(&character, &population, &balance),
            Action::Rest
        );
    }

    #[test]
    fn socialize_target_is_never_self() {
        let character = test_character();
        let population = Population {
            ids: vec![character.id],
        };
        assert_eq!(socialize_target(&character, &population), character.id);

        let population = Population {
            ids: vec![character.id, 5, 9],
        };
        assert_ne!(socialize_target(&character, &population), character.id);
    }
}
