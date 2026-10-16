# Character Customization Pipeline

How the creator (and the in-game player) turns appearance choices into a
rendered character.

## The two halves

The pipeline is split between **option lists** and **rendering recipes**, both
data-driven (ADR 0003):

| Concern | Data | Code |
| --- | --- | --- |
| Option lists the creator shows | `data/appearance/appearance.json` | `characters/appearance.rs` |
| How each option renders | `data/appearance/customization.json` | `presentation/customization.rs` |

`Appearance` (on `CharacterConfig`) stores the chosen option **labels**. The
presentation layer resolves each label through `CustomizationCatalog` to a
`CustomizationRecipe`, applied to the shared humanoid model. An option with no
recipe is a safe no-op.

## A recipe

```json
"hair": { "Long": { "group": "hair", "show": "long01" } }
```

A recipe combines three effects:

- **`materials`** — tint every material whose name contains `match` by
  multiplying `base_color`. Substring matching means `"body"` hits `Human.body`
  and any `Human.body.001`.
- **`group` + `show`** — mesh-slot exclusivity. `group` names a slot defined
  under `groups` (a list of `matches` substrings + a `default`). Every mesh
  matching the slot's `matches` is hidden, then the one matching `show` is shown.
  `show` omitted = the whole slot is hidden (e.g. Bald).
- **`scale`** — a whole-model scale (body types), multiplied by
  `Appearance.height` on Y.

```json
"groups": {
  "hair":    { "matches": ["afro","bob","braid","long","ponytail","short"], "default": "short01" },
  "clothes": { "matches": ["casualsuit","elegantsuit","worksuit","sportsuit"], "default": "male_casualsuit06" },
  "shoes":   { "matches": ["shoes"], "default": "shoes02" }
}
```

Slots without a creator category (eyebrows, eyelashes, hats) still get a
`default`, so their unused variants are hidden automatically.

## The shared model

One character, every variant in one file:
`assets/characters/Basic_Human_with_items_anims_rsized.glb` (CC0 — see
`assets/characters/CREDITS.md`). It is the MakeHuman hm08 body with **all**
hair/clothes/shoes variants skinned to **one 53-bone rig**, retargeted Mixamo
clips (idle/walk/run/crouch/jump), and 1024²/512² textures (~59 MB). Both the
creator preview and the in-game player use it.

| Slot | Meshes |
| --- | --- |
| Hair | `afro01`, `bob01/02`, `braid01`, `long01`, `ponytail01`, `short01–04` |
| Clothes | `male_casualsuit01–06`, `male_elegantsuit01`, `male_worksuit01` (+ 4 female) |
| Shoes | `shoes01–06` |
| Extras | 12 eyebrows, 4 eyelashes, 2 hats, eyes, teeth, tongue, body |

## How it stays skinned

Because every mesh binds to the *same* skeleton, the animation clips drive all
of them — swapping hair or clothes is purely a `Visibility` toggle, no
re-rigging. `presentation/customization.rs::apply_mesh_visibility` walks the
spawned scene and applies the slot rules (last matching substring wins).

## Changing the model later

Adding a new hair/clothes/shoes variant is a **data-only change**:

1. Export the character again with the new meshes (all on the one rig),
   retarget via mesh2motion.org, cap textures at ≤1024², drop the `.glb` in
   `assets/characters/`.
2. Add the option to `appearance.json` and its recipe to `customization.json`.
3. Point `PREVIEW_MODEL_PATH` / `PLAYER_MODEL_PATH` at the new file.

## Known limitations

- **Multiplicative tinting can't lighten** the baked textures (blonde over
  brown reads mid-brown); lighter hair/skin needs lighter base textures.
- **Eye colour tints the whole eye texture**, sclera included.
- **Body shape is whole-model scale**, not per-bone (0 morph targets).

## Files

- `src/presentation/customization.rs` — `CustomizationCatalog`, recipes, apply
  helpers.
- `src/presentation/preview.rs` — `sync_preview_model` (preview) +
  `attach_preview_animation`.
- `src/presentation/world/spawning.rs` — `apply_player_appearance` (in-game).
- `data/appearance/customization.json` — groups + recipes.
- `data/appearance/appearance.json` — option lists.
