# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/), and versions map to the
milestones in `ROADMAP.md`.

## [Unreleased]

### Added

- **Storylet scaffold design tables** (`data/storylets/scaffold.json`,
  `narrative/scaffold.rs`): the finite lists a quest is rolled from — themes
  (identity crisis, moral ambiguity, power structures, memory & time, grief &
  loss, survival, found family, justice & vengeance, technology & humanity,
  altered reality, obsession), lenses, shapes, curves, beat types, slot types,
  cast roles, and outcomes — loaded and validated at startup.
- **On-disk saving** (`infrastructure/persistence/`): a game directory tree
  (`game_data/` by default, overridable with `SIMULACRUM_DATA_DIR`) with
  `worlds/`, `PlayerCharacters/`, `screenshots/`, `memories/`, and `config/`.
  Each world is a folder of `header.sim`, `player.sim`, `npc.sim`, and
  `region.sim` (pretty JSON, atomic writes). The world auto-saves on leaving
  Play and on app exit, and each created player character is stored under
  `PlayerCharacters/`. Saves carry the player config/character/position, every
  NPC's character/position/story seed, the clock, and the social graph; the
  Worlds screen lists saved headers.
- **Story seeds spawn with the population** (`narrative/storylet.rs`): seeds were
  generated at `PostStartup` before the population existed; they now attach on
  the first frame after spawn, so NPC saves and dialogue carry real wants,
  obstacles, and secrets.
- **World load/restore** (`infrastructure/persistence/`,
  `presentation/ui/worlds.rs`): the Worlds screen's **Open** action now loads a
  saved world and restores its player/NPC characters, positions, story seeds,
  current actions, clock, social graph, and world identity, then enters Play
  without regenerating the population. Saves also carry each character's
  `CurrentAction`.

### Fixed

- **NPC barks are pure first-person speech** (`data/dialogue/barks.json`,
  `infrastructure/llm/provider.rs`): removed third-person narration like
  "{name} admits", "sighs", "mutters", and "stares" from the authored barks, and
  strengthened the LLM system/instruction prompts to forbid action or tone beats.
- **Opening chat with `E` no longer types `e`** (`presentation/ui/dialogue.rs`):
  the keypress that opens the chat is swallowed for one frame via
  `PlayerInput.just_opened`, so it never lands in the text box.
- **Shoe rendering** (`presentation/preview.rs`,
  `presentation/world/spawning.rs`): shoe materials stay opaque and double-sided,
  and each shoe mesh is re-skinned at load by copying the nearest body-foot
  vertex's skin weights, so the shoe deforms with the foot instead of lagging
  behind it and exposing the foot through the upper.
- **In-game player shows every customization asset**
  (`presentation/world/spawning.rs`): `apply_player_appearance` now re-applies
  the mesh visibility every frame (like the creator preview) instead of once, so
  hair/clothes/shoes that spawn after the first pass are hidden correctly.

### Changed

- **Locomotion reverted to the v0.5.0 feel** (`presentation/world/`): removed the
  post-v0.5.0 exhaustion glide/speed scale and the explicit
  presentation-after-simulation ordering, and restored `TURN_SMOOTH` to 14, so
  movement responds immediately again. The save-only serde derive on `Position`
  is kept.

## [0.5.0] — 2026-11-05 — Character Creation & Life Loop
### Added

- **Home (main menu) screen** (`presentation/ui/menu.rs`, art under
  `assets/UI/Screens/Home/`): a light "Animus-like" title screen behind
  `GamePhase::MainMenu`, which is now the launch state. It maps
  `home_screen_bg.png` to the full-window background,
  `simulacrum_logo_home_screen.png` to the title, and `home_screen_button.png`
  to all four slanted buttons (Create World, Worlds, Options, Quit), with a
  generated radial vignette and outlined labels. One `UiScale`
  (`min(w/1920, h/1080)`) scales the 1920×1080 baseline design space to 1080p,
  1440p, and 2160p while the background fills non-16:9 windows. Buttons have
  hover/selected/pressed states plus keyboard and gamepad navigation; **Create
  World** enters the create-world flow, **Quit** exits, and **Options**
  is an inert TODO.
