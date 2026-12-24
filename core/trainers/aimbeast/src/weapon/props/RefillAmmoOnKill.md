---
label: Refill Full Ammo on Kill
scenario: player.weapons.magazine.shots_per_kill
unit: –
depends on: InfiniteAmmo?
status: read
rules: C-019, C-028
section: Weapon
name: RefillAmmoOnKill?
---
A kill fills the magazine.
