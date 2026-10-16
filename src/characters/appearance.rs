//! Data-driven appearance options for the character creator.
//!
//! The creator exposes six appearance categories — body type, skin, hair, eyes,
//! features, and clothes — each a list of named options. The lists live in
//! `data/appearance/appearance.json` so they can be edited without recompiling
//! (ADR 0003). A load failure is fatal with a clear error; there is no
//! hard-coded fallback content.
//!
//! This module only describes the *options*. The chosen option ids are stored on
//! [`crate::characters::creation::Appearance`]; how an option looks is the
//! presentation layer's job (the model preview).

use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

/// Directory (relative to the working directory) holding appearance content.
pub const APPEARANCE_DATA_DIR: &str = "data/appearance";

/// The appearance categories the creator exposes, in display order.
pub const CATEGORY_IDS: [&str; 7] = [
    "body_type",
    "skin",
    "hair",
    "hair_color",
    "eyes",
    "clothes",
    "shoes",
];

/// One appearance category and its selectable options.
#[derive(Debug, Clone)]
pub struct AppearanceCategory {
    pub id: String,
    /// Human-facing label, e.g. "Body Type".
    pub label: String,
    /// Option labels, in display order.
    pub options: Vec<String>,
}

/// All appearance categories, loaded and validated at startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct AppearanceCatalog {
    categories: Vec<AppearanceCategory>,
}

/// Error produced when appearance content cannot be loaded or is invalid.
#[derive(Debug)]
pub struct AppearanceDataError(String);

impl std::fmt::Display for AppearanceDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for AppearanceDataError {}

fn error(message: impl Into<String>) -> AppearanceDataError {
    AppearanceDataError(message.into())
}

#[derive(Deserialize)]
struct RawCategory {
    id: String,
    label: String,
    options: Vec<String>,
}

impl AppearanceCatalog {
    /// Loads and validates the appearance options from `dir`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, AppearanceDataError> {
        let dir = dir.as_ref();
        let path = dir.join("appearance.json");
        let contents = std::fs::read_to_string(&path)
            .map_err(|err| error(format!("failed to read {}: {err}", path.display())))?;
        let raw: Vec<RawCategory> = serde_json::from_str(&contents)
            .map_err(|err| error(format!("failed to parse appearance.json: {err}")))?;

        let mut categories: Vec<AppearanceCategory> = Vec::with_capacity(raw.len());
        for category in raw {
            if category.id.trim().is_empty() {
                return Err(error("appearance.json has a category with an empty id"));
            }
            if categories.iter().any(|existing| existing.id == category.id) {
                return Err(error(format!(
                    "appearance.json has a duplicate category id '{}'",
                    category.id
                )));
            }
            if category.options.is_empty() {
                return Err(error(format!(
                    "appearance.json category '{}' needs at least one option",
                    category.id
                )));
            }
            categories.push(AppearanceCategory {
                id: category.id,
                label: category.label,
                options: category.options,
            });
        }

        // Every category the creator renders must be present, in the fixed order.
        let mut ordered = Vec::with_capacity(CATEGORY_IDS.len());
        for id in CATEGORY_IDS {
            let category = categories
                .iter()
                .find(|category| category.id == id)
                .ok_or_else(|| error(format!("appearance.json is missing category '{id}'")))?;
            ordered.push(category.clone());
        }

        Ok(Self { categories: ordered })
    }

    /// All categories in display order.
    pub fn all(&self) -> &[AppearanceCategory] {
        &self.categories
    }

    /// Looks up one category by id.
    pub fn category(&self, id: &str) -> Option<&AppearanceCategory> {
        self.categories.iter().find(|category| category.id == id)
    }

    /// The option labels for a category, or an empty slice if unknown.
    pub fn options(&self, id: &str) -> &[String] {
        self.category(id)
            .map(|category| category.options.as_slice())
            .unwrap_or(&[])
    }

    /// The number of options in a category.
    pub fn option_count(&self, id: &str) -> usize {
        self.options(id).len()
    }

    /// The option at `index`, wrapping around, or `None` if the category is
    /// unknown or empty.
    pub fn option_at(&self, id: &str, index: usize) -> Option<&str> {
        let options = self.options(id);
        if options.is_empty() {
            None
        } else {
            Some(options[index % options.len()].as_str())
        }
    }

    /// The index of `value` within a category, or 0 if not found.
    pub fn index_of(&self, id: &str, value: &str) -> usize {
        self.options(id)
            .iter()
            .position(|option| option == value)
            .unwrap_or(0)
    }

    /// The first option of a category, if any.
    pub fn first_option(&self, id: &str) -> Option<String> {
        self.options(id).first().cloned()
    }
}

/// Loads the appearance options from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_appearance_catalog() -> AppearanceCatalog {
    AppearanceCatalog::load_from_dir(APPEARANCE_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load appearance data: {err}"))
}

/// Loads the real appearance content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_catalog() -> AppearanceCatalog {
    AppearanceCatalog::load_from_dir(APPEARANCE_DATA_DIR).expect("test appearance data should load")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_loads_all_categories_in_order() {
        let catalog = test_catalog();
        let ids: Vec<&str> = catalog.all().iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, CATEGORY_IDS);
        assert!(!catalog.options("skin").is_empty());
    }

    #[test]
    fn missing_directory_is_an_error() {
        assert!(AppearanceCatalog::load_from_dir("data/definitely_missing").is_err());
    }

    #[test]
    fn index_and_option_wrap_around() {
        let catalog = test_catalog();
        let count = catalog.option_count("hair");
        assert!(count > 0);
        assert_eq!(catalog.option_at("hair", count), catalog.option_at("hair", 0));
        assert_eq!(catalog.index_of("hair", "not-a-real-option"), 0);
    }
}
