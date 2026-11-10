//! Story seeds: lightweight narrative hooks attached to each character.
//!
//! Seeds are generated from data templates in `data/storylets/`. A seed is a
//! want, an obstacle, a secret, and links to related characters. Links always
//! point at characters who are actually spawned in the world, so beans only ever
//! mention names that exist in the prototype. Narrative systems read seeds; they
//! never mutate character state.

use std::path::Path;

use bevy::prelude::*;
use rand::Rng;
use serde::{Deserialize, Serialize};

use crate::characters::character::Character;
use crate::characters::traits::CharacterTraits;

/// Directory (relative to the working directory) that holds narrative content.
pub const STORYLET_DATA_DIR: &str = "data/storylets";

/// A character's lightweight story seed.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Storylet {
    pub want: String,
    pub obstacle: String,
    pub secret: String,
    /// Ids of spawned characters this story is linked to.
    pub links: Vec<u32>,
}

/// Pools of seed fragments loaded from disk.
#[derive(Resource, Debug, Clone)]
pub struct StoryletTemplates {
    pub wants: Vec<String>,
    pub obstacles: Vec<String>,
}

/// Loads and validates story seed templates.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content. Wants and obstacles live in
/// `data/storylets/seeds.json`; secrets are authored with the other character
/// traits in `data/personalities/traits.json`.
pub fn load_storylet_templates() -> StoryletTemplates {
    let path = Path::new(STORYLET_DATA_DIR).join("seeds.json");
    let contents = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let raw: RawTemplates = serde_json::from_str(&contents)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));

    if raw.wants.is_empty() || raw.obstacles.is_empty() {
        panic!(
            "{}: wants and obstacles must both be non-empty",
            path.display()
        );
    }

    StoryletTemplates {
        wants: raw.wants,
        obstacles: raw.obstacles,
    }
}

#[derive(Deserialize)]
struct RawTemplates {
    wants: Vec<String>,
    obstacles: Vec<String>,
}

/// Attaches a generated story seed to every character that lacks one.
///
/// Runs after character spawns have been applied to the world. Links are picked
/// from the surviving population only.
pub fn generate_story_seeds(
    mut commands: Commands,
    templates: Res<StoryletTemplates>,
    traits: Res<CharacterTraits>,
    characters: Query<(Entity, &Character), Without<Storylet>>,
) {
    let ids: Vec<u32> = characters
        .iter()
        .map(|(_, character)| character.id)
        .collect();
    if ids.is_empty() {
        return;
    }

    let mut rng = rand::thread_rng();
    for (entity, character) in &characters {
        let storylet = Storylet {
            want: pick(&templates.wants, &mut rng),
            obstacle: pick(&templates.obstacles, &mut rng),
            secret: traits.random_secret(&mut rng),
            links: pick_links(character.id, &ids, &mut rng),
        };
        commands.entity(entity).insert(storylet);
    }
}

fn pick(pool: &[String], rng: &mut impl Rng) -> String {
    pool[rng.gen_range(0..pool.len())].clone()
}

fn pick_links(self_id: u32, ids: &[u32], rng: &mut impl Rng) -> Vec<u32> {
    let others: Vec<u32> = ids.iter().copied().filter(|id| *id != self_id).collect();
    if others.is_empty() {
        return Vec::new();
    }

    let count = rng.gen_range(1..=others.len().min(2));
    let mut chosen: Vec<u32> = Vec::with_capacity(count);
    while chosen.len() < count {
        let candidate = others[rng.gen_range(0..others.len())];
        if !chosen.contains(&candidate) {
            chosen.push(candidate);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn templates_load() {
        let templates = load_storylet_templates();
        assert!(!templates.wants.is_empty());
        assert!(!templates.obstacles.is_empty());
    }

    #[test]
    fn links_never_include_self() {
        let ids = vec![0, 1, 2, 3];
        let mut rng = StdRng::seed_from_u64(5);
        for _ in 0..100 {
            let links = pick_links(2, &ids, &mut rng);
            assert!(!links.contains(&2));
            assert!(!links.is_empty());
        }
    }
}