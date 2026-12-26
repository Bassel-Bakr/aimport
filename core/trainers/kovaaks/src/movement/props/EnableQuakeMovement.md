---
label: Enable Quake/Source Movement
scenario: character.movement.speed
unit: –
depends on: ClampVelocityToInputSpeed, Acceleration, Friction, BrakingDeceleration
status: read
rules: C-008, C-055
section: Character
---
Moves the character by the rules of Quake.
