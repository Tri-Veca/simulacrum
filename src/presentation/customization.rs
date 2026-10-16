//! Data-driven customization recipes: how each appearance option changes a
//! character model (material tints, mesh visibility, body scale).
//!
//! This is the presentation half of the creator pipeline. The option *lists*
//! live in [`crate::characters::appearance`] (+ `data/appearance/appearance.json`),
//! and the option *labels* stored on `Appearance` are resolved here to concrete
//! rendering recipes from `data/appearance/customization.json` (ADR 0003). A
//! label with no recipe is a safe no-op, so missing content never panics and new
//! options can be added as data without touching code.
//!
//! Materials are matched by case-insensitive **substring**, so one recipe works
//! across exports whose material names differ (`Human.body` vs `Human.body.001`).
//! Mesh nodes are matched the same way, so a rule like `"match": "short"` hides
//! the hair mesh whether Blender named it `Human.short01_export_copy` or the
//! THREE exporter named it `Humanshort01_export_copy`.

use std::collections::HashMap;
use std::path::Path;

use bevy::gltf::Gltf;
use bevy::prelude::*;
use serde::Deserialize;

use crate::characters::appearance::CATEGORY_IDS;
use crate::characters::creation::Appearance;

/// Directory (relative to the working directory) holding customization content.
pub const CUSTOMIZATION_DATA_DIR: &str = "data/appearance";

/// A tint applied to every material whose name contains `material_match`.
#[derive(Debug, Clone, Deserialize)]
pub struct MaterialTint {
    #[serde(rename = "match")]
    pub material_match: String,
    pub color: [f32; 3],
}

/// A visibility rule applied to every mesh node whose name contains `mesh_match`.
#[derive(Debug, Clone, Deserialize)]
pub struct MeshRule {
    #[serde(rename = "match")]
    pub mesh_match: String,
    pub visible: bool,
}

/// The rendering effects of one appearance option.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CustomizationRecipe {
    #[serde(default)]
    pub materials: Vec<MaterialTint>,
    #[serde(default)]
    pub meshes: Vec<MeshRule>,
    pub scale: Option<[f32; 3]>,
}

/// Resolves an appearance's option labels to rendering recipes.
#[derive(Resource, Debug, Clone, Default)]
pub struct CustomizationCatalog {
    recipes: HashMap<String, HashMap<String, CustomizationRecipe>>,
}

/// Error produced when customization content cannot be loaded or is invalid.
#[derive(Debug)]
pub struct CustomizationDataError(String);

impl std::fmt::Display for CustomizationDataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for CustomizationDataError {}

impl CustomizationCatalog {
    /// Loads the customization recipes from `dir/customization.json`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, CustomizationDataError> {
        let path = dir.as_ref().join("customization.json");
        let contents = std::fs::read_to_string(&path).map_err(|err| {
            CustomizationDataError(format!("failed to read {}: {err}", path.display()))
        })?;
        let recipes: HashMap<String, HashMap<String, CustomizationRecipe>> =
            serde_json::from_str(&contents).map_err(|err| {
                CustomizationDataError(format!("failed to parse customization.json: {err}"))
            })?;
        Ok(Self { recipes })
    }

    /// The recipe for `option` within `category`, if any.
    pub fn recipe(&self, category: &str, option: &str) -> Option<&CustomizationRecipe> {
        self.recipes.get(category)?.get(option)
    }
}

/// Loads the customization recipes from disk.
///
/// A load failure is fatal and reported with a clear message; there is no
/// hard-coded fallback content.
pub fn load_customization_catalog() -> CustomizationCatalog {
    CustomizationCatalog::load_from_dir(CUSTOMIZATION_DATA_DIR)
        .unwrap_or_else(|err| panic!("failed to load customization data: {err}"))
}

/// Loads the real customization content. Used by tests across the crate.
#[cfg(test)]
pub(crate) fn test_catalog() -> CustomizationCatalog {
    CustomizationCatalog::load_from_dir(CUSTOMIZATION_DATA_DIR)
        .expect("test customization data should load")
}

/// The whole-model scale for an appearance: the body-type scale with the
/// height factor applied to Y.
pub fn customization_scale(appearance: &Appearance, catalog: &CustomizationCatalog) -> Vec3 {
    let mut scale = catalog
        .recipe("body_type", &appearance.body_type)
        .and_then(|recipe| recipe.scale)
        .map(Vec3::from)
        .unwrap_or(Vec3::ONE);
    scale.y *= appearance.height;
    scale
}

