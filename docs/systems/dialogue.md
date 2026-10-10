# Dialogue

How Simulacrum turns simulation and narrative state into voiced lines. The
dialogue layer reads authoritative state, produces text, and hands it to
presentation. It never mutates simulation state, and the language model (when it
arrives) is voice only (ADR 0002).

## Pipeline

```
state ─► dialogue::context (bounded BarkRequest) ─► BarkProvider
      ─► BarkResponse ─► BarkEmitted ─► presentation/ui/dialogue (subtitle + queue)
```

- `src/dialogue/context.rs` builds a bounded `BarkRequest` from a character and
  its story seed (`want`/`obstacle`/`secret`) plus mood/goal. It includes only a
  small set of facts and is length-capped.
- `src/infrastructure/llm/provider.rs` defines the `BarkProvider` trait and the
  implementations:
  - `AuthoredProvider` — fills templates from `data/dialogue/barks.json`.
  - `MockProvider` — deterministic, for tests.
  - `SidecarProvider` — a llama.cpp `llama-server` subprocess over localhost,
    with automatic fallback to authored barks on any failure.
  - `select_bark_provider(&ModelConfig)` picks the provider: the sidecar is used
    when enabled and its binary + model files exist, otherwise authored barks.
- `src/dialogue/dialogue.rs` resolves `BarkRequested` events into `BarkEmitted`
  lines via `BarkService`.
- `src/presentation/ui/dialogue.rs` reveals emitted barks as subtitles.

## Barks

"Barks" are short one-shot lines — greetings, reactions, and story teasers — not
open-ended chat. A bark reveals as a subtitle at a normal speaking cadence
(about 15 characters per second), pauses briefly after sentence punctuation, and
holds for roughly 1.2 seconds once complete. New barks queue behind the current
one (FIFO, small backlog).

## Content

Authored bark templates live in `data/dialogue/barks.json`, grouped by kind
(e.g. `greeting`, `generic`), with placeholders `{name}`, `{mood}`, `{goal}`,
`{want}`, `{obstacle}`, `{secret}`. Loading is validated and fails with a clear
error; there is no hard-coded fallback (ADR 0003).

## Placement (presentation)

Bark subtitles can be drawn in one of three placements, switchable in debug
builds with `F4` and shown in the HUD:

- `BottomBar` (default) — full-width subtitle bar at the bottom.
- `SpeechBubble` — anchored above the speaking bean via screen projection.
- `LeftPanel` — under the character/selection panel.

## Sidecar provider (llama.cpp)

Bark generation runs on a dedicated worker thread (`BarkService`) so a slow model
never stalls a frame. The `SidecarProvider`:

1. Spawns `llama-server` (`-m <model> --host 127.0.0.1 --port <port> -c 2048`),
   reading the env/config in `infrastructure/llm/mod.rs`:
   `SIMULACRUM_LLM_MODE`, `SIMULACRUM_LLAMA_SERVER`, `SIMULACRUM_LLM_MODEL`,
   `SIMULACRUM_LLM_PORT`, `SIMULACRUM_LLM_CHAT` (`phi`|`qwen`).
2. Waits for `/health` before generating (model load can take a while).
3. POSTs a bounded prompt to `/completion` with `n_predict`, `temperature`,
   `seed`, and per-format stop tokens. Output is trimmed to the first line / two
   sentences and length-capped.
4. On any failure it falls back to authored barks and logs the reason. The child
   process is killed on clean exit (`BarkService::drop` → provider `shutdown`).

The prompt wraps the same bounded facts in the model's chat template
(`[INST]…[/INST]` for Phi, `<|im_start|>…<|im_start|>assistant` for Qwen).

## Player input

Selecting a bean opens a **Talk** button. Talking opens a text field; a message
is sent with Enter or the Send button and becomes a `PlayerMessage` event. The
dialogue layer records the player's line in the conversation window and builds a
`PlayerMessage` bark request, so the character replies to what the player
actually said. Depth scales up as the conversation continues (`player_depth`),
starting at least at Teaser.

The character has autonomy: it answers the message and then waits. It will not
keep speaking on its own — the player must send another message (or use a dev
trigger) to continue. The conversation window mixes player beats and character
beats and is capped by the tier turn count.

Typed text is captured by mapping `KeyCode` → characters (Bevy 0.12 has no text
input event). Camera movement is suspended while the field is open.

Subtitles hold for ~10 seconds, or dismiss immediately on left-click.

## Location-driven pathing

Locations are data-driven content in `data/locations/town.json`
(`src/simulation/location.rs`): each town location has a name, keyword aliases
used to match speech, a spawn point characters start at, and a world position
they walk to. The registry is loaded at startup with a fatal error on failure
(ADR 0003).

Characters have an authoritative `Position` (`src/simulation/movement.rs`), and
the simulation is the only place positions change. A walk is requested with a
`PathToLocation { character_id, location_id }` event, which `apply_path_requests`
turns into a `WalkTarget` component; `advance_movement` steps the position toward
that target (walking pauses while the sim clock is paused) and emits
`LocationArrived` on completion.

`src/dialogue/location.rs` is the deterministic bridge between speech and
walking — the LLM keeps producing words only (ADR 0002):

- **Player proposes, character agrees.** When the player's message names a town
  location, `capture_location_proposals` remembers it for that character. When
  that character's reply bubbles contain an agreement marker ("sure", "let's
  go", "alright", …), `resolve_location_paths` requests the walk.
- **Character invites.** If a character's own reply both names a location and
  invites a trip ("Let's grab some ice cream!"), they walk there themselves.
- Disagreement or a mere location mention starts nothing; proposals clear after
  the character speaks.

*Stub:* `dialogue::dialogue::suggest_player_replies` will eventually generate up
to four contextually valid reply options from the character, story, and
conversation (and the player creator). It returns an empty list for now.

## Settings

`DialogueSettings` holds `subtitles_enabled`, `speaking_rate_chars_per_sec`,
`max_chars`, and a stubbed `voice_enabled` flag. `ModelConfig`
(`infrastructure/llm/mod.rs`) configures the sidecar backend. A settings UI and
the TTS voice are planned for later v0.4 increments.