- **Multi-screen menu flow** (`presentation/ui/`): a shared design module
  (`design.rs`) gives every screen the same chrome (near-white background,
  radial vignette, dark heading, slanted buttons) and a `UiScale` of
  `min(w/1920, h/1080)`. New screens: **Worlds** (lists created world instances;
  in-memory until v0.8 persistence), **Create World** (five region slots — the
  town plus four locked "coming soon" slots), and **Game Mode** (Story/Easy/
  Normal/Hard). Flow is now Home → Create World → Mode → Creator → Play; each
  screen spawns on `OnEnter` and despawns on `OnExit`.
- **Rewritten character creator** (`presentation/ui/creator.rs`): two tabs over a
  live 3D preview. **Appearance** cycles Body Type, Skin, Hair, Eyes, Features,
  and Clothes; **Stats** allocates 18 points across the six core stats with a
  name field and a Myers-Briggs **dropdown** (all 16 types from
  `docs/design/myers-briggs-map.md`). Every +/− control is a 30%-scale menu
  button (102×24). Appearance options are data-driven
  (`data/appearance/appearance.json`, `characters/appearance.rs`).
- **Live character preview** (`presentation/preview.rs`): a dedicated camera
  draws the shared MakeHuman mesh (`assets/characters/basic_human_2.glb`, the
  hm08 body — see `assets/characters/CREDITS.md`) on its own render layer into the
  creator's preview rectangle (above the UI via a viewport). Body type and height
  scale the rig; existing skin/clothes/hair materials are recoloured when present.
  The seam for a morph-capable mesh is marked in `sync_preview_model`, where
  `Appearance.morphs` would become `MorphWeights`. Appearance stores the six
  categorical option ids on `Appearance` (`value`/`set_value`).
- **Player is the 3D character** (`presentation/world/spawning.rs`): the player
  entity now renders the shared MakeHuman model
  (`assets/characters/basic_human_2_t_pose_anims.glb`) instead of a capsule; NPCs
  keep capsules. The model's materials are normalised (opaque + back-face culling,
  alpha mask for hair-like cut-outs), it faces away from the follow camera by
  default, and movement stays authoritative in the simulation. Third-person WASD
  control and the follow camera are unchanged.
- **Retargeted player animations** (`presentation/world/spawning.rs`): the player
  model carries Mixamo clips retargeted onto the hm08 rig, and an `AnimationPlayer`
  on the named rig node plays the locomotion set — idle, walk, run, crouch, and
  jump — selected by keyword and driven from the player's motion state, so the
  character visibly moves instead of skating.
- **Fixed:** the character creator's buttons did nothing — they carried a
  `CreatorAction` component while the systems queried an unused `CreatorButton`
  wrapper. The systems now read `CreatorAction` directly (regression test added),
  so the tabs, stat +/−, Myers-Briggs dropdown, and **Begin Life** all respond.
- **Starting conditions affect the spawn** (`simulation/state.rs`,
  `data/regions/regions.json`): each condition carries an optional starting
  `career` value, applied to the player's background on spawn, so an employed
  downtown start and a between-jobs trailer-park start genuinely differ.
- **Single serializable `CharacterConfig`** (`characters/creation.rs`): the one
  struct the creator produces, that saves will store, and that spawns the player.
  It validates the point budget and stat caps with clear errors. The six core
  stats and Myers-Briggs types are now serde-serializable, and `Appearance`
  carries a forward-compatible `morphs` vector for the shared skinned mesh.
- **Region registry** (`simulation/region.rs`, `data/regions/regions.json`):
  data-driven regions with a spawn point and starting conditions, loaded and
  validated at startup with a fatal error on failure (ADR 0003). The town is the
  only region in v0.5; v0.6 adds the rest.
- **Game phase** (`simulation/state.rs`): the world now starts in
  `GamePhase::CharacterCreation` and only spawns the population on
  `OnEnter(GamePhase::Playing)`. Presentation emits a `PlayerConfirmed` request;
  the simulation validates the config, stores `PlayerCreation`, and changes the
  phase — preserving the simulation boundary (ADR 0001). The player spawns at
  their chosen region/condition spawn point.
- **Player controller** (`presentation/world/movement.rs`): a third-person
  camera orbits and follows the player; WASD sends `PlayerMoveIntent` events and
  the simulation applies them to the authoritative `Position`
  (`simulation/movement.rs`), with sprint and a pause guard. `F3` toggles the
  original free-fly debug camera. The player's bean turns to face travel.
- **Smoke coverage**: headless tests prove that confirming a config starts the
  world with that player, and that player input moves only the player and
  respects the paused clock.
