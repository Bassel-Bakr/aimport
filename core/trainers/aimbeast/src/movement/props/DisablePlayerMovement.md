---
label: Disable Player Movement
scenario: character.movement.speed
unit: –
depends on:
status: read
rules:
section: Scenario
name: DisablePlayerMovement?
---
The player cannot walk, crouch or jump. For a player who only jumps on the spot, `MovSpeed` is 0 instead.
