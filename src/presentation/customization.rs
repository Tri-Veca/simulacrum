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
//! # Mesh slots (exclusivity)
//!
//! The shared model carries many style variants at once (ten hair meshes, six
//! shoe meshes, …) all skinned to one rig. A recipe's `group` + `show` selects
//! exactly one mesh in a *slot*: every mesh matching the slot's `matches` list is
//! hidden, then the one matching `show` is made visible. Slots also carry a
//! `default`, so unused variants (extra eyebrows, hats) are hidden automatically
//! even though no creator category controls them.
//!
//! Materials are matched by case-insensitive **substring**, so one recipe works
//! across exports whose names differ (`Human.body` vs `Human.body.001`, and the
//! THREE exporter's dot-stripped node names).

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

/// A mutually-exclusive mesh slot: every mesh node whose name contains one of
/// `matches` is hidden except the one selected via a recipe's `show`.
#[derive(Debug, Clone, Deserialize)]
pub struct MeshGroup {
    pub matches: Vec<String>,
    /// Substring of the mesh to show by default; `None` hides the whole slot.
    #[serde(default)]
    pub default: Option<String>,
}

/// The rendering effects of one appearance option.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CustomizationRecipe {
    #[serde(default)]
    pub materials: Vec<MaterialTint>,
    pub scale: Option<[f32; 3]>,
    /// Slot id this option controls (e.g. `"hair"`); the whole slot is hidden
    /// except for `show`.
    pub group: Option<String>,
    /// Substring of the single mesh to show within `group`; `None` = all hidden.
    pub show: Option<String>,
}

/// Resolves an appearance's option labels to rendering recipes and mesh slots.
#[derive(Resource, Debug, Clone, Default)]
pub struct CustomizationCatalog {
    recipes: HashMap<String, HashMap<String, CustomizationRecipe>>,
    groups: HashMap<String, MeshGroup>,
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

/// The raw `customization.json` shape: a `groups` map plus one entry per
/// category (captured by `flatten`).
#[derive(Deserialize)]
struct RawCatalog {
    #[serde(default)]
    groups: HashMap<String, MeshGroup>,
    #[serde(flatten)]
    recipes: HashMap<String, HashMap<String, CustomizationRecipe>>,
}

impl CustomizationCatalog {
    /// Loads the customization recipes from `dir/customization.json`.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, CustomizationDataError> {
        let path = dir.as_ref().join("customization.json");
        let contents = std::fs::read_to_string(&path).map_err(|err| {
            CustomizationDataError(format!("failed to read {}: {err}", path.display()))
        })?;
        let raw: RawCatalog = serde_json::from_str(&contents).map_err(|err| {
            CustomizationDataError(format!("failed to parse customization.json: {err}"))
        })?;
        Ok(Self {
            recipes: raw.recipes,
            groups: raw.groups,
        })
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

/// Case-insensitive substring match without allocating.
fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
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
///
/// Rules are ordered so the "show" of a selected mesh comes after the "hide all"
/// of its slot; [`apply_mesh_visibility`] applies the *last* matching rule, so a
/// selected mesh wins over its slot's blanket hide.
pub fn customization_mesh_rules(
    appearance: &Appearance,
    catalog: &CustomizationCatalog,
) -> Vec<(String, bool)> {
    // Start from each slot's default, then let the chosen options override.
    let mut selected: HashMap<String, Option<String>> = catalog
        .groups
        .iter()
        .map(|(id, group)| (id.clone(), group.default.clone()))
        .collect();
    for category in CATEGORY_IDS {
        let option = appearance.value(category);
        if let Some(recipe) = catalog.recipe(category, option) {
            if let Some(group) = &recipe.group {
                selected.insert(group.clone(), recipe.show.clone());
            }
        }
    }

    let mut rules = Vec::new();
    for (id, group) in &catalog.groups {
        for m in &group.matches {
            rules.push((m.clone(), false));
        }
        if let Some(show) = selected.get(id).cloned().flatten() {
            rules.push((show, true));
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
            for (name, handle) in &gltf.named_materials {
                if contains_ignore_case(name, &tint.material_match) {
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
/// The *last* rule whose substring matches a node wins, so a slot's blanket hide
/// is overridden by its selected mesh's `show`. The walk covers the whole
/// spawned scene, so a rule matches a node anywhere in the hierarchy.
///
/// Returns `(shown, hidden)` counts for diagnostics.
pub fn apply_mesh_visibility(
    rules: &[(String, bool)],
    root: Entity,
    children: &Query<&Children>,
    names: &Query<&Name>,
    visibilities: &mut Query<&mut Visibility>,
) -> (usize, usize) {
    if rules.is_empty() {
        return (0, 0);
    }
    let (mut shown, mut hidden) = (0, 0);
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok(name) = names.get(entity) {
            let mut result: Option<bool> = None;
            for (needle, visible) in rules {
                if contains_ignore_case(name.as_str(), needle) {
                    result = Some(*visible);
                }
            }
            if let Some(visible) = result {
                if let Ok(mut visibility) = visibilities.get_mut(entity) {
                    *visibility = if visible {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    if visible {
                        shown += 1;
                    } else {
                        hidden += 1;
                    }
                }
            }
        }
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter().copied());
        }
    }
    (shown, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_and_slot_is_present() {
        let catalog = test_catalog();
        for id in CATEGORY_IDS {
            // Each creator category has at least one option with a recipe.
            assert!(
                catalog.recipes.contains_key(id),
                "missing recipe table for {id}"
            );
        }
        // The mesh slots needed to keep the shared model from overlapping.
        for slot in ["hair", "clothes", "shoes", "eyebrows", "eyelashes", "hat"] {
            assert!(catalog.groups.contains_key(slot), "missing slot {slot}");
        }
    }

    #[test]
    fn defaults_show_one_mesh_per_slot() {
        let catalog = test_catalog();
        let appearance = Appearance::default();
        let rules = customization_mesh_rules(&appearance, &catalog);

        // Defaults: short01 hair, casualsuit06 clothes, shoes02, one eyebrow set.
        for show in [
            "short01",
            "male_casualsuit06",
            "shoes02",
            "eyebrow001",
            "eyelashes01",
        ] {
            assert!(
                rules.iter().any(|(m, visible)| m == show && *visible),
                "missing show {show}"
            );
        }
        // The hat slot defaults to hidden.
        assert!(rules.iter().any(|(m, visible)| m == "fedora" && !*visible));
    }

    #[test]
    fn bald_hides_all_hair_and_long_selects_long() {
        let catalog = test_catalog();
        let mut appearance = Appearance::default();
        appearance.set_value("hair", "Bald");
        let rules = customization_mesh_rules(&appearance, &catalog);
        // Every hair substring is hidden; none shown.
        for (m, visible) in &rules {
            if ["afro", "bob", "braid", "long", "ponytail", "short"]
                .iter()
                .any(|k| m == k)
            {
                assert!(!*visible, "hair '{m}' should be hidden for Bald");
            }
        }

        let mut long = Appearance::default();
        long.set_value("hair", "Long");
        let rules = customization_mesh_rules(&long, &catalog);
        assert!(rules.iter().any(|(m, v)| m == "long01" && *v));
        assert!(rules.iter().any(|(m, v)| m == "short" && !*v));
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