- **Data-driven customization pipeline** (`presentation/customization.rs`,
  `data/appearance/customization.json`, `docs/design/character-customization-pipeline.md`):
  appearance options resolve through a `CustomizationCatalog` to rendering
  recipes (material tints, body scale, and mesh-slot exclusivity), applied to
  both the creator preview (`sync_preview_model`) and the in-game player
  (`apply_player_appearance`). Materials/meshes are matched by case-insensitive
  substring, so recipes survive export renaming. Style categories now swap
  meshes instead of just recolouring: **Hair** (Bald/Short/Bob/Long/Ponytail/
  Braid/Afro), a new **Hair Colour** category, **Clothes** (Casual/Smart/Formal/
  Work/Sport), and **Shoes** (six styles). The character model is now
  `Basic_Human_with_items_anims_rsized.glb` — one 53-bone rig carrying every
  hair/clothes/shoes variant as separate meshes, with 1024² textures (59 MB),
  so style swaps are pure mesh visibility with no re-rigging. The preview now
  plays the Idle clip (arms relax from the T-pose rest). Previously the preview
  recoloured material names (`Skin`, `Shirt`) that don't exist in the GLB — a
  silent no-op.
- **Polished in-game HUD** (`presentation/ui/game_hud/`, `assets/shaders/hud_*.wgsl`):
  clock, health bar, six need icons, inventory panel with a 5×3 slot grid and
  money, and a world-anchored stamina ring, spawned on `Playing` and despawned on
  exit. Bevy 0.12 has no built-in gradients, box shadows, or border radius, so
  four small `UiMaterial` WGSL shaders supply them (panel gradient/radius/border,
  circle/ring/conic, vertical gradient, soft shadow). Layout is baseline pixels
  with `UiScale`, verified at 1080p/1440p/4K: panel 654×1032 at (1242, 24), health
  340×36 at (32, 98), need icons at x 32/142/252/362/472/582, y 950, slot grid
  580×340. `PlayerStats` mirrors health and the joy/career/stress/social needs
  from the player's `Character`; stamina (sprint-driven) and money are
  presentation-owned for now. Fonts remain placeholders until the authored
  Roboto Slab / Inter / Bebas Neue are supplied. The six
  need icons now use the supplied PNGs (white copies generated from the black
  originals); the need icons and inventory panel are 30% smaller; the inventory
  starts **closed** on world load and its shadow hides with it; and a **DEV**
  button toggles a dev mode that reveals the bean/tick/voice overlay (plus the
  selected bean's name/mood/goal/tier), the narrative event log, and the harness
  indicator — repositioned top-centre and bottom-centre so they clear the HUD.
  The fullscreen button now uses the supplied fullscreen icon; the inventory
  panel is 10% larger; the need icons use a thicker ring hugging a smaller
  circle (glyph size unchanged) with a tighter gap; and the health bar and
  clock text are smaller. The bundled font is a 95-glyph subset that lacks
  `-` (U+2212), `▼` (U+25BC), and `·` (U+00B7), so every menu label now uses
  ASCII equivalents (`-`, `v`) instead of rendering tofu boxes. The need-icon
  outer rings are 10% larger (glyphs unchanged and safely inside); the health
  bar and clock are smaller again; stamina and energy are now distinct (energy is
  the larger reserve, drains/refills slower, and the energy icon reads it while
  the ring reads stamina); stamina regen is 30% slower; the player stops moving
  when exhausted; the stamina ring only appears after stamina is first spent; and
  the player is raised slightly so the shoes clear the floor. Further polish:
  the money-style outline/shadow now applies to the title, slot numbers, DEV
  label, and fullscreen overlay; the panel gradient is 15% darker and 15% more
  transparent; the fullscreen button has a vertical gradient and a larger glyph;
  the need-icon rings are 15% bigger again; and the stamina ring is 50% smaller.
  `Esc` closes the inventory (or fullscreen) and otherwise opens a pause menu
  (dark overlay + slanted Return/Menu/Quit buttons) that pauses the clock and
  stops movement. Pausing now freezes in-world time too (stamina/energy and the
  player animation). The static Talk button is gone: a contextual **Talk**
  prompt (with the `E` key cap) appears next to the selected NPC, and `E` opens
  the chat. Interest tiers (Seed/Teaser/…) are no longer shown on nameplates —
  they only appear in dev mode — and hovering/selecting an NPC highlights it
  with a ground ring and a tinted nameplate. The DEV button is now a circular
  wrench button matching the fullscreen button, and `H` toggles a controls panel
  built from the Kenney input-prompt art (WASD, Shift, RMB, E, I, Esc, H). The
  follow camera is a close, wide third-person view (3.5 units back, 65° FOV,
  lower pitch) that follows the player directly with immediate mouse look, so it
  never lags or pulls back. The character turns smoothly toward its movement
  direction instead of snapping. The selected-NPC stats panel is centred and only
  appears in dev mode.

### Fixed

- **Nameplates now sit above NPC beans and stay put** (`presentation/ui/character.rs`):
  `world_to_viewport` returns logical window pixels while UI positions are
  `UiScale`-scaled, so the labels were offset and drifted as the camera moved. The
  position is now divided by `UiScale`, anchored to the top of the bean (its head),
  and horizontally centred.
- **Player no longer sinks into the ground** (`presentation/world/spawning.rs`): the
  model is raised by a small `PLAYER_Y_OFFSET` (0.08 world units) so the shoes
  clear the floor.
- **Speech bubble stays above the speaker** (`presentation/ui/dialogue.rs`): the
  `SpeechBubble` placement anchored to the bean's centre and ignored `UiScale`,
  so it sat at chest height and drifted as the camera moved. It now anchors to
  the top of the head, divides by `UiScale`, and centres horizontally — locked
  to the speaker like the nameplates.
- **No duplicate population on re-entering Play** (`simulation/state.rs`,
  `presentation/ui/character.rs`): leaving `Playing` now despawns the character
  population and nameplates and clears the selection, so pause → Menu → play
  again no longer spawns a second set of characters (which caused "ghost" copies
  of the player/NPCs and mismatched talk targets).
- **HUD keys are ignored while typing** (`presentation/ui/game_hud`): `I`, `H`,
  and `Esc` no longer open the inventory / controls / pause menu while the chat
  input is active.
- **Movement/animation lag** (`presentation/world/`): the camera, player model,
  and bean visuals now run explicitly after the simulation's movement (and the
  controller after the camera), so they use the current frame's position/yaw
  instead of a stale one. The per-frame appearance walk runs once, material/mesh
  matching is allocation-free, and the locomotion clip is only re-picked when the
  state changes. Turning is faster (`TURN_SMOOTH` 14 → 24).
