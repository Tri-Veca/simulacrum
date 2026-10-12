# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/), and versions map to the
milestones in `ROADMAP.md`.

## [Unreleased] — v0.4 Dialogue (status: undecided)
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

### Status: undecided

v0.4 work is paused. The dialogue harness, player chat, breath-sized speech,
GPU model (Qwen2.5-7B), and session logging are working and verified; worthwhile
**next iterations were proposed but not started**: (1) a short-sentence preference
rule to reduce staccato fragments, (2) monotonic depth (once Arc, stays Arc), and
(3) cross-character "world memory" so the town gossips on its own. The v0.4
milestone is deliberately **not marked complete or abandoned** — treat the scope
above as a working snapshot pending the developer's next directive. See
`docs/systems/dialogue-harness.md`, `docs/systems/dialogue.md`, and
`docs/decisions/0004-llm-model-choice.md`.

Still outstanding: story seeds link only to **spawned** characters, so beans
name only people who actually exist in the world this version (see **Fixed**).
A future version can reintroduce latent residents by adding a spawn path when a
named-out-of-world link warrants it (the `InterestSignal` plumbing remains for
that).

New observations from the 2026-10-10 pathing session (also undecided):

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
