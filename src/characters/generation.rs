//! Rule-based character generation backed by data files.
//!
//! Characters are produced from statistical rules and content loaded from
//! `data/characters/`. No individual character is hard-coded. Loading failures
//! are reported as clear errors — there is intentionally no fallback data.

use std::path::Path;

use bevy::prelude::*;
use rand::Rng;
use serde::Deserialize;

use crate::characters::character::{
    BackgroundSystems, Character, CharacterKind, CoreStats, Goal, Health, Mood, CORE_STAT_MAX,
};
use crate::characters::creation::CharacterConfig;
use crate::characters::personality::MyersBriggs;
use crate::characters::traits::CharacterTraits;

#[cfg(test)]
use crate::characters::traits::test_traits;

/// Directory (relative to the working directory) that holds generation content.
pub const GENERATION_DATA_DIR: &str = "data/characters";

/// A range of values used when generating a character profile.
#[derive(Debug, Clone, Copy)]
pub struct GenerationProfile {
    pub core_min: u8,
    pub core_max: u8,
    pub background_min: f32,
    pub background_max: f32,
}

impl GenerationProfile {
    fn core(&self, rng: &mut impl Rng) -> u8 {
        rng.gen_range(self.core_min..=self.core_max)
    }

    fn background(&self, rng: &mut impl Rng) -> f32 {
        rng.gen_range(self.background_min..=self.background_max)
    }

    /// Core stats clustered around the middle of the allowed range.
    fn balanced_core(&self, rng: &mut impl Rng) -> u8 {
        let mid = (self.core_min + self.core_max) / 2;
        let low = mid.saturating_sub(1).max(self.core_min);
        let high = (mid + 1).min(self.core_max);
        rng.gen_range(low..=high)
    }
}

/// One of the six locked core stats, used to target caricature extremes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreStat {
    Intelligence,
    Maturity,
    Agency,
    Likability,
    Cool,
    Quirky,
}

impl CoreStat {
    fn index(self) -> usize {
        match self {
            CoreStat::Intelligence => 0,
            CoreStat::Maturity => 1,
            CoreStat::Agency => 2,
            CoreStat::Likability => 3,
            CoreStat::Cool => 4,
            CoreStat::Quirky => 5,
        }
    }

    fn parse(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "intelligence" => Some(Self::Intelligence),
            "maturity" => Some(Self::Maturity),
            "agency" => Some(Self::Agency),
            "likability" => Some(Self::Likability),
            "cool" => Some(Self::Cool),
            "quirky" => Some(Self::Quirky),
            _ => None,
        }
    }
}

/// A caricature shape: which stats are extreme, and a fixed mood and goal.
#[derive(Debug, Clone)]
pub struct CaricatureTemplate {
    pub id: String,
    pub high_stats: Vec<CoreStat>,
    pub low_stats: Vec<CoreStat>,
    pub mood: Mood,
    pub goal: Goal,
}

/// Pools of names used to build procedural character names.
#[derive(Debug, Clone)]
pub struct NameData {
    pub first_names: Vec<String>,
    pub last_names: Vec<String>,
}

/// All data-driven rules for character generation.
#[derive(Resource, Debug, Clone)]
pub struct GenerationRules {
    pub caricature_ratio: f32,
    pub player: GenerationProfile,
    pub npc: GenerationProfile,
    pub names: NameData,
    pub caricatures: Vec<CaricatureTemplate>,
}

/// Error returned when generation content cannot be loaded or is invalid.
///
/// This is never silently replaced with hard-coded defaults.
#[derive(Debug)]
pub struct GenerationDataError(String);

impl std::fmt::Display for GenerationDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for GenerationDataError {}

fn error(message: impl Into<String>) -> GenerationDataError {
    GenerationDataError(message.into())
}

#[derive(Deserialize)]
struct RawGeneration {
    caricature_ratio: f32,
    player: RawProfile,
    npc: RawProfile,
}

#[derive(Deserialize)]
struct RawProfile {
    core_min: u8,
    core_max: u8,
    background_min: f32,
    background_max: f32,
}

#[derive(Deserialize)]
struct RawNames {
    first_names: Vec<String>,
    last_names: Vec<String>,
}

#[derive(Deserialize)]
struct RawCaricature {
    id: String,
    high: Vec<String>,
    low: Vec<String>,
    mood: String,
    goal: String,
}

