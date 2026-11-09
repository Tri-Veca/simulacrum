# Storylet Scaffold v0.1 — Quest Authoring Sequence

Status: draft for workshopping. Applies to Side Quests and Main Quests.
Principle: the sim decides facts, templates give them shape, the LLM only supplies voice (ADR 0002).
Every step is a choose-one from a finite list, so a quest is rollable from a seed, reproducible, and testable.
Each step's Output line is one field group of the quest sheet the sim stores.

## How the author's method maps to the steps

Method: know the first and final mission objectives, pick a theme, create characters, build a setting, place characters on the theme's spectrum, craft the plot.

| Story method | Step |
| --- | --- |
| Know the first and final mission objectives | 1 |
| Pick a theme | 2 |
| Create main characters | 3 |
| Build a setting | 4 |
| Place characters on the theme spectrum | 5 |
| Craft a plot that suits all of it | 6, 7 |
| Engineering additions: outcomes, reveal map, validation | 8, 9 |

Deviation from a blank page: NPCs already carry a want, obstacle, and secret before any quest exists. Step 1 therefore starts from that seed, and theme is filtered by compatibility tags rather than rolled blind.

## Side vs Main budgets

Same pipeline, different budgets.

| | Side quest | Main quest |
| --- | --- | --- |
| Promotion tier | Teaser to Thread | Thread to Arc |
| Beats | 3 | 6 to 8 |
| Cast | giver + up to 1 | giver + up to 2 |
| Details (Step 4) | 3 slots | 5 slots |
| Shapes (Step 6) | find, fetch, follow, deliver, cover, gauge | any, plus confront or mediate |
| Spectrum movement | giver only | giver, target, and a player moral choice |
| Outcomes | success / fail | success / partial / fail, secret surfaced |
| Job | trust, bond, texture | resolve the want, surface the secret, test the player morally |

Loop: greet, gain trust, side 1, bond, side 2, wait, main. The wait is the director going quiet while next-beat wording is cached.

## Step 1 — Objective Anchors

The scaffold cannot know the exact beginning and end. It knows the mission objectives at each edge: what the first mission asks, and what the final mission is steering toward. Both are provisional and get refined as later steps fill in.

- Pick the giver NPC and read their seed: want, obstacle, secret, links.
- Gate: minimum tier and relationship value required to offer this quest.
- First objective: the concrete, checkable ask the player receives, drawn from the want.
- Final objective: the direction the quest resolves toward, stated as a goal, not an outcome. Side quests nudge the want closer or further. Main quests aim to surface the secret or force a moral choice.
- Later steps may revise either objective. Log each revision, and lock the final objective only at Arc commitment (Step 8).

Output: `giver`, `gate`, `first_objective`, `final_objective`, `revision_log[]`.

## Step 2 — Theme

The one question the quest asks. Pick exactly one, filtered by the giver's seed tags.

Draft list: Belonging, Trust, Redemption, Pride vs Humility, Truth vs Comfort, Loyalty vs Self, Letting Go, Second Chances, Recognition, Envy.

- Wants, obstacles, and secrets carry theme tags. "To make one real friend" suggests Belonging or Trust. "Sabotaging a friend out of envy" suggests Envy or Loyalty vs Self.
- The theme never changes mid-quest and is never contradicted by a later tier.

Output: `theme`.

## Step 3 — Cast

Decide which characters the story requires, in this order of preference.

1. Live spawned entities connected to the giver in the social graph.
2. Unspawned seed links, used as hooks. A mention emits an interest signal toward spawning them.
3. Archetype stand-ins, only when nothing else fits the theme.

Roles: giver (required), target (optional), witness (optional). Honor the cast cap in the budget table. Each cast member exists to pressure the theme.

Output: `cast[]` with role, entity id, and live/unspawned status.

## Step 4 — Setting and Details

One primary location from `data/locations/`, chosen because it carries the theme. A place the giver actually frequents beats a convenient one.

Fill typed slots from world data, never from the LLM:

| Slot | Example |
| --- | --- |
| object | the keys |
| place | the gas station bathroom |
| time | before closing Friday |
| witness | Tovi saw him there |
| sensory | smells like bleach and pine |

Side quests fill 3 slots, main quests fill 5. The slot values become the fact sheet used in Step 9.

Output: `location`, `slots{}`.

## Step 5 — Spectrum

Give the theme two poles, then place the cast on it.

- Example, Trust: guarded to open. Example, Pride: certain to humbled.
- Mark each cast member's starting position and where the final objective could leave them. Outcomes are derived in Step 8.
- Main quests add a player moral choice that can push someone along the spectrum.
- The distance between a character's start and end is the amount of story available. Zero distance means no quest.

Output: `poles[2]`, `positions{entity: start, ends}`.

