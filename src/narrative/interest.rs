//! The interest system: how deeply the game invests in a character's story.
//!
//! Interest rises from player familiarity and from story pressure in the
//! simulation, spreads along story links, and decays over time. Tiers use
//! hysteresis so a brief dip does not drop a thread.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::characters::character::{Character, CharacterKind};
use crate::narrative::situation;
use crate::narrative::storylet::Storylet;
use crate::narrative::NarrativeEvent;
use crate::simulation::relationships::Relationships;
use crate::simulation::time::{GameTime, MAX_TICKS_PER_FRAME};

/// Score needed to reach each tier.
pub const TEASER_THRESHOLD: f32 = 4.0;
pub const THREAD_THRESHOLD: f32 = 12.0;
pub const FULL_ARC_THRESHOLD: f32 = 30.0;

/// Score margin that must be lost before a tier drops (hysteresis).
pub const HYSTERESIS: f32 = 3.0;

/// Narrative depth level of detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterestTier {
    Seed,
    Teaser,
    Thread,
    FullArc,
}

impl InterestTier {
    /// Short human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            InterestTier::Seed => "Seed",
            InterestTier::Teaser => "Teaser",
            InterestTier::Thread => "Thread",
            InterestTier::FullArc => "FullArc",
        }
    }

    /// Resolves the tier for a score, using `current` for hysteresis.
    pub fn tier_for(score: f32, current: InterestTier) -> InterestTier {
        let bands = [
            (InterestTier::FullArc, FULL_ARC_THRESHOLD),
            (InterestTier::Thread, THREAD_THRESHOLD),
            (InterestTier::Teaser, TEASER_THRESHOLD),
        ];

        for (tier, promote_at) in bands {
            let threshold = if current >= tier {
                promote_at - HYSTERESIS
            } else {
                promote_at
            };
            if score >= threshold {
                return tier;
            }
        }
        InterestTier::Seed
    }
}

/// Interest state for a single character.
#[derive(Debug, Clone, Copy)]
pub struct Interest {
    pub score: f32,
    pub tier: InterestTier,
}

impl Default for Interest {
    fn default() -> Self {
        Self {
            score: 0.0,
            tier: InterestTier::Seed,
        }
    }
}

/// Per-tick rates that drive interest.
#[derive(Resource, Debug, Clone)]
pub struct InterestRules {
    pub decay_per_tick: f32,
    pub player_familiarity_gain: f32,
    pub pressure_gain: f32,
    pub spread_fraction: f32,
}

impl Default for InterestRules {
    fn default() -> Self {
        Self {
            decay_per_tick: 0.1,
            player_familiarity_gain: 0.05,
            pressure_gain: 1.0,
            spread_fraction: 0.05,
        }
    }
}

/// Interest state for every character, keyed by character id.
#[derive(Resource, Debug, Default)]
pub struct InterestMap {
    entries: HashMap<u32, Interest>,
}

impl InterestMap {
    /// Returns interest state for a character, defaulting to a fresh seed.
    pub fn get(&self, id: u32) -> Interest {
        self.entries.get(&id).copied().unwrap_or_default()
    }

    /// Current interest score for a character.
    pub fn score(&self, id: u32) -> f32 {
        self.get(id).score
    }

    /// Current interest tier for a character.
    pub fn tier(&self, id: u32) -> InterestTier {
        self.get(id).tier
    }

    /// Adds to a character's score (never below zero).
    pub fn adjust(&mut self, id: u32, delta: f32) {
        let entry = self.entries.entry(id).or_default();
        entry.score = (entry.score + delta).max(0.0);
    }

    /// Reduces every score by `amount`.
    pub fn decay_all(&mut self, amount: f32) {
        for interest in self.entries.values_mut() {
            interest.score = (interest.score - amount).max(0.0);
        }
    }

    /// Recomputes tiers with hysteresis, returning `(id, from, to)` changes.
    pub fn recompute_tiers(&mut self) -> Vec<(u32, InterestTier, InterestTier)> {
        let mut changes = Vec::new();
        for (id, interest) in self.entries.iter_mut() {
            let tier = InterestTier::tier_for(interest.score, interest.tier);
            if tier != interest.tier {
                changes.push((*id, interest.tier, tier));
                interest.tier = tier;
            }
        }
        changes
    }

    /// Iterates over all tracked interest entries.
    pub fn iter(&self) -> impl Iterator<Item = (&u32, &Interest)> {
        self.entries.iter()
    }
}

/// A player-interest signal derived from dialogue, such as gossip about an
/// unspawned story link. Adds to the referenced character's interest score.
#[derive(Event, Debug, Clone)]
pub struct InterestSignal {
    pub id: u32,
    pub weight: f32,
}

