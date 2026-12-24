---
label: Spawn Delay (Min / Max)
scenario: bot.respawn_delay
unit: –
depends on: CustomSpawnDelay, CustomSpawnDelayMax, SpawningSystem
status: read
rules:
section: Spawns
name: CustomSpawnDelay?
---
The time until the next bot appears, in seconds. All bots share it.
