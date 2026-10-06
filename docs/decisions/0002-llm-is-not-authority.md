# ADR 0002: The LLM Is Not Authority

- **Status:** Accepted
- **Date:** 2026-10-05

## Context

A custom LLM provides the game's narrative voice. Model output is
non-deterministic and may contradict established state. Letting it drive state
would break determinism, tone, and player trust.

## Decision

All LLM code lives in `src/infrastructure/llm/`. The LLM receives bounded context
derived from simulation state and returns text only. It can never read or write
authoritative state directly, and its output may never change gameplay outcomes.

## Consequences

- Game logic stays deterministic and auditable even if the model changes.
- Dialogue is constrained to what the simulation already knows.
- The LLM can be swapped, mocked, or disabled without affecting the simulation.