- **Spawn T-pose, jittery animation, and phantom auto-run**
  (`presentation/world/spawning.rs`, `movement.rs`): the animation now starts on
  the idle clip the moment it is attached (instead of an arbitrary first clip
  that could be a walk/run), the model stays hidden until that clip is ready, and
  the attach retries until the scene has fully spawned. The locomotion state
  cache only records a state after a player was actually driven — previously the
  cache was set on the frame the `AnimationPlayer` was still deferred, so the
  model could get stuck playing a random clip. Releasing the movement keys also
  cancels the exhaustion glide immediately, so the player never keeps moving on
  their own.

### Changed

- **Vibrant need-icon rings** (`presentation/ui/game_hud/mod.rs`): the six
  secondary need icons now use saturated hues (amber, azure, violet, cyan, red,
  lime) so their rings pop like the health bar and the inventory money text; the
  energy progress arc is a bright lime fill over a dimmed track.
- **Darker, more translucent HUD** (`presentation/ui/game_hud`): the inventory
  panel, DEV/fullscreen buttons, and need icons now use a dark translucent
  treatment matching the controls panel, and the need-icon rings are 1px thicker.
- **Smooth stop when stamina runs out** (`presentation/world/movement.rs`,
  `simulation/movement.rs`): the move intent carries a 0–1 speed scale, and the
  controller eases the player to a stop over ~0.9 s from the speed they were
  already at (a sprint keeps sprint speed while fast, then drops through walk to
  idle) instead of snapping to a halt.

### Notes

- The shared mesh is the MakeHuman hm08 body
  (`assets/characters/Basic_Human_with_items_anims_rsized.glb`; see
  `assets/characters/CREDITS.md`). It carries retargeted Mixamo clips plus every
  hair/clothes/shoes variant on one rig. Driving `MorphWeights` from
  `Appearance.morphs` (the `sync_preview_model` seam) is the next step for
  body-shape customisation beyond whole-model scale.
