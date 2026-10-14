# World & Regions

## Fixed World
The game uses a fixed world with exactly **5 distinct regions**.

There is no building or terraforming mode.

## Development Approach
- Region content is built incrementally
- Start with a single greybox location
- Additional regions are added only after the core gameplay loop is proven

## Camera & Presentation Principles
- Fully 3D scenes with baked lighting (not pre-rendered backdrops)
- Camera is never constrained by the art
- Launches as third-person with free-moving camera
- Designed to support first-person later
- Camera logic lives entirely in the presentation layer
- Interactions use location slots and targets (not screen position)

## Lighting
- Each location is authored and lit once with baked lighting
- Characters use a simple dynamic light rig to sit believably in the baked scenes

## Timescale
15 minutes real-time = daytime  
15 minutes real-time = nighttime
30 minute total days