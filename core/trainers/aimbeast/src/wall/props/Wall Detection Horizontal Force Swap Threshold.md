---
label: –
scenario: bot.patterns.walls.gap
unit: –
depends on: Wall Detection Range, DisableWallDetection?
status: read
rules: C-039
section: Characters and bots
---
Within this share of "Wall Detection Range", the bot turns away from the wall after 0.05 s. Farther away, it only does not turn to the wall. With exactly 1, it turns away at once in the whole range. Take 1 for fast bots that turn slowly: with the delay, a wall can hold them and make them turn around again and again.