- Permadeath and the rebirth life loop are **deferred** to a later increment; no
  death or life-loop systems exist yet.
- Hard mode rolls random stats but does not yet force a homeless/unemployed
  starting condition; the player still picks region + condition.
- The home-screen art is rendered at its native resolution with linear
  filtering. Bevy 0.12 does not generate mipmaps for loaded images, so the
  background/title/buttons rely on linear minification only; the button art
  (339×80) is drawn into a 340×80 slot (a sub-pixel stretch).
- `examples/menu_screenshots.rs` is a dev-only utility for capturing a chosen
  screen at a chosen resolution (`... <out.png> [w] [h] [phase]`), used to verify
  the 1080p/1440p/2160p scaling.
- Screen headings use Bevy's default font: the project ships no serif TTF yet, so
  the "dark serif title" of the home logo is not yet matched by the other screens.
- The Worlds list is in-memory; there is not yet a path back to the main menu from
  Play, so created worlds only appear on a later visit to Worlds.

### Status: complete

v0.5 is complete as of 2026-11-05. Character creation, the multi-screen menu, the
creator with live preview, the animated in-game player, the data-driven
customization pipeline, and the polished HUD are working. Permadeath and the
rebirth life loop are deferred to a later increment (tracked for v0.6+).

Re-released 2026-11-09 with post-release movement/animation fixes and the vibrant
need-icon rings.

## [0.4.0] — 2026-10-13 — Dialogue & LLM Voice
### Added

- **Rural American town greybox** (`presentation/world/spawning.rs`): the
  prototype room is replaced by an open town on a 240×240 plane — a road grid
  (Main Street, Center/West/East Streets, Trailer Park Lane, North Road, a west
  approach, and a warehouse spur), a grade-crossing railroad with gate posts,
  a commercial strip (bar, barbershop, ice cream shop, small gym, and a gas
  station with canopy and pump islands), a trailer park (single and double
  wides), an industrial warehouse, and scattered greybox trees. Beans now gather
  on the field south of Main Street. Pure presentation — no simulation state
  changes.
- **Location-driven pathing & location spawning**:
  - Town locations are data-driven content (`data/locations/town.json`,
    `simulation/location.rs`): each has a name, keyword aliases, a spawn point,
    and a walk target. A load failure is fatal with a clear error (ADR 0003).
  - NPCs spawn placed at town locations (`simulation/state.rs`), spread across
    the bar, barbershop, ice cream shop, gym, gas station, warehouse, and the
    trailer park; the player starts on Main Street.
  - Authoritative `Position` + `WalkTarget` components and a movement system
    (`simulation/movement.rs`): `PathToLocation` events start a walk, positions
    advance toward the target each frame (paused with the sim clock), and a
    `LocationArrived` event fires on completion. Position is owned by the sim;
    presentation mirrors it onto the beans (`presentation/world/spawning.rs`).
  - **Dialog-prompted pathing** (`dialogue/location.rs`): when the player's
    message names a location and the character's reply agrees ("Sure, let's
    go"), or a character's own reply invites a trip ("Let's grab some ice
    cream!"), the dialogue layer emits a `PathToLocation` request. The LLM stays
    voice-only — agreement/intent is parsed deterministically from its words.
  - **Session-log observability**: the per-session log now records spawn
    placement (`spawned id=4 Tovi at the Gym (…, …)` via nearest-spawn
    labeling), every triggered walk (`walk Tovi -> the Ice Cream Shop`), and
    arrivals (`arrived id=3 at the Bar`), so "who was already where" and
    whether pathing fired can be answered from the log instead of memory.

- **Dialogue harness v1.0** (`docs/systems/dialogue-harness.md`): voice-only
  prompt contract with a Prime Directive, tier-scaled context, character-kind
  branching, tone mapping, windowed conversation memory, and breath-sized
  output constraints.
- **Breath-sized speech model**: responses are split into bubbles (~20–60 chars,
  hard cap 80, 1 line per beat) and reveal one bubble at a time with natural
  pauses (sentence 0.4s, clause 0.25s, thought-shift 0.7s, between-bubble 0.6s).
- **Tier ladder**: Seed/Teaser/Thread/Arc budgets (80/140/220/320 chars) and
  turn caps (1/2/3/4); caricatures always stay shallow and capped at 80.
