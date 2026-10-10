//! Authoritative town locations, loaded from data.
//!
//! Locations are data-driven content (`data/locations/`). Each location is a
//! named place with keyword aliases for matching speech and a world position
//! characters walk to. A load failure is fatal with a clear error — there is
//! intentionally no hard-coded fallback (ADR 0003).

use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

/// Directory (relative to the working directory) holding location content.
pub const LOCATION_DATA_DIR: &str = "data/locations";

/// A named place characters can walk to and be talked about.
#[derive(Debug, Clone)]
pub struct TownLocation {
    pub id: String,
    /// Display name, e.g. "the Ice Cream Shop".
    pub name: String,
    /// Keyword aliases used to match the location in dialogue, lowercased.
    pub keywords: Vec<String>,
    /// World position characters stand at when "at" this location.
    pub position: Vec3,
    /// Where a character placed at this location spawns.
    pub spawn: Vec3,
}

/// All town locations, loaded once and validated at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct LocationRegistry {
    locations: Vec<TownLocation>,
}

/// Error produced when location content cannot be loaded or is invalid.
///
/// Never silently replaced with hard-coded defaults.
#[derive(Debug)]
pub struct LocationDataError(String);

impl std::fmt::Display for LocationDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for LocationDataError {}

fn error(message: impl Into<String>) -> LocationDataError {
    LocationDataError(message.into())
}

#[derive(Deserialize)]
struct RawLocation {
    id: String,
    name: String,
    keywords: Vec<String>,
    position: [f32; 3],
    spawn: [f32; 3],
}

impl LocationRegistry {
    /// Loads and validates all town location content from `dir`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, LocationDataError> {
        let dir = dir.as_ref();
        let contents = std::fs::read_to_string(dir.join("town.json"))
            .map_err(|err| error(format!("failed to read {}: {err}", dir.join("town.json").display())))?;
        let raw: Vec<RawLocation> = serde_json::from_str(&contents)
            .map_err(|err| error(format!("failed to parse town.json: {err}")))?;

        if raw.is_empty() {
            return Err(error("town.json must define at least one location"));
        }

        let mut locations = Vec::with_capacity(raw.len());
        for raw in raw {
            if raw.id.trim().is_empty() {
                return Err(error("town.json has a location with an empty id"));
            }
            if raw.name.trim().is_empty() {
                return Err(error(format!(
                    "town.json location '{}' has an empty name",
                    raw.id
                )));
            }
            let keywords: Vec<String> = raw
                .keywords
                .into_iter()
                .map(|keyword| keyword.trim().to_lowercase())
                .filter(|keyword| !keyword.is_empty())
                .collect();
            if keywords.is_empty() {
                return Err(error(format!(
                    "town.json location '{}' needs at least one keyword",
                    raw.id
                )));
            }
            locations.push(TownLocation {
                id: raw.id,
                name: raw.name,
                keywords,
                position: Vec3::new(raw.position[0], raw.position[1], raw.position[2]),
                spawn: Vec3::new(raw.spawn[0], raw.spawn[1], raw.spawn[2]),
            });
        }

        Ok(Self { locations })
    }

    /// Looks up a location by id.
    pub fn location(&self, id: &str) -> Option<&TownLocation> {
        self.locations.iter().find(|location| location.id == id)
    }

    /// All registered locations, in file order.
    pub fn all(&self) -> &[TownLocation] {
        &self.locations
    }

    /// The longest keyword match for `text`, if any.
    ///
    /// Longer keywords win so "barbershop" beats "bar" and "ice cream shop"
    /// beats "shop"; ties go to the earlier match. Case-insensitive.
    pub fn resolve(&self, text: &str) -> Option<&TownLocation> {
        let text = text.to_lowercase();
        let mut best: Option<(&TownLocation, usize, usize)> = None;
        for location in &self.locations {
            for keyword in &location.keywords {
                if let Some(match_start) = text.find(keyword) {
                    let better = match best {
                        Some((_, best_len, best_start)) => {
                            keyword.len() > best_len
                                || (keyword.len() == best_len && match_start < best_start)
                        }
                        None => true,
                    };
                    if better {
                        best = Some((location, keyword.len(), match_start));
                    }
                }
            }
        }
        best.map(|(location, _, _)| location)
    }

    /// The nearest location (by its spawn point) to `(x, z)`, with distance.
    ///
    /// Used by observability code to label where a character started its life.
    pub fn nearest_spawn(&self, x: f32, z: f32) -> Option<(&TownLocation, f32)> {
        let mut best: Option<(&TownLocation, f32)> = None;
        for location in &self.locations {
            let dx = location.spawn.x - x;
            let dz = location.spawn.z - z;
            let distance = (dx * dx + dz * dz).sqrt();
            let closer = match best {
                Some((_, best_distance)) => distance < best_distance,
                None => true,
            };
            if closer {
                best = Some((location, distance));
            }
        }
        best
    }
}

/// Loads the real location content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_registry() -> LocationRegistry {
    LocationRegistry::load_from_dir(LOCATION_DATA_DIR).expect("test location data should load")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_loads_from_town_file() {
        let registry = LocationRegistry::load_from_dir(LOCATION_DATA_DIR).expect("load");
        assert!(!registry.all().is_empty());
        // The town has the commercial strip plus the trailer park.
        assert!(registry.location("bar").is_some());
        assert!(registry.location("ice_cream_shop").is_some());
    }

    #[test]
    fn missing_directory_is_an_error() {
        assert!(LocationRegistry::load_from_dir("data/definitely_missing").is_err());
    }

    #[test]
    fn empty_file_is_an_error() {
        let dir = std::env::temp_dir().join("simulacrum_loc_empty");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("town.json"), "[]").unwrap();
        let result = LocationRegistry::load_from_dir(&dir);
        assert!(result.is_err());
    }

    #[test]
    fn longest_keyword_wins() {
        let registry = test_registry();
        assert_eq!(registry.resolve("let's go to the bar").unwrap().id, "bar");
        assert_eq!(
            registry.resolve("the barbershop is downtown").unwrap().id,
            "barbershop"
        );
        assert_eq!(
            registry.resolve("let's grab ice cream").unwrap().id,
            "ice_cream_shop"
        );
    }

    #[test]
    fn resolve_is_case_insensitive() {
        let registry = test_registry();
        assert_eq!(
            registry.resolve("MEET ME AT THE ICE CREAM SHOP").unwrap().id,
            "ice_cream_shop"
        );
    }

    #[test]
    fn resolve_returns_none_when_no_match() {
        let registry = test_registry();
        assert!(registry.resolve("tell me about the moon").is_none());
    }

    #[test]
    fn nearest_spawn_picks_the_closest_location() {
        let registry = test_registry();
        // The gym spawns at (14, 0, 18).
        let (location, distance) = registry.nearest_spawn(15.0, 17.0).expect("a location");
        assert_eq!(location.id, "gym");
        assert!(distance < 5.0);
    }
}