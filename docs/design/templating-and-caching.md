# Templating, Caching & Diegetic Design

## Core Separation
Simulation decides facts. Authored templates give shape. LLM only supplies voice.

## Quest Skeletons
Authored with slots (giver, target, item, location, clue chain, outcomes) and compatibility tags. When promoted, the sim resolves a fact sheet. The LLM may only word facts that exist on the sheet; anything else is rejected.

Every NPC also has a generic fallback quest.

## Reference Sheets
On world/life creation, markdown reference files are generated for each character (stats, dialect, frequent locations, quick backstory). These act as stable context for the LLM.

## Caching & Latency Hiding
- Voice sheets, teaser barks, quest wording, and gossip are generated early and cached
- Conversations use rolling summaries
- System prompt + voice sheet stay identical so the local model can reuse prompt cache
- Only the direct player reply is live; it has a latency budget and authored fallback
- Waiting is diegetic (“Come back Friday”, walking to the ice cream shop, breath-sized bubbles)