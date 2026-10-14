//! Authoritative regions, loaded from data.
//!
//! A region is a large area of the world the player can start in. Each region
//! carries a default spawn point and a set of starting conditions (a combined
//! housing/employment choice) that may override where the player begins.
//!
//! Regions are data-driven content (`data/regions/`). Only the town exists in
//! v0.5; v0.6 expands toward the fixed five regions. A load failure is fatal
//! with a clear error — there is intentionally no hard-coded fallback (ADR 0003).

use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

/// Directory (relative to the working directory) holding region content.
pub const REGION_DATA_DIR: &str = "data/regions";

/// A combined housing/employment start within a region.
#[derive(Debug, Clone)]
pub struct StartingCondition {
    pub id: String,
    /// Display name, e.g. "Trailer Park".
    pub name: String,
    /// Flavor description of where the player lives.
    pub housing: String,
    /// Flavor description of how the player earns money.
    pub employment: String,
    /// Starting Career background value (0.0–5.0), if the start sets one.
    pub career: Option<f32>,
    /// Optional spawn override; `None` uses the region's default spawn.
    pub spawn: Option<Vec3>,
}

/// A large, named area of the world the player can start in.
#[derive(Debug, Clone)]
pub struct Region {
    pub id: String,
    /// Display name, e.g. "Rural Town".
    pub name: String,
    /// One-line description for the creator UI.
    pub description: String,
    /// Where the player starts if no starting condition overrides it.
    pub spawn: Vec3,
    /// Available housing/employment starts within this region.
    pub starting_conditions: Vec<StartingCondition>,
}

impl Region {
    /// Looks up a starting condition by id.
    pub fn condition(&self, id: &str) -> Option<&StartingCondition> {
        self.starting_conditions.iter().find(|c| c.id == id)
    }

    /// The spawn point for a starting condition, falling back to the region's.
    pub fn spawn_for(&self, condition_id: &str) -> Vec3 {
        self.condition(condition_id)
            .and_then(|condition| condition.spawn)
            .unwrap_or(self.spawn)
    }
}

/// All regions, loaded once and validated at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct RegionRegistry {
    regions: Vec<Region>,
}

/// Error produced when region content cannot be loaded or is invalid.
///
/// Never silently replaced with hard-coded defaults.
#[derive(Debug)]
pub struct RegionDataError(String);

impl std::fmt::Display for RegionDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for RegionDataError {}

fn error(message: impl Into<String>) -> RegionDataError {
    RegionDataError(message.into())
}

#[derive(Deserialize)]
struct RawRegion {
    id: String,
    name: String,
    description: String,
    spawn: [f32; 3],
    starting_conditions: Vec<RawCondition>,
}

#[derive(Deserialize)]
struct RawCondition {
    id: String,
    name: String,
    housing: String,
    employment: String,
    #[serde(default)]
    career: Option<f32>,
    #[serde(default)]
    spawn: Option<[f32; 3]>,
}

impl RegionRegistry {
    /// Loads and validates all region content from `dir`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, RegionDataError> {
        let dir = dir.as_ref();
        let path = dir.join("regions.json");
        let contents = std::fs::read_to_string(&path)
            .map_err(|err| error(format!("failed to read {}: {err}", path.display())))?;
        let raw: Vec<RawRegion> = serde_json::from_str(&contents)
            .map_err(|err| error(format!("failed to parse regions.json: {err}")))?;

        if raw.is_empty() {
            return Err(error("regions.json must define at least one region"));
        }

        let mut regions: Vec<Region> = Vec::with_capacity(raw.len());
        for raw in raw {
            if raw.id.trim().is_empty() {
                return Err(error("regions.json has a region with an empty id"));
            }
            if regions.iter().any(|region| region.id == raw.id) {
                return Err(error(format!("regions.json has a duplicate region id '{}'", raw.id)));
            }
            if raw.name.trim().is_empty() {
                return Err(error(format!(
                    "regions.json region '{}' has an empty name",
                    raw.id
                )));
            }

            let mut conditions = Vec::with_capacity(raw.starting_conditions.len());
            for condition in raw.starting_conditions {
                if condition.id.trim().is_empty() {
                    return Err(error(format!(
                        "regions.json region '{}' has a starting condition with an empty id",
                        raw.id
                    )));
                }
                if conditions
                    .iter()
                    .any(|existing: &StartingCondition| existing.id == condition.id)
                {
                    return Err(error(format!(
                        "regions.json region '{}' has a duplicate starting condition id '{}'",
                        raw.id, condition.id
                    )));
                }
                if let Some(career) = condition.career {
                    if !(0.0..=5.0).contains(&career) {
                        return Err(error(format!(
                            "regions.json region '{}' condition '{}' career must be within 0..=5",
                            raw.id, condition.id
                        )));
                    }
                }
                conditions.push(StartingCondition {
                    id: condition.id,
                    name: condition.name,
                    housing: condition.housing,
                    employment: condition.employment,
                    career: condition.career,
                    spawn: condition
                        .spawn
                        .map(|s| Vec3::new(s[0], s[1], s[2])),
                });
            }

            regions.push(Region {
                id: raw.id,
                name: raw.name,
                description: raw.description,
                spawn: Vec3::new(raw.spawn[0], raw.spawn[1], raw.spawn[2]),
                starting_conditions: conditions,
            });
        }

        Ok(Self { regions })
    }

    /// Looks up a region by id.
    pub fn region(&self, id: &str) -> Option<&Region> {
        self.regions.iter().find(|region| region.id == id)
    }

    /// The region used when a config does not name one.
    ///
    /// Falls back to the first authored region, so the file order defines the
    /// default.
    pub fn default_region(&self) -> Option<&Region> {
        self.regions.first()
    }

    /// All registered regions, in file order.
    pub fn all(&self) -> &[Region] {
        &self.regions
    }
}

/// Loads the real region content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_registry() -> RegionRegistry {
    RegionRegistry::load_from_dir(REGION_DATA_DIR).expect("test region data should load")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_loads_from_file() {
        let registry = RegionRegistry::load_from_dir(REGION_DATA_DIR).expect("load");
        assert!(registry.region("town").is_some());
        assert_eq!(registry.default_region().unwrap().id, "town");
    }

    #[test]
    fn missing_directory_is_an_error() {
        assert!(RegionRegistry::load_from_dir("data/definitely_missing").is_err());
    }

    #[test]
    fn duplicate_region_ids_are_rejected() {
        let dir = std::env::temp_dir().join("simulacrum_region_dup");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("regions.json"),
            r#"[
                {"id":"town","name":"Town","description":"","spawn":[0,0,0],"starting_conditions":[]},
                {"id":"town","name":"Other","description":"","spawn":[1,0,0],"starting_conditions":[]}
            ]"#,
        )
        .unwrap();
        assert!(RegionRegistry::load_from_dir(&dir).is_err());
    }

    #[test]
    fn starting_condition_spawn_overrides_region_spawn() {
        let registry = test_registry();
        let region = registry.region("town").unwrap();
        assert_eq!(region.spawn_for("trailer_park").x, -52.0);
        // Unknown conditions fall back to the region spawn.
        assert_eq!(region.spawn_for("unknown"), region.spawn);
    }

    #[test]
    fn starting_conditions_carry_a_career_start() {
        let registry = test_registry();
        let region = registry.region("town").unwrap();
        assert_eq!(region.condition("trailer_park").unwrap().career, Some(0.5));
        assert_eq!(region.condition("downtown").unwrap().career, Some(3.0));
    }
}
