//! Pairwise relationships between characters.
//!
//! Relationship state is authoritative and keyed by character id. The per-
//! character "Relationships" background system is an aggregate; the detailed
//! social graph lives here.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::simulation::time::{GameTime, MAX_TICKS_PER_FRAME};

/// Minimum affinity between two characters.
pub const AFFINITY_MIN: f32 = -100.0;

/// Maximum affinity between two characters.
pub const AFFINITY_MAX: f32 = 100.0;

/// Maximum familiarity between two characters.
pub const FAMILIARITY_MAX: f32 = 100.0;

/// The directed-in-name-only link between two characters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Relationship {
    /// How much the characters like each other, from -100.0 to 100.0.
    pub affinity: f32,
    /// How well the characters know each other, from 0.0 to 100.0.
    pub familiarity: f32,
}

/// The authoritative social graph. Pairs are stored unordered.
#[derive(Resource, Debug, Default)]
pub struct Relationships {
    links: HashMap<(u32, u32), Relationship>,
}

impl Relationships {
    fn key(a: u32, b: u32) -> (u32, u32) {
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    }

    /// Returns the relationship between two characters, defaulting to neutral.
    pub fn get(&self, a: u32, b: u32) -> Relationship {
        self.links
            .get(&Self::key(a, b))
            .copied()
            .unwrap_or_default()
    }

    fn entry(&mut self, a: u32, b: u32) -> &mut Relationship {
        self.links.entry(Self::key(a, b)).or_default()
    }

    /// Adjusts affinity, clamping to the valid range.
    pub fn adjust_affinity(&mut self, a: u32, b: u32, delta: f32) {
        let relationship = self.entry(a, b);
        relationship.affinity = (relationship.affinity + delta).clamp(AFFINITY_MIN, AFFINITY_MAX);
    }

    /// Adjusts familiarity, clamping to the valid range.
    pub fn adjust_familiarity(&mut self, a: u32, b: u32, delta: f32) {
        let relationship = self.entry(a, b);
        relationship.familiarity = (relationship.familiarity + delta).clamp(0.0, FAMILIARITY_MAX);
    }

    /// Number of tracked relationships.
    pub fn len(&self) -> usize {
        self.links.len()
    }

    /// Whether any relationship is tracked.
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    /// Returns every tracked connection for a character, with the other id.
    pub fn connections(&self, id: u32) -> Vec<(u32, Relationship)> {
        self.links
            .iter()
            .filter_map(|(&(a, b), relationship)| {
                if a == id {
                    Some((b, *relationship))
                } else if b == id {
                    Some((a, *relationship))
                } else {
                    None
                }
            })
            .collect()
    }

    /// Every tracked pair, for persistence.
    pub fn entries(&self) -> Vec<((u32, u32), Relationship)> {
        self.links
            .iter()
            .map(|(&key, &relationship)| (key, relationship))
            .collect()
    }

    /// Rebuilds the graph from saved pairs.
    pub fn from_entries(entries: impl IntoIterator<Item = ((u32, u32), Relationship)>) -> Self {
        let mut links = HashMap::new();
        for ((a, b), relationship) in entries {
            links.insert(Self::key(a, b), relationship);
        }
        Self { links }
    }

    /// Decays every relationship toward neutral over `ticks` ticks.
    pub fn decay_all(&mut self, affinity_decay: f32, familiarity_decay: f32, ticks: u32) {
        let steps = ticks as f32;
        for relationship in self.links.values_mut() {
            relationship.affinity = move_toward(relationship.affinity, 0.0, affinity_decay * steps);
            relationship.familiarity =
                (relationship.familiarity - familiarity_decay * steps).max(0.0);
        }
    }
}

fn move_toward(value: f32, target: f32, max_delta: f32) -> f32 {
    if (target - value).abs() <= max_delta {
        target
    } else if value < target {
        value + max_delta
    } else {
        value - max_delta
    }
}

/// Per-tick rates at which relationships fade.
#[derive(Resource, Debug, Clone)]
pub struct RelationshipRules {
    pub affinity_decay_per_tick: f32,
    pub familiarity_decay_per_tick: f32,
}

impl Default for RelationshipRules {
    fn default() -> Self {
        Self {
            affinity_decay_per_tick: 0.02,
            familiarity_decay_per_tick: 0.01,
        }
    }
}

/// Decays all relationships by the number of ticks that have elapsed.
pub fn update_relationships(
    game_time: Res<GameTime>,
    rules: Res<RelationshipRules>,
    mut relationships: ResMut<Relationships>,
    mut last_tick: Local<u64>,
) {
    let ticks = game_time.tick.saturating_sub(*last_tick);
    if ticks == 0 {
        return;
    }
    *last_tick = game_time.tick;

    let ticks = ticks.min(MAX_TICKS_PER_FRAME) as u32;
    relationships.decay_all(
        rules.affinity_decay_per_tick,
        rules.familiarity_decay_per_tick,
        ticks,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_are_order_independent() {
        let mut relationships = Relationships::default();
        relationships.adjust_affinity(3, 7, 20.0);
        assert_eq!(relationships.get(7, 3).affinity, 20.0);
        assert_eq!(relationships.len(), 1);
    }

    #[test]
    fn affinity_clamps_to_range() {
        let mut relationships = Relationships::default();
        relationships.adjust_affinity(1, 2, 500.0);
        assert_eq!(relationships.get(1, 2).affinity, AFFINITY_MAX);
        relationships.adjust_affinity(1, 2, -1000.0);
        assert_eq!(relationships.get(1, 2).affinity, AFFINITY_MIN);
    }

    #[test]
    fn decay_moves_affinity_toward_neutral() {
        let mut relationships = Relationships::default();
        relationships.adjust_affinity(1, 2, 30.0);
        relationships.adjust_familiarity(1, 2, 10.0);
        relationships.decay_all(1.0, 1.0, 5);

        let relationship = relationships.get(1, 2);
        assert!(relationship.affinity < 30.0);
        assert!(relationship.affinity >= 0.0);
        assert!(relationship.familiarity < 10.0);
    }

    #[test]
    fn decay_does_not_cross_zero() {
        let mut relationships = Relationships::default();
        relationships.adjust_affinity(1, 2, -3.0);
        relationships.decay_all(100.0, 100.0, 1);
        assert_eq!(relationships.get(1, 2).affinity, 0.0);
    }
}