- **Windowed conversations** (`dialogue/conversation.rs`): clicking the same
  bean continues a short conversation (recent beats fed back as memory); a depth
  change or clicking elsewhere starts a fresh window; no cross-session
  persistence yet.
- Extended `BarkRequest` (depth, speaker kind, tone register, turn position,
  memory beats) and `BarkResponse` (bubbles); tier-aware prompt dispatch in
  `provider.rs` for `(depth × kind × trigger × tone)` across the `BarkProvider`
  trait.
- Dev hotkeys (debug builds): `F4` placement, `F5` depth override,
  `F6` kind override, `F7` sends a `TierChanged` bark for the selected bean.
- Local LLM sidecar (`SidecarProvider`): spawns llama.cpp `llama-server`,
  health-checks it, requests completions over localhost on a worker thread
  (inference never blocks a frame), with authored-bark fallback and child
  cleanup on exit. `ModelConfig` env overrides
  (`SIMULACRUM_LLM_MODE/_LLAMA_SERVER/_LLM_MODEL/_LLM_PORT/_LLM_CHAT`).
- Packaging decision (Phi-4-mini bundled, Qwen3.5-4B optional DLC) captured in
  ADR 0004.
- **Player conversation input**: select a bean, click **Talk**, and type a
  message (Enter or Send). Messages feed a windowed, player-driven conversation
  whose depth escalates with turns; the character replies and then waits
  (autonomy — it does not keep talking on its own). Esc closes the field.
- Subtitles now hold ~10s, or dismiss on left-click.
- Built-in session logging to `logs/session-<UTC timestamp>.log` — one file per
  run (never overwritten), with `bark [Depth] Name: [...]` lines. Retains the
  newest 20 sessions and prunes older ones; `logs/` is gitignored.
- **Stub:** `suggest_player_replies` — future 4 contextually generated reply
  options (needs the player creator); returns empty for now.
- **Model upgrade for testing:** default voice is now **Qwen2.5-7B-Instruct**
  (Apache 2.0) running on the GPU through the CUDA `llama-server` build
  (`-ngl 99`). Switched the sidecar to the OpenAI-style chat endpoint with
  `--jinja` and a split system/user prompt; Qwen3-8B was evaluated but rejected
  (thinking-mode CoT leaked into speech), and this fixed Phi-4-mini's prompt
  echo and narration leakage. Phi-4-mini remains available as the CPU/offline
  fallback baseline.
- **Single trait source of truth** (`data/personalities/traits.json`,
  `characters/traits.rs`): the untagged mood/goal/secret arrays, their display
  labels, and the dialogue-harness tone mapping now live in **one authored file**
  read by every layer. `CharacterTraits` loads and validates it at startup
  (every `Mood`/`Goal` variant must be present; ids are the parsing keys, so
  `data/characters/caricatures.json` needed no changes), and obsolete hard-coded
  arrays/parsers/tones were removed from `characters/generation.rs` and
  `dialogue/context.rs`. Story secrets moved out of `data/storylets/seeds.json`;
  wants and obstacles stay there. Random mood/goal/secret selection now draws
  from the loaded tables (ADR 0003).
- **Trait set & story-pool update** (content pass): moods are now
  Playful/Brooding/Sad/Anxious/Content/Joyful/Aggressive (`Serious` removed,
  `Anxious` added); goals expand from 4 to 10 — `Revenge`, `Fame`, `Escape`,
  `Belonging`, `Redemption`, `Curiosity`, `Survival`, `Protection`, `Legacy`,
  `Love`. Wants (14) and obstacles (13) were rewritten in
  `data/storylets/seeds.json`; secrets (12) in `data/personalities/traits.json`.
  `Mood::from_key`/`Goal::from_key` and the `MOOD_KEYS`/`GOAL_KEYS` validation
  tables follow the new sets, `situation.rs` mood weights gained `Anxious`, and
  `data/characters/caricatures.json` mood/goal references were remapped to valid
  values so startup validation still passes (ADR 0003).
- **Name pools are realistic**, swapped for a small-town American feel
  (`data/characters/names.json`): 50 common given names and 50 common surnames
  replace the placeholder fantasy names.

### Fixed

- Harness Prime Directive now forbids fragments: "Complete thoughts only. No
  sentence fragments. Never end a bubble mid-thought."
