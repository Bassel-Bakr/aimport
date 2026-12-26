---
label: Blocked Self Spawn Radius
scenario: bot.free_radius
unit: cm
depends on: MainBBRadius
status: read
rules: C-027, C-080
section: Character
---
The character avoids spawn points with others this close to them. Unless its collisions are off, it also never appears closer to others than about 2.5 times its radius.
