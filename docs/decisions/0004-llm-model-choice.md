# ADR 0004: LLM Model Choice & Delivery

- **Status:** Accepted
- **Date:** 2026-10-05

## Context

The game ships an offline, local LLM for narrative voice (ADR 0002). Constraints:
offline, fast, minimal performance impact, open permissive license (MIT or
similar), desktop target matching the 2026 Steam hardware survey (8GB VRAM is a
baseline, 16GB is now the most common).

## Decision

- **Base provider:** a llama.cpp `llama-server` **sidecar** process spoken to over
  localhost (`SidecarProvider`), running on a worker thread so inference never
  blocks a frame.
- **Models:**
  - **Phi-4-mini** (Microsoft, MIT) — the guaranteed offline baseline; runs on
    CPU and 8GB VRAM (~2.5GB at Q4).
  - **Qwen3.5-4B** (Apache 2.0) — optional GPU tier for 16GB+ hardware.
- **Delivery:** bundle Phi-4-mini with the base game; ship Qwen3.5-4B as a free,
  optional Steam DLC depot (so weaker machines don't download models they can't
  run), matching the "Fall of an Empire" pattern.
- **Fallback:** authored templates (`data/dialogue/barks.json`) always ship and
  are used automatically if the sidecar is unavailable or fails.

## Consequences

- The game is fully playable offline with no model installed.
- Clean licensing: MIT and Apache 2.0 permit commercial use and shipping
  fine-tuned derivatives with no MAU/branding/geographic terms.
- A small model fits 8GB VRAM with room left for rendering (CPU for the
  baseline avoids GPU contention entirely).
- Trade-off: bundles force ~2.5GB on all players; accepted for a voice-central
  game, re-evaluated before release.
- Exact model checkpoints and their `LICENSE` files must be pinned and verified
  at integration/packaging time.

## Addendum (2026-10-05, dev/tuning)

For testing, the on-GPU dev default is **Qwen2.5-7B-Instruct** (Apache 2.0),
run through the llama.cpp chat-completions endpoint with `--jinja`, because it
produces clean, in-character dialogue. **Qwen3-8B** was evaluated first but
rejects usable output: its thinking mode leaks chain-of-thought into speech
(` thinking` / `reasoning_content`) that the harness cannot reliably suppress.
Phi-4-mini remains the documented CPU/offline baseline. The packaging decision
above (Phi bundled, optional GPU tier) is unchanged.