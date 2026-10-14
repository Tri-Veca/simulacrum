# Character Creator & Animation

## MakeHuman Character Creator

The player character creator is powered by the MakeHuman base mesh (hm08) via the MPFB2 Blender addon. It generates a single rigged topology with full body and facial morph targets.

In-game, a `bevy_ui_widgets` slider panel maps directly to `MorphWeights` on the shared skinned mesh. Every character is the same GLB, deformed by a `CharacterConfig` struct that stores:

- Morph values
- Clothing / hair IDs
- Personality-derived traits

No separate meshes per body type. Variation is purely parametric.

Because all characters share one skeleton:

- Any animation plays on any body
- Hair and clothing are swappable meshes skinned to the same rig
- Personality stats (posture, expression, gesture) feed into the same morph and animation systems

A character’s visible appearance is a direct function of their behavioral data.

The creator’s output is a single serializable struct — the same struct used for save files, NPC generation, and network sync.

---

## Animation

### Prototype

**Primary source: Quaternius Universal Animation Library (UAL)**

- 120+ CC0 clips (locomotion, combat, emotes, swimming, climbing)
- Built on a universal humanoid rig
- Shipped as GLB and FBX
- Explicitly designed for retargeting onto any humanoid skeleton
- GLB files drop straight into Bevy with no conversion

**Alternatives:**

| Source          | Pros                              | Cons                                      |
|-----------------|-----------------------------------|-------------------------------------------|
| Mixamo          | Larger library, free              | Requires Adobe account, FBX only, manual retargeting to MPFB2/MakeHuman rig |
| Mesh2Motion     | Browser-based, open-source, no account | Smaller CC0 library                      |

### Release Pipeline

The shared-skeleton architecture means you animate one rig and every character inherits the set.

Practical steps:

1. Source or commission clips in Blender (or import from UAL)
2. Retarget to the MakeHuman skeleton once
3. Export as GLB with the animation baked in
4. Load in Bevy via `bevy_gltf_animation`

### Runtime Organization

Because personality stats drive gesture selection at runtime, the animation set is organized as a **verb library**, not a linear sequence:

- idle, walk, run
- point, shrug, nod
- emote variants
- combat / interaction verbs

The system picks and blends clips based on the character’s behavioral state, the same way it selects morph weights.