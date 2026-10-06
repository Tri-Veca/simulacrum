//! Story seeds: lightweight narrative hooks attached to each character.
//!
//! Seeds are generated from data templates in `data/storylets/`. A seed is a
//! want, an obstacle, a secret, and links to related characters. Narrative
//! systems read seeds; they never mutate character state.

use std::collections::HashSet;
use std::path::Path;

use bevy::prelude::*;
use rand::Rng;
use serde::Deserialize;

use crate::characters::character::Character;
use crate::characters::generation::GenerationRules;

/// Directory (relative to the working directory) that holds narrative content.
pub const STORYLET_DATA_DIR: &str = "data/storylets";

/// Id base for latent (unspawned) residents referenced by story links.
///
/// Latent ids never collide with spawned character ids, which start at 0.
pub const LATENT_ID_BASE: u32 = 100_000;

/// A character's lightweight story seed.
#[derive(Component, Debug, Clone)]
pub struct Storylet {
    pub want: String,
    pub obstacle: String,
    pub secret: String,
    /// Ids of spawned characters this story is linked to.
    pub links: Vec<u32>,
    /// Story links to residents who are not (yet) spawned: `(latent id, name)`.
    /// These are intentional gossip hooks; mentioning one is a player-interest
    /// signal toward spawning that resident.
    pub latent_links: Vec<(u32, String)>,
}

/// Pools of seed fragments loaded from disk.
#[derive(Resource, Debug, Clone)]
pub struct StoryletTemplates {
    pub wants: Vec<String>,
    pub obstacles: Vec<String>,
    pub secrets: Vec<String>,
}

/// Loads and validates story seed templates.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_storylet_templates() -> StoryletTemplates {
    let path = Path::new(STORYLET_DATA_DIR).join("seeds.json");
    let contents = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let raw: RawTemplates = serde_json::from_str(&contents)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));

    if raw.wants.is_empty() || raw.obstacles.is_empty() || raw.secrets.is_empty() {
        panic!(
            "{}: wants, obstacles, and secrets must all be non-empty",
            path.display()
        );
    }

    StoryletTemplates {
        wants: raw.wants,
        obstacles: raw.obstacles,
        secrets: raw.secrets,
    }
}

#[derive(Deserialize)]
struct RawTemplates {
    wants: Vec<String>,
    obstacles: Vec<String>,
    secrets: Vec<String>,
}

/// Attaches a generated story seed to every character that lacks one.
///
/// Runs after character spawns have been applied to the world.
pub fn generate_story_seeds(
    mut commands: Commands,
    templates: Res<StoryletTemplates>,
    rules: Res<GenerationRules>,
    characters: Query<(Entity, &Character), Without<Storylet>>,
) {
    let ids: Vec<u32> = characters
        .iter()
        .map(|(_, character)| character.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let live_names: HashSet<String> = characters
        .iter()
        .map(|(_, character)| character.name.clone())
        .collect();

    let mut rng = rand::thread_rng();
    for (entity, character) in &characters {
        let storylet = Storylet {
            want: pick(&templates.wants, &mut rng),
            obstacle: pick(&templates.obstacles, &mut rng),
            secret: pick(&templates.secrets, &mut rng),
            links: pick_links(character.id, &ids, &mut rng),
            latent_links: pick_latent_link(character.id, &rules, &live_names, &mut rng),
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

/// Picks one latent (unspawned) resident for a character to gossip about.
///
/// The name is drawn from the same pools as spawned characters but never
/// duplicates a resident who is already in the world.
fn pick_latent_link(
    self_id: u32,
    rules: &GenerationRules,
    live_names: &HashSet<String>,
    rng: &mut impl Rng,
) -> Vec<(u32, String)> {
    let mut name = generate_latent_name(rules, rng);
    let mut attempts = 0;
    while live_names.contains(&name) && attempts < 32 {
        name = generate_latent_name(rules, rng);
        attempts += 1;
    }
    vec![(LATENT_ID_BASE + self_id, name)]
}

fn generate_latent_name(rules: &GenerationRules, rng: &mut impl Rng) -> String {
    let first = &rules.names.first_names[rng.gen_range(0..rules.names.first_names.len())];
    let last = &rules.names.last_names[rng.gen_range(0..rules.names.last_names.len())];
    format!("{first} {last}")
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
        assert!(!templates.secrets.is_empty());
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

    #[test]
    fn latent_links_use_offscreen_ids_and_names() {
        let rules = crate::characters::generation::test_rules();
        let mut rng = StdRng::seed_from_u64(3);
        let live: HashSet<String> = ["Alra Bellow".to_string()].into_iter().collect();

        let links = pick_latent_link(5, &rules, &live, &mut rng);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].0, LATENT_ID_BASE + 5);
        assert!(!live.contains(&links[0].1));
        assert!(links[0].1.contains(' '));
    }
}
