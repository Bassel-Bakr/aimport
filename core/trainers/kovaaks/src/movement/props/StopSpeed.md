---
label: Stop Speed
scenario: character.movement.rules.slow_like
unit: cm/s
depends on: StopSpeedThreshold, ContinuousGroundFriction
status: read
rules: C-055
section: Character
---
A slow character loses as much speed to the continuous friction as if it were this fast. So it stops sooner.