/// Applies incoming interest signals to the interest map.
pub fn apply_interest_signals(
    mut signals: EventReader<InterestSignal>,
    mut interests: ResMut<InterestMap>,
) {
    for signal in signals.read() {
        interests.adjust(signal.id, signal.weight);
    }
}

/// Advances interest by the elapsed ticks: decay, growth, spread, then tiers.
#[allow(clippy::too_many_arguments)]
pub fn update_interest(
    game_time: Res<GameTime>,
    rules: Res<InterestRules>,
    relationships: Res<Relationships>,
    characters: Query<&Character>,
    storylets: Query<(&Character, &Storylet)>,
    mut interests: ResMut<InterestMap>,
    mut events: EventWriter<NarrativeEvent>,
    mut last_tick: Local<u64>,
) {
    let ticks = game_time.tick.saturating_sub(*last_tick);
    if ticks == 0 {
        return;
    }
    *last_tick = game_time.tick;
    let steps = ticks.min(MAX_TICKS_PER_FRAME);

    let player_id = characters
        .iter()
        .find(|character| character.kind == CharacterKind::Player)
        .map(|character| character.id);
    let names: HashMap<u32, &str> = characters
        .iter()
        .map(|character| (character.id, character.name.as_str()))
        .collect();
    let mut names = names;
    for (_, storylet) in storylets.iter() {
        for (id, name) in &storylet.latent_links {
            names.entry(*id).or_insert(name.as_str());
        }
    }

    for _ in 0..steps {
        interests.decay_all(rules.decay_per_tick);

        if let Some(player_id) = player_id {
            for (other, relationship) in relationships.connections(player_id) {
                if relationship.familiarity > 0.0 {
                    interests.adjust(
                        other,
                        rules.player_familiarity_gain * relationship.familiarity,
                    );
                }
            }
        }

        for character in characters.iter() {
            let pressure = situation::story_pressure(character);
            if pressure > 0.0 {
                interests.adjust(character.id, pressure * rules.pressure_gain);
            }
        }

        let mut spread: Vec<(u32, f32)> = Vec::new();
        for (character, storylet) in storylets.iter() {
            if interests.tier(character.id) >= InterestTier::Teaser {
                let source = interests.score(character.id);
                for target in &storylet.links {
                    spread.push((*target, source * rules.spread_fraction));
                }
                for (target, _) in &storylet.latent_links {
                    spread.push((*target, source * rules.spread_fraction));
                }
            }
        }
        for (target, amount) in spread {
            interests.adjust(target, amount);
        }

        for (id, from, to) in interests.recompute_tiers() {
            let name = names.get(&id).copied().unwrap_or("Unknown");
            events.send(NarrativeEvent {
                text: format!("{name}: {} -> {}", from.label(), to.label()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_promote_at_thresholds() {
        assert_eq!(
            InterestTier::tier_for(0.0, InterestTier::Seed),
            InterestTier::Seed
        );
        assert_eq!(
            InterestTier::tier_for(TEASER_THRESHOLD, InterestTier::Seed),
            InterestTier::Teaser
        );
        assert_eq!(
            InterestTier::tier_for(THREAD_THRESHOLD, InterestTier::Seed),
            InterestTier::Thread
        );
        assert_eq!(
            InterestTier::tier_for(FULL_ARC_THRESHOLD, InterestTier::Seed),
            InterestTier::FullArc
        );
    }

    #[test]
    fn hysteresis_holds_tier_just_below_threshold() {
        let just_below = THREAD_THRESHOLD - HYSTERESIS + 0.1;
        assert_eq!(
            InterestTier::tier_for(just_below, InterestTier::Thread),
            InterestTier::Thread
        );
        assert_eq!(
            InterestTier::tier_for(just_below, InterestTier::Seed),
            InterestTier::Teaser
        );
    }

    #[test]
    fn adjust_and_decay_stay_non_negative() {
        let mut interests = InterestMap::default();
        interests.adjust(1, 4.0);
        assert_eq!(interests.score(1), 4.0);
        interests.decay_all(100.0);
        assert_eq!(interests.score(1), 0.0);
    }

    #[test]
    fn interest_signals_raise_the_referenced_character() {
        let mut app = App::new();
        app.add_event::<InterestSignal>()
            .init_resource::<InterestMap>()
            .add_systems(Update, apply_interest_signals);

        app.world.send_event(InterestSignal { id: 7, weight: 0.3 });
        app.update();

        assert!((app.world.resource::<InterestMap>().score(7) - 0.3).abs() < f32::EPSILON);
    }
}
