# Visual Fidelity & Graphics Target

## Target Look
Stylized realism — visual quality between The Sims 3, Far Cry 3, and Skate 3.

Goals:
- Readable character silhouettes at a distance
- Strong color grading
- Warm and cohesive lighting
- Moderate polygon budgets
- Art direction does the heavy lifting instead of complex rendering tech

## Characters
- Every character shares a single skeleton (any animation works on any body)
- Body variation via morph targets
- Hair and clothing are swappable meshes skinned to the same skeleton
- Personality stats map to visible traits (posture, gesture, expression)

## Voice & Animation
- No recorded voice acting (dialogue is LLM-generated)
- Speech = text or stylized gibberish audio
- Paired with mood-driven facial expressions and body language
- Avoids the uncanny gap between realistic faces and generated lines

## Asset Policy
- Prototype assets may be AI-generated or free CC0 packs
- **Release build uses only human-made assets**
- The prototype look is a placeholder and does not define final art direction

## First-Person Support
Character rig supports hiding the head and showing the arms so first-person can be added later without rebuilding characters.