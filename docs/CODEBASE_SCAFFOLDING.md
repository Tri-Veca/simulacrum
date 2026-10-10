# Codebase Scaffolding

This document describes the intended folder and file structure for Simulacrum.  
All AI agents and contributors must follow this layout unless you prompt the user with additons, better soltutions or want to refactor.
simulacrum/
│
├── Cargo.toml
│   # Defines the Rust project, Bevy dependencies, feature flags, and build configuration.
│
├── README.md
│   # Human-readable overview of Simulacrum, how to run it, and what currently exists.
│
├── AGENTS.md
│   # Rules AI coding agents must follow for honesty, architecture, implementation, verification, and scope.
│
├── ARCHITECTURE.md
│   # System boundaries, data flow, authoritative state, and major architectural principles.
│
├── ROADMAP.md
│   # Versioned development roadmap.
│
├── CHANGELOG.md
│   # Meaningful changes so humans and agents can understand how the codebase has evolved.
│
├── docs/
│   # Durable design knowledge that should not have to be rediscovered from source code.
│
│   ├── GDD.md
│   │   # Top-level Game Design Document overview + links to detailed design files.
│   │
│   ├── ASSUMPTIONS.md
│   │   # Current assumptions and unresolved questions (clearly separated from verified decisions).
│   │
│   ├── design/
│   │   # High-level design intent (player-facing and conceptual).
│   │   ├── vision.md
│   │   ├── gameplay-loop.md
│   │   ├── narrative-lego.md
│   │   ├── character-taxonomy.md
│   │   ├── world-and-regions.md
│   │   ├── visual-fidelity.md
│   │   └── tech-principles.md
│   │
│   ├── systems/
│   │   # Concise explanations of how major gameplay systems are intended to behave.
│   │   ├── simulation.md
│   │   ├── characters.md
│   │   ├── relationships.md
│   │   ├── narrative.md
│   │   └── dialogue.md
│   │
│   └── decisions/
│       # Permanent architectural decisions (ADRs).
│       ├── 0001-simulation-boundary.md
│       ├── 0002-llm-is-not-authority.md
│       └── 0003-data-driven-content.md
│
├── prompts/
│   # Version-specific and task-specific prompts for AI agents.
│   ├── README.md
│   ├── 00-always.md
│   ├── v0.1-greybox.md
│   ├── github-and-commits.md
│   └── ...
│
├── src/
│   # Executable game code organized around clear gameplay responsibilities.
│
│   ├── main.rs
│   │   # Creates the Bevy application and assembles major plugins (no gameplay logic).
│   │
│   ├── app.rs
│   │   # Application-level configuration, plugin registration, startup order, shared runtime config.
│   │
│   ├── lib.rs
│   │   # Exposes reusable game modules for tests and tools.
│   │
│   ├── simulation/
│   │   # Authoritative gameplay rules — how the simulated world changes over time.
│   │   ├── mod.rs
│   │   ├── time.rs
│   │   ├── state.rs
│   │   ├── actions.rs
│   │   ├── needs.rs
│   │   ├── relationships.rs
│   │   ├── location.rs   # Authoritative town locations, loaded from data.
│   │   └── movement.rs   # Authoritative positions and walking to locations.
│   │
│   ├── characters/
│   │   # Character identity, personality, stats, goals, and behavior-related data.
│   │   ├── mod.rs
│   │   ├── character.rs
│   │   ├── personality.rs
│   │   └── generation.rs
│   │
│   ├── narrative/
│   │   # Which authored narrative possibilities become relevant based on sim state + player interest.
│   │   ├── mod.rs
│   │   ├── storylet.rs
│   │   ├── interest.rs
│   │   ├── director.rs
│   │   └── situation.rs
│   │
│   ├── dialogue/
│   │   # Converts authoritative simulation state into bounded conversational interactions.
│   │   ├── mod.rs
│   │   ├── dialogue.rs
│   │   ├── context.rs
│   │   ├── conversation.rs
│   │   └── location.rs  # Dialog-driven pathing: location talk → PathToLocation.
│   │
│   ├── infrastructure/
│   │   # External systems the core simulation should not depend on.
│   │   ├── mod.rs
│   │   ├── llm/
│   │   │   ├── mod.rs
│   │   │   ├── provider.rs
│   │   │   ├── request.rs
│   │   │   └── response.rs
│   │   ├── persistence/
│   │   │   ├── mod.rs
│   │   │   └── save.rs
│   │   └── logging/
│   │
│   └── presentation/
│       # Everything responsible for displaying and interacting with the simulation through Bevy.
│       ├── mod.rs
│       ├── world/
│       │   ├── mod.rs
│       │   ├── spawning.rs
│       │   └── movement.rs
│       ├── ui/
│       │   ├── mod.rs
│       │   ├── dialogue.rs
│       │   ├── character.rs
│       │   └── hud.rs
│       └── debug/
│           ├── mod.rs
│           ├── inspector.rs
│           └── event_log.rs
│
├── data/
│   # Human-authored and machine-readable game content (separate from implementation).
│   ├── characters/
│   ├── storylets/
│   ├── dialogue/
│   ├── locations/
│   └── personalities/
│
├── assets/
│   # Visual, audio, and other runtime assets used by the current prototype.
│
└── tests/
Higher-level tests that verify meaningful system behavior.
├── simulation/
├── narrative/
└── integration/
text## Key Principles Encoded in This Structure

- **Simulation is authoritative** — all gameplay rules live under `src/simulation/`.
- **LLM is not authority** — anything related to the language model lives under `src/infrastructure/llm/`.
- **Data-driven content** — characters, storylets, locations, and personalities live in `data/`.
- **Presentation is pure** — Bevy rendering, UI, and debug tools never own simulation state.
- **Clear boundaries** — each major folder has a `mod.rs` that defines what is public.