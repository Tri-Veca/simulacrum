# Roadmap

Versions are scoped deliberately. Each version must keep `cargo check` and
`cargo run` working and must not implement systems reserved for a later version.

## v0.1 — Greybox Foundation ✅ complete

- Full module skeleton per `docs/CODEBASE_SCAFFOLDING.md`.
- One greybox location: flat ground, box walls, capsule "bean" characters.
- Free third-person camera and a basic debug overlay (bean count).

## v0.2 — Simulation Core ✅ complete

- Deterministic time/tick and authoritative state in `src/simulation/`.
- Character taxonomy: core stats, background systems, mood/action/goal axes.
- Needs, relationships, and actions; data-driven characters and personalities.

## v0.3 — Narrative ✅ complete

- Storylets with want/obstacle/secret/links seeds.
- Interest system (Seed → Teaser → Thread → Full Arc) with decay and spread.
- Director: thread limits, pacing, and offscreen resolution.

## v0.4 — Dialogue & LLM Voice ✅ complete

- Dialogue layer builds bounded context from simulation state.
- LLM provider under `src/infrastructure/llm/` returns voice only.
- AI-use transparency surfaced clearly to the player.

## v0.5 — Character Creation & Life Loop ✅ complete

- Advanced, personality-first character creation.
- Region choice; spawn with balanced stats.
- Permadeath and rebirth into the ongoing world.

## v0.6 — Regions & World

- Expand toward the fixed 5 regions; location slots and interaction targets.
- Baked lighting per location; simple dynamic light rig for characters.

## v0.7 — Background Systems & Outcomes

- Needs mini-games (working out, cooking, relationship building).
- Life Tier S–F and the full range of life outcomes.

## v0.8 — Persistence

- Save/load under `src/infrastructure/persistence/`.

## v0.9 — Polish & First-Person Prep

- UI/dialogue polish, balancing, and debug tooling.
- First-person camera support without rebuilding characters.

## v1.0 — Release

- Fixed world with all 5 regions and the complete life loop.
- Custom LLM narrative voice.
- Zero AI-generated assets.
