# Architecture

This document defines the system boundaries, authoritative state, and data flow
for Simulacrum. It is the contract every contributor and AI agent must follow.
The concrete file layout lives in `docs/CODEBASE_SCAFFOLDING.md`.

## Core Rules (never break these)

1. **The simulation is the single source of truth.** All authoritative state and
   gameplay rules live in `src/simulation/`.
2. **The LLM never mutates authoritative state.** Anything language-model related
   lives in `src/infrastructure/llm/` and may only return text.
3. **Prefer data-driven content.** Authored content lives in `data/`, not in code.

## Layers & Boundaries

| Layer | Path | Responsibility | Mutates sim state? |
| --- | --- | --- | --- |
| Simulation | `src/simulation/` | Deterministic rules: time, needs, relationships, actions | Yes — only here |
| Characters | `src/characters/` | Identity, personality, stats, generation | Via simulation only |
| Narrative | `src/narrative/` | Selects authored storylets from sim state + interest | No — reads only |
| Dialogue | `src/dialogue/` | Builds bounded conversational context from sim state | No — reads only |
| Infrastructure | `src/infrastructure/` | LLM, persistence, logging (external systems) | No |
| Presentation | `src/presentation/` | Bevy rendering, UI, debug tooling | No — reads only |
| Content | `data/` | Human-authored, machine-readable content | N/A |

## Data Flow

Deterministic input updates authoritative `simulation` state. `characters`,
`narrative`, and `dialogue` read that state and derive conclusions but never write
it. `dialogue` may ask the LLM for **voice** through `infrastructure/llm`.
`presentation` observes state and renders it. Information flows one way: outward
from the simulation.

## Authoritative State

- Owned exclusively by `src/simulation/`.
- Deterministic and replayable.
- No layer outside `simulation` may write it directly; changes are requested
  through the simulation.

## Enforced Boundaries

- `simulation` and `characters` must not import from `infrastructure` or
  `presentation`.
- `presentation` is pure: it never owns simulation state.
- The LLM is a sink for requests and a source of text only.
- Content changes are data changes in `data/`, not hard-coded logic.

## Related Documents

- Scaffolding: `docs/CODEBASE_SCAFFOLDING.md`
- Decisions (ADRs): `docs/decisions/`
- Design: `docs/GDD.md`
