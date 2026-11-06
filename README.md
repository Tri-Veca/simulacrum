# Simulacrum

A cozy, reactive life simulation focused on character immersion and emergent
storytelling. Built with Rust and [Bevy](https://bevyengine.org/).

See `docs/GDD.md` for the full design intent and `docs/CODEBASE_SCAFFOLDING.md`
for the codebase layout.

## Current Version

**v0.5 — Character Creation & Life Loop.** A full menu flow (Home → Create World →
Mode → Creator → Play), a personality-first character creator with a live 3D
preview, a data-driven customization pipeline (body type, skin, hair, hair
colour, eyes, clothes, shoes) that swaps meshes and tints materials on one shared
rig, and an animated MakeHuman player character. The in-game HUD shows the clock,
health, needs, inventory, and stamina; a pause menu, contextual talk prompts, and
dev-mode overlays are included. Permadeath and the rebirth life loop are deferred
to a later increment.

## Running

```sh
cargo run
```

### Controls

- `W` / `A` / `S` / `D` — move (camera-relative)
- `Left Shift` — sprint (drains stamina)
- Hold **right mouse button** — look around (locks the cursor)
- **Left-click an NPC** — select it; a contextual **Talk** prompt appears next to it
- **Talk** / `E` — opens a text field; type a message and press **Enter** (or
  **Send**) to talk to that character. The character replies, then waits for you
  (it does not keep talking on its own). `Esc` closes the field.
- `I` — toggle the inventory panel
- `H` — toggle the controls / button-prompt panel
- `Esc` — close the inventory/fullscreen, or open the pause menu (Return / Menu /
  Quit)
- `F3` — toggle the free-fly debug camera (`Space` / `Left Ctrl` move it up/down)
- Subtitles hold for ~10s or until you **left-click** to dismiss
- `F4` / `F5` / `F6` / `F7` *(debug builds)* — dialogue-harness placement / depth /
  kind overrides and a tier bark
- **DEV** (wrench button, bottom-right) — shows bean/tick/voice info, the narrative
  event log, NPC stats, and interest tiers

The game's character voice runs through the dialogue harness — see
`docs/systems/dialogue-harness.md` for the Prime Directive, tier ladder,
breath-sized speech model, and memory rules. Barks appear as breath-sized
subtitles with natural pauses. Talking to a character escalates depth as the
conversation continues.

## Local AI voice (optional)

Barks can run through a real local model instead of the authored templates. The
game spawns `llama-server` (llama.cpp) as a sidecar process and talks to it over
localhost using the chat-completions endpoint (`--jinja`).

Defaults: `models/llama-server.exe` (CUDA build) + `models/qwen2.5-7b-instruct-q4_k_m-00001-of-00002.gguf`
(Qwen2.5-7B on the GPU via `-ngl 99`). These are git-ignored. Alternatively drop
`Phi-4-mini-instruct-q4_K_M.gguf` in and set `SIMULACRUM_LLM_CHAT=phi` for the
CPU/offline tier.

Configuration via environment variables:

- `SIMULACRUM_LLM_MODE` = `auto` | `templates` | `sidecar`
- `SIMULACRUM_LLAMA_SERVER` = path to the sidecar binary
- `SIMULACRUM_LLM_MODEL` = path to the model
- `SIMULACRUM_LLM_PORT` = sidecar port (default 8099)
- `SIMULACRUM_LLM_CHAT` = `phi` | `qwen` (prompt template family)
- `SIMULACRUM_LLM_NGL` = GPU layers (-1 auto, 99 all GPU)

The debug HUD shows the active `Voice:` provider. If the sidecar can't start or
fails, barks fall back to authored templates automatically.

See `docs/systems/dialogue.md` for the pipeline and `docs/decisions/0004-llm-model-choice.md`
for the model/packaging rationale.