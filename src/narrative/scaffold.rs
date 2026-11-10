//! The storylet scaffold design tables: the finite lists a quest is rolled from.
//!
//! These are authored data (`data/storylets/scaffold.json`), loaded and validated
//! once at startup. The roller never invents an entry outside these lists, so a
//! quest stays reproducible and every option is deliberate.

use std::collections::HashSet;
use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

/// Path (relative to the working directory) to the scaffold tables.
pub const SCAFFOLD_DATA_PATH: &str = "data/storylets/scaffold.json";

/// The finite lists the storylet scaffold designs from.
#[derive(Resource, Debug, Clone, Default)]
pub struct StoryletScaffold {
    /// The one question a quest asks (e.g. "Identity Crisis").
    pub themes: Vec<String>,
    /// How the quest feels, each capped by the cozy intensity ceiling.
    pub lenses: Vec<String>,
    /// Lenses that are designed but not yet shipped.
    pub lens_candidates: Vec<String>,
    /// What the player does (Find, Fetch, Follow, ...).
    pub shapes: Vec<String>,
    /// Pacing curves that compile beats to numbers.
    pub curves: Vec<String>,
    /// The beat vocabulary assigned in order.
    pub beat_types: Vec<String>,
    /// Typed fact slots filled from world data.
    pub slot_types: Vec<String>,
    /// Roles a quest cast member can hold.
    pub cast_roles: Vec<String>,
    /// Outcome kinds a quest can resolve to.
    pub outcomes: Vec<String>,
}

#[derive(Deserialize)]
struct RawScaffold {
    themes: Vec<String>,
    lenses: Vec<String>,
    #[serde(default)]
    lens_candidates: Vec<String>,
    shapes: Vec<String>,
    curves: Vec<String>,
    beat_types: Vec<String>,
    slot_types: Vec<String>,
    cast_roles: Vec<String>,
    outcomes: Vec<String>,
}

/// Loads and validates the scaffold tables.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content (ADR 0003).
pub fn load_scaffold() -> StoryletScaffold {
    let path = Path::new(SCAFFOLD_DATA_PATH);
    let contents = std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let raw: RawScaffold = serde_json::from_str(&contents)
        .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));

    let scaffold = StoryletScaffold {
        themes: raw.themes,
        lenses: raw.lenses,
        lens_candidates: raw.lens_candidates,
        shapes: raw.shapes,
        curves: raw.curves,
        beat_types: raw.beat_types,
        slot_types: raw.slot_types,
        cast_roles: raw.cast_roles,
        outcomes: raw.outcomes,
    };
    validate(&scaffold, path);
    scaffold
}

fn validate(scaffold: &StoryletScaffold, path: &Path) {
    let tables: [(&str, &[String]); 9] = [
        ("themes", &scaffold.themes),
        ("lenses", &scaffold.lenses),
        ("lens_candidates", &scaffold.lens_candidates),
        ("shapes", &scaffold.shapes),
        ("curves", &scaffold.curves),
        ("beat_types", &scaffold.beat_types),
        ("slot_types", &scaffold.slot_types),
        ("cast_roles", &scaffold.cast_roles),
        ("outcomes", &scaffold.outcomes),
    ];

    for (name, values) in tables {
        // `lens_candidates` may legitimately be empty; every other table is a
        // required design axis.
        if name != "lens_candidates" && values.is_empty() {
            panic!("{}: '{}' must not be empty", path.display(), name);
        }

        let mut seen = HashSet::new();
        for value in values {
            if value.trim().is_empty() {
                panic!("{}: '{}' contains an empty entry", path.display(), name);
            }
            if !seen.insert(value.to_ascii_lowercase()) {
                panic!(
                    "{}: '{}' contains duplicate '{}'",
                    path.display(),
                    name,
                    value
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_loads_with_every_design_axis() {
        let scaffold = load_scaffold();
        assert!(scaffold.themes.contains(&"Identity Crisis".to_string()));
        assert!(scaffold.themes.contains(&"Grief & Loss".to_string()));
        assert!(scaffold.shapes.contains(&"Find".to_string()));
        assert!(scaffold.beat_types.contains(&"Hook".to_string()));
        assert!(scaffold.cast_roles.contains(&"giver".to_string()));
    }

    #[test]
    fn scaffold_tables_have_no_duplicates() {
        let scaffold = load_scaffold();
        for (name, values) in [
            ("themes", &scaffold.themes),
            ("lenses", &scaffold.lenses),
            ("shapes", &scaffold.shapes),
            ("curves", &scaffold.curves),
            ("beat_types", &scaffold.beat_types),
            ("slot_types", &scaffold.slot_types),
            ("cast_roles", &scaffold.cast_roles),
            ("outcomes", &scaffold.outcomes),
        ] {
            let unique: HashSet<String> =
                values.iter().map(|v| v.to_ascii_lowercase()).collect();
            assert_eq!(unique.len(), values.len(), "'{name}' has duplicates");
        }
    }
}
