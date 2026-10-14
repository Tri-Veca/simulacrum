# Character assets — credits & licences

## `base_human.glb` (MakeHuman hm08 body; current preview base)

- **Source:** MakeHuman **hm08** base mesh, generated with **MPFB2** in Blender
  (Blender glTF I/O v4.2.83) and exported by the project author.
- **Licence:** **CC0 1.0 (public domain).** MakeHuman core assets are CC0 — free
  for commercial and personal use, no attribution required.
- **Contents:** the body mesh with a 2048² baked skin **texture** embedded, **UVs**,
  and a **137-joint MakeHuman rig** (`Human.rig_export_copy`; full torso/limbs/fingers,
  `eye.L`/`eye.R`, jaw and face bones). **No morph targets** and **no separate eyes,
  hair, or clothing meshes** in this export. Node names use the exporter's
  `*_export_copy` suffix; the preview only hides such a node when a matching
  original sibling exists.

## `Casual_Male.glb` (previous preview base)

- **Source:** Quaternius, *Ultimate Animated Characters* pack.
- **Downloaded from:** `<https://cdn.cinevva.com/assets/packs/quaternius/ultimate-animated-characters/Casual_Male.glb>`
  (Cinevva's free CC0 3D asset library). `Casual_Female.glb` from the same pack
  is also included for a future gender/base option.
- **Author:** Quaternius — <https://quaternius.com>
- **Licence:** **CC0 1.0 (public domain).** Free for commercial and personal use;
  no attribution required. Credit is given here voluntarily.
- **File:** glTF 2.0 binary (`.glb`), ~1.7 MiB, both mesh and materials in one
  file (no external images).

### What's inside

- **Rig:** skinned humanoid, 23 joints, 6 skinned meshes.
- **Materials (separate, so they can be recoloured by the creator):** `Skin`,
  `Shirt`, `Pants`, `Belt`, `Face`, `Hair`.
- **Animations (17):** Idle, Walk, Run, Run_Carry, Walk_Carry, Jump, SitDown,
  StandUp, PickUp, Punch, SwordSlash, Shoot_OneHanded, Roll, RecieveHit,
  Death, Defeat, Victory.
- **Morph targets:** none. Parametric morph-based appearance still needs a mesh
  with blend shapes (e.g. a MakeHuman export); this file drives the preview and
  later animation with its skeleton and material colours.
