---
label: Max Respawn Delay
scenario: bot.respawn_delay.max
unit: s
depends on: UseMinimumRespawnTime
status: confirmed
rules: C-027, C-102
section: Character
---
The longest time until a bot with this character is back after its death, in seconds. It only counts for bots that have their minimum
respawn time off. All others come back after the shortest time.
