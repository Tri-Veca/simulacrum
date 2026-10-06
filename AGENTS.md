# AGENTS.md — Rules for all AI coding agents

## Mandatory first actions
Before writing any code you must:

1. Read this entire file.
2. Read `ARCHITECTURE.md`.
3. Read `docs/GDD.md` (the full Game Design Document).
4. Read all files in `docs/decisions/`.
5. Check `ROADMAP.md` and `CHANGELOG.md` to determine the current version.
6. Read the matching prompt in `prompts/` for the current version.
7. Read `prompts/github-and-commits.md` if the task involves git or GitHub.

You are **not allowed** to start writing code until you have completed the above.

## Core rules (never break these)
- The simulation is the single source of truth.
- The LLM is never allowed to mutate authoritative game state.
- Stay strictly inside the scope of the current version (see ROADMAP.md).
- Prefer data-driven solutions over hard-coded logic.
- Keep the module structure exactly as defined in the scaffolding.
- After every meaningful change, make sure `cargo check` and `cargo run` still succeed.
- Use Conventional Commits for all git commits.

## When in doubt
- Ask before expanding scope.
- Prefer small, working increments over large incomplete features.
- Update `CHANGELOG.md` when a version milestone is reached.