impl GenerationRules {
    /// Loads and validates all generation content from `dir`.
    ///
    /// `traits` supplies the valid mood/goal sets that caricature templates are
    /// validated against.
    pub fn load_from_dir(
        dir: impl AsRef<Path>,
        traits: &CharacterTraits,
    ) -> Result<Self, GenerationDataError> {
        let dir = dir.as_ref();

        let raw_generation: RawGeneration = read_json(&dir.join("generation.json"))?;
        let raw_names: RawNames = read_json(&dir.join("names.json"))?;
        let raw_caricatures: Vec<RawCaricature> = read_json(&dir.join("caricatures.json"))?;

        let player = validated_profile("player", raw_generation.player)?;
        let npc = validated_profile("npc", raw_generation.npc)?;

        if !(0.0..=1.0).contains(&raw_generation.caricature_ratio) {
            return Err(error(format!(
                "generation.json: caricature_ratio must be between 0 and 1, got {}",
                raw_generation.caricature_ratio
            )));
        }

        if raw_names.first_names.is_empty() || raw_names.last_names.is_empty() {
            return Err(error(
                "names.json: first_names and last_names must both be non-empty",
            ));
        }

        if raw_caricatures.is_empty() {
            return Err(error("caricatures.json: at least one template is required"));
        }

        let mut caricatures = Vec::with_capacity(raw_caricatures.len());
        for raw in raw_caricatures {
            caricatures.push(validated_caricature(raw, traits)?);
        }

        Ok(Self {
            caricature_ratio: raw_generation.caricature_ratio,
            player,
            npc,
            names: NameData {
                first_names: raw_names.first_names,
                last_names: raw_names.last_names,
            },
            caricatures,
        })
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, GenerationDataError> {
    let contents = std::fs::read_to_string(path)
        .map_err(|err| error(format!("failed to read {}: {err}", path.display())))?;
    serde_json::from_str(&contents)
        .map_err(|err| error(format!("failed to parse {}: {err}", path.display())))
}

fn validated_profile(
    name: &str,
    raw: RawProfile,
) -> Result<GenerationProfile, GenerationDataError> {
    if raw.core_min > raw.core_max {
        return Err(error(format!(
            "generation.json: {name}.core_min must be <= core_max"
        )));
    }
    if raw.core_max > CORE_STAT_MAX {
        return Err(error(format!(
            "generation.json: {name}.core_max must be <= {CORE_STAT_MAX}"
        )));
    }
    if raw.background_min > raw.background_max {
        return Err(error(format!(
            "generation.json: {name}.background_min must be <= background_max"
        )));
    }
    if raw.background_min < 0.0 || raw.background_max > 5.0 {
        return Err(error(format!(
            "generation.json: {name} background range must be within 0..=5"
        )));
    }
    Ok(GenerationProfile {
        core_min: raw.core_min,
        core_max: raw.core_max,
        background_min: raw.background_min,
        background_max: raw.background_max,
    })
}

fn validated_caricature(
    raw: RawCaricature,
    traits: &CharacterTraits,
) -> Result<CaricatureTemplate, GenerationDataError> {
    let high_stats = parse_stats(&raw.high).map_err(|key| {
        error(format!(
            "caricatures.json: template '{}' has unknown high stat '{key}'",
            raw.id
        ))
    })?;
    let low_stats = parse_stats(&raw.low).map_err(|key| {
        error(format!(
            "caricatures.json: template '{}' has unknown low stat '{key}'",
            raw.id
        ))
    })?;

    if high_stats.is_empty() && low_stats.is_empty() {
        return Err(error(format!(
            "caricatures.json: template '{}' must set at least one high or low stat",
            raw.id
        )));
    }

    let mood = traits.parse_mood(&raw.mood).ok_or_else(|| {
        error(format!(
            "caricatures.json: template '{}' has unknown mood '{}'",
            raw.id, raw.mood
        ))
    })?;
    let goal = traits.parse_goal(&raw.goal).ok_or_else(|| {
        error(format!(
            "caricatures.json: template '{}' has unknown goal '{}'",
            raw.id, raw.goal
        ))
    })?;

    Ok(CaricatureTemplate {
        id: raw.id,
        high_stats,
        low_stats,
        mood,
        goal,
    })
}

fn parse_stats(keys: &[String]) -> Result<Vec<CoreStat>, String> {
    keys.iter()
        .map(|key| CoreStat::parse(key).ok_or_else(|| key.clone()))
        .collect()
}

/// Generates a valid player character with balanced stats.
pub fn generate_player(
    id: u32,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
) -> Character {
    let stats = core_stats_from(profile_core_values(rng, &rules.player, true));
    let background = BackgroundSystems::new(
        rules.player.background(rng),
        rules.player.background(rng),
        rules.player.background(rng),
        rules.player.background(rng),
    );

    Character {
        id,
        name: generate_name(rng, &rules.names),
        kind: CharacterKind::Player,
        stats,
        health: Health::new(100.0),
        background,
        mood: traits.random_mood(rng),
        goal: traits.random_goal(rng),
        personality: MyersBriggs::random(rng),
    }
}

/// Builds the player character from a validated [`CharacterConfig`].
///
/// The config supplies the chosen stats, personality, and name; an empty name
/// is rolled from the name pools. Mood and goal are still drawn from the trait
/// tables. Health and background systems start balanced.
pub fn generate_player_from_config(
    id: u32,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
    config: &CharacterConfig,
) -> Character {
    let name = if config.name.trim().is_empty() {
        generate_name(rng, &rules.names)
    } else {
        config.name.trim().to_string()
    };

    let background = BackgroundSystems::new(
        rules.player.background(rng),
        rules.player.background(rng),
        rules.player.background(rng),
        rules.player.background(rng),
    );

    Character {
        id,
        name,
        kind: CharacterKind::Player,
        stats: config.stats,
        health: Health::new(100.0),
        background,
        mood: traits.random_mood(rng),
        goal: traits.random_goal(rng),
        personality: config.personality,
    }
}

/// Generates a single NPC, applying the caricature ratio.
pub fn generate_npc(
    id: u32,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
) -> Character {
    if rng.gen::<f32>() < rules.caricature_ratio {
        generate_caricature(id, rng, rules, traits)
    } else {
        generate_nuanced(id, rng, rules, traits)
    }
}

/// Generates a full population: one player followed by `count - 1` NPCs.
pub fn generate_population(
    count: usize,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
) -> Vec<Character> {
    generate_population_with(count, None, rng, rules, traits)
}

/// Generates a full population, building the player from `player_config` when
/// one is supplied (falling back to the random balanced player otherwise).
pub fn generate_population_with(
    count: usize,
    player_config: Option<&CharacterConfig>,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
) -> Vec<Character> {
    let mut population = Vec::with_capacity(count);
    if count == 0 {
        return population;
    }
    let player = match player_config {
        Some(config) => generate_player_from_config(0, rng, rules, traits, config),
        None => generate_player(0, rng, rules, traits),
    };
    population.push(player);
    for id in 1..count as u32 {
        population.push(generate_npc(id, rng, rules, traits));
    }
    population
}

/// A shallow caricature built from a data-defined template.
fn generate_caricature(
    id: u32,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    _traits: &CharacterTraits,
) -> Character {
    let template = &rules.caricatures[rng.gen_range(0..rules.caricatures.len())];

    let mut values = profile_core_values(rng, &rules.npc, false);
    for stat in &template.high_stats {
        values[stat.index()] = CORE_STAT_MAX;
    }
    for stat in &template.low_stats {
        values[stat.index()] = 0;
    }

    let background = BackgroundSystems::new(
        rules.npc.background(rng),
        rules.npc.background(rng),
        rules.npc.background(rng),
        rules.npc.background(rng),
    );

    Character {
        id,
        name: generate_name(rng, &rules.names),
        kind: CharacterKind::Caricature,
        stats: core_stats_from(values),
        health: Health::new(100.0),
        background,
        mood: template.mood,
        goal: template.goal,
        personality: MyersBriggs::random(rng),
    }
}

/// A nuanced NPC using the full stat range.
fn generate_nuanced(
    id: u32,
    rng: &mut impl Rng,
    rules: &GenerationRules,
    traits: &CharacterTraits,
) -> Character {
    let stats = core_stats_from(profile_core_values(rng, &rules.npc, false));
    let background = BackgroundSystems::new(
        rules.npc.background(rng),
        rules.npc.background(rng),
        rules.npc.background(rng),
        rules.npc.background(rng),
    );

    Character {
        id,
        name: generate_name(rng, &rules.names),
        kind: CharacterKind::Nuanced,
        stats,
        health: Health::new(100.0),
        background,
        mood: traits.random_mood(rng),
        goal: traits.random_goal(rng),
        personality: MyersBriggs::random(rng),
    }
}

fn profile_core_values(rng: &mut impl Rng, profile: &GenerationProfile, balanced: bool) -> [u8; 6] {
    let mut values = [0; 6];
    for value in &mut values {
        *value = if balanced {
            profile.balanced_core(rng)
        } else {
            profile.core(rng)
        };
    }
    values
}

fn core_stats_from(values: [u8; 6]) -> CoreStats {
    CoreStats::new(
        values[0], values[1], values[2], values[3], values[4], values[5],
    )
}

/// Builds a procedural name from the loaded name pools.
fn generate_name(rng: &mut impl Rng, names: &NameData) -> String {
    let first = &names.first_names[rng.gen_range(0..names.first_names.len())];
    let last = &names.last_names[rng.gen_range(0..names.last_names.len())];
    format!("{first} {last}")
}

/// Loads the real generation content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_rules() -> GenerationRules {
    let traits = test_traits();
    GenerationRules::load_from_dir(GENERATION_DATA_DIR, &traits)
        .expect("test generation data in data/characters should load")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn generation_data_loads() {
        let rules = test_rules();
        assert!(!rules.names.first_names.is_empty());
        assert!(!rules.caricatures.is_empty());
        assert!(rules.caricature_ratio > 0.0);
    }

    #[test]
    fn missing_data_directory_is_an_error() {
        let traits = test_traits();
        assert!(GenerationRules::load_from_dir("data/definitely_missing", &traits).is_err());
    }

    #[test]
    fn generated_values_respect_ranges() {
        let rules = test_rules();
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(42);

        for character in generate_population(200, &mut rng, &rules, &traits) {
            let stats = character.stats;
            for value in [
                stats.intelligence,
                stats.maturity,
                stats.agency,
                stats.likability,
                stats.cool,
                stats.quirky,
            ] {
                assert!(value <= CORE_STAT_MAX);
            }
            assert!((0.0..=5.0).contains(&character.background.joy));
            assert!((0.0..=5.0).contains(&character.background.career));
            assert!((0.0..=5.0).contains(&character.background.stress));
            assert!((0.0..=5.0).contains(&character.background.relationships));
            assert!(character.health.is_alive());
            assert!(character.name.contains(' '));
        }
    }

    #[test]
    fn population_contains_exactly_one_player() {
        let rules = test_rules();
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(1);
        let population = generate_population(50, &mut rng, &rules, &traits);

        assert_eq!(population.len(), 50);
        assert_eq!(
            population
                .iter()
                .filter(|c| c.kind == CharacterKind::Player)
                .count(),
            1
        );
    }

    #[test]
    fn player_from_config_uses_chosen_name_and_stats() {
        use crate::characters::creation::CharacterConfig;
        use crate::characters::personality::{
            DecisionAxis, EnergyAxis, InformationAxis, LifestyleAxis, MyersBriggs,
        };

        let rules = test_rules();
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(3);

        let mut config = CharacterConfig::balanced();
        config.name = "Wren Rook".to_string();
        config.stats = CoreStats::new(5, 5, 4, 2, 1, 1);
        config.personality = MyersBriggs {
            energy: EnergyAxis::Extravert,
            information: InformationAxis::Sensing,
            decision: DecisionAxis::Thinking,
            lifestyle: LifestyleAxis::Judging,
        };
        assert!(config.validate().is_ok());

        let player = generate_player_from_config(0, &mut rng, &rules, &traits, &config);
        assert_eq!(player.name, "Wren Rook");
        assert_eq!(player.kind, CharacterKind::Player);
        assert_eq!(player.stats, config.stats);
        assert_eq!(player.personality.code(), "ESTJ");
    }

    #[test]
    fn blank_config_name_rolls_from_pools() {
        use crate::characters::creation::CharacterConfig;

        let rules = test_rules();
        let traits = test_traits();
        let mut rng = StdRng::seed_from_u64(9);
        let config = CharacterConfig::balanced();
        let player = generate_player_from_config(0, &mut rng, &rules, &traits, &config);
        assert!(player.name.contains(' '));
    }

    #[test]
    fn caricature_ratio_is_roughly_a_quarter() {
        let rules = test_rules();
        let traits = test_traits();
        let ratio = rules.caricature_ratio;
        let mut rng = StdRng::seed_from_u64(7);
        let total = 4000;
        let caricatures = (0..total)
            .filter(|_| generate_npc(1, &mut rng, &rules, &traits).kind == CharacterKind::Caricature)
            .count();
        let observed = caricatures as f32 / total as f32;
        assert!(
            (observed - ratio).abs() < 0.05,
            "observed ratio was {observed}"
        );
    }
}