- The on-screen narrative event log — the pane that prints interest-tier changes
  like `Tovi: Seed -> Teaser` — moved from the bottom-left to the bottom-right
  corner of the screen so the tier text no longer collides with the character
  panel.
- Talk button dropped ~14px lower in the chat column so it clears the dialogue
  bar and reads as part of the input area.
- **Beans only name people who are actually spawned.** Removed the latent
  (unspawned-resident) story-link machinery that fabricated offscreen names for
  gossip (`Storylet::latent_links`, `LATENT_ID_BASE`, `pick_latent_link`).
  Story seeds now link only to live population ids, `BarkFacts.links` feeds the
  LLM spawned names only, and the `signal_unspawned_mentions` interest hook was
  deleted. No character can reference a person who is not in the world.
- **NPCs address the player as `[Player Character]`.** When a story link or
  conversation resolves to the player, their generated placeholder name is
  replaced with `[Player Character]` (`PLAYER_REFERENCE` in `dialogue.rs`), so
  beans never call the player by a random (possibly duplicate) NPC-sourced name.
  Tied to the player creator — when that lands, the real chosen name replaces
  the placeholder.
- Bubble splitter merges fragments shorter than 30 chars into an adjacent
  bubble, so short riddle answers and emotional beats are not orphaned.
- Sanitizer inserts a space where an uppercase letter is glued to a lowercase
  letter (`swappingPrincipal` → `swapping Principal`).
- Conversation depth is now monotonic: once a window reaches Arc it stays there
  even if interest decays mid-conversation.
- A response's first bubble can no longer exceed the tier character budget.
- Sanitizer drops characters outside Latin-1 (multilingual model bleed, e.g.
  CJK mid-bubble), keeping only em/en dashes, ellipses, and curly quotes.
- Harness Prime Directive now sets pause punctuation: use em-dashes or ellipses,
  never isolated periods between words (`I. don't. cook.`).
- Conversation windows decouple identity from depth: a tier promotion updates
  the window in place so history and turn counts survive (Teaser words are
  remembered at Arc); only an explicit reset starts a fresh window.
- Memory feed is turn-based and capped at the tier turn cap (Seed 1 → Arc 4);
  `conversation_memory_beats` raised to 6 so a multi-bubble reply cannot crowd
  out earlier turns.
- Gossip about an unspawned story link now emits a `0.3` interest signal; the
  director treats it like any other interest and can elevate the latent
  resident toward spawning.

### Notes

- TTS/audio and the 4-option reply generator are stubs for a later increment.
- Default `Auto` mode now uses the sidecar + Qwen2.5-7B on GPU when present,
  else falls back through Phi-4-mini to authored barks.
- Published on GitHub (private): `https://github.com/Tri-Veca/simulacrum`. The
  initial commit carries all work through v0.4; `models/` and `target/` are
  gitignored, and the repo is dual-licensed MIT/Apache-2.0.

### Status: complete

v0.4 is complete as of 2026-10-13. The dialogue harness, player chat,
breath-sized speech, GPU model (Qwen2.5-7B), and session logging are working and
verified. Three follow-up ideas were proposed during the milestone and remain
**not started**, tracked for a later polish pass rather than blocking v0.5:
(1) a short-sentence preference rule to reduce staccato fragments, (2) monotonic
depth (once Arc, stays Arc), and (3) cross-character "world memory" so the town
gossips on its own. See `docs/systems/dialogue-harness.md`,
`docs/systems/dialogue.md`, and `docs/decisions/0004-llm-model-choice.md`.

Story seeds link only to **spawned** characters, so beans name only people who
actually exist in the world this version (see **Fixed**). A future version can
reintroduce latent residents by adding a spawn path when a named-out-of-world
link warrants it (the `InterestSignal` plumbing remains for that).

New observations from the 2026-10-10 pathing session:

- **Duplicate names observed live:** the player (id 0) and an NPC (id 5) were
  both generated as *Wren Rook*. Names come from the shared pools in
  `data/characters/names.json` with no collision guard. Worth deciding: dedupe
  at generation, allow duplicates for realism, or keep as-is. Not yet actioned.
- **Moods / secrets / goals now have one source of truth.** This observation is
  resolved: the full sets, labels, parsing keys, and tone mapping moved into a
  single authored file (`data/personalities/traits.json`, see **Added** above),
  and every layer reads it through `CharacterTraits`. The typed `Mood`/`Goal`
  enums remain the authoritative-state contract; a data edit is now a content
  change, not a code change (ADR 0003). Residual: presentation still renders
  mood/goal via their Rust `Debug` names rather than the authored `label`s —
  worth plumbing the labels through for human-facing panels later.

