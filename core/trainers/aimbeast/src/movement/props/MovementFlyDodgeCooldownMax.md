---
label: –
scenario: none
unit: s
depends on: Movement/FlyDodgeCooldownMin
status: read
rules: C-028
section: Characters and bots
name: Movement/FlyDodgeCooldownMax
---
The longest pause that the bot puts between two changes of direction, such as one to the left and one ahead, in seconds. If the second one would come within the pause, it comes later by that much, or at once with `EnableJoinDirectionsBelowCooldown`. All of that needs `EnableMovement/FlyDodgeCooldown`.