## Step 6 — Shape and Genre Lens

Shape is what the player does. Lens is how it feels.

Shapes: Find (puzzle), Fetch (errand), Follow (observe and report), Deliver (carry a message), Cover (social bluff), Gauge (does X like Y), Mediate, Confront.

Lenses, each capped by a cozy intensity ceiling (0 calm to 3 uneasy, never above 3):
- Sci-fi: logic, confrontation, what-ifs, and society.
- Horror: the relationship between monsters and victims. In a cozy town the unease is real and the cause is mundane.
- Fantasy: morality, adventure, escapism, and friendship.
- Candidates to add: mystery, comedy of errors, romance, drama.

The lens changes clue style and tone. It never changes the facts. Same keys, three lenses: a deduction chain, a feeling of being followed, a small friends-rally adventure.

Output: `shape`, `lens`, `intensity`.

## Step 7 — Pacing and Beat Schedule

Plot = shape + lens + beat schedule applied to the Step 1 objectives. Pick one curve, then compile it to numbers so the sim can schedule it.

| Curve | Spacing | Reveal beat | Director quiet |
| --- | --- | --- | --- |
| Front-fast, back-slow | tight early, long late | about 60% through | before the final beat |
| Front-slow, back-fast | long early, tight late | about 80% through | after beat 1 |
| Slow | even and long | final beat | between every beat |
| Fast | even and short | about 40% through | brief, before resolution |

Beat types, assigned in order: Hook, Complication, Turn, Reveal, Choice, Resolution. Side quests use 3 of them. Numbers are draft and need playtest tuning.

Output: `curve`, `beats[]` with type, trigger, and quiet gap after.

## Step 8 — Outcomes and Tier Reveal Map

Outcomes are derived from the final objective plus the spectrum, not fixed in advance. Every outcome writes back to the simulation. The LLM never writes state.

Per outcome: relationship delta, need deltas, secret surfaced (yes/no), flags set, follow-up quest unlocked.

What is committed at each interest tier:

| Tier | Committed | Still open |
| --- | --- | --- |
| Seed | want | everything else |
| Teaser | want plus an ambiguous hint of the obstacle | theme, shape, secret |
| Thread | theme, shape, obstacle, cast | secret, outcomes |
| Arc | final objective locked, secret, spectrum positions, outcomes | nothing |

Lazy commitment rule: a teaser must be consistent with at least two valid skeletons, so it never promises more than the library can deliver.

Output: `outcomes{}`, `reveal_map`.

## Step 9 — Validation and Fallback

The fact sheet is the contract. Everything the LLM says is checked against it.

- Any line that introduces a fact not on the sheet is rejected and replaced with the template line.
- Every NPC keeps a generic fallback quest so no roll leaves them empty-handed.
- Live player replies have a latency budget and an authored fallback beat.
- Cache ahead: voice sheet at life creation, teaser barks early, quest wording at promotion, gossip lines when a relationship changes.
- Feed rolling summaries, not full history. Keep the system prompt and voice sheet identical at the front of every request for prompt-cache reuse.

QA checklist:
- [ ] Same seed produces the same quest.
- [ ] Every slot is fillable from world data.
- [ ] Every outcome writes at least one sim change.
- [ ] Objective revisions are logged and the final objective is locked by Arc.
- [ ] Each teaser fits two or more skeletons.
- [ ] Lens intensity never exceeds the ceiling.
- [ ] Fallback quest exists for every giver.
- [ ] No fact outside the sheet survives validation.

## Authoring cost rule

Keep axes orthogonal. Skeletons are keyed by shape. Theme, lens, and pacing are data tables that parameterize them. Do not author one template per combination. Test every skeleton against every pacing curve and sample across themes and lenses.

## Worked example (side quest)

1. Giver Bob Parker. Want: to be taken seriously. Obstacle: a lie he told to fit in. First objective: find the keys. Final objective: get Bob taken seriously (provisional).
2. Theme: Recognition.
3. Cast: Bob, Tovi (live, witness).
4. Setting: gas station. Slots: keys, bathroom, Friday, Tovi saw him, smells like bleach.
5. Spectrum: overlooked to respected. Bob starts overlooked.
6. Shape: Find. Lens: mystery, intensity 1.
7. Curve: front-fast, back-slow. Three beats: Hook, Turn, Resolution.
8. Success raises Bob's relationship and joy. Partial lets the lie surface.
9. Validate every clue line against the five slots.

## Open questions

- One shared skeleton format for side and main, or two formats?
- Final theme list and their seed-tag mappings.
- Intensity scale values and which lenses ship first.
- Beat counts and quiet-gap lengths in game minutes.
- How main quests fold in combat without breaking the cozy ceiling.