### Verified

- `cargo check` clean; 90 unit tests pass; `cargo build` succeeds and the app
  launches without panic.
- Live session with Qwen2.5-7B + chat endpoint produced clean, in-character,
  empathetic replies to player messages with no thinking tokens, no narration,
  and no meta leakage.

## [v0.3.0] — 2026-10-05 — Narrative

### Added

- Narrative story seeds (`src/narrative/storylet.rs`): every character gets a
  want / obstacle / secret plus links to other characters, generated from
  `data/storylets/seeds.json` (validated with a clear error, no fallback).
- Interest system (`interest.rs`): Seed → Teaser → Thread → FullArc tiers with
  hysteresis, driven by player familiarity and simulation story pressure, spread
  along story links, and decayed over simulation ticks.
- Situation assessment (`situation.rs`): converts stress, joy, and mood into a
  0–1 story-pressure score that feeds interest.
- Director (`director.rs`): caps the number of active threads, opens new threads
  by interest, and resolves dropped threads offscreen.
- Presentation: an on-screen event log plus world-anchored nameplates above
  every bean (name + interest tier), and left-click selection of a bean via
  screen-space picking.
- A selected-character panel showing core stats, background systems,
  mood/goal/MBTI, interest, and the character's story seed.
- `simulation::relationships::connections` accessor for the social graph.

### Notes

- Narrative reads simulation state and owns only its own interest/director
  bookkeeping; it never mutates authoritative state.
- No dialogue or LLM work yet (that is v0.4).

### Verified

- `cargo check` clean; 26 unit tests pass; `cargo build` succeeds; the app runs
  and narrative events fire (Seed → Teaser, then Thread).

## [v0.2.0] — 2026-10-05 — Character & Simulation Core

### Added

- Character data model in `src/characters/`: six locked core stats, Health,
  background systems (Joy/Career/Stress/Relationships), Life Tier (S–F ±),
  Mood/Goal enums, and a Myers-Briggs personality type.
- Data-driven generation content under `data/characters/`: profile ranges and
  the caricature ratio (`generation.json`), first/last name pools (`names.json`),
  and five caricature templates (`caricatures.json`). Content is parsed with
  serde, validated, and loaded at startup — a load failure is a clear error with
  no hard-coded fallback (ADR 0003).
- Rule-based character generation (`generation.rs`): a balanced player, nuanced
  NPCs, and 25% shallow caricatures built from data templates. Names are
  assembled from the loaded name pools; no individual character is hard-coded.
- Authoritative simulation: a `GameTime` tick clock, a needs drift loop, a
  pairwise relationship graph with decay, and a rule-based action system
  (Rest/Work/Exercise/Socialize) that resolves into needs and affinity changes.
- The simulation now spawns the character population; presentation attaches
  capsule visuals to those entities, and the debug HUD reports beans + tick.

### Notes

- All relationship and action effects stay inside `src/simulation/`.
- Needs formulas, action effects, and relationship rules deliberately remain in
  code; only generation content is data-driven for now.

### Verified

- `cargo check` clean; 19 unit tests pass; `cargo build` succeeds; the app runs
  without panicking.

## [v0.1.0] — 2026-10-05 — Greybox Foundation

### Added

- Full module structure from `docs/CODEBASE_SCAFFOLDING.md`: `simulation`,
  `characters`, `narrative`, `dialogue`, `infrastructure`, and `presentation`,
  with `main.rs` / `lib.rs` / `app.rs` entry chain and correct `mod.rs`
  declarations.
- Greybox scene: flat ground, four box walls, and eight random capsule "bean"
  characters.
- Free third-person camera (WASD + Space/Ctrl, Shift to sprint, hold right mouse
  to look).
- Debug overlay showing the live bean count.
- `data/`, `assets/`, and `tests/` directory scaffolding.

### Notes

- Pinned Bevy 0.12.1; toolchain updated to stable Rust 1.99.0 to support current
  crate resolution.
- No simulation, narrative, dialogue, or LLM code (out of v0.1 scope).

### Verified

- `cargo check` clean (no warnings); `cargo build` succeeds.
- Binary launches, renders on Vulkan, and runs without panicking.
