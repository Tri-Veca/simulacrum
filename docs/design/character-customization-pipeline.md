# Character Customization Pipeline

How the creator (and the in-game player) turns appearance choices into a
rendered character, and what content is still needed to unlock style swapping.

## The two halves

The pipeline is deliberately split between **option lists** and **rendering
recipes**, both data-driven (ADR 0003):

| Concern | Data | Code |
| --- | --- | --- |
| Option lists the creator shows | `data/appearance/appearance.json` | `characters/appearance.rs` |
| How each option renders | `data/appearance/customization.json` | `presentation/customization.rs` |

`Appearance` (on `CharacterConfig`) stores the chosen option **labels**. The
presentation layer resolves each label through `CustomizationCatalog` to a
`CustomizationRecipe`, which is applied to the shared humanoid model.

## A recipe

```json
"skin": {
  "Deep": { "materials": [{ "match": "body", "color": [0.35, 0.24, 0.18] }] }
}
```

A recipe can combine three effects:

- **`materials`** — tint every material whose name contains `match` by
  multiplying `base_color`. `match` is a case-insensitive **substring**, so
  `"body"` matches both `Human.body` (Blender export) and `Human.body.001`
  (the retargeted export) without two entries.
- **`meshes`** — set a mesh node visible/hidden by name substring. `"Bald"`
  hides the `"short"` hair mesh.
- **`scale`** — a whole-model scale (body types); multiplied by
  `Appearance.height` on Y.

An option with no recipe is a safe no-op, so adding a new option to
`appearance.json` without a recipe never panics — it just doesn't change the
render yet.

## The shared model

Every character is the MakeHuman hm08 body (`assets/characters/basic_human_2*.glb`,
CC0 — see `assets/characters/CREDITS.md`). The mesh/material names the recipes
match today:

| Slot | Material | Mesh node |
| --- | --- | --- |
| Skin | `Human.body` / `Human.body.001` | `base` |
| Eyes | `Human.high-poly` | `high-poly` |
| Hair | `Human.short01` | `short01` |
| Clothes | `Human.male_casualsuit06` | `male_casualsuit06` |
| Shoes | `Human.shoes02` | `shoes02` |

The player model (`basic_human_2_t_pose_anims.glb`) additionally carries seven
retargeted Mixamo clips; the creator preview uses the non-T-pose
`basic_human_2.glb`. Both share one 53-bone rig, which is why animations keep
working regardless of what meshes are shown.

## What works today (colour only)

- Skin tone, eye colour, hair colour, clothes colour, shoe colour (tint).
- Hair **Bald** (hides the hair mesh).
- Body type + height (scale).

## What needs new assets (style swapping)

Style changes require **more meshes on the same rig**. The code already
supports this — `meshes` rules toggle any number of meshes by name — it just
has nothing else to toggle yet.

### What to export (MakeHuman → Blender MPFB)

Export **one** GLB from MakeHuman containing the base body **plus every style
variant**, all bound to the same rig:

- **Hair**: `short01`, `long02`, `ponytail01`, `bob01`, `buzz01`, `afro01`, …
- **Clothes**: `male_casualsuit06`, `t_shirt01`, `jacket01`, `sweater01`, …
- **Shoes**: `shoes02`, `boots01`, `sneakers01`, `loafers01`, …
- **Features**: `glasses01`, `beard01`, `mustache01`, …

Rules:

1. **One rig for everything.** All meshes must bind to the same 53-bone
   skeleton (same joint names/order). Then the retargeted Mixamo clips drive
   every style with no extra work.
2. **T-pose.** Export in T-pose and re-run the same retargeting
   (mesh2motion.org) that produced `basic_human_2_t_pose_anims.glb`, so the
   animation clips target the new file's bones.
3. **Clear mesh/material names.** Name each part uniquely (e.g.
   `Human.long02`); the recipes match by substring, so unique suffixes are what
   make "show long, hide short" unambiguous.
4. **Diffuse textures** with alpha for hair/beard cut-outs (as now).

### After the new GLB lands

This is a **data-only change**, no code:

1. Drop the new file in `assets/characters/`.
2. Add style options to `data/appearance/appearance.json` (e.g. hair: `"Long"`,
   `"Ponytail"`).
3. Add their recipes to `data/appearance/customization.json` (e.g. `"Long"` →
   hide `"short"`, show `"long"`, tint `"long"`).
4. Point `PREVIEW_MODEL_PATH` / `PLAYER_MODEL_PATH` at the new file.

## Known limitations

- **Multiplicative tinting cannot lighten.** The baked skin/hair/clothes
  textures are multiplied by the tint, so "Blonde" hair over a dark-brown hair
  texture comes out mid-brown, not blonde. Proper light hair / light skin needs
  lighter base textures (or a colour that also drives a shader to desaturate).
- **Eye colour tints the whole eye texture**, including the sclera. The current
  eye texture is a baked brown eye; a clean blue/green eye needs per-eye
  textures (or a separate iris material).
- **Body shape is whole-model scale**, not per-bone. The mesh has 0 morph
  targets, so finer builds (broad shoulders, waist) would need a
  morph-capable export or bone-scale recipes (a future `bone_scales` recipe
  field).

## Files

- `src/presentation/customization.rs` — `CustomizationCatalog`, recipes, apply
  helpers.
- `src/presentation/preview.rs` — `sync_preview_model` applies the catalog to
  the creator preview.
- `src/presentation/world/spawning.rs` — `apply_player_appearance` applies the
  catalog to the in-game player.
- `data/appearance/customization.json` — the recipes.
- `data/appearance/appearance.json` — the option lists.