/// The mesh-visibility rules for an appearance, as `(name_substring, visible)`.
pub fn customization_mesh_rules(
    appearance: &Appearance,
    catalog: &CustomizationCatalog,
) -> Vec<(String, bool)> {
    let mut rules = Vec::new();
    for category in CATEGORY_IDS {
        let option = appearance.value(category);
        if let Some(recipe) = catalog.recipe(category, option) {
            for mesh in &recipe.meshes {
                rules.push((mesh.mesh_match.clone(), mesh.visible));
            }
        }
    }
    rules
}

/// Tints a model's materials to match an appearance.
///
/// Idempotent: it only writes `base_color`, so it is safe to call every frame.
pub fn apply_customization_materials(
    appearance: &Appearance,
    catalog: &CustomizationCatalog,
    gltf: &Gltf,
    materials: &mut Assets<StandardMaterial>,
) {
    for category in CATEGORY_IDS {
        let option = appearance.value(category);
        let Some(recipe) = catalog.recipe(category, option) else {
            continue;
        };
        for tint in &recipe.materials {
            let needle = tint.material_match.to_ascii_lowercase();
            for (name, handle) in &gltf.named_materials {
                if name.to_ascii_lowercase().contains(&needle) {
                    if let Some(material) = materials.get_mut(handle) {
                        material.base_color =
                            Color::rgb(tint.color[0], tint.color[1], tint.color[2]);
                    }
                }
            }
        }
    }
}

/// Applies visibility rules to every mesh node under `root`.
///
/// The walk covers the whole spawned scene, so a rule matches a node anywhere in
/// the hierarchy (e.g. the hair mesh under the rig node).
pub fn apply_mesh_visibility(
    rules: &[(String, bool)],
    root: Entity,
    children: &Query<&Children>,
    names: &Query<&Name>,
    visibilities: &mut Query<&mut Visibility>,
) {
    if rules.is_empty() {
        return;
    }
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok(name) = names.get(entity) {
            let lower = name.as_str().to_ascii_lowercase();
            for (needle, visible) in rules {
                if lower.contains(&needle.to_ascii_lowercase()) {
                    if let Ok(mut visibility) = visibilities.get_mut(entity) {
                        *visibility = if *visible {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                    }
                    break;
                }
            }
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter().copied());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_loads_recipes_for_every_category() {
        let catalog = test_catalog();
        for id in CATEGORY_IDS {
            let options = match id {
                "body_type" => &["Slim", "Average", "Athletic", "Heavy", "Tall", "Petite"][..],
                "skin" => &["Fair", "Light", "Medium", "Olive", "Tan", "Brown", "Deep"][..],
                "hair" => &["Bald", "Black", "Brown", "Blonde", "Red", "Grey"][..],
                "eyes" => &["Blue", "Green", "Hazel", "Brown", "Grey", "Amber"][..],
                "clothes" => &["Casual", "Formal", "Athletic", "Work", "Punk", "Preppy"][..],
                "shoes" => &["Black", "Brown", "White", "Grey", "Tan"][..],
                // `features` has no recipes yet (needs glasses/beard meshes).
                _ => &[][..],
            };
            for option in options {
                assert!(
                    catalog.recipe(id, option).is_some(),
                    "missing recipe for {id}/{option}"
                );
            }
        }
    }

    #[test]
    fn unknown_options_are_no_ops() {
        let catalog = test_catalog();
        assert!(catalog.recipe("skin", "NotASkinTone").is_none());
        assert!(catalog.recipe("nope", "nope").is_none());
    }

    #[test]
    fn bald_hides_the_hair_mesh() {
        let catalog = test_catalog();
        let mut appearance = Appearance::default();
        appearance.set_value("hair", "Bald");
        let rules = customization_mesh_rules(&appearance, &catalog);
        assert_eq!(rules, vec![("short".to_string(), false)]);
    }

    #[test]
    fn body_type_and_height_compose_the_scale() {
        let catalog = test_catalog();
        let mut appearance = Appearance::default();
        appearance.set_value("body_type", "Tall");
        appearance.height = 1.2;
        let scale = customization_scale(&appearance, &catalog);
        assert!((scale.y - 1.15 * 1.2).abs() < 1e-5);
    }
}
