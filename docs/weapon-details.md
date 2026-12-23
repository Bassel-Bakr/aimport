# Weapon details: findings for later

Research of 2026-12-20 for a part of the weapons. Since 2026-12-21, AimPort converts it from KovaaKs to Aimbeast except
for second weapons (`porting-followup.md`, C-058). Only about 25 of 1,887 scenarios play differently without it. "Read" means read in the decompiled
code, "recorded" means calculated by the game's own code.

## What really matters

282 scenarios have a note about weapon details, but most of these settings do nothing there.

| Setting in KovaaKs | Notes | Scenarios that play differently |
|---|---|---|
| `UsePerBulletSpread` | 94 | 14: 11 with 2 bullets in the middle and 8 on a ring of 0.5°, 2 with 0.7°, 1 with 0.12° |
| `UsePerShotRecoil` | 8 | 8 |
| `CanAimDownSight` | 60 | 3 that slow the player down: Surge Tags 0.66, Windowmaker 0.35, Valorant 360 botmap 0.8 |
| `AlsoShoot`, `ADSShoot` | 84 | 1 with damage ("BB Gun"), and 3 real second weapons for the sights |
| aim assistance | 91 | none, see below |
| `Pierces` | 4 | 4 |
| `BounceOffWorld` and others of projectiles | 4 | 1 that bounces (Windowmaker) |

## KovaaKs (read)

- **Bullets of one shot:** `PBSi=radius,angle` turns bullet i up by radius × sin(angle) and to the right by
  radius × cos(angle), in degrees, on top of every other spread. The recorded table `c006_spread_place.tsv` confirms
  which of the two is up.
- **Recoil pattern:** each shot adds `PSRi=up,right`, times `PSRADSScale` or `PSRCrouchScale`. After the last entry,
  the entry `PSRLoopStartIndex` (counted from 0) follows.
  - A turn takes `PSRTimeToPeak`. About 95% of it is done after 0.15 of 0.16 s.
  - The view turns by `PSRViewRecoilTracking` × the recoil. Bullets fly by all of it.
  - The view goes back with `PSRResetDegreesPerSec` as soon as no turn is left, also while the button is held. So
    weapons with 0.3 s between shots are back before the next shot, and those with 0.15 s or less never are.
  - The place in the pattern only goes back once the button is released.
- **Sights:** `ADSShoot` does nothing without `CanAimDownSight=true`.
- **Aim assistance:** shooting only starts it with `AAMode=1`. Otherwise only the aim key does, which works with
  nearly every weapon. No installed scenario has any that shooting starts and that does something.
- **Not checked:** whether the random recoil (`MinRecoilUp` and others) still applies next to a pattern. All of these
  scenarios but "Valorant 360 botmap Novice" have both, with 0.3° up and up to 0.3° to each side.

## Aimbeast (recorded)

- **`RecoilType = "PREDICTIVE (Multishot)"`** with `EnableRecoil?`: each point of `RecoilPattern` is one bullet, also
  for automatic weapons.
  - It flies (point − first point) / 500 × scale off the crosshair, with X to the right and Y up. So a point is
    500 × tan(angle).
  - The first point is always the crosshair. A ring therefore needs a bullet in the middle, which must come first.
  - `BulletsPerShot` multiplies the bullets of a weapon that is not automatic, so it must be 1.
- **Ammunition:** every bullet takes one round. `AmmoCount` and the refills must be shots × bullets. AimPort does not
  do that yet, so this is an error in weapons that shoot several bullets from a magazine.
- **`"PREDICTIVE"`:** the points are places of the view. Shot k turns it by (point k − point k−1) × 0.025° × scale,
  with X to the right and **Y downwards**.
  - After the last point, it goes on at the index `RecoilLoopRangeStart` − 1 while the index is below
    `RecoilLoopRangeEnd`. For the KovaaKs entry k of n that is k + 2 and n + 1.
- **`"PREDICTIVE (CSGO)"`:** the same, but bullets fly by the turn of the view again on top of it. That is a tracking
  of 0.5, close to the 0.45 and 0.6 of KovaaKs, with points for half of the recoil.
- **Time:** a turn takes 0.2 / `RecoilSpeed` s, and the next shot drops what is left of it. The way back starts
  `RecoilResetDelay` after the turn and takes 0.2 / `RecoilResetSpeed` s. A delay of 0 works. The place in the pattern
  starts again as soon as the view goes back.
- **Sights:** the player's own settings turn them on. A scenario decides `ADSMovSpeed`, `ADSCrouchMovSpeed`,
  `SpreadADS`, `SpreadADSCrouch`, `RecoilScaleADS` and `RecoilScaleADSCrouch`.
- **File format:** a list of `Vector2D` has the same header as other lists of structs, and then two 32-bit numbers for
  each point without names. `format.rs` rejects such lists unless they are empty. This is how the engine stores them;
  no known file has one.

## Plan

1. `format.rs`: read and write lists of `Vector2D`.
2. Model: the places of the bullets, the turns of a pattern with its loop, and what changes with the sights.
3. KovaaKs reader: `PBSi`, `PSRi` and the sights, and no notes for settings that do nothing.
4. Aimbeast writer: the three recoil types, and ammunition for each bullet.
5. The other direction, so that converted scenarios can be converted back.

The tables `bullet_places` and `recoil_patterns` of the recorder for Aimbeast (`record_weapon.py`) are ready to become
tests.
