---
label: Run Speed
scenario: character.movement.speed
unit: cm/s
depends on: StrafeSpeedMult, BackSpeedMult, Acceleration, Friction, BrakingDeceleration, ContinuousGroundFriction, ClampVelocityToInputSpeed, EnableQuakeMovement
status: read
rules: C-008, C-055
section: Character
---
How fast the character runs.
