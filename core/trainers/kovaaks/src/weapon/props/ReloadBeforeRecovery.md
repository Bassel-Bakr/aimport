---
label: Reload Before Shot Recovery
scenario: none
unit: –
depends on: MagazineMax, TimeBetweenShots
status: read
rules: C-109
section: Weapon
---
An empty weapon reloads at once. Otherwise, it first waits until it could shoot again.
