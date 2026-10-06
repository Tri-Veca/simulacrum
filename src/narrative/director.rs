//! The narrative director: paces how many stories are active at once.
//!
//! The director watches interest tiers and keeps at most a configured number of
//! threads open. Extra threads are deferred; threads that fall out of interest
//! are resolved offscreen so the world keeps moving.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::characters::character::Character;
use crate::narrative::interest::{InterestMap, InterestTier};
use crate::narrative::storylet::Storylet;
use crate::narrative::NarrativeEvent;

/// Director pacing settings.
#[derive(Resource, Debug, Clone)]
pub struct DirectorSettings {
    /// Maximum number of simultaneously active story threads.
    pub max_active_threads: usize,
}

impl Default for DirectorSettings {
    fn default() -> Self {
        Self {
            max_active_threads: 3,
        }
    }
}

/// Currently active story thread ids, highest interest first.
#[derive(Resource, Debug, Default)]
pub struct Director {
    pub active: Vec<u32>,
}

/// Keeps the active thread list in sync with interest tiers and the cap.
pub fn update_director(
    settings: Res<DirectorSettings>,
    interests: Res<InterestMap>,
    characters: Query<&Character>,
    storylets: Query<&Storylet>,
    mut director: ResMut<Director>,
    mut events: EventWriter<NarrativeEvent>,
) {
    let mut names: HashMap<u32, &str> = characters
        .iter()
        .map(|character| (character.id, character.name.as_str()))
        .collect();
    // Latent (unspawned) residents can carry interest; name them for events.
    for storylet in storylets.iter() {
        for (id, name) in &storylet.latent_links {
            names.entry(*id).or_insert(name.as_str());
        }
    }

    let mut candidates: Vec<(u32, f32)> = interests
        .iter()
        .filter(|(_, interest)| interest.tier >= InterestTier::Thread)
        .map(|(id, interest)| (*id, interest.score))
        .collect();
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let allowed: Vec<u32> = candidates
        .iter()
        .take(settings.max_active_threads)
        .map(|(id, _)| *id)
        .collect();

    for id in &allowed {
        if !director.active.contains(id) {
            if let Some(name) = names.get(id) {
                events.send(NarrativeEvent {
                    text: format!("{name}: a story thread opens"),
                });
            }
        }
    }

    let previous = director.active.clone();
    for id in &previous {
        if !allowed.contains(id) {
            if let Some(name) = names.get(id) {
                events.send(NarrativeEvent {
                    text: format!("{name}: story resolves offscreen"),
                });
            }
        }
    }

    director.active = allowed;
}
