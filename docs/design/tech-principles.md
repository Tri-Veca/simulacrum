# Tech Principles

## Engine & Language
- Bevy + Rust
- Chosen because agentic coding works exceptionally well with Rust and Bevy’s ECS

## Core Technical Rules
- Data-driven systems
- Custom LLM designed for the game (narrative voice only)
- Simulation is the authoritative source of truth
- LLM can never directly mutate game state
- Pre-rendered / baked regions for performance and art quality
- Characters remain fully data-driven

## AI Transparency
Users must know upfront that the project uses AI to power its narrative. This should be abundantly clear.

## Asset Rules
- Only prototype assets may be AI-generated
- Full release = zero AI-generated assets

## Workflow
- OpenCode (or equivalent) agentic workflow inside VS Code
- Strict adherence to architecture boundaries and version scope