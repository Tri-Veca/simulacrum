# ADR 0003: Data-Driven Content

- **Status:** Accepted
- **Date:** 2026-10-05

## Context

Characters, storylets, locations, and personalities are content that will change
frequently and grow large. Hard-coding them in Rust makes iteration slow and
blocks non-programmers from contributing.

## Decision

Authored content lives in `data/` as human-authored, machine-readable files
(`data/characters/`, `data/storylets/`, `data/locations/`,
`data/personalities/`). Systems in `src/` load and interpret that data instead of
hard-coding content. Prefer data over code.

## Consequences

- Content can be authored and tuned without recompiling logic.
- Systems must define and validate data schemas.
- Logic stays generic while content stays replaceable.
