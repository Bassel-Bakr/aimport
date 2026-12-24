---
label: Block Other Spawn FOV
scenario: player.clear_view.angle
unit: °
depends on: BlockSpawnDistance, InvertBlockedSpawn
status: read
rules: C-027
section: Character
---
Bots avoid spawn points that the player aims at, within this angle.
