# ADR 0001: Simulation Boundary

- **Status:** Accepted
- **Date:** 2026-10-05

## Context

The game needs emergent, consistent, and replayable behavior. If multiple systems
could mutate character and world state, behavior would become non-deterministic
and impossible to reason about, reproduce, or test.

## Decision

The deterministic simulation in `src/simulation/` is the single source of truth.
All gameplay rules and authoritative state live there. Every other layer
(`characters`, `narrative`, `dialogue`, `infrastructure`, `presentation`) may read
state but must not mutate it directly.

## Consequences

- Behavior is deterministic and testable.
- Presentation and narrative can change without altering game rules.
- State changes must be requested through the simulation, adding a small amount
  of indirection — accepted deliberately.
