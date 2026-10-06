# Narrative Lego

## Core Principle
Narrative is built from small, modular story pieces (storylets) that the game assembles around whatever the player cares about. There is no fixed plot and the AI does not write freely.

## Narrative Level of Detail
Every NPC is generated with a lightweight story seed:
- One want
- One obstacle
- One secret or tension
- Links to other NPCs

This seed is shown as a **teaser** through behavior, barks, and what other characters say about them. A story only deepens if the player pursues it.

## Interest System
The game scores player interest from multiple signals:
- Time spent with a character
- Return visits
- Asking about an NPC
- Emotional investment

Interest has decay and hysteresis. A single conversation only warms a character slightly. Sustained interest promotes them through tiers:

1. Seed
2. Teaser
3. Thread
4. Full Arc (with stakes and consequences)

Interest also spreads through the social graph — people connected to a high-interest character inherit priority.

## Lazy Commitment
Teasers stay deliberately ambiguous. When a story is promoted, it deepens into one of several valid options that are consistent with everything already shown. This prevents contradictions.

## Authority Split
- Deterministic simulation = source of truth
- Authored storylet templates + preconditions = story shape
- Custom LLM = voice, specificity, and dialogue only

## Director System
- Limits the number of active threads
- Controls pacing
- Can deliberately go quiet to keep the experience cozy
- Abandoned stories resolve offscreen at low resolution so the world keeps moving