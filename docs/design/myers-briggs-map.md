# Myers-Briggs Personality Map

Each character (player and NPC) is assigned one of the 16 Myers-Briggs types at creation. The type influences dialogue tone, decision-making bias, relationship behavior, and which pathway fantasies feel natural.

| Code  | Name                  | Brief Description |
|-------|-----------------------|-------------------|
| **INTJ** | The Architect        | Strategic, independent, and future-oriented. Plans several steps ahead and values competence over popularity. Prefers systems and long-term goals. |
| **INTP** | The Logician         | Curious, analytical, and detached. Lives in ideas and theories. Can appear absent-minded but is constantly modeling how things work. |
| **ENTJ** | The Commander        | Bold, decisive, and efficiency-driven. Natural leader who organizes people and resources toward clear objectives. Impatient with inefficiency. |
| **ENTP** | The Debater          | Quick-witted, inventive, and argumentative for sport. Loves exploring possibilities and challenging assumptions. Easily bored by routine. |
| **INFJ** | The Advocate         | Insightful, principled, and quietly intense. Sees patterns in people and is driven by a strong internal vision of how things should be. |
| **INFP** | The Mediator         | Idealistic, empathetic, and values-driven. Seeks authenticity and meaningful connections. Can withdraw when the world feels too harsh. |
| **ENFJ** | The Protagonist      | Charismatic, empathetic, and organizing. Naturally draws people together and wants to help others reach their potential. |
| **ENFP** | The Campaigner       | Enthusiastic, imaginative, and people-oriented. Sees potential everywhere and thrives on new connections and ideas. Dislikes being boxed in. |
| **ISTJ** | The Logistician      | Practical, reliable, and duty-focused. Values tradition, accuracy, and clear rules. The person who actually gets things done. |
| **ISFJ** | The Defender         | Warm, responsible, and protective. Quietly supports others and maintains stability. Remembers details about people that others forget. |
| **ESTJ** | The Executive        | Organized, direct, and results-oriented. Takes charge of practical matters and expects others to meet standards. |
| **ESFJ** | The Consul           | Sociable, caring, and harmony-seeking. Attuned to others’ needs and works to keep groups cohesive and comfortable. |
| **ISTP** | The Virtuoso         | Hands-on, adaptable, and observant. Masters tools and physical skills through experimentation. Speaks little, acts decisively. |
| **ISFP** | The Adventurer       | Gentle, aesthetic, and present-focused. Lives through the senses and personal values. Avoids conflict but has a quiet stubborn streak. |
| **ESTP** | The Entrepreneur     | Energetic, pragmatic, and action-oriented. Thrives on immediate results and social energy. Quick to seize opportunities. |
| **ESFP** | The Entertainer      | Spontaneous, warm, and attention-loving. Brings energy and fun to any room. Prefers experience over theory. |

---

## Usage in Simulacrum

- Assigned at character creation (player chooses; NPCs are rolled).
- Influences default dialogue tone, risk tolerance, and social approach.
- Softly biases which Pathways feel natural (e.g. INTJ/ENTJ lean Technologist or Scholar; ESFP/ENFP lean Socialite).
- Does **not** override core stats or story seeds — it colors behavior, it does not dictate it.
- Stored as a simple enum on the Character component and included in the LLM voice sheet for consistent tone.