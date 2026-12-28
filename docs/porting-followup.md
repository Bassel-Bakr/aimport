# Porting follow-up answers (DSH)

Answers to the first follow-up questions (C-001 to C-005), in that
order. Tags: **[confirmed]** is directly verified from a decompiled function, a Blueprint dump
line, an extracted asset, or a reproducible measurement; **[inferred]** follows from confirmed
facts and a stated assumption; **[unresolved]** means the evidence does not decide it and names
what is missing. "dump Lnnnn" is a line in the kismet_pretty Blueprint dump named in the text;
`bc N` is a bytecode offset printed in that dump.

## C-001: Where bots with `KeepSpawnHeightFromGround?` are seen and hit

Sources: `AB_M_BOT.txt` dump (load, component offsets, collision and visibility blocks),
`AB_C_Trainer.txt` decompiled (fire path and `Hit`), `AB_M_BOT.json` asset (SCS component
parents, `CollisionCylinder` BodyInstance), Aimbeast `DefaultEngine.ini` (collision channels and
their trace-type flags).

### 1. The raised components are the hit target; the capsule is not

**[confirmed]** The hitscan fire path calls `LineTraceSingle(self, Start, End, 0, ...)` with
TraceTypeQuery index 0 (`AB_C_Trainer.txt` L439, L11774); the result is cast to `AB_M_BOT_C` and
passed to `Hit(...)` together with `HitComponent` (`AB_C_Trainer.txt` L446-450). TraceTypeQuery
index 0 is ECC_Visibility in this project: collision channel 3 is `ECC_Visibility`, and the
project's traceable channels in enum order are Visibility (index 0), Camera (1), IKTrace (2),
WallDetection (3) - Visibility and Camera are the engine's two built-in trace channels and
IKTrace (ECC_GameTraceChannel3) then WallDetection (ECC_GameTraceChannel5) are the two
`bTraceType=True` entries in Aimbeast `DefaultEngine.ini`; `LineTraceSingle(..., 3, ...)` for
wall/floor checks confirms the last index. See `docs/porting-open-questions.md` "Does the bot
hover or fall?" for the same statement in context.

**[confirmed]** `AB_M_BOT.LoadBotModel` sets the collision responses on every component for
each BotType (dump L6736-6869):

| BotType (Type) | Components that block Visibility (ECC 3) and Projectile (ECC 14) |
|---|---|
| SPHERE (1) | `sphere_c` only |
| BOX (2) | `box_c` only |
| CAPSULE (0) | `c_middle_c`, `c_top`, `c_bottom_c`, `c_head`; `c_head` has collision disabled when `CapsuleHideHead?` is true (dump L6716, L6725) |
| HUMAN (3) | `Mesh` only (`CharacterMesh0`) |

The other components in each branch are set to Ignore (0), so only the visible target pieces
block the shot. Channel 14 is `ECC_GameTraceChannel1`, named Projectile in Aimbeast
`DefaultEngine.ini`; the same active components block it. (The projectile actor's own hit code
was not in the dumps: the collision setup is confirmed, the projectile path is inferred.)
The optional capsule humanoid skin (`Mesh`, shown by `Update Capsule Humanoid Skin`) ignores
Visibility and Projectile in the CAPSULE branch, so a skin does not change the hit target.

**[confirmed]** `CapsuleComponent` (`CollisionCylinder` in the SCS) is not hit: its
BodyInstance has Visibility = Overlap (not Block), Projectile = Ignore, Camera = Overlap, and
`LoadBotModel` never sets a Visibility block on it (its only runtime responses are Pawn
collision channels, dump L6757-6804, and `SetCapsuleSize` calls). It stays the actor's
movement capsule. The shot hit component is therefore one of the raised meshes, not the
grounded capsule.

### 2. The raised height stays fixed while the bot moves

**[confirmed]** `HeightFromGround` is written only inside `LoadBotModel` (dump L6493, L6562,
L6569, L6571, L6575, L6577) and its inputs are assigned only when `LoadBotModel` runs. The
respawn path calls it at dump L5477 (`LoadBotModel(false)`, new profile) and L5498
(`LoadBotModel(true)`, size refresh), and stores `Spawn Point Ground Distance` at dump L5466
(dump L5435 `Respawn Bot At Location & Initiate`). `Spawn Point Ground Distance` is read only
at dump L6493 and L6562. The model load assigns relative offsets once:
`c_middle_c`, `box_c`, `sphere_c` get relative Z = `HeightFromGround` (dump L6608-6611) and
`Mesh` gets relative Z = `HeightFromGround - GetScaledCapsuleHalfHeight()` (dump L6612-6616).

The capsule meshes are children of `c_middle_c` (`AB_M_BOT.json` SCS: `c_middle_c` parent
`CollisionCylinder`, children `c_top` and `c_bottom_c`; `c_head` is a child of `c_top`), so the
single offset on `c_middle_c` carries `c_top`, `c_bottom_c` and `c_head`. The actor moves and
falls with `CharacterMovement`; its children keep their relative transforms.

No tick recomputes the height. The only other writers of the target component positions are
the flying code, which starts from the current position and so keeps the offset:
`LastFlyLocation = <active component>.RelativeLocation` (dump L311) then
`K2_SetRelativeLocation(VLerp(LastFlyLocation, ...))` (dump L3120-3142); the V2 path reads
`K2_GetComponentLocation()`, adds the fly delta, clamps with `Resolve Next Fly Location`, and
writes it back with `K2_SetWorldLocation` (dump L8331-8336, L8361-8370, L3207-3229).
`Update Bot Size By Multiplier` re-applies the stored `HeightFromGround` when it refreshes the
mesh offsets after a size change (dump L7420-7422). The next respawn calls `LoadBotModel`
again and assigns a new `Spawn Point Ground Distance`.

**[inferred]** Consequently a Keep=true bot that has fallen to rest has its capsule centre at
floorZ + HH and its visible/hittable target centre at floorZ + HH + HeightFromGround =
AI_Spawn.Z + HH, where HeightFromGround = AI_Spawn.Z - floorZ was sampled at spawn. The target
keeps that offset while the actor moves or flies; it is raised again only by the next respawn.
For the 10 keep=true installed bots (all SPHERE) this raised, visible and hittable component is
`sphere_c`.

This corrects the earlier conclusion "It does not hover": the actor does not hover, but the
visible target and its hitbox do.

## C-002: Friction in the air and the highest falling speed

Sources: KovaaKs decompiles `prof_readers.txt` (`KB:FUN_141347780`, the
`CharacterProfileNative` reader) and `apply_211f50.txt` (`KB:FUN_141211f50`, the function that
applies a profile to a pawn and its `CharacterMovement`); the executable's `.rdata` constants;
`AB_M_BOT.txt` `Load Bot Config`; the `AB_M_BOT.json` and `AB_C_Trainer.json` CDOs; stock UE4
`CharacterMovementComponent` code (field order, defaults, and the falling/flying call paths).

### 1. KovaaKs keys -> CharacterMovement fields

**[confirmed]** The reader's destinations (profile byte offsets, from `prof_readers.txt`):
`AirControl` +0x74; `AerialFriction` +0x15c; `AerialVerticalTurningFriction` +0x160;
`AerialVerticalBreakingFriction` +0x164; `UseAerialVerticalFriction` +0x168 (byte);
`TerminalVelocity` +0x1c8. `FUN_141211f50` receives the pawn in `param_1` (profile copy at
pawn+0x610, so the runtime offsets are pawn+0x684, +0x76c, +0x770, +0x774, +0x778, +0x7d8) and
gets its `CharacterMovement` through the virtual call at `*param_1+0x630` (`apply_211f50.txt`
lines 108-122). It writes only these two air-friction fields from the new keys (for `BrakingFrictionFactor`, see C-096):

| KovaaKs key | CharacterMovement field (byte offset) | Factor | Where the field acts (stock UE4) |
|---|---|---|---|
| `AirControl` | `AirControl` (+0x1c4) | 1 | MOVE_Falling only: `GetFallingLateralAcceleration` -> `GetAirControl` -> `GetMaxAcceleration` clamp; not used by MOVE_Flying. |
| `AerialFriction` | `FallingLateralFriction` (+0x1d0) | 1 | MOVE_Falling only: `PhysFalling` passes it as `CalcVelocity`'s `Friction`; it damps the horizontal/lateral velocity (the Z component is zeroed around that call and restored). |
| `AerialFriction` | `BrakingDecelerationFlying` (+0x1c0) | × 1000 | MOVE_Flying only: `GetMaxBrakingDeceleration` returns it for `MOVE_Flying`, and `PhysFlying` passes it to `CalcVelocity` as the braking deceleration. |

The field names come from the UE4 `CharacterMovementComponent` declaration order around the
known `AirControl` assignment: BrakingDecelerationWalking +0x1b4, BrakingDecelerationFalling
+0x1b8, BrakingDecelerationSwimming +0x1bc, BrakingDecelerationFlying +0x1c0, AirControl
+0x1c4, AirControlBoostMultiplier +0x1c8, AirControlBoostVelocityThreshold +0x1cc,
FallingLateralFriction +0x1d0. The `CharacterMovement` pointer is assigned at
`apply_211f50.txt` L116 (+0x1c4), L118-119 (+0x1d0 and +0x1c0), L117 (+0x1ac
BrakingFrictionFactor) and L122 (+0x1b4 BrakingDecelerationWalking). The factor at L119 is
`DAT_143e07b14` = **1000.0**, read from `.rdata` at VA 0x143e07b14 (bytes `00 00 7a 44`).
**[inferred]** the deceleration unit is cm/s², the usual UE velocity-acceleration unit; no
explicit unit label exists in the code.

**Corrected on 2026-12-27:** the three vertical frictions do act, through `HandleJump`, on characters that fly (C-100), and
`TerminalVelocity` brakes everybody (C-103). What follows is the older search.

**[unresolved]** `AerialVerticalTurningFriction` (+0x160), `AerialVerticalBreakingFriction`
(+0x164), `UseAerialVerticalFriction` (+0x168) and `TerminalVelocity` (+0x1c8) have no consumer
we could find. Only the reader writes them. `FUN_141211f50` never reads them and does not copy
them to `CharacterMovement`. A displacement scan of all 190,593 functions finds **no**
instruction referencing the pawn-copy offsets +0x770, +0x774, +0x778 or +0x7d8
(`DispFns` scan `dsh-c002/disp_air.txt`, 51 hits, all +0x76c only). A scan requiring the four
profile-relative offsets +0x15c,+0x160,+0x164,+0x168 gives 107 functions
(`dsh-c002/disp_vertall.txt`); the hits are readers/copy constructors or SIMD/other-struct
code (for example `FUN_14121b240` also treats the preceding byte at +0x158 as a float, while
the Character Profile has `HideWeapon` there, so it is not this struct). No function on the
profile-apply path reads them. That means the question "does `TerminalVelocity` limit only
falling or every vertical speed, and is it a hard limit" **cannot be answered from this
build**: no code was found that uses the value. What `0` means is likewise unknown; the field
is stored but not consumed in any path found. This is not a claim that no indirect or
obfuscated use exists; the searches above are the evidence.

**Developer statement about `TerminalVelocity` (not code).** The KovaaK 2.0 patch notes say
`TerminalVelocity` "may be set to a positive value to apply a maximum velocity for falling
characters, or 0 for same behavior as before". That supports a **falling-only** maximum and
**0 = no limit**, consistent with the field name. It does not say whether the cap is a hard
clamp or a smooth drag; the native consumer was not located, so still **[unresolved]**.

### 2. Aimbeast: what friction in the air exists

**[confirmed]** Both `AB_M_BOT` and `AB_C_Trainer` use the stock `CharacterMovementComponent`.
Their serialized component data has no `FallingLateralFriction`,
`BrakingDecelerationFalling` or `BrakingDecelerationFlying` override (the two assets contain
none of those names; `AB_M_BOT`'s `CharMoveComp` only serializes
`NetworkSmoothingMode`, `bUseAccelerationForPaths`, `bUseFixedBrakingDistanceForPaths`).
The UE4 class defaults therefore apply: **FallingLateralFriction = 0,
BrakingDecelerationFalling = 0, BrakingDecelerationFlying = 0, BrakingFriction = 0,
BrakingFrictionFactor = 2.0**. In `MOVE_Falling` that means `CalcVelocity` is called with
`Friction = 0` and `BrakingDeceleration = 0`: there is no lateral air friction and no
falling braking; gravity still acts vertically. The player CDO overrides (only) what the
blueprint serializes: `AirControl = 0.5`, `AirControlBoostMultiplier = 1.0`,
`AirControlBoostVelocityThreshold = 15.0`, `GroundFriction = 4.0`, `MaxAcceleration = 4096`,
`GravityScale = 2.2`, `JumpZVelocity = 900`, `MaxStepHeight = 70`. Bots copy from the `.bot`:
`AirControl`, `GroundFriction`, `BrakingFrictionFactor = BrakingFriction`,
`BrakingDecelerationWalking = BrakingDeceleration`, `GravityScale`; `Load Bot Config` does not
set any falling/flying friction field (`AB_M_BOT.txt` dump L6164-6174, L5845-5851). **[inferred]**
the same UE4 defaults apply to both; the values are not serialized because they equal the
class defaults. (In MOVE_Flying stock UE4 uses `0.5*PhysicsVolume.FluidFriction` as the
`CalcVelocity` friction and `BrakingDecelerationFlying` for braking; the value of the game's
volume `FluidFriction` was not measured.)

**[confirmed]** Aimbeast's own terminal-velocity limiter is separate from these
`CharacterMovement` fields and is not jetpack-only. `AB_M_BOT.ReceiveTick` calls
`Check & Limit Terminal Velocity` every tick for every bot (`AB_M_BOT.txt` dump L2452-2456,
bc 59632; the function body is L8026-8041). At bc 0 it returns unless the bot's
`LimitTerminalVelocity?` is true; it does not check `Fly System` or `Jetpack Activated`.
When `Velocity.Z < 0` and `abs(Velocity.Z) > TerminalVelocity`, it writes
`Velocity.Z = FInterpTo(Velocity.Z, -TerminalVelocity, Delta, TerminalVelocityDrag)` back
into `CharacterMovement.Velocity`, leaving X and Y unchanged. In UE, `FInterpTo` with an
interp speed <= 0 returns its target, so `TerminalVelocityDrag = 0` is a **hard clamp** to
exactly `-TerminalVelocity` on the first tick; a positive drag approaches the limit
exponentially. This acts whenever the bot has downward vertical velocity, in any movement
mode.

### 3. Is there an Aimbeast setting equivalent to `AerialFriction`?

**[confirmed] No.** No `.bot`, `.char` or Blueprint assignment writes
`CharacterMovement.FallingLateralFriction` or `BrakingDecelerationFlying`. `AirControl` in
Aimbeast is the same field as KovaaKs `AirControl` (1:1) and is not equivalent to
`AerialFriction`. `BrakingFrictionFactor` (Aimbeast `BrakingFriction`) is not a substitute:
in `MOVE_Falling` with `Friction = FallingLateralFriction = 0` it multiplies zero. Aimbeast's
terminal limit is the separate `Check & Limit Terminal Velocity` in `AB_M_BOT.ReceiveTick`
(not jetpack-only; see above): every tick, for any bot with `LimitTerminalVelocity?` true
and downward speed above `TerminalVelocity`, it clamps or interpolates `Velocity.Z` to
`-TerminalVelocity` using `TerminalVelocityDrag` (0 = hard clamp). KovaaKs also has a
`TerminalVelocity` key, which works differently: it brakes the whole speed (C-103).

## C-003: Spread, in both games

### Aimbeast: five spread keys and the exact cone

Sources: `D:\Projects\aimbeast-reverse-engineer\notes\decompiled\AB_C_Trainer.txt` (the
decompiled `AB_C_Trainer` Blueprint), function `GetShotLinetracePositions` at lines
5106-5138; the weapon copy sites at lines 3803-3807 and 5227-5231; UE4
`UKismetMathLibrary::RandomUnitVectorInConeInDegrees` semantics.

**[confirmed]** `GetShotLinetracePositions` computes the shot direction for a shot; the same
function feeds the calls to `LineTraceSingle` used as the hit trace (for example
`AB_C_Trainer.txt` lines 439 and 11774). The five keys enter as follows:

1. `Speed = VSize(GetVelocity())` (lines 5121-5122).
2. The velocity ceiling comes from the stance: `CrouchMovSpeed` / `ADSCrouchMovSpeed` when
   crouching, otherwise `MovSpeed` / `ADSMovSpeed`, selected by `isCrouching?` and
   `IsADSing?` (lines 5118-5120).
3. `Base = MapRangeClamped(Speed, 0, ceiling, Spread, SpreadMoving)` (line 5123). So
   **`Spread` is the base at zero velocity and `SpreadMoving` is the base at or above the
   stance's movement-speed ceiling**; in between is linear and clamped to those two values.
4. A stance multiplier is applied (lines 5124-5127): standing + hip = `1.0`; standing + ADS
   = `SpreadADS`; crouching + hip = `SpreadCrouch`; crouching + ADS = `SpreadADSCrouch`.
5. `HalfAngleDegrees = Base * multiplier / 20.0` (the multiply at line 5129 and the
   `Divide_FloatFloat` by 20.0 at line 5131).
6. The direction is the camera forward plus the recoil offset, then
   `RandomUnitVectorInConeInDegrees(Direction, HalfAngleDegrees)` (lines 5128-5132); the
   endpoint is camera location + 100000 * that unit vector (lines 5133-5136).

So the unit of the `.weap` values is **1/20 degree**, and the number passed to
`RandomUnitVectorInConeInDegrees` is a **half-angle in degrees**: a raw value `v` gives a
half-angle of `v / 20` degrees and a full cone opening of `2*v/20 = v/10` degrees.
`RandomUnitVectorInConeInDegrees` picks a vector inside a circular cone; Aimbeast has no
square-spread switch among these keys. Every shot uses the same formula - there is no
separate first-shot branch (lines 5106-5138 are the only direction builder used by the
`LineTraceSingle` shot paths inspected). **[confirmed]**

The five keys in one table:

| Key | Role | Formula / selection |
|---|---|---|
| `Spread` | base at zero velocity | `MapRangeClamped(Speed, 0, stance ceiling, Spread, SpreadMoving)` at Speed 0 |
| `SpreadMoving` | base at/above the stance's speed ceiling | same MapRangeClamped at the far end |
| `SpreadADS` | standing ADS multiplier | multiplies Base when standing and `IsADSing?` |
| `SpreadCrouch` | crouching hip-fire multiplier | multiplies Base when crouching and not ADS |
| `SpreadADSCrouch` | crouching ADS multiplier | multiplies Base when crouching and `IsADSing?` |

**A player who cannot walk [read in the code].** With a speed ceiling of 0, the range of step 3 is empty. Then
`MapRangeClamped` returns its far end for a speed of 0 (`0x140a81540` in KovaaKs' copy of the engine), so
`SpreadMoving` counts alone, although the player stands. KovaaKs takes the stationary tuple for such a
player (`FUN_141237820`). So a new Aimbeast weapon gets the spread of standing in both keys then, and
`SpreadMoving` is read as the spread of standing if `MovSpeed` is 0. 11 installed scenarios have such a player and
two different values, such as e1se One Tap EASY, with 0 degrees for standing and 100 for moving.

Correction to an earlier claim: the strength of Aimbeast's spread is no longer an estimate;
the code above gives the exact formula (previous converter notes said "the strength of
the spread is an estimate").

### KovaaKs: the four numbers, first shot, cone and square

Sources: native decompiles from the UFunction exec-thunk table: `HandleSpread` ->
`FUN_14122f160`, `GetCircleSpreadRotation` -> `FUN_14122d1f0`, `GetSquareSpreadRotation` ->
`FUN_14122e8c0`, `GetPerBulletSpread` -> `FUN_14122d820`, `GetHitscanDestination` ->
`FUN_14122d3d0` (`%TEMP%/dsh-c003-agent/spread_impl.txt`, `spread_core.txt`); firing update
`FUN_1412318f0` (`spread_math.txt`); tick spread update `FUN_141238160` -> `FUN_14122f160`.
The weapon holds a copy of the 0x458-byte profile at weapon+0x11d0; the SpreadSSA tuple is at
weapon+0x12c4 = profile+0xf4, in file order.

**The four numbers, in order [confirmed]:** `SpreadIncreasePerShoot`,
`SpreadDecreasePerSecond`, `MinimumSpread`, `MaximumSpread`. The UDS asset `StanceSpread`
defines its StructData in that order (converted asset JSON; fields
`SpreadIncreasePerShot_2_...`, `SpreadDecreasePerSecond_6_...`,
`MinimumSpread_10_...`, `MaximumSpread_7_...`), and the runtime `WeaponSpreadNative` struct
fields at +0/+4/+8/+0xc are read in the same sequence by `FUN_1412318f0`: +0x350 increase,
+0x354 decrease per second, +0x358 lower bound, +0x35c upper bound. So
`SpreadSSA=1,1,-1,5` means **+1 degree per shot, 1 degree per second decay, minimum -1,
maximum 5**. (The file reader writes the four numbers sequentially to profile offsets
0xf4/0xf8/0xfc/0x100.)

**Which number is the first shot [confirmed].** The firing function `FUN_1412318f0` calls
the shot-direction functions first and only afterwards updates the spread state:
`CurrentSpread = clamp(CurrentSpread, MinimumSpread, MaximumSpread) + SpreadIncreasePerShoot`
and stores it at weapon+0x2d0 **without capping the stored value** at MaximumSpread. It then
caps a local copy at MaximumSpread, subtracts `SpreadDecreasePerSecond * dt`, and clamps
that to `[MinimumSpread, MaximumSpread]` to write `NextSpread` (weapon+0x2f0). The next
tick, `FUN_141238160` -> `HandleSpread` (`FUN_14122f160`), decays the stored CurrentSpread by
`dt * SpreadDecreasePerSecond` and clamps it to `[MinimumSpread, MaximumSpread]`; if
MaximumSpread <= 0 it sets CurrentSpread = MinimumSpread. So the spread after a shot can
be above MaximumSpread by the increment until the next tick; the cap is applied then, not
at once in `FUN_1412318f0`. The shot-direction function clamps the value it uses to
[0, 360].

- The **first shot** uses the resting `CurrentSpread` - the clamped floor, not the
  per-shot increment. For a tuple with MinimumSpread <= 0 the first shot is therefore
  effectively **0 degrees**; if MinimumSpread is positive, the resting/first-shot value is
  MinimumSpread. For `[1,1,-1,5]`: first shot 0°, then the shot adds 1° -> the next shot is
  at most 1°; the next adds to at most 2° ... up to the MaximumSpread 5° cap applied on the
  following tick (with 1°/s decay between them).
- The first number (`SpreadIncreasePerShoot`) is added only **after** a shot, the second
  number is the decay rate per second, MinimumSpread is the floor (resting value), and
  MaximumSpread is the cap.

**Degrees and half-angle [confirmed].** `FUN_14122d1f0` takes
`S = clamp(CurrentSpread, 0, 360)`, draws `r = (rand()&0x7fff)/32767 * S` and
`theta = (rand()&0x7fff) * (2*pi/32767)`, and returns
`FRotator(Pitch = r*cos(theta), Yaw = r*sin(theta), Roll = 0)`. The rotator is in degrees
(it is composed through the UE rotator-to-quat/quat-to-rotator functions, which use pi/180
and 57.2958) and is applied to the aim vector. Thus `CurrentSpread` is the **maximum
deflection in degrees = cone half-angle**; the full cone opening is `2*S` degrees. The radius
`r` is drawn uniformly in [0,S] and `theta` uniformly in [0,2*pi), without a square root, so
the shots are uniform in the angle from the centre and **not** uniform in area: half of them
are within S/2, which is a quarter of the area.

**Aimbeast's `RandomUnitVectorInConeInDegrees` is the stock UE4 function.**
**[confirmed from the UE4 engine source; same function present in the Aimbeast exe]** The
Blueprint node `RandomUnitVectorInConeInDegrees(ConeDir, halfAngleDeg)` calls
`RandomUnitVectorInConeInRadians` -> `FMath::VRandCone(Dir, halfAngleRad)`: draw
`Theta = 2*pi*U` and `Phi = acos(2*V - 1)`, then fold `Phi = fmod(Phi, halfAngleRad)` and
rotate Dir around the two axes. The `Phi` distribution is the sphere-point density folded
onto [0, halfAngle]; for the tiny Aimbeast spread angles this is almost uniform in the
angle, not uniform in solid angle. So for small angles both games spread their shots in the
same way, and only the largest angle has to be converted.

**`CircularSpread=false` is a square [confirmed].** The two functions test the same byte
(`weapon+0x1458` = profile+0x288 CircularSpread): the circle function returns zero when the
flag is false; the square function returns zero when the flag is true. With `CircularSpread`
false, `FUN_14122e8c0` draws three independent uniform values in `[-S,+S]` degrees for Pitch,
Yaw and Roll. Pitch and Yaw form a square in angle space (each independently in [-S,+S],
corners up to ~S*sqrt(2)), not a disc of radius S. Roll does not change the aim direction.

**Which of the eight tuples is selected [confirmed].** The last three letters are
`[S/M stationary/moving][S/C standing/crouching][H/A hip/ADS]`: SSH/SSA/SCH/SCA are the
stationary tuples (weapon+0x1304/0x12c4/0x1314/0x12d4), MSH/MSA/MCH/MCA the moving tuples
(+0x1324/0x12e4/0x1334/0x12f4). `HandleSpread` picks by the ADS flag and crouch state.
`FUN_141237820` computes horizontal speed = hypot(vx, vy); speed <=
`SpreadStationaryVelocity` (weapon+0x145c = profile+0x28c) uses the stationary tuple, and
above it linearly blends toward the moving tuple (upper endpoint ~0.95 * owner MaxSpeed;
the identity of owner+0x660 as MaxSpeed is [inferred]). There is no hard switch at the
threshold.

**Run outside the game [confirmed]** (both builds, see C-027). `NextSpread` takes away
`SpreadDecreasePerSecond * TimeBetweenShots`, not `dt`. With steady fire, the angle is the largest one
minus the recovery in the pause between two shots without one frame. From 95% of `MaxSpeed` on, the
moving numbers count alone. In a circle, up is `r*sin(theta)` and sideways `r*cos(theta)`.

The spread only grows if a shot adds more than the recovery of the whole pause. AimPort takes 240 frames
a second for that one frame, which matters for 4 installed scenarios. A player who crouches keeps the
spread of standing, which the report says in 450.

## C-004: The two jetpack settings for air control

Sources: `AB_M_BOT.txt` dump: `Update Jetpack Air Control` entry at L4520-4526 (wrapper at
L4567-4570 calls the ubergraph at bytecode 105811); the calls in the ubergraph at L196-198,
L213-215, L4474-4476, L4490-4492; Reset Bot Variables at L5800-5802; Load Bot Config
L6039-6040 and L6167; LoadBotModel at L6479-6873; `AB_M_BOT.json` default object.

**1. Yes: the fields are read, at one place.** **[confirmed]** `Update Jetpack Air Control`
(bc 105811, dump L4520-4526) is the only reader:

- bc 105811 (L4521): `if not self.Jetpack Override Air Control` -> return; nothing is written.
- bc 105835 (L4523): when the override is on and `Jetpack Activated` is true ->
  `CharacterMovement.AirControl = self.Jetpack Air Control` (plain assignment, no factor, no
  blend, no other movement field).
- bc 105885 (L4525): override on and `Jetpack Activated` false ->
  `CharacterMovement.AirControl = self.AirControl` (the bot's normal air control).

It runs only on state transitions, not every tick: activation (`Jetpack Activated = true`,
bc 4643, L196-198), deactivation at bc 5114 (L213-215), the ceiling-blocked deactivation in
Jetpack Apply Force at bc 105340 (L4474-4476), successful TryStopJetpack at bc 105566
(L4490-4492), and Reset Bot Variables at bc 949 (L5801-5802). It is not called by Load Bot
Config, LoadBotModel or Load Data From Profile. So a configured value first takes effect at
the first jetpack activation, and deactivation restores `self.AirControl`. **[confirmed]**

**2. Load Bot Config copies both fields; LoadBotModel does not touch them.** **[confirmed]**
In `Load Bot Config` (function at dump L5825-6271), bc 9660 (dump L6039) does
`self.Jetpack Override Air Control = self.Bot_SGO.self.JetpackOverrideAirControl` and bc 9701
(L6040) does `self.Jetpack Air Control = self.Bot_SGO.self.JetpackAirControl`. Both are in
the shared main body, so both the TDS and LEGACY branches execute them. The same function
later sets `CharacterMovement.AirControl = self.AirControl` at bc 15786 (L6167) from
`Bot_SGO.AirControl` (bc 899, L5850), and it does not call Update Jetpack Air Control itself.
`LoadBotModel` (L6479-6873) has no reference to either jetpack field or to AirControl; the
only other occurrences of the names in the whole dump are the Update function and its calls
above. `Load Data From Profile` has none either. So the game does not ignore the fields if a
`.bot` record contains them.

**Defaults, and what happens with the installed bots.** **[inferred]** from the CDO and the
missing records: `Default__AB_M_BOT_C` serializes `Jetpack Air Control = 0.5` and leaves
`Jetpack Override Air Control` absent (zero/false). The Bot SGO CDO has the same defaults
(docs/aimbeast-sgo-format.md L881-882). No installed `.bot` serializes either record, so the
copied values are `Override = false`, `Jetpack Air Control = 0.5`; at bc 105811 the function
returns immediately and never touches AirControl. The branch is therefore dead for the
shipped bots. A `.bot` that adds `JetpackOverrideAirControl = true` and a
`JetpackAirControl` value would take effect as described above after the loader accepts the
records **[unresolved: the exact native default-fill/record-acceptance path for absent or
new records was not decompiled]**.

**Correction to the Q8 table.** The three shipped jetpack bots do **not** leave `AirControl`
absent: AIR BEGINNER has 0.5, AIR KVAKA 0.25, AIR JETPACK 1.0. Only
`JetpackOverrideAirControl` and `JetpackAirControl` are absent. Also the old note "CDO: Air
Control 0.5" was the `Jetpack Air Control` CDO field, not `self.AirControl` (CDO 0.0). The
Q8 table and the Update sentence in `docs/porting-open-questions.md` have been corrected
accordingly.

## C-005: Recoil and knockback

### Aimbeast recoil

Source: `D:\Projects\aimbeast-reverse-engineer\notes\decompiled\AB_C_Trainer.txt`:
`GetRecoilYawAndPitchStrenght` L4968-5040, `UpdatePlayerYawAndPitch` L4962-4966,
`AddRecoil_TL`/`ResetRecoil_TL` setup at L3815-3818, `ResetRecoil` at L2708-2719,
`UpdateCharacter` / tick at L1478-1506; Aimbeast engine config `BaseGame.ini` L125-128 and
`DefaultInput.ini` L8-9; timeline templates in `AB_C_Trainer.json`.

**Random recoil type (`RANDOM`, `PREDICTIVE (Multishot)`, any unknown value).**
**[confirmed]** `GetRecoilYawAndPitchStrenght` (L4968-5040, ubergraph bc 235-690) does:

1. Select the stance factor `s` from four keys (the same `SelectFloat(A,B,cond)` form as the
   spread code, `cond ? A : B`): `RecoilScaleADSCrouch` when crouching and ADS;
   `RecoilScaleCrouch` when crouching only; `RecoilScaleADS` when ADS only; `RecoilScale`
   otherwise (L4977-4980, 5001-5003).
2. Draw `v = RandomFloatInRange(MinRecoilVerticalStrength, MaxRecoilVerticalStrength)` and
   `h = RandomFloatInRange(MinRecoilHorizontalStrength, MaxRecoilHorizontalStrength)`
   (bc 345/571).
3. `Pitch = -v * (s * 0.4)` and `Yaw = h * (s * 0.4)` (bc 446-663).
4. `UpdatePlayerYawAndPitch` adds `Yaw` to `AddControllerYawInput` and `Pitch` to
   `AddControllerPitchInput` (L4962-4966). Aimbeast's `BaseGame.ini` has
   `InputYawScale = 2.5` and `InputPitchScale = -2.5`; the 0.4 and 2.5 cancel. So the
   effective camera change is **pitch = +v * s degrees (up), yaw = +h * s degrees (right)**
   for positive values; a negative horizontal draw goes left.

Therefore **[confirmed, degrees reading supported by config]**: `Min/MaxRecoilVerticalStrength`
is the uniform range of the upward kick in **degrees per shot at scale 1** (vertical is
forced upward by the negation); `Min/MaxRecoilHorizontalStrength` is the signed uniform
range in degrees per shot. `RecoilScale`, `RecoilScaleADS`, `RecoilScaleCrouch`,
`RecoilScaleADSCrouch` multiply the kick (1 = the listed strengths). One random draw is made
per shot (`AddRecoil` is called once per shot; ubergraph bc 76382).

**`RecoilSpeed` is a rate multiplier, not degrees per second and not seconds.**
**[confirmed]** At L3815-3818 the code calls `AddRecoil_TL.SetPlayRate(RecoilSpeed * 5.0)`.
Both timelines have length 1.0 s and a linear alpha curve (AB_C_Trainer.json timeline
exports), so the time to reach the full per-shot kick is **0.2 / RecoilSpeed seconds**
(1.0 -> 0.2 s). The total angle does not depend on RecoilSpeed. The reset timeline is
`ResetRecoil_TL.SetPlayRate(RecoilResetSpeed * 5.0)`; the return takes
`0.2 / RecoilResetSpeed` seconds after `RecoilResetDelay`. `Reset Recoil?` gates that reset.
Kicks accumulate in the recoil state (`AddedPitch&YawAbsolute`), and each new shot restarts
the add timeline. **[confirmed]** (Timeline easing implementation is the standard UE
timeline; details of its interpolation are not needed for the unit.)

**Predictive recoil type (`PREDICTIVE`, `PREDICTIVE (CSGO)`).** **[confirmed]** It uses the
same stance scale but reads the `RecoilPattern` array: with pattern points p[i], the
per-shot pitch/yaw delta is `(p[i] - p[i-1]) / 500 * s * 5`; after the camera's 2.5 input
scale that is `(p[i] - p[i-1]) * s * 0.025` degrees (loop from `RecoilLoopEnd` back to
`RecoilLoopStart`). All 62 installed `.weap` files have an empty pattern and
`EnableRecoil? = false`, so this path is unused by the shipped corpus.

### Aimbeast knockback

**[confirmed]** `ApplyKnockback(StartPoint, ImpactPoint, Target)` at
`AB_C_Trainer.txt` L4199-4213 is called immediately after the hitscan `Hit(...)` only when
the hit actor is an `AB_M_BOT` (L446-452):

1. `grounded = NearlyEqual_FloatFloat(Target.HeightFromGround, 0.0, 0.5)`.
   `k = SelectFloat(GroundKnockback, AirKnockback, grounded)` (grounded -> GroundKnockback,
   otherwise AirKnockback); if `k == 0` it returns.
2. `dir = GetDirectionUnitVector(StartPoint, ImpactPoint)` = normalize(ImpactPoint -
   StartPoint).
3. `vec = dir * (k * 100.0)`; `Target.LaunchCharacter(vec, false, false)`.

So the launch velocity is **`100 * k` cm/s along the shot ray** (StartPoint is
`FHitResult.TraceStart`, the camera; ImpactPoint is the hit point). `LaunchCharacter` with
both override flags false adds `vec` to the bot's existing velocity; the cm/s unit is the
UE convention **[inferred]**, the 100.0 factor is in the bytecode. The `grounded` test is
**not** a floor or movement-mode test: `HeightFromGround` is the bot's stored spawn-height
offset from C-001 (0 for ordinary spawns, nonzero when Keep/random offset was applied), so
"AirKnockback" is selected by that stored offset. For projectile weapons the code copies
`GroundKnockback` and `AirKnockback` to the spawned `AB_Projectile` (L409-410), which pushes by the
same factor but chooses by whether the bot is on the ground (C-028).
In the installed weapons (62 `.weap` records scanned) both fields are 0, so this is a no-op
for the shipped content.

### KovaaKs recoil

**Run outside the game [confirmed]** (both builds, see C-027). Each shot draws the kick up as
`MinRecoilUp + (MaxRecoilUp - MinRecoilUp) * u`, and the one to the side in the same way with another
number. Both are multiplied by `FirstShotRecoilMult` for the first shot, by the charge, and by
`RecoilCrouchScale` and `RecoilADSScale`. The kick is spread evenly over `TimeToRecoilPeak`. With
`RecoilAutoReset`, the view goes back evenly over `TimeToRecoilReset`, except for the part of the last
frame. Each shot starts this anew and drops what is left of the kick before. The state is at weapon+0x2d8
(1 is the kick, 2 the way back), the times are at weapon+0x135c and +0x1360. Knockback is in C-009.

So with fast shots, each kick only counts by `min(1, TimeBetweenShots / TimeToRecoilPeak)`. Only D2 SMG
Static Pressure Tracking is that fast. The same would hold for the way back of `RecoilAutoReset`, which
only Surge Tags Training Clicking and Valorant Fireworks Flick Horizontal - Far reach if the player
clicks as fast as possible. This is not converted.

## C-006: Corrections to C-002 and C-003

All three corrections are applied in place above.

1. **[confirmed] Aimbeast's terminal-velocity check is not jetpack-only.**
   `AB_M_BOT.ReceiveTick` calls `Check & Limit Terminal Velocity` every tick for every bot
   (`AB_M_BOT.txt` L2452-2456, bc 59632; function L8026-8041). The function returns only if
   `LimitTerminalVelocity?` is false or `Velocity.Z >= 0` or `abs(Velocity.Z) <= TerminalVelocity`;
   otherwise it sets `Velocity.Z = FInterpTo(Velocity.Z, -TerminalVelocity, Delta,
   TerminalVelocityDrag)` and writes it to `CharacterMovement.Velocity`. It is the counterpart
   of KovaaKs `TerminalVelocity`. UE's `FInterpTo` returns Target when InterpSpeed <= 0, so
   `TerminalVelocityDrag = 0` is a **hard limit** to exactly `-TerminalVelocity` on that tick;
   positive drag approaches it exponentially. Corrected in C-002 sections 2 and 3.
2. **[confirmed] Aimbeast's cone vector is the stock UE4 `FMath::VRandCone` distribution.**
   `UKismetMathLibrary::RandomUnitVectorInConeInDegrees` -> `RandomUnitVectorInConeInRadians`
   -> `FMath::VRandCone(Dir, halfAngleRad)`: `Theta = 2*pi*U`, `Phi = acos(2*V - 1)`, then
   `Phi = fmod(Phi, halfAngleRad)`, then the two rotations. This is not uniform in solid angle
   or area; the folded distribution is almost uniform in the angle for small half-angles.
   The Aimbeast exe contains the same UFunction names; the implementation matches the stock
   engine function. Corrected in C-003's "Degrees and half-angle" paragraph.
3. **[confirmed] KovaaKs `CurrentSpread` is not capped immediately.** `FUN_1412318f0` stores
   `clamp(CurrentSpread, Min, Max) + SpreadIncreasePerShoot` at weapon+0x2d0 without capping it.
   It caps only a local copy to compute `NextSpread` (+0x2f0) = `clamp(copy - DecreasePerSecond*dt,
   Min, Max)`. The next tick, `HandleSpread` (`FUN_14122f160`) subtracts
   `dt * SpreadDecreasePerSecond` and clamps stored CurrentSpread to `[Min, Max]` (or sets it
   to Min if Max <= 0). Corrected in C-003's "Which number is the first shot" paragraph.

## C-007: Targets that are lower than their body

Sources: `AB_M_BOT.txt` full text search: every occurrence of `HeightFromGround` is in
LoadBotModel (L6492-6577, 6592-6616), Update Bot Size By Multiplier (L7420-7422), the flight
code's stored current-position reads (L311-3142, 8331-8370), and the selection of the target
component; `AB_C_Trainer.txt` L4202 and L4206 (the only comparisons).

**No clamp and no `> 0` test exists.** **[confirmed]** A full search of the 8,585-line AB_M_BOT
dump finds these occurrences of `HeightFromGround` / `HeightFromGroundMin`:
`LoadBotModel` copies `HeightFromGroundMin` / `HeightFromGroundMax` from Bot_SGO (L6553-6554),
selects `HeightFromGround = RandomHeightFromGround? ? RandomRange(Min,Max) : Min` at L6561-6577
for Keep=false, and uses the same value with no sign check; the input is a plain float and
there is no `FClamp`, `FMax`, `> 0` or `>= 0` test on it. It is used directly as relative Z:
`c_middle_c`, `box_c`, `sphere_c` get `(0,0,HeightFromGround)` (L6608-6611) and `Mesh` gets
`HeightFromGround - GetScaledCapsuleHalfHeight()` (L6612-6616). Those calls are
`K2_SetRelativeLocation(..., false, ..., true)` - no sweep, teleport - so the negative
offset is not blocked. A negative value simply puts the visible/hittable target that far
below the actor. The capsule of a `SPHERE` bot is exactly as large as its target
(`docs/porting-open-questions.md`, section 7), so with 0 the target touches the floor, and
`HeightFromGround = -radius` would put its centre on the floor.

The other code does not treat a negative differently: **Update Bot Size By Multiplier**
(L7420-7422) computes `HeightFromGround - fitted relative Z * 90` with no clamp; the flight
code starts V1 from `LastFlyLocation = <active component>.RelativeLocation` (L311) and V2
from `K2_GetComponentLocation()` (L8331-8370, L3207-3229), both include the negative offset,
and `Resolve Next Fly Location` (L7560-7583) only clamps absolute Z to `GroundWallZ + 2` /
`TopWallZ - 2` - there is no zero check and no `HeightFromGround > 0` branch. The wall
distance code (`CheckWallDistance` entry L3148; `Get Wall Detection Vectors New` L8487)
does not read HeightFromGround at all; it traces from the relevant sockets/components. The
only comparisons of HeightFromGround in the decompiled code are the two
`NearlyEqual_FloatFloat(Target.HeightFromGround, 0, 0.5)` tests in
`AB_C_Trainer.ApplyKnockback` (L4202, L4206): |HeightFromGround| <= 0.5
is "grounded" for choosing GroundKnockback; any larger magnitude, positive or negative
(including -radius when radius > 0.5), chooses **AirKnockback**. The sign itself does not
change that test: the magnitude does. **[confirmed]**

So writing `HeightFromGroundMin = -radius` with Keep=false and Random=false is allowed by
the bot code; the one indirect consequence to know is that the bot then counts as
"not grounded" for the Aimbeast knockback factor selection.

**From Aimbeast to KovaaKs.** The reader takes a negative height as it is since 2026-12-28, and as 0 before. The target and the body are
the same in KovaaKs, and the engine moves a body out of the floor, so the report says that such a target can be in the ground. None of the
installed bots has a negative height.

## C-008: KovaaKs speeds that depend on the direction

Addresses are from the analysed exe (built 2026-09-28). The installed one (built 2026-12-10) has
the same two formulas at 0x141072160 and 0x141063fc0.

**Keys and fields [confirmed].** `FUN_141347780` reads the keys into the profile, and
`FUN_140ec70e0` copies them to pawn+0x610: `StrafeSpeedMult` pawn+0x77c, `BackSpeedMult` +0x780,
`ForwardSpeedBias` +0x7a8.

**Speed [confirmed].** `SetMoveSpeed` (`FUN_1412128d0`) runs every 0.02 s for the player and for
bots. F and R are the forward and the right input, which are -1, 0 or 1 for a bot:

| Input | Highest speed along the direction of movement |
|---|---|
| F > 0, any R | `MaxSpeed` |
| F = 0, R not 0 | `MaxSpeed * StrafeSpeedMult` |
| F < 0, R = 0 | `MaxSpeed * BackSpeedMult` |
| F < 0, R not 0 | `MaxSpeed * (BackSpeedMult + (1 - BackSpeedMult) / 3)` |

Nothing is blended by angle or clamped, and `StrafeSpeedMult` never acts on a diagonal. While
crouching, `MaxSpeed` is blended to `MaxCrouchSpeed` first. The result is written to
`MaxWalkSpeed` and `MaxFlySpeed`, so it acts on the ground, in the air and in flight. With
`EnableQuakeMovement`, `MaxAirSpeed` replaces it in the air. Acceleration and friction do not
depend on the direction.

**Direction [confirmed].** `BiasMovementSpeeds` (`FUN_1412044d0`) multiplies F by
`ForwardSpeedBias` B if B > 1, and divides R by B if 0 < B < 1. 0 and less act like 1. The input is
then cut to length 1, and `SetMoveSpeed` uses F and R from before that. So B never changes the
speed. It only turns diagonals: forward to sideways is B to 1.

**In the air.** Both formulas hold there too, and so do the angles of Aimbeast below if `ForceMaxAirAcceleration?` is on (C-012).
Until 0.1.0-beta.2, the simulation only used them on the ground. A floating bot moved straight ahead or diagonally at 45 degrees
at its whole speed, whatever its settings are.

**What is forward for a bot.** The yaw of its own aim [confirmed], so the direction to the player
only as far as it aims well. A bot with `NoAiming` keeps the yaw of its spawn (C-071).

**How a bot chooses F and R [confirmed]** (`FUN_1411d9b10`). F is 1 if it is farther away than
`MaxTargetDistance`, and -1 if it is nearer than `MinTargetDistance`. Otherwise it is the
forward/back state, which is always 1 or -1, if `ToggleForwardBack`, and else 0. R is the
left/right state if `ToggleLeftRight`, and 0 during the pause between two strafes.

**Aimbeast [confirmed].** `ForwardAngleMultiplier` and `BackAngleMultiplier` place the goals of the
diagonals at (500 * multiplier, 500) (`AB_M_BOT.txt` L6762-6785), which is the same ratio as B to 1.
`BackAngleMultiplier` only counts from `GameVersion` 1.6 on. A bot has one `MovementSpeed`, and
nothing makes one direction slower. It gets the mean of its speeds, which C-085 describes.

**Corpus** (1,888 scenarios, with bots in rotations): a key differs from 1 in 446 and changes how a
bot moves in 386, of which 311 all the time and the others only while a distance limit pushes the
bot. B acts through the timers in 283, `BackSpeedMult` in 55. `StrafeSpeedMult` acts in 23, and is
set without any effect in 47.

**Slower after jumps [read in the code].** With `JumpSpeedPenaltyDuration` (+0x7b8) and `JumpSpeedPenaltyPercent` (+0x7bc) above 0, the speed is multiplied
by `1 - min(1, JumpSpeedPenaltyPercent)` for that time (`FUN_14106fd70` of 3.9.16). It is `OnComponentHitCapsuleComponent`, so it
only runs when the body hits something, and it only does that if `IsMovingOnGround` (+0x568 in the table 0x143de0ff8 of the movement component, 0x141043100;
+0x560 is `IsFalling`) differs from `bLastOnGround` (+0xd99). That is 0 at a spawn, and no code of the exe changes it. The tick of the Blueprint `FPSCharacter` sets it to
`IsMovingOnGround` **[read]**, so a hit only counts if that has changed since the last tick. **Open:** whether a bot that lands counts as on the ground already when
its hit comes, and so after which hits the penalty comes. Only two installed scenarios have both settings: "MSS Raspberry v2" and "VSFSI Raspberry 85%". AimPort does not convert or play that yet, and the report says so.

**Unresolved.** The names of other factors of the speed, which are the same in every direction except
for that of a sprint (+0xd8c, with a switch for each direction at +0xd90 to +0xd93). Nothing was measured in the running games.

## C-009: KovaaKs knockback of weapons

Addresses in this and the next section are from the analysed exe (built 2026-09-28).

**[confirmed]** `FUN_141203a50(victim, source, a, b)` adds this to the velocity of the victim, in cm/s:

`normalize(victim - source) * damage * factor * DamageKnockbackFactor`

- `a` is the damage of the hit, and `b` is `KnockbackFactor` if the victim stands or walks on the
  ground, or `KnockbackFactorAir` if it falls or flies. `DamageKnockbackFactor` is the victim's
  (character+0x65c).
- The function multiplies by 100 and calls `AddImpulse` of the movement component (the call
  `+0x810`), which divides by `Mass`. The constructor sets `Mass` to 100, so both cancel out.
- The direction has three dimensions and starts at the root of the shooter, or at the blast.
- Example: damage 25, factor 4 and `DamageKnockbackFactor` 8 give 800 cm/s.
- `FlatKnockbackHorizontal` and `FlatKnockbackVertical` of the weapon come on top, as in C-010.

**Off the ground, and through the air [run]** (3.9.10 and 3.9.16, 1,500 random hits of 5 s each, which both gave the same to the last digit).
A push up only lifts a body off the ground if it is faster than what gravity takes in one frame. In the air, a body moves by the
mean of its speeds before and after the gravity of the frame, so it takes the same way at each frame rate: `½ · g · t²`. Until 2026-12-27,
AimPort lifted a player with any push, and moved bodies by the speed after gravity, so each jump was
`JumpVelocity / 120` too low, 5% for 800 cm/s with a `Gravity` of 3. 555 installed scenarios have targets that jump. Now the speed of a
body that was hit is at most 0.05% of its `MaxSpeed` off from the game at 60 frames a second, and the game at 144 is 0.7 to 2% off from itself at 480.

**The same in Aimbeast.** `ApplyKnockback` (C-005) calls `LaunchCharacter` for any push but 0
**[confirmed]**. In Unreal, that also lets the target fall until it lands again, for about 0.04 s with a
gravity of 3 **[inferred]**. On the ground, this matters more than the push: the target only steers with
its `AirControl` meanwhile, has no friction, and cannot start a jump. So the place of the target decides
what is right **[simulated]**, with 60% of all shots hitting:

| Target | In Aimbeast | Why |
|---|---|---|
| walks and never leaves the ground | half of the push for the ground, `AirControl` 1 | Its speed to the side is 1% off in the median, and its drift 15 cm/s. With the whole push and its own `AirControl`, that is 14% and 102 cm/s, and without any push 0% and 70 cm/s. |
| stands still on the ground | no push | Nothing would slow it down in the air: the target of Revolving Tracking 180 Super Easy would drift with 104 cm/s instead of 2. |
| is in the air at least 90% of the time | the push for the air | Jumps and drift are almost the same, such as for B180T Voltaic and VT bounceTS. |
| jumps now and then | no push | Hits would keep it from jumping: Smoothbot Voltaic has 0.39 jumps per second, and would have 0.13. |

Of the 1,888 KovaaKs scenarios, 151 have hits that push a target and do not kill it. 87 get half of the
push, 30 the whole one, and 34 none: 31 with targets that jump now and then, and 3 with ones that stand
still. If targets differ, the most common one decides, because the push belongs to the weapon. Not tried
in the game yet.

**The push of the last hit moves the next bot.** A shot calls `Hit` and then `ApplyKnockback`
(`AB_C_Trainer.txt`, offsets 12475 and 12724). If it kills, the bot is already switched off, so its push
waits until the same body becomes the next bot, which then starts with that speed **[confirmed in the
code, and fits what a user saw]**: the balls of KovaaKs Sandbox Intro Scenario drifted, and never move in
KovaaKs. Friction or the bot's own movement end that soon, but nothing stops a bot that floats and stands
still, that floats and cannot steer, or that floats and waits for the first hit. If a scenario has one,
the weapon pushes no bot at all. That concerns 10 files. In 8 of them, such as eth Triflick Speed and
Valorant Vertical Flicks, a floating bot loses pushes that it gets in KovaaKs. About 110 scenarios still
push.

## C-010: Helper bots that keep a target in the air

**The push [confirmed]** (`FUN_1412038d0`). Each hit of a melee ability adds
`FlatKnockbackVertical` to the vertical speed (above 0 is up) and `FlatKnockbackHorizontal` to the
horizontal speed, away from the helper, in cm/s. Each is drawn between its `...Min` and itself. The
damage, the surface and `DamageKnockbackFactor` play no part, and a damage of 0 still pushes.

**How often [confirmed].** With all its timers at 0.01, a helper pushes 50 times per second at 100 or
more frames per second, and at half the frame rate below that.

**Whom it reaches [confirmed]** (0x14103c790, 0x14103cac0). Characters of other teams that touch a ball with `HurtboxRadius` in
centimetres, right in front of the helper, if the line between both is free. `MapScale` does not
change the radius. The ball hangs on the camera of the helper, its middle `MainBBRadius + HurtboxRadius` ahead of it, and the line goes from
this camera to that of the target. A helper with `NoAiming` always looks the way of its spawn point (C-071), so it reaches only what is ahead of
that: 22 installed scenarios have such helpers, and all but one of these do not move. The helper pushes away from its middle, not from its eyes.

**The targets lift themselves [confirmed].** While the jump key is held and the vertical speed is below
`JetpackMaxZVelocity`, `JetpackThrust * dt` is added to it (`FUN_14120cbf0`). A bot holds the key for
a whole interval of `MinJumpTime` to `MaxJumpTime` with the chance `JumpFrequency` (`FUN_1411d0b30`).
The helpers only push near the floor, the ceiling and the walls.

**Corpus.** 93 scenarios have bots that push a target that falls:

| Target | Scenarios |
|---|---|
| has a jetpack, and sinks without the pushes | 66 |
| has a jetpack, and rises without them (Leisphere) | 4 |
| jumps again in the air, such as VT Pasu and Pasu Revosect | 20 |
| has no lift of its own, and is only pushed sideways | 3 |

Whether a jetpack stays up by itself depends on more than `JumpFrequency * JetpackThrust` and
`Gravity * 800` (C-096), because the speed has two limits: `JetpackMaxZVelocity` up and `TerminalVelocity`
down. RawControlSphere rises at 200 cm/s at most and falls at up to 800, so it sinks at 294 cm/s in
the mean, although its jetpack is strong enough (0.30 against 0.22). Without a floor and a ceiling, it
needs a chance of 0.50 to stay at one height, and the VT scenarios need 0.51 to 0.61 (simulated with 980 instead
of 800 cm/s²).

**When the jetpack is on.** Most of these targets, such as those of VT Controlsphere, VT Raw Control and
RawControlSphere, press jump and crouch in turns (see C-011). Their jetpack is on for one time and off
for the next, whatever `JumpFrequency` is. The chances above only matter for the others.

**The installed exe (built 2026-12-10)** has the same formulas and constants for C-009 and C-010,
compared by instructions: flat push 0x141063300, knockback 0x141063480, jetpack 0x14106c440, jump key
0x141030280, use of the ability 0x14103cfc0, its ball 0x14103c790, whom it hits 0x14103cac0. Its
`FPSCharacter` Blueprint does not change `Mass`.

**Off the ground [confirmed]** (0x141041090, 0x1410410f0, only in 3.9.16, run outside the game with 432
sets of numbers). Pushes up and down add to a sum that is never below 0. Each frame takes `Gravity * 800
* dt` from it (C-096). A target on the ground starts to rise when the sum is above `Gravity * 800 * max(1/60,
dt)`. One push is enough in 63 installed scenarios. In 12, the target never lifts: 11 of voidTrack and VT
Raw Control (7.2 with a limit of 12.0), and WALLHACK - VertTrack. No installed target has several helpers
that push it up, so the sum matters for none of them.

**The same in Aimbeast.** A bot cannot push, but the jetpack minds the floor and the ceiling
**[confirmed]** (`AB_M_BOT.txt` L4456-4499). While it is off and the floor is closer than
`JetpackMinFloorClearance`, it starts at once. While it is on and the ceiling is closer than
`JetpackMinCeilingClearance`, it stops. Both are measured from the body along the WallDetection
channel, which invisible blocks stop too: `Invisible_Block` only ignores Visibility and Projectile. The places are the sockets `Up` and
`Down` of the target **[read in the meshes of the game of 6 December]**: 50 cm above and below the middle of `sphere_c` and `box_c`, which are
100 cm high, and at the lower end of `c_bottom_c`. So the room counts from the top and the bottom of the target, not from its middle.

**More rules of the jetpack [read]** (`AB_M_BOT.txt` L2214-2226, L4480-4483, L4516-4518). The pictures play them since 2026-12-28.

- With `JetpackJumpBeforeActivation`, the bot jumps first, and the jetpack starts a random time from `JetpackActivationDelayAfterJumpMin` to
  `JetpackActivationDelayAfterJumpMax` later. As long as it is off and the floor is too close, the bot jumps again in each frame.
- Without `JetpackAllowJumpInAir`, that needs the ground. In the air, the jetpack does not start, and its next interval begins.
- With `JetpackForceActivateWhenGrounded`, it starts at once while the bot stands on the ground.
- An interval or a duration of 0 never ends, like each timer of the engine (docs/game-logic.md).

None of the 10 installed bots by others that have a jetpack uses one of the first three.

The zone of a helper reaches from the floor to its own height plus its reach. With that zone times
(acceleration of the push / thrust), the jetpack does the same work as the push. With the whole zone, it
does more. The converter takes the geometric middle of both, so the zone times the root of that ratio,
and at most the zone. This was the best balance in a simulation of 57 scenarios (median and worst tenth
of the difference to KovaaKs; heights as a share of the room, speeds as a share of the mean):

| Clearance | Heights | Speeds |
|---|---|---|
| none | 27%, 31% | 30%, 49% |
| same work | 10%, 20% | 9%, 18% |
| geometric middle | 8%, 12% | 7%, 15% |
| whole zone | 7%, 12% | 11%, 22% |

Simulated heights (5, 50 and 95%) in cm and median vertical speeds in cm/s, for lives of 20 s:

| Scenario | KovaaKs | Aimbeast with the clearance |
|---|---|---|
| VT Controlsphere Intermediate S5 | -877, 34, 652; 214 | -1012, -287, 706; 228 |
| VT Controlsphere Advanced S5 | -907, -50, 628; 219 | -1012, -362, 714; 233 |
| VT Raw Control Intermediate S5 | -952, -91, 632; 353 | -963, -355, 775; 385 |
| VT Raw Control Advanced S5 | -972, -140, 640; 368 | -968, -376, 801; 426 |
| RawControlSphere | 1429, 1881, 2058; 121 | 1419, 1951, 2244; 111 |

The targets are lower in Aimbeast, partly because its jetpack first waits for one time when a target
appears, while KovaaKs starts with the jump key held. No setting or event of a bot starts it earlier.

Since 2026-12-20, a search starts from the following rule and improves it (C-032).

**The rule since 2026-12-19.** A target that falls from the middle between both zones should turn around
at the same height in both games. With the thrust T, the gravity g in cm/s², the share p of time in which
the jump key is down, and the zones Z with the pushes P:

- Floor: in the zone, KovaaKs brakes the fall with K = P + pT - g in the mean, and Aimbeast with A = T -
  g. The energy of the fall is E = g times half of the gap between both zones, but at most half of
  `TerminalVelocity` squared. So the jetpack must start at Z + min(Z, E/K)(K/A - 1). The converter goes
  three quarters of the way there from the geometric middle above, and never below the latter.
- Ceiling: Z times (P + g - pT)/g, but at most Z. Then gravity does the work of all that brings the
  target down.

Without gravity, with a thrust below it, or without a floor or a ceiling, the geometric middle stays.

In a simulation of all 68 targets (42 different ones, lives of 60 s), this rule made 29 of the 42 better
and 2 worse. The table has the median and the worst tenth of the difference to KovaaKs, with the time
within 7% of the room from the floor or the ceiling in points:

| Clearances | Heights | Speeds | Near the floor | Near the ceiling |
|---|---|---|---|---|
| geometric middle | 5.1%, 6.5% | 15.9%, 25.8% | 1.3, 5.2 | 1.1, 2.0 |
| half of the way | 2.8%, 5.0% | 10.8%, 26.2% | 0.7, 4.6 | 0.8, 2.9 |
| three quarters, this rule | 2.1%, 4.8% | 7.9%, 26.4% | 0.5, 2.7 | 0.6, 4.8 |
| turning at the same height | 2.3%, 4.6% | 9.4%, 26.9% | 0.4, 2.8 | 0.4, 5.6 |
| best of all clearances for each target | 1.6%, 3.6% | 5.6%, 26.3% | 0.2, 1.5 | 1.3, 4.5 |

The numbers further up are older. They leave out that a change to another dodge profile releases the jump
key and starts its turns anew (`FUN_1411d5eb0`, C-023). The targets of VT Controlsphere Intermediate S5
do that every 3 to 5 s, which makes them faster: 343 instead of 296 cm/s in the mean. With it, they are
near the floor for 8.8% of the time and near the ceiling for 4.0%. Before this rule, Aimbeast had 11.3%,
2.0% and 262 cm/s, and now it has 8.5%, 6.3% and 320 cm/s **[simulated]**. The target was in the lower
half for 64% of the time, which a user noticed in the game. Now it is there for 55%, with 52% in KovaaKs.
All of them still brake less hard than in KovaaKs, because the jetpack alone has to do what the pushes do
there.

The converter does this for 69 of the 74 scenarios in which a target with a jetpack is pushed up or
down (some of them also jump in the air). It takes the middle of the first place where a bot appears,
and a reach of `MainBBRadius + 2 * HurtboxRadius`. The other 5 keep a note in the report: the push
ends below the domed floor of ControlTrack and TornadoTrack, and the first place of the target is
inside a wall in the three Pasu Revosect scenarios.

In 9 scenarios, such as Bounce House and Frog House, the pushing bots and the targets are in one team,
so nobody is pushed. The neutral scenario has no teams, so the report still says that pushes to the side are lost.

**Unresolved.** Which shape of the target the ball of the helper has to touch, and how closely moving
helpers follow the target.

## C-011: Jumps in the air

174 scenarios have a target that falls and jumps again in the air. `AirJumpCount` is 10 or less in 151
of them, and 1000 or more in the other 23, such as VT Pasu.

**KovaaKs [confirmed].** An air jump sets the vertical speed to `AirJumpVelocity` and takes one from
the count, which fills up on the ground. The jump key must have been released since the last jump
(`FUN_14120cfc0`). A bot holds or releases it for a whole interval, so it jumps with the chance
`p * (1 - p)` per interval and not `p`, where p is `JumpFrequency`.

With `AlterateJumpCrouchInput`, `JumpFrequency`, `MinJumpTime` and `MaxJumpTime` do not count, also for
bots that do not fly. The bot holds the jump key for `ToggleUpDownMinTime` to `ToggleUpDownMaxTime`,
waits for `UpDownSwapPauseMinTime` to `UpDownSwapPauseMaxTime`, does the same with the crouch key, and
starts again (`FUN_1411c98e0`, `FUN_1411c9b10`). 92 scenarios do this: the 12 of VT Popcorn, and 80 with
a jetpack, such as VT Controlsphere, VT Raw Control, VT FlyTS and VT Floating Heads. So a target of VT
Popcorn jumps again about 0.2 s after it lands [simulated]. In Aimbeast, a jetpack with the chance 1 to
start and to stop is on and off in turns too, and a jump from the ground gets the chance 1 and twice the
time of a key.

`BounceOffWalls` mirrors the speed at whatever a bot hits in the air, without loss, but not at a floor
that it can stand on (`FUN_1412104e0`). C-042 says what becomes of that.

**Aimbeast [confirmed].** `Jump In Air` sets the vertical speed too. Three ways lead to it or to a
normal jump in the air:

- `JetpackJumpBeforeActivation` with `JetpackAllowJumpInAir` jumps with `JumpVelocity` whenever the
  jetpack starts. The jetpack is on and off like the jump key in KovaaKs, so with a force of 0, this
  is the same jump at the same times. It has no limit, so it fits the 23 scenarios.
  A start close to the floor gives force from the next frame on, and in the frame in which the ceiling stops the jetpack, it still brakes a fall (L4437-4526).
- `CanJump?` with `JumpMaxCount` above 1 jumps in the air after a jump from the ground, until the count
  is used up. It fits the 151 scenarios with `JumpMaxCount = AirJumpCount + 1`. Each try is
  independent, so `JumpChance = 3p(1-p)` and three times the interval give the same mean and spread of
  the time between two jumps. This holds for bots that keep their profile; see C-023 for the others.
  `JumpTimerMax` only counts from `GameVersion` 2.1 of the `.lmp` on.
- The event `JUMP (IN AIR)`. The converter only uses it for pushes (C-034), never when a bot appears.

The same rule of 3 fits jumps from the ground. `CanPogoJump` is the exception: a held key then jumps at
each landing, so `p` stays as it is, and the time is `1 - p` of the interval. No time is shorter than
0.05 s; such a try gets the chance of all those that it stands for.

**Simulated.** The largest gap between the distributions of the height is 0.002 for VT Pasu
Intermediate S5 (first way), and 0.005 and 0.049 for the two most common sets with a limit.

The converter does all of this, and reads it back. It writes `ON JUMP` with `JUMP` if jumps from the
ground have another speed. It writes no jump for `ON SPAWN`: KovaaKs puts a new body its own height above
the place where it appears, and a body has no jumps in the air before it first lands (see below). Of 975
jumping bots, 925 appear in the air. Until 2026-12-20, the converter wrote such a jump, so 172 installed
bots jumped once too often. The `.lmp` keeps `GameVersion` 1.8, so `JumpTimerMax` is not written. In 249 scenarios,
targets only jump from the ground. Their simulated jumps per second are 1.4% off in the median, and 37%
in the worst of them (Smooth Tracking), where a landing and the next try rarely meet.

Clearances do not help a jetpack that stands for the jump key, so pushed targets such as those of VT
Pasu keep the note about pushes.

**Run outside the game [confirmed]** (both builds, see C-027). Without `AllowBufferedJumps` and
`CanPogoJump`, the key must be up while the bot is on the ground before it counts there again. An air
jump also moves the speed to the side toward the direction times `MaxSpeed` by `AirJumpExtraControl`. The
air jumps are filled by the Blueprint in every frame on the ground. A new body has none, so it cannot
jump in the air before it first lands.

**The key of a jump [confirmed: the function was run in all its states]** (`FUN_14120cfc0`, `c011_jumps.tsv`). A held key makes a character jump in the first frame in which it
may: on the ground, or in the air with a jump left. It was then used for both. In the air, it counts again once it was up. On the ground, it counts again once it was up there,
or anywhere with `AllowBufferedJumps`. With `CanPogoJump`, a jump does not use it up on the ground. So with `AllowBufferedJumps`, a bot that
presses its key in the air and still holds it when it lands jumps at once. 129 scenarios have such bots that only jump from the ground and by
chance. Since 2026-12-27, the simulation plays all of that. Before, only the moment counted in which a bot presses the key.

**After it appears [read in the code and in the Blueprint `FPSCharacter`].** The key counts as used on the ground (`SetStuffToMax`, `FUN_141214080`), until it was up or
`UnblockJump` frees it after 0.2 s, even if a bot holds it all the time or has just used it for a jump. And nobody jumps before
`UnblockSpawnJump`. That comes 0.11 s after the first appearance. After each respawn, `RespawnAnimationDuration` comes on top, and 0.01 s: the body is there and
moves, but its jumps are blocked that long. 49 scenarios have jumping bots that die, with such a time, mostly 0.5 s. The simulation plays that too. Flyers and
jetpacks are not blocked. Also at the end of that time, the game sets the health to the highest one again and turns on flights with `FlightObeysPitch` (4 scenarios); the
simulation does neither. Aimbeast has nothing like it, so a converted bot may jump at once.

A key that is still held at a landing makes jumps about 2.5% rarer in the middle of 63 scenarios, and 23%
in Smooth Thin Strafes Raspberry. This depends on the whole flight and is not converted. Neither is
`AirJumpExtraControl`, which matters for 5 scenarios: the three Pasu Revosect, Pasu Viscose Entry Small
and inovaTrack.

**Unresolved.** Nothing was tried in Aimbeast, and no published bot uses the first way.

## C-012: Directions and friction in the air

**Directions in Aimbeast [confirmed].** `UpdateNextMovementPosition` (`AB_M_BOT.txt` L2669-2724) runs every
3 frames. It only takes over a new direction if the bot is on the ground, or if
`ForceMaxAirAcceleration?` is on. Otherwise the bot keeps its last direction until it lands. Nothing else
reads the setting. In KovaaKs, the keys of a bot also count in the air. 650 of 1,888 KovaaKs scenarios
have targets that jump, use a jetpack or float, and that change direction.

A bot that never lands gets no direction at all without the setting, because each spawn resets it to
"None + None" **[read in the code]** (`Reset Bot Variables`, offsets 375 to 430; `UpdateNextMovementPosition`, 65725 to 65785 and 67292). So every bot from KovaaKs gets the setting. The other way round, KovaaKs
cannot keep a direction in the air, which the report says.

**First directions [confirmed].** A KovaaKs bot always starts with `InitialRightMovementState` or
`InitialForwardMovementState`, unless that is `Random`. It takes it again at each spawn with
`EverySpawn`. `SwapDodgeProfile` does nothing, because the code only compares the setting with the other
two values (`FUN_1411d0560`, `FUN_1411d04d0`, `FUN_1411d6320`, `FUN_1411d8710`). Aimbeast draws the first
direction, and turns the bot around at every change of its movement profile (`AB_M_BOT`, offsets
8450-8491 and 73548-73600). The report names the change of the profile in 44 scenarios. How the first
direction stays the same is in C-040.

**`AirControl` of flying bots.** `AB_M_BOT` never sets a movement mode, so a bot in the air falls, with a
gravity of 0 if it floats **[inferred]**, and `AirControl` scales its acceleration. A KovaaKs character with
`IsFlyer` flies, where `AirControl` has no effect with `FlightObeysPitch`, but does without it (C-100). 102 scenarios have flying targets with an
`AirControl` below 1, mostly 0. Of the 73 known Aimbeast bots, the 9 that float with air control and
without another way to fly have an `AirControl` of 1 and `ForceMaxAirAcceleration?` on.

So a bot that flies with `FlightObeysPitch` gets an `AirControl` of 1, and one from Aimbeast whose body floats has its acceleration
times `AirControl`. Bots of which only the target is raised walk on the ground below it, with their whole
acceleration, such as PASU RCT AIR BOT 1 with an `AirControl` of 0. A bot that floats with an `AirControl`
of 1 and one that flies at one height move the same way, so files that go there and back may swap the two.

**Jumps of floating bots.** A body without gravity never lands, so it never jumps, whatever `JumpChance` is. If only the target floats, its body
does jump on the ground, and the target goes up and down with it. AimPort leaves that out and reports it. Until 2026-12-27, such a bot pressed the
keys for jumping and crouching in KovaaKs, where they make a flying character go up and down ("VERTICAL RECOIL").

**`AerialFriction` hardly matters for targets that fall [simulated].** Aimbeast has no friction in the air
(C-002). It would only make a target turn a bit faster. Without it, the speed to the side is 0 to 4% off in
the median and 10 to 17% in the worst tenth, in 258 scenarios. A higher `AirControl` would halve that for a
friction of up to 0.1, and cannot help the others, because most have an `AirControl` of 1 already.
For targets that fly, it is the deceleration without a key, which only matters for pauses between two directions. Of the
98 scenarios with such targets and a friction, 6 have these.

This is how it was until C-037, which imitates it, and C-100, which says when the friction acts at all.
`ContinuousAirFriction` has no reader that we could find.

## C-013: How long a movement profile lasts

**[confirmed]** in KovaaKs (`FUN_1411cbfa0`, called whenever a profile starts, by `FUN_1411d5eb0` and
`FUN_1411d22b0`): if the `MaxProfileChangeTime` of the movement profile (bot+0x5cc) is above 0, the profile
lasts a random time between its own `MinProfileChangeTime` and that. Otherwise, the two times of the bot
count (bot+0x3d8 and +0x3dc, `DodgeProfileMaxChangeTime` and `DodgeProfileMinChangeTime`). The profile
changes at once if the result is 0.

**[confirmed]** Aimbeast has the same rule: if `MovementProfileNNOverrideSwapTime` is on, the profile in
the slot NN lasts between `MovementProfileNNSwapTimeMin` and `...Max`, and otherwise as long as
`SwapProfileTimeMin` and `...Max` say (`Get Movement Profile Override Swap Times`, `AB_M_BOT.txt`
L8472-8486). No known file uses the override.

128 of 1,888 scenarios have a target with several profiles of which one has its own time that differs from
the one of the bot.

**Times begin anew [run]** (`c013_renewals.tsv`, 3.9.10 and 3.9.16). At each end of this time, `FUN_1411d8060` begins the profile, also if it is the
only one of the bot. It draws the time of the way ahead or back (`FUN_1411d6cd0`, without its factor) and to the side (`FUN_1411d6320`, with
the factor of the way that the bot goes) again. The bot keeps its direction, unless `EverySpawn` returns it to the first one (C-040), and
a pause goes on. If the new time ends in that pause and the profile has no pause, the bot turns around then, and once more when the old
pause is over. So a bot whose ways last 3 to 5 s and whose profile lasts 1 to 5 s ("voxTargetSwitch") turns around 1.8 times in 30 s, not
6.9 times. Without `RestartDodgeProfileTimerOnRespawn`, the profile, its time and the way ahead or back go on from life to life. Until
2026-12-27, AimPort did none of that. Of 1,148 installed scenarios with bots that turn around, 516 had a bot that was more than 10% off in how often it does.

- **To Aimbeast.** A way goes on there when the profile changes, and only its end asks for a new time. So the keys of the bot are played with
  all of its profiles (`core/simulation/src/renewals.rs`), and each profile gets the times that ways really have that begin in it: the same mean, and as
  far as possible the same spread. If that differs by up to 5% from the settings, they stay. The report names it.
- **To KovaaKs.** A bot with one profile gets a time of 10 hours, because the times of its ways must not begin anew. Before, it had the 1 to 60 s of the
  template. With several profiles, see "Ways that go on" below.
- **Limits.** Long and short ways follow each other by chance, not in the order that the profiles lead to. If a turn and the end of a profile
  are less than a frame apart, the frame rate can decide which one comes first, in the game too: 3 of the 90 recorded bots differ for that reason.
- **Playback [run]** (3.9.10 and 3.9.16). The functions of the game and `Actor` got the same settings and the same random numbers: turns, pauses, the
  choice of profiles, their times, deaths and spawns of 12,000 random bots of 20 s, the game with 4,800 frames per second. 11,939 pressed the same
  keys at the same times in all 473,000 changes. This found that a turn right before the end of a profile or before a death got lost, and that the game
  has two times to turn at once if a profile without a pause begins in the pause of the last one. With both, 7,969 of 8,000 bots are the same.
  Of the other 31, 6 still differ with four times as many frames, and one with 16 times as many: its profile ends 0.05 ms after a spawn.
  C-038 and C-039 have the same for bots with distances and walls.
- **Not done.** If the random number that chooses the next profile is the highest of all 32,768, the game chooses none and sets no new time, so the bot
  keeps its profile from then on. The simulation takes the last one of the list.

Both directions are converted. How much of its time a bot takes a profile is its weight times how long
the profile lasts, and this now decides which profiles count most, for example for the only speed of an
Aimbeast bot. An own time of 0 to 0 makes KovaaKs use the time of the bot **[read in the code]** (`FUN_1411cbfa0`). In an Aimbeast file it would
probably never end **[inferred]**. No known file has that.

**Ways that go on [read in the code].** With `FinishDodgeBeforeSwap?`, a bot of Aimbeast changes its profile on time all the same (`AB_M_BOT`, offset 96970).
`LoadMovementProfile` takes over all values of the new one at once (3514 to 8141), and the time of the next change is drawn after that (97047). Only the
choice of a direction is left out (8450 to 8491, 73572). The time of the way goes on, and its end asks the profile of that moment for the side, the pause and
the next time. So if the changes come faster than the ways end, each way draws a profile by its share of the time. 49 of 607 installed bots do that,
and 28 of them change their profile every 0.1 s.

KovaaKs has nothing like it: `FUN_1411d8060` draws the times of both ways anew at each change. So the conversion (`kovaaks/src/movement/changes.rs`) does one of two things:

- **One profile of all**, if no way is shorter than the longest time of a profile, and the profiles only differ in their ways. Its ways have the mean of all
  that the bot draws, and their spread as far as no way gets shorter than the shortest one. Both directions keep times of their own, and the pauses
  stay. Lost, and in the report: the rhythm of the changes, and that ways of some lengths come more often than those between them.
- **Shorter times**, for all others, such as bots that jump with their profiles, because the game starts the times of their keys anew with them. The profiles
  keep their times. The times of all ways are multiplied by one factor for the sides and one for ahead and back. Both are found by playing the keys, so that a way
  lasts as long on average as in the source. Lost, and in the report: the ways are spread differently. The first direction does not come back at each change.

Two profiles for each one, to the left and to the right, would keep the lengths of the ways to the sides. But each turn to a side would then begin the
time of the way ahead or back anew, which most of these bots have too.

Until 2026-12-28, the reader made the times of the profiles as long as the ways instead. KovaaKs then cut many ways off or began them again.

**Checked** with 45 of the 49 bots (3 have recorded movement, and one names a profile that is not installed): the turns to the sides per second by the rule of
the game and the files of Aimbeast, against the rule of KovaaKs and the converted files, for 6000 s each. Before, the bots turned 39% too seldom in the median, and 50% at
worst. Now the median is 0.8%, and all of them are within 6%.

**Two things about the search.** If all ways last almost as long, the bot turns at nearly each change with a slightly smaller factor, and nearly never with a slightly
larger one. So the search halves its range 24 times: with 12, the ways ahead and back of "JUMPTRACK INT" lasted 12.5 s instead of 1.51 s. And the search for walls ahead and
behind (C-039) plays each pattern by itself, so it gets the times before they become shorter. Otherwise they would become shorter twice.

## C-014: Reactions to damage

**KovaaKs [confirmed]** (`FUN_1411cd490`, then `FUN_1411c81a0` after the delay). At a hit that does not come
from the bot itself:

1. During the cooldown, nothing happens, and the damage is not added up.
2. The damage is added to a sum. Below `DamageReactionThreshold`, the sum is kept for `...ResetTimer`
   after the last hit. With a timer of 0, each hit has to reach the threshold alone.
3. At the threshold, the sum is cleared and the cooldown starts. A cooldown of 0 never ends, because its timer never
   fires (`FUN_1411d14f0`). Only that timer clears the flag for it (+0x768 of the controller), and a death does not:
   the bot comes back as the same actor with the same controller (`FUN_141205860`, `FUN_1412111d0`), which clears
   other values (`FUN_1411caa70`), also if it takes the profile of another bot (`FUN_1411cb5e0`). So such a bot reacts
   once in a whole run [read in the code]. An event of Aimbeast has a chance and an interval, but no limit for how
   often it happens, so the conversion leaves this out and reports it. No installed scenario has that.
4. The bot reacts with the chance 1 - `...ChanceToIgnore`, after a delay between `...MinimumDelay` and
   `...MaximumDelay`. If it changes direction left or right by itself before, the reaction is dropped.

| Settings | Reaction |
|---|---|
| `ChangesDirection` | other way left or right, after the usual pause and for a new time |
| `ChangesDirection` and `TriggersProfileChange` | another movement profile, in the same direction |
| `ChangesFB` without `ChangesDirection` | other way ahead or back, without a pause |
| `TriggersProfileChange` alone | none |
| `ChangesDirection` with `TargetStrafeOverride` | a profile that does not mimic, and a change of direction at once |

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L2446-2451, L1941, L4117-4168). The event `ON HIT` happens after
each hit of the player that does not kill. `EventChance_N` is drawn each time, and the effect follows at once:
`EventInterval_N` only counts for `TIMER`. `SWITCH DIRECTION (L/R)` and `(F/B)` need this exact case. They
include the usual pause and a new time, and do nothing during a pause. In the air, they need
`ForceMaxAirAcceleration?` (C-012). No effect changes the movement profile.

**From KovaaKs to Aimbeast.** With `h` as the time between hits, `D` as the damage of one, and `m` as the mean
time between two changes of direction, including the pause:

- `n = max(1, ceil(Threshold / D))` hits are needed. There is no reaction if `n > 1` and `ResetTimer <= h`.
- `T = h * (max(1, ceil(Cooldown / h)) + n - 1)` is the time between two draws.
- `K` is the mean of `max(0, 1 - d / m) * ChanceToIgnore ^ floor(d / T)` over the delays `d`: the part of
  the reactions that nothing cancels.
- `EventChance = (1 - ChanceToIgnore) * K * h / T`

In a simulation of 114 settings, the number of changes per second is 6% off with it and 18% without any event
if all shots hit, and 5% and 15% if 60% do. The delay is lost, and the changes are spread less evenly. For
targets that mimic or oppose the player, the event hardly helps (13% instead of 16%).

**From Aimbeast to KovaaKs [inferred]:** `ChanceToIgnore = 1 - EventChance`, no delay, threshold or reset
timer, and a cooldown of 0.01. Both directions together cannot be expressed.

**Counts.** 586 of 1,888 scenarios have one of the three switches on, but only 128 can show a reaction: 105
left or right, 24 that mimic or oppose, 6 with another profile, and 4 ahead or back. In most others, a
hit kills the target. Of the 81 known Aimbeast bots, none changes direction when it is hit.

**Conversion.** Both directions are converted. An event counts for the whole bot, so its chance is the mean of
the profiles that move it in these directions, by how much of its time it takes them. 97 scenarios get an
event for left or right. 5 others (Trackstop) have delays that are longer than `T`, so each hit replaces the
reaction before, and only the last one turns the target: they get none. In 3 more, no body hit counts, the
threshold is never reached, or the target cannot be hit. The 4 profiles for ahead or back are beyond the 10
that an Aimbeast bot can have. Changes of the profile are reported as lost. Targets that mimic or oppose turn around
too since C-054.

## C-015: How high balls that fall rest above the floor

In both games, the body of a ball is as high as the ball, so it touches the floor when it lies on it, as
far as is known. In Aimbeast, the capsule of a `SPHERE` bot has the radius of its target (C-007)
**[confirmed]**. In KovaaKs, the capsule gets the radius `MainBBRadius` and half of the height of the body, or of the body, the head
offset and the head together **[read in the code: 0x141073510 in 3.9.16]**. Nothing needs to be converted. In a few
scenarios, such as VT B180TI Intermediate and tamTargetSwitch Control Intermediate, the ball is written
lower (60) than wide (69). The game then takes twice the radius as its height (C-018) **[confirmed]**.

## C-016: Bots that wait until they are hurt

**KovaaKs [confirmed]** (`FUN_1411cd490`; in 3.9.16 `FUN_14102cc10`, called from `FUN_14106bbf0`). With `StandStillUntilHurt`, a
bot does not move to any side, jump or hold its keys in turns until the first hit that does not come from itself. This starts anew at
each spawn. Crouching by chance goes on. Only the keys do nothing meanwhile: `FUN_1410392f0` leaves out the movement, and the
decision about a jump leaves out the key (`14103.c` L309) but still sets the next time. So the times of the directions and the
profiles go on, and a bot that is hit may be in the middle of a direction. The jetpack has no rule of its own: it burns while the jump
key is held (`FUN_14106c440`, set by `FUN_141072120`), so it stays off too.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L1148-1152, L3017-3041). No setting does this, but two events do:
`ON SPAWN` with `SPEED UP/DOWN` and power 0, and `ON HIT` with the same effect and power 1. This effect has no
end, and `ON SPAWN` also happens at each respawn. `FREEZE` ends by itself, so it does not fit.
`SPEED UP/DOWN (FLY)` does the same for the flight up and down of the system "V2 (LMP)" (L1195, L8311), so two
more events let that wait, too.

**Conversion.** Both directions are converted, for 49 scenarios. If the bot also jumps or uses a jetpack, or if there
is no place for the two events of its flight, it does so before the first hit in Aimbeast, too, and in its pictures. The second event sets the whole speed
at each hit, so hits cannot also slow such a bot down. Crouching sets the speed too, so `CanCrouch?` has to
stay off for these bots. A bot has five events at most: two for jumps, two for waiting, and what is left for
turning around at hits (C-014).

## C-017: Hits that slow down their target

**KovaaKs [confirmed]** (`FPSCharacter.txt` L259-265, `range.txt` L47590-47670). With `TaggingDuration` `D`,
`TaggingHitFactor` `H` and `TaggingMaxFactor` `M`, each hit sets the factor of the speed to
`max(M, factor * H)`, and then it goes back to 1 evenly over `D`. Both factors have to be below 1.
In 3.9.16, the Blueprint `FPSCharacter` still does the same **[read]**: `CharacterTagged` sets `TagFactor` and starts the timeline
`UnTag` anew at the speed `1 / D`, and its curve is a straight line from 0 to 1 within a second.
`StunDuration` stops all movement of the target for that time. Further hits start it anew.

**Run outside the game [confirmed]** (both builds, see C-027). A hit only slows down a target that is
alive and not in the team of the shooter (team 0 never counts as the same), if the duration is above 0
and both factors are below 1.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L1063, L4001-4004). `SlowEnemyOnHitAmount` is the part of the speed
that is left. Hits do not add up, each one starts `SlowEnemyOnHitDuration` anew, and then the whole speed is
back at once.

**From KovaaKs to Aimbeast.** With `T` as the time between shots and `x = min(1, T / D)`, the amount is
`max(M, H x / (1 - H (1 - x)))` and the duration `D / 2`. A stun is the amount 0 for its own time. In a
simulation with the most common values (2, 0.85, 0.5), the mean speed is 0.515 instead of 0.536. Without
the conversion, the target keeps its whole speed. This shows in 14 scenarios. In Aimbeast, a slow-down by
the hit that kills would last into the next life (C-028), so an `ON SPAWN` event with `SPEED UP/DOWN` and
the power 1 gives the bot its whole speed. 14 installed scenarios have it.

**From Aimbeast to KovaaKs.** Both factors are the amount, and the duration is doubled. The amount 0 becomes a
stun. No known Aimbeast weapon slows anything down.

## C-018: How high a body appears above its spawn point

**KovaaKs [confirmed]** (`FUN_141204b10`, `range.txt` L37062). The middle of the capsule is put at `spawn
point + SpawnOffset + MainBBHeight`. The game does not look for the ground. So a body appears by its
whole height above the point, and half of its height above the ground if the point is on the floor. This
is where it is in 246 of the 388 installed scenarios whose player falls. The most common vertical offset
takes back exactly this height. A head makes the body lower inside the same capsule, and the camera is
then at the head. For a ball, the height is the larger of `MainBBHeight` and `2 * MainBBRadius`. The
offset, fixed or random, goes along the axes of the map. The rotation and the scale of a spawn point
change neither the offset nor the place, only where the body looks. `MapScale` moves the points, but
scales no offset. The game's own functions gave this in the builds 3.9.10 and 3.9.16. If `SpawnOffsetMin`
and `SpawnOffsetMax` are both there, the older `SpawnXOffset`, `SpawnYOffset` and `VerticalSpawnOffset`
do not count. If only one is there, it does not count.

**Volumes [confirmed]** (`FUN_1412c10f0`, 0x14111be00 in 3.9.16). A `SpawnVolume` chooses a place in its
box, which is scaled and then turned. The offset is added afterwards along the axes of the map, then
`MainBBHeight`. The box is the one of the volume's mesh, and the Blueprint `SpawnableSpawnVolume` has `SM_Cube`
there, the mesh of a cube of the map **[confirmed in the files]**. So the place of a volume is a corner of its
box, which goes from there 100 cm times the scale along each axis. The installed maps fit to that: in 7 of the
109 with version 1.0.0, a corner of such a box is more than 5 cm outside of all cubes, and in 65 of them if the
place was the middle. The game takes the middle and half the size of the mesh (`FUN_14315a280`, 50 cm each for this
one) and scales both. Nobody has compared the box with places of bots in the running game yet.

**How likely each place is [read in the code]** (`FUN_141209170`, 0x141068ac0 in 3.9.16). The game first draws a spawn point or volume by
its `Weight`, 1 in all but 4 installed scenarios, and then a place in it. So a small volume is as likely as a large one. In Aimbeast,
all points are equally likely, so each volume gets as many points as its weight says: its own ones repeat, all of them equally often if the
most points of a map allow it. A place that would get less than half a point has none, and the report says so. That is so in the two "Revolving
Avasive Easier" with weights of 100,000 and 1. The simulation draws by the weights too. Until 2026-12-28, volumes with fewer points came up to 36% too rarely, in 24 of 71 scenarios with several places.

**A volume that is blocked in part [read in the code, 3.9.16].** `FUN_14111ce50` keeps each free cell with the volume that it belongs to, so a
volume counts as free if one of its cells is, and stays as likely as any other. `FUN_14111be00` then draws a free cell in it. So the
simulation keeps the volume and draws the place again, and only takes another volume if it finds none. In Aimbeast, a blocked spawn block leaves
the list (`Set Is Disabled`), and the game draws among the others, so the simulation draws a point without a width only once. If all weights
are 0, KovaaKs takes the first free place of its list (0x141068ac0). The simulation takes the first one too, but stays there if it is
blocked. None of 2,044 installed scenarios has a weight of 0.

**Whom a point is for [confirmed]** (`FUN_1412bfd00`, 0x14111aa10 in 3.9.16). An empty
`PermittedCharacterProfiles` means everyone. Otherwise it is split at commas only, empty parts are
dropped, and one part must equal the whole name of the character. Spaces at the ends count, and upper and
lower case are the same for A to Z. A text of only commas is for nobody. Nothing on the way from the file
trims a name.

**Seen in the game** on 2026-12-19, with conversions that took the point for the middle of the body: the
player fell by 164 to 166 cm (170 to 172 expected) in 1 WALL 6 TARGETS and GRIDSHOT 3X3, and targets without
gravity were above their points by their height.

**Conversion.** `core/trainers/kovaaks/src/common/rise.rs` holds this rule. Reading adds the height, and
writing sets both offsets to minus the height, so that the point is the middle of the body as in
Aimbeast. Before, all 46 Aimbeast scenarios started 170 cm too high in KovaaKs, for good without gravity
(143 LINEAR CLICK), and bots from KovaaKs were too low in Aimbeast. Where KovaaKs puts a body that
appears in a block is not known **[unresolved]**. In four scenarios, the player of Aimbeast does not fit
between the ground and the ceiling, which the report says. The box of random distances is no longer
turned with the spawn point, which moved the places of 81 scenarios. If a turned volume also has random
distances, the converter leaves out the points of its grid that no body gets to (CatClick Medium, cA
x-axis flick). In Aimbeast, a random height goes straight up, also from a tilted point.

**Volumes were wrong until 2026-12-25.** AimPort took the place of a volume for the middle of a box that is 200 cm
long times the scale. So bots also appeared next to where they should, and outside of the map, in both directions of
the conversion. Played for 8 s, bots were outside of the map in 60 of the 137 converted scenarios with volumes, and are
in 7 now, in which they also are in the original **[simulated]**.

## C-019: Hits that put bullets back

**Aimbeast [confirmed]**. `RefillAmmoOnHit?` fills the whole magazine at each hit, and
`RefillAmmoOnKill?` at each kill. Without these switches, `RefillAmmoOnHitAmount` and
`RefillAmmoOnKillAmount` put back a whole number of bullets (C-028).

**KovaaKs [confirmed]**. Only a kill puts bullets back (`AmmoReloadedOnKill`), as many as the setting says.

**Conversion.** To KovaaKs, a hit that fills the magazine becomes a kill that does. This is the same for
all 8 installed scenarios with the setting, because each hit kills there. If a bot survives a hit, the
report says that something is lost. To Aimbeast, a kill puts back the same number of shots. 30 installed
scenarios put back part of a shot, which is rounded, and the report says so. KovaaKs takes `AmmoPerShot` off
before the shot flies (`FUN_1412318f0`), and so does Aimbeast (`AB_C_Trainer.txt` L11523-11727, L79223-79541). So
a kill puts the bullets back after that in both games, and none is missing [read in the code].

## C-020: Which bots are helpers

**KovaaKs [confirmed]** (`FUN_14120ef40`, `range.txt` L44701-44720). `Untargetable` only keeps other bots from
choosing this bot as their target. Only this function reads it, and its callers choose the target of a bot. It
changes nothing for the player, who can hit such a bot and gets its points. 113 installed scenarios mark all
their bots.

**KovaaKs [confirmed]** (`FUN_1412186c0`, `range.txt` L51955-51969; `FUN_141218c10`, L52074-52097). Hits count
for nothing if the bot has `DisableScoring`, or is in the team of the shooter and that team is not 0. The kill
does not count either (`FUN_14120c3a0`, L43056). Only `BlockTeamDamage` blocks damage to team mates.

**Conversion.** Aimbeast picks a bot by chance for every spawn, so a helper that is kept takes the place of a
target. A bot is a helper if it is in the player's team in all its slots, or if it gives no points and is
invincible. Helpers are left out, and their pushes are converted as before. If a scenario has no other bots,
all of them stay. Bots without points that can be killed also stay, because some have to be shot in turn (VT
PeekShot Valorant). Before, marked targets were left out in GliderTrack, Plaza Pure Revosect Int and others,
and launchers without a mark were kept in about 23 scenarios. `Untargetable` is not written to KovaaKs.
Whether the timers and buffers of a few scenarios should be left out too is open **[unresolved]**.

**What is lost without them.** 119 scenarios leave out helpers (counted on 2026-12-22), but this note alone does not
mean that they play differently. In 110 of them the helpers only push, which C-010 and C-045 replace where the pushes
reach a target. Helpers shoot the targets in 5: "1w1t Race", its three WIP versions and "AAA 1wall6targets TE". There
the player races against the helper, and in Aimbeast nobody else shoots. The targets could get a life time instead, as
in C-048, but how fast such a helper aims was not worked out. The other helpers do nothing to a target: they only move
(1w2t Race, DotTS), or shoot at one that nothing hurts (shimtracking).

## C-021: How high the eyes of a player are who cannot walk

**KovaaKs.** A player who falls comes to rest with the feet on the ground, so the eyes are at
`ground + MainBBHeight / 2 + CameraOffset`. This was measured in the game on 2026-12-19 for a player without a
head: 262 cm in GRIDSHOT 3X3, where the formula gives 260 **[confirmed]**. The function that sets up the body (0x141073510 in 3.9.16)
also moves the camera (0x141060dd0, 0x141061940 and 0x141060350): to the middle of the head, or of a body without one, and up by
`CameraOffset` **[read in the code]**. Of the 1887 scenarios compared, 1644 have a player who cannot walk, and 219 of these fall.
Their bodies are up to 600 cm high, and their eyes up to 665 cm above the middle.

**Aimbeast.** Every player is 170 cm high, with the eyes 75 cm above the middle. The game multiplies
`GravityScale` of the character with `GravityMultiplier` of the scenario, so a player without gravity
floats **[confirmed in the bytecode]**. It puts the player at the spawn point, loads the settings and
freezes the player without a wait between these (`Main_GI.txt` L1887-1946). Each start of a run does the
first and the last again, sets the speed to 0, and ends with the own gravity of the player (`T_HUD.txt`
L580-594, L209; `AB_C_Trainer.txt` L2405-2410, L4084-4104). Nine of Aimbeast's own scenarios need this:
the player is more than 1 m above the next block, and in AIR ANGELIC and INSTA CLICK V2 there is none.

**Conversion.** For a player who cannot walk, only the view matters, so the eyes are put where they come
to rest in KovaaKs. If that is higher than a body on the ground has them, a player who falls stands on an
invisible block, which 160 scenarios need. One who floats needs none. If it is lower, the body stays on
the ground, and the report says it. A player who can walk keeps the feet on the ground. The report names
77 scenarios whose eyes are higher or lower. Most of them have eyes that are too near the ground, and
some have a solid above them. The room is searched for the body together with its head, so a body below a
floor with its head above it belongs to the room above. Sliding Sphere apex has only 150 cm of room
there. The tip of an invisible cone is filled with boxes, so the player of Smooth Horizontal Tracking
Adapt stands on it. It stays open where the new body would hang into it (Silo). A player who cannot walk
falls by at most 5 cm.

**Holes.** If only invisible blocks keep the body of a player who cannot walk from the right height, they
get a hole of its size. A block becomes up to six boxes around it, and what is left below carries the
player. This keeps the eyes where they are in 50 more scenarios, such as Anti-Centering and Sliding
Sphere apex. From the new height, the rule of C-024 leaves out one visible block of iiTzTimmy - Tile
Frenzy 180 Strafing 400Prct Track, because it would stop shots. How the engine treats a body next to such
a hole was not seen **[unresolved]**.

A player whom zones throw about gets a hole along the whole way instead (C-041).

## C-022: Bots that crouch

**KovaaKs [confirmed]** (`range.txt` L4515-4530, L12930-12985, L13407-13452). A bot decides anew after
`MinCrouchTime` to `MaxCrouchTime` whether it holds its crouch key, by `CrouchOnGroundFrequency` or
`CrouchInAirFrequency`. It also decides when it appears and at each change of its dodge profile. With the mean
interval `a` and the chance `p`, it crouches for `a / (1 - p)` at once and stands for `a / p`. Its speed is
then `MaxCrouchSpeed`, its acceleration `CrouchingAcceleration`, and its height
`max(CrouchHeightModifier * MainBBHeight, 2 * MainBBRadius)`. Balls and bots without `CanCrouch` never crouch,
and nobody does so in the air without `CanCrouchInAir`. With `AlterateJumpCrouchInput`, it crouches for
`T / (2 (T + P))` of its time, where `T` is the time of a key and `P` the pause.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L3065, L3525, L4280-4305, L6418-6428, L6474). Each time that
`CrouchTimer` ends, a bot crouches by `CrouchChance` for `CrouchTimeMin` to `CrouchTimeMax`. A success while it
crouches starts that time anew. Only capsules and humans do so. The straight part of a capsule gets
`CrouchHeightMultiplier`, the round ends keep their size, and the head comes down with them. The timer starts
anew with each movement profile. It does not look at `CanCrouch?`, so it goes on with a profile that does not
allow crouching. In the air, the body shrinks around its middle **[inferred]**.

**Conversion.** With the timer `t`, the chance `c`, the time `d`, `P` as the chance that no try within `d`
succeeds and `r` as the rest of `d` after the last try, a bot crouches for `t (1 / P - 1) / c + r` at once and
stands for `t / c - r`. Both directions use this. A new timer is about 0.05 s, because some bots change their
profile after 0.03 to 0.35 s and would never crouch with a longer one. `d` is a whole number of timers and
0.02 s. Profiles without crouching get the chance 0 and the height 1 if another one of the bot crouches. A bot
that crouches with all its profiles all the time gets that speed and acceleration instead.

Bots that wait until they are hurt (C-016), boxes, and bots that press both keys in turns do not crouch in
Aimbeast, and neither do balls and flying bots in KovaaKs. They always have the mean of their speeds. The
acceleration of Aimbeast bots does not change while they crouch. 18 installed scenarios have another one then, such as VT Snake Track and
inovaTrack. The simulation plays that since 2026-12-27, so the searches make up for it as far as they can, and the report still names it.

**Counts.** 45 installed scenarios changed. Before, the mean speed of a target was off by more than 5% in 36
of 1889, now in 5. The 19 files of Snake Track were 7 to 33% too fast, and their mean speed is now the same.
The other 5 have 21 profiles, of which Aimbeast keeps 10. 8 of the 11 scenarios with keys in turns fly without
`CanCrouchInAir`, so they never crouch.

**The way down and up [read in the code and the assets of both games, 2026-12-28].** The height and the highest speed change together, on
a way that takes its time. A bot that changes its mind on the way goes back from there.

- KovaaKs plays the curve `CrouchCurve`: 0 at 0 s and 1 at 0.3 s, cubic and flat at both ends. `CrouchAnimationSpeed` is its rate
  (`FUN_14304f3a0`), so a bot takes 0.3 s divided by that. `FUN_141065ef0` takes the value for the height, and `FUN_141072160` for
  `MaxWalkSpeed`, from `MaxSpeed` to `MaxCrouchSpeed`. The key plays it forward (`FUN_14106bb80`) or back (`FUN_1410747b0`). The acceleration
  changes at once with the key (addresses of 3.9.16).
- Aimbeast plays the timeline `CrouchTL`, a straight line of 0.05 s, for the height and the speed (`AB_M_BOT.txt` L4280-4292). A death sets
  it back to the start.

The simulation plays both (`zones/stance.rs`), with the numbers of `crouch_read` in `constants/kovaaks.json` and `constants/aimbeast.json`.
Until 2026-12-28, every bot was down at once. The mean speed of a conversion stays the same, because the ways down and up are equally long,
unless a bot changes its mind before the end of one. To Aimbeast, the report names each bot that takes longer than 0.05 s. To KovaaKs,
`CrouchAnimationSpeed` is 6, which takes 0.05 s too, and only the shape of the way differs. Bots that crouch in turns with another key keep the time of the
events that change their speed, which is none.

## C-023: Jumps of bots that swap their movement profile

**KovaaKs [confirmed].** A change to another dodge profile releases the jump key, clears its timer and
draws again at once (`FUN_1411d5eb0`, `FUN_1411d5950`, `FUN_1411d0b30`). The key must have been up
before, so the new draw only leads to a jump if the last one did not hold it. The same profile again
changes nothing. Bots that take their profiles in order do not release the key and do not draw again,
because `FUN_1411d8060` stores the new place in `bot+0x738` before it calls `FUN_1411d5eb0`, which
compares with it **[confirmed]** (version 3.9.10). See "Profiles in their order" below.

A death releases the keys and draws again too, whatever the order of the profiles is (`FUN_1411caa70`), and a new body changes nothing about them
(`FUN_1411d0050`) **[confirmed: the functions were run]**. So the intervals begin with the death and go on while the bot is dead, changes of its profile included, and a bot may
come back with its jump key down. The crouch key does the same, and so do the keys of a bot that holds both in turns or flies up and down with them. Such a bot
goes on with the other key than the last one (`+0x7d8`). A time of 0 is no time for the engine, so a bot with it decides only once for each profile and life.
Since 2026-12-27, the simulation plays all of that, also that a jump key was never up if the new draw holds it again. Before, only crouching began anew at a change of the profile, a flyer kept the times of its first
profile, and each life began with new keys. 134 installed scenarios have bots with several profiles that use these keys, and 249 have ones that come back
after a pause. With the same random numbers, 798 of 800 random bots with up to three profiles, deaths and both keys pressed them in the simulation as in the
game's functions for 20 s, and the other two decided in the very frame of another event. A bot with its profiles in order also stays with keys in turns
or by chance until its next death, whatever its next profile says, which the simulation does not play: only DotTS has such a bot. The conversion already counted the draws at a change (below), and Aimbeast has nothing like the keys of a dead bot.

**Aimbeast [confirmed].** Each swap starts the jump timer anew (`LoadMovementProfile`, `InitLMP`,
`JumpATimer`), also with `FinishDodgeBeforeSwap?`, where only the direction waits. The first try comes after
the whole `JumpTimer`, so a bot never jumps if its profiles are shorter. From `GameVersion` 2.2 of the
`.lmp` on, landing starts the timer anew too; converted files have 1.8.

**Conversion.** With the mean time D of a profile, the mean interval m and the share c of swaps that come
from another profile, KovaaKs decides n = max(c, D/m + c/2) times. A bot that must release its key jumps
p(c(1-q) + (1-p)(n-c)) times, where q is the chance that the key was down before. Aimbeast gets k tries:
n/3 rounded up, or more if the chance would be above 0.75. `JumpTimer = D/(k + 1/2)`, so k tries fit on
average and none falls on the swap, and `JumpChance` is the number of jumps divided by k. Bots with
`CanPogoJump` get n/(1-p) tries with the chance p. For long profiles, this is the rule of C-011. The way
back counts how many whole timers fit into the swap time of the file.

**Special timers of Aimbeast files (2026-12-28) [read]** (`AB_M_BOT.txt` 24791 and L6402-6410). The bot sets its timer with exactly the time
of the file, and the engine sets none for a time of 0 (see "Timers of the engine" below). So with a `JumpTimer` of 0, a bot never jumps by itself, and from `GameVersion` 2.2 on,
with an `InAirJumpTimer` of 0, it never jumps in the air. From 2.1 on, each time is drawn between `JumpTimer` and `JumpTimerMax`, whichever is
longer, and KovaaKs gets the mean. If several tries last exactly as long as the profile, the last one is lost, because the swap comes first. Until 0.1.0-beta.10, only the pictures knew the times of 0 and the drawn ones. The bot of MINITRACK got two
jumps in the air, with which it did not bounce by its event. ZOMBIE VIJIVANIE tried to jump in the air without a pause, and JUMPTRACK V2 INT jumped 600
instead of 450 times a minute.

**Timers of the engine [read in `Aimbeast-Win64-Shipping.exe`]** (sha256 `7109ac20…3189`, 2026-12-28). All timers of bots are made by `K2_SetTimerDelegate`
(0x142a18700), which first looks for one with the same function (0x143071c80), and then calls 0x143071620. That ends the old one, and sets no new one
if the time is not above 0 (0x1430716bf). Each frame, 0x143078ec0 adds the time of the frame to the clock and takes the timers in the order of their ends. One
only fires once the clock is past its end, not when it is equal (0x143079108). A timer that is set while others fire begins after all of them, at the
clock of that frame (0x143079612). So each new round begins a little later than the last one should have ended. From the second
try on, a timer that is set again and again therefore ends after another one that was set together with it for the same time in all, such as that of the swap.
This matters for one installed bot, JUMPTRACK INT, with 4 tries of 0.05 s in 0.2 s. If the very first try ends with the swap, both ends are equal, and
which comes first is **[not known]**. No installed bot has that. AimPort takes it as lost, too.

**Flights (2026-12-28) [read in the code]** (`AB_M_BOT.txt` 24776 to 25141 and 25208 to 25382, `FUN_1411d0b30`, `FUN_14120cfc0`). A flight costs both games
jumps, but not equally many. In Aimbeast, the timer of a profile below `GameVersion` 2.2 runs on in the air, where a try does nothing, and from 2.2 on, each landing starts
it anew, so a flight and the whole wait follow each other. In KovaaKs, the bot goes on to decide about its key in the air, and a key that is down at the landing must first
be up on the ground, unless the bot has `CanPogoJump`. The rules above leave the flights out. So for a bot of Aimbeast, AimPort plays the timers with their draws,
the changes of the profiles, the flights and the jumps in the air for many tries (`jump_counts.events`), does the same with the keys, and changes their intervals until the bot
jumps as often with each profile. It stops when the difference is no larger than the standard deviation of the numbers of jumps, or when a few rounds in a row bring no improvement (`jump_counts.worse_rounds`), and takes the best one. The highest speed
of the fall counts in all flights ([game-logic.md](game-logic.md)). The way to Aimbeast starts with the rules above and changes the chance of the tries in the same way, and their time if the chance would
be above 1. The report says that a bot jumps less often only if it still does after that. The tries of Aimbeast are counted with the swap times of the file, and those of KovaaKs with the times that the
conversion gives it. The pushes of an event count too: in Aimbeast they take the jumps in the air from the bot, because `JumpCurrentCount` is still 0 (85732 to 86070).

**Pushes by a timer (2026-12-28) [read in the code]** (`AB_M_BOT.txt` 25208 to 25382, 88667 and 95747). The timer of an event runs on in the air too, where `JUMP` does nothing. So
the time from one push to the next is the first end of the timer after the landing, and each end without luck adds an interval. A bot of KovaaKs tries its abilities by the
same rule, so an interval that is always the same becomes `AbilityUseTimer` and the chance becomes `UseAbilityFrequency`, which is exact ([game-logic.md](game-logic.md)). KovaaKs cannot draw the time
between two tries. A drawn interval, or a chance of a bot that also dashes or stops, keeps its mean and spreads in another way, as the report says. Until 0.1.0-beta.10, AimPort gave the bot a wait of 0 to one
interval after each landing, and a timer of up to 0.05 s became a jump right at each landing. On the way to Aimbeast, an ability that is ready again at each try becomes the same
event. For any other one, the timer gets a time of which a whole number ends as long after the landing as the push of KovaaKs comes on average.

**Counts.** 20 installed scenarios changed. Before, 14 had a different number of jumps without a reason
in the report, and the bots of LDDH, MSS Insanity Raspberry and LG56 AIMGOD never jumped. Now 5 differ by
more than 5%, all because Aimbeast keeps 10 of 21 profiles. LDDH and odb MFSI still jump about 0.82 and
0.86 times as often in a simulation, because their jumps last about as long as their profiles. Since
then, no installed scenario has a jump timer that is longer than its longest profile.

**Profiles in their order (2026-12-20).** A change does not touch the key of such a bot. The running
interval goes on, and only the next decision follows the new profile, which may end before that. Both
directions of the conversion do this now. In a simulation of 145 random keys, the number of jumps was
16% off in the median with the old rule and 56% in the worst tenth, and now 0.9% and 5.5%. No file of the
1,889 installed scenarios changed: only 7 bots take profiles in order and also jump, and they decide much
more often than they change. If a decision comes exactly as often as all profiles together, it falls into
the same profile nearly each time, and the worst such case is still 36% off.

## C-024: Visible blocks that stop nothing

**KovaaKs.** The game creates the same mesh for every brush (`FUN_1412bdbf0`), and its name only picks a
material and a collision profile **[confirmed]**. `DefaultNoCollision` has no collision, so bodies and
shots pass it. In the installed files, it has materials for its sides as `Default` has, so it is drawn
like a wall **[confirmed]**. `Clip` lets shots pass, and `WeaponClip` stops only them
(`DefaultEngine.ini` L184-218) **[confirmed]**. The table `MapCreator/KovaakMapCreatorBrushTable` of the game links the names to the
profiles **[confirmed]**: `NoCollision` for `DefaultNoCollision`, and `Clip` and `WeaponClip` for the names that are the same. `Default` and `FullClip`
have none, so both stop the same: bodies and shots. A `FullClip` looks like glass (`MI_TR_Glass2`), and only a `Clip` is not drawn at all.

**Aimbeast.** Every visible block of the editor that AimPort writes is solid. An image block may be
visible without stopping anything, but this was never tried in the game **[unresolved]**, and the editor only offers it to
verified users. A block of a container that is visible is solid too: only hiding it can take its collision away
**[read in the code]**.

**Conversion.** Such a block becomes a wall or is left out. Rays show where the bots and a walking player
can get to. If one flat side of the block has all these places in front of it, the block becomes a wall
without a line in the report, because only shots that miss notice it. If somebody can get to it, it
becomes a wall too, and the report says it, because a hole in the room is worse. It is left out, also
with a line, if it would stop a shot at a bot that nothing stops in KovaaKs. If the player sees no bot at
the start, every place that somebody can get to counts as a target. The rays turn once, so a room behind
more corners can be missed.

**Counts.** 194 installed scenarios have such blocks, and 189 changed. 99 need no line in the report, 86
have solid blocks that somebody can get to, and 13 lack some blocks. VT Controlsphere Intermediate S5 has
its floor and ceiling again, which were 69% of the view. In Frog Simulator, the player stands on leaves
of 4 cm, so the eyes are 4 cm higher. 24 scenarios still lack blocks with more than 32 corners. In
Vertical Smoothing 60 and 120 Altered, the tube is missing, because the middle of the bot is inside its
wall by the size of the hole that AimPort uses **[unresolved]**.

The water of Fisher Simulator is at its true height since long thin brushes keep their sides (C-026). It
is left out, because it would stop shots.

## C-025: Which blocks of a Reflex map count

**KovaaKs [confirmed]** (`FUN_1412bd450`). Only `entity` and `brush` blocks inside `global` count.
Everything before it, such as `prefab` sections, is ignored. The start of a line decides, ignoring case,
so `entity //center` is an entity and `//entity` is nothing. A line that is less deep ends a block. Blank
lines have no effect.

**Conversion.** AimPort reads maps in the same way. Before, seven scenarios had blocks or spawn points
that the game does not have.

## C-026: Long thin brushes, and maps without blocks

The corners of a brush may miss the plane of their side a little. In 8481 brushes of 274 installed Reflex
maps, they do so by at most 0.712 cm. AimPort allows 1 cm. Before, the limit grew with the length, so
long walls up to 64 cm thick became flat.

**Boxes [read in the code].** KovaaKs makes a `Cube` of a brush of an old map with 8 corners, 24 indices and 6 sides if the four edges in each of its three
directions differ by at most 0.001 in length and in the cosine between them (`FUN_1411161a0`, `FUN_1411166e0`). It does not check
for right angles, but in all 9770 installed brushes that pass, the angles are right. So the `Cube` has the same corners as the
body of the reader.

A map with nothing solid gets a plain floor, because a player of Aimbeast who falls needs something to
stand on. It is below the body of the player and of every bot.

**Pillars.** A body is written as a bar along one of its sides if the outline is the same all the way to
the opposite side. That needs one side for each edge of the outline and two more. Before, two opposite
sides of the same size were enough, so a pillar with six or more sides became a bar as wide as one of
them. This was wrong in 58 scenarios, mostly for invisible cylinders, and for visible blocks in Clicking
Dodgy.

## C-027: KovaaKs' own functions, run outside the game

KovaaKs' functions can be run without the game. A small program outside this repository gives them our
numbers in an emulator and writes down what they return. It did so for the builds 3.9.10 and 3.9.16, with
the same results for all functions that both have. Each table has the `sha256` of both programs and the
addresses.

**Covered:** spread (C-003), recoil (C-005), speed by direction (C-008), knockback (C-009), pushes and
the jump key (C-010, C-011), the own time of a profile (C-013), reactions to hits (C-014, C-016), where a
body appears (C-018), the slow-down after a hit (C-017), who scores (C-020), crouching (C-022), damage,
projectiles, the choice of a spawn point, and the turns and pauses of bots (C-039).

Since 2026-12-26, the functions can also run directly on the processor, in a process of our own into which the program is only
copied. Nothing of the game starts, and a call to a function of the system without a stand-in ends the run. 300 bots for 12 s took 55 s
in the emulator and take 0.6 s now, with the same results to the last digit. The emulator is still the one that tells what a
function needs.

The tables are in `core/tests/recorded`, and the tests compare AimPort's own functions with them. Two are
left out: pushes that lift a body off the ground, for which AimPort has no rule, and what a projectile
does when it touches something (C-029). A test that only runs on demand compares the installed program
with the `sha256` in the tables, so that an update of the game does not go unnoticed.

**Spawn points [confirmed]** (`FUN_1412bfa90`, `FUN_141209170`; 0x14111a7a0 and 0x141068ac0 in 3.9.16). A
point is the last resort if a body is within `max(1.5 * MainBBRadius, BlockedSpawnRadius)` of it. The
radius is the one of the new body. Among the others, those out of the player's view come first: farther
than `BlockSpawnDistance`, or with yaw or pitch beyond `BlockSpawnFOV`. `InvertBlockedSpawn` turns this
test around within that distance. These three come from the character of the player, so they mean nothing
for a bot. Within the best group, the draw goes by `Weight`.

**Room for a new body [run in 3.9.10; 3.9.16 has the same instructions and constants].** After the choice, `FUN_141204b10` looks
for other bodies in a capsule around the new one, with 1.5 times its radius and its whole height. If there is one, the body
does not appear, and the game tries again in the next frame with a new choice. So the middles of two bodies of the same size are
at least 2.5 radii apart at first, wherever the points are, and even farther if one is above the other. A bot with
`DisableCharacterCollision` does not look. Since 2026-12-27, AimPort keeps this distance too. Until then it only had the rule for points,
which starts at the point below a body and so allowed less, often nothing at the height of the body. This matters for 71 of 475 installed scenarios
with JSON maps and several bots, such as Clicking Static 5 and Gridshot 3x3. AimPort does not have the greater distance above
and below, and if there is no room at all, it lets the bot appear anyway.

**Spawn points in Aimbeast.** A bot blocks the points within a radius for `SpawnOverlapProtectionTime`
when it dies or appears. The radius is the rule above, made smaller by how far a body is above its point.
For the player's view, the ball around the bot that just died is as wide as `BlockSpawnFOV` at the mean
distance of the points. This works in 96 of the 1887 installed scenarios. 118 have too few points for it,
so new bots may appear in view. In a simulation of VT 1w2ts Advanced S5, the angle between a dead bot and
the next one is about 23 degrees, as in KovaaKs, and 16 to 17 without this. That the player looks at the
same place for 0.25 s, and 0.1 s more time for the game to notice a death, are choices and not values of
the games. The inverted rule, with bots only where the player looks, has no counterpart (137 scenarios,
such as Air CELESTIAL and Air Pure Perfected).

**Which spawn points Aimbeast refuses [read in the code].** `AI_Spawner_Manager` (offsets 3430 to 3484 and 4200 to 4331) looks at the
next point before it uses it. With `DisableSpawnOverlapProtection?`, it takes the point at once, and no bot blocks any point (3890), so bots
may appear inside each other. Without it, it takes a point only if no bot has blocked it and `IsAnyBotInRange?` of `AI_Spawn` finds no capsule
of a character within 10 cm of the point, and otherwise looks again 0.02 s later. So without the switch, a point is free if it is farther from
a bot than the radius of the setting and 10 cm, and also farther than the radius of the bot's capsule and 10 cm, whatever the
time and the radius of the setting are. AimPort had it the wrong way round until 2026-12-28. The switch is off in 358 of 436 installed scenarios, and
the radius is 0 in 187.

**When bots of KovaaKs appear inside each other [read in the code of 3.9.16].** 0x141068ac0 never refuses a point: those with a character
within the radius above only come last, whatever `DisableCharacterCollision` says. 0x141064600 then looks for room, which refuses the point, but
not for a character with `DisableCharacterCollision` (`+0x841`). So bots with that switch appear inside each other if the
radius around the points does not reach up to their bodies, or if no other point is left. Then the conversion switches the protection
of Aimbeast off, if all bots have the switch. Of 1,065 installed scenarios with several bots, all have it in 198, and the radius does not reach their
bodies in 10, such as Popcorn Palace Easy. In all others, the protection stays on. Back to KovaaKs, bots without protection still come last to a point with
another one within 1.5 times their radius, which no setting changes, and the report says so.

**The player blocks points too [read in the code].** In KovaaKs, both rules count every character, so also the player. In Aimbeast,
the radius of the setting only lies around bots, but `IsAnyBotInRange?` finds the capsule of the player too, so without the switch no bot
appears within 10 cm of it. The neutral scenario has the distance to the player besides the one to other bots (`player_radius`), and the simulation
keeps it. No setting of either game changes it alone.

**Values that a file leaves out [confirmed]** (3.9.16). A character or a weapon takes them from the asset
`ProfileDefaults`, which only stores what differs from the constructor. The asset changes these of the
constructor: `StrafeSpeedMult`, `BackSpeedMult` and `ForwardSpeedBias` are 1, `AllowBufferedJumps` is on,
`MaxRespawnDelay` is 5 and `JetpackThrust` is 4000. `JumpVelocityMin` and `JumpVelocityMax` stay 800,
`FlightAccelUp` and `FlightAccelDown` 800. The asset is not in this repository.

In the 1887 installed scenarios, this matters in few places. All files without `JumpVelocityMin` have the
old `JumpVelocity`. 236 leave out the acceleration of flights, but bots fly in only two of them, DTS
Static Clicking and Fireworks Flick Small, and never press a key to go up or down. Five leave out
`AllowBufferedJumps`, POPCORN among them.

**Not covered.** What the Blueprints do, collision, and whether there is room for a body cannot be run
this way.

## C-028: Aimbeast's own bytecode, run outside the game

The exported bytecode of Aimbeast's Blueprints can be run by a small interpreter outside this repository,
which writes tables like those of C-027. The bot is from the installed build. The trainer, the score and
the projectile are from an export of 2026-10-11.

**Score [confirmed]** (`T_HUD.txt` L799-876, L2296-2360). The score is the square root of `points^2 *
first multiplier * second multiplier`. So one `ACCURACY` multiplies by the square root of the accuracy,
as `MultSqrtAcc` does in KovaaKs, and `ACCURACY` twice by the accuracy itself. So the accuracy of KovaaKs
takes both multipliers, and the square root of it takes one, which changed 182 scenarios. 14 that also
multiply by the efficiency of kills or of damage keep the accuracy and lose the other one, and 10 have
only such a multiplier, which Aimbeast does not know. A race has `TIME REMAINING` twice, or once next to
the accuracy. Then the score is the root of that in KovaaKs, which ranks runs in the same order.

**Misses right after a kill [read in the code]** (3.9.16, exe of 3.9.10 for the addresses). Each kill calls `KilledMob`
of the weapon (`FUN_141231550`). If its category is `FullyAuto` and `OvershotProtectionTimer` is above 0, that sets a
flag of the weapon (+0x29c) and starts a timer with this time. The flag goes when the timer ends (`0x1412337a0`) or a
shot hits (`FUN_141229460`, `FUN_1412186c0`). Without the setting, the time is 0.25 s. While the flag is set, a shot
only counts as an overshot (`FUN_14122f580`), so it lowers neither the accuracy nor `ScoreLossPerMiss`. With a time of
0 the flag is never set. Aimbeast counts every miss. So a new KovaaKs file gets a time of 0, which plays the same, and
to Aimbeast the report says that these misses count. That matters for 21 installed scenarios, in which misses change
the score and the first weapon of the player is automatic.

**Bullets [confirmed]** (`AB_C_Trainer.txt` L2443-2445, L2803-2805). Without `RefillAmmoOnHit?`, each hit
puts `RefillAmmoOnHitAmount` bullets back, and each kill `RefillAmmoOnKillAmount` without
`RefillAmmoOnKill?`. That stops a reload.

**Projectiles [confirmed].** The radius that hits is `ProjectileBulletRenderScale * 50` cm. Each bot
within the splash radius takes the whole damage once. A hit pushes by `100 * GroundKnockback` or
`AirKnockback` along the way from the start to the hit, added to the speed, and less with the distance if
`ProjectileScaleKnockbackForce?` is on. The visible ball is as large as that. Before, all converted
projectiles had a radius of 50 cm, but the 18 installed weapons of KovaaKs have 0.1 to 2 cm. So converted
projectiles are hard to see, too.

**Cooldown of dodges [confirmed].** `EnableMovement/FlyDodgeCooldown` never stops a bot. It only
postpones a change on one axis that is due within the cooldown after a change on another. With
`EnableJoinDirectionsBelowCooldown`, both change at once. Real pauses have their own keys: `LR/FB Swap
Pause Chance`, its times, and `FlyPauseSwap`. The ones for left, right, ahead and back are in the `.lmp`,
those for flights in the `.bot`.

**Pauses [confirmed].** A pause comes after the time of a direction and before the next one. A chance of
1 always pauses, and the first direction has no pause before it. AimPort writes these keys since it no
longer uses the cooldown, which changed 307 scenarios. No installed `.lmp` has them, but the class `LMP`
of the installed game (2026-12-06) has all six as floats, and `LoadMovementProfile` copies them from
every file, whatever its `GameVersion` is (`AB_M_BOT.txt` L6440-6450). The class of 2026-10-11 lacks
them, and `InAirJumpTimer` and `InAirJumpTimerMax`, too. The two numbers of bullets above are in the
class of weapons, but no installed `.weap` has them. None of this was seen in the running game.

**Directions [confirmed].** The next direction is only certain with both `ForcedLR?` (or `ForcedFB?`) and
`AvoidRepeatingDodgeDirections`. With the second one alone, a bot goes nowhere half of the time and then
takes either side. 38 of 116 installed `.lmp` files lack it, and the game then has it off, because the
installed class has no default value for it. AimPort had taken it as on.

**Flying [confirmed for version 1.8].** Without `FlySpeedScaledAccelerationDeceleration`, the
acceleration up and down is `setting * speed / 500`. With it, the setting is in cm/s^2. AimPort switches
it on. A bot that turns around first slows down with its own deceleration, so without a pause, AimPort
writes the acceleration of the next direction there. That this is the same movement as in KovaaKs follows
from how Unreal moves bodies **[inferred]**. 166 bots of installed scenarios fly.

**Slow-down and lives [confirmed].** A slow-down replaces the one before. At its end, the bot gets its
whole `MovementSpeed`, also while it crouches or has a `SPEED` event. A hit gives points first, then
slows down, then does its damage. A respawn with the same profile does not load the speed again, so a
slow-down lasts into the next life unless an `ON SPAWN` event sets the speed. That rests on two
assumptions about parts which are not exported: the spawner passes the same profile, and
`ClearLatentActions` of a plugin also stops the end of the slow-down **[inferred]**.

**Recoil [confirmed].** The strength 1 is 1 degree. `RecoilSpeed` only changes how fast the view gets
there. So AimPort no longer calls it an estimate.

**Jumps.** `InAirJumpTimer` counts from `GameVersion` 2.2 on, for tries after a jump.

**Tests.** The tables are in `core/tests/recorded/aimbeast`. 21 are from the installed bot, and a test
that only runs on demand notices an update of its file. 11 are from the older export, which that test
says. The trainer, the score and projectiles have to be exported again to check these.

**Health after a hit [confirmed].** An Aimbeast bot gains no health for 0.25 s after a hit
(`AB_M_BOT.txt` L1940-1946, L2531-2532). In KovaaKs, health comes every 0.1 s, and a hit only stops that
if `HealthRegenDelay` is above 0. The steps then start again after the delay, which costs half a step
more on average. AimPort writes the same steps of 0.1 s, and reports the difference for bots that gain
health and survive a hit, in 84 scenarios. A bot from Aimbeast gets a delay of 0.2 s, which costs as
much.

**Rare values [confirmed].** No installed file has the first three:

- A bot with `LifeTime?` and a time of 0 or less is gone after 0.01 s.
- A negative `HealthRegenAmount` only takes health once a hit has taken some. KovaaKs has nothing like it, so the bot
  keeps its health, and the report says so.
- A spawn point below 0 pushes a bot as one in the air does.
- A random choice among movement profiles misses the one after a weight of 0, and then the bot keeps its profile [read in the code]
  (`AB_M_BOT`, offsets 29755 to 31288): the game looks for the first profile whose part of the weights begins at the same number, and that is the one
  without a weight. The later ones do follow. The report says that the bot keeps its profile more often. Until 2026-12-28, the choice ended there.
- Points are multiplied by the factor of the bot first, and rounded then.
- A direction with the weight 0 can still be taken by a forced bot (C-101).

**Not covered.** The spawner, the controller of the bots and the blocks of maps are not exported. A
projectile vanishes without an explosion at anything without the tag `PROJECTILE_BLOCK`. Of all 1273 assets that were
unpacked, only the trainer, the bots and the projectile itself have this name, and no block does [read in the files], so a projectile that
hits a wall is a miss without a splash (C-057). Walking, traces, the jump of the engine and the order within
a frame are machine code.

## C-029: Explosions of projectiles

**KovaaKs [confirmed for 3.9.10].** A projectile with `Explosive` explodes when it hits a bot only if
`ExplodesOnContactWithEnemy` is on (`FUN_141218d00`), and at a wall in any case (`FUN_1412186c0`).
`ExplodesOnContactWithWorld` has no reader that we could find. The explosion leaves out the bot that was
hit. The damage to the others goes evenly from `DamageAtCenter` to `DamageAtEdge` at the distance
`Radius`, and the player who shot takes it times `SelfDamageMultiplier` (`FUN_14122b330`). Bullets
without a way to fly can explode too (`FUN_141235fb0`).

**The edge [read in 3.9.16, `14108.c` L11074 and L11215-11240].** The game takes everybody whose body touches the ball with
`Radius`. The distance goes from the middle of the ball to the middle of the body, and counts at most as `Radius`. So a body that
only touches the ball takes `DamageAtEdge`.

**Aimbeast [confirmed].** Each bot within `ProjectileSplashRange` takes the whole damage once, and the
player none (C-028).

**Conversion.** Only a projectile that explodes when it hits a bot gets a splash. Before, those of 12
scenarios such as 1w4tsmaller Voltaic Nevermiss had one of 100 m, so each hit would have hurt every bot.
There, a shot that misses hurts the player and every bot within 100 m in KovaaKs, which Aimbeast cannot
do, and the report says so. It also names damage to the player (13 scenarios), damage that depends on the
distance (2) and bullets that explode (1). Launchers from Aimbeast get a `SelfDamageMultiplier` of 0.

None of the 62 installed weapons of Aimbeast shoots projectiles, so that direction rests on tests alone.
So do pushes of projectiles that a bot survives, which no installed file has.

## C-030: Nothing below 0 in Aimbeast

**Seen in the game.** The target of VT Controlsphere Intermediate S5 could not be hit in the lower half
of its room, which was below 0.

**Why.** The level has an actor with the tag `M_E_GRID` (mesh `SM_M_E_Grid`, flat, 250 m to each side).
Loading a scenario only hides it, and nothing in `Main_GI.txt` (L1897-1909) turns its collision off
**[confirmed]**. It lies at 0, 0, 0 of the level `Menu` without a scale or a turn, and its collision is only for traces (`QueryOnly`). Its
answer to the channel `Projectile` is to block, and only dead bodies pass, so it stops shots **[confirmed in the file of the level]**. None of 40 maps made in
Aimbeast has a block or a spawn point below 0.

**Conversion.** The whole map goes up by whole centimetres until no body at its spawn point and no block
is below 0, and the report names the distance. That concerns 1775 of 1889 scenarios, by 1152 cm in the
median. A block only counts down to 500 m below the lowest body, because five maps such as TornadoTrack
have walls that go down for 40 km. The largest lift is 496 m.

**Left.** In 34 scenarios, such as Skeet Tracking, a bot can still fall or fly below 0, because there is
no floor below one of its spawn points.

## C-031: Dashes of bots

**KovaaKs [the tries run in 3.9.10 and 3.9.16, the rest read].** Every `AbilityUseTimer` seconds, a bot tries each
ability of its character (`FUN_1411da0c0`), but only while it wants to. It draws that with the chance
`UseAbilityFrequency`, anew after a random time between `UseAbilityFreqMinTime` and
`UseAbilityFreqMaxTime` (`FUN_1411daf70`). A try also needs the right health, distance, angle
(`AIMaxTargFOV`) and a free line to the target, and `AIUseOnGround` or `AIUseInAir`. Then the ability is
blocked for `AIReuseTimer`, even if it was not ready. It is ready with a charge and if `DelayAfterUse` is
over since its last use. One charge comes back each `ChargeTimer`. With `AIReuseTimer=0`, the ability stays blocked after
its first try, because the timer of the engine ignores a time of 0 (`FUN_1431b3f30`). `core/tests/recorded/c031_tries.tsv` has the
times between two uses for the settings of all 152 installed scenarios whose bots use a movement ability by themselves.
`AbilityGlobalCooldown` does nothing to a bot [run]: the pause that all abilities share only stops those that a player starts with a key (`FUN_1411f44c0`), and a bot
starts its abilities without that (`FUN_1411f4da0`). 14 scenarios set it for a bot.

A movement ability with an `AbilityDuration` sets the speed to `MainVelocity` for that time, along the
pressed keys, or where the bot looks if it presses none or without `MainVelocitySetToMovementKeys`
(`FUN_1411df9f0`, `FUN_1411debe0`). So the way is the product of both. Without a duration, it is one push: `MainVelocity` is added to the speed that the bot has,
and `EndVelocityFactor` does nothing. Until 2026-12-28, the flight of a bot at the player took it for a new speed instead.

**During and after a dash [read in 3.9.16].** In each frame, the ability sets the whole speed of the bot (0x14103e890, 0x14103e310). With
`NegateGravityForDuration`, the speed up is `UpVelocity`, and gravity does nothing meanwhile. Without it, the bot goes on falling, and each
frame adds `UpVelocity`, so its effect depends on the frame rate. At the end, the speed that the bot has by then, up and down too, is
multiplied by `EndVelocityFactor` (0x14103d940, 0x14103e180), and a factor of 0 leaves 0.1 cm/s. The bot does not get the speed back
that it had before. The simulation gave it that until 2026-12-28, and let every bot fall. 112 of 125 installed scenarios with dashing bots
have a speed left, and in 51 a bot that falls has a dash without gravity.

In combat, which is as long as it has a living target, a bot only uses an ability while nothing is between it and the target (`FUN_1412452b0`), whatever its other
limits are. A bot of Aimbeast does not ask for that, so the report says so for each ability with `AIUseInCombat` that is converted, also for one that shoots a weapon at the bot itself (C-043). A bot with
`NoAiming` has no target by itself, so nothing is said for it.

Two more times of 0 stop a timer [read]. An ability with `AIReuseTimer=0` is only tried once in a life. AimPort plays that for the abilities that end the life of a bot, and leaves such a dash, push or
sprint out, which the report says. With `UseAbilityFreqMinTime` and `UseAbilityFreqMaxTime` at 0, a bot draws only once whether it wants to use its abilities (`FUN_1411daf70`). The conversion lets it draw at
each try, and the report says so. No installed scenario has either.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L3374-3507). `Blink ATimer` starts when the bot appears and
again after each `BlinkInterval`, or a random time up to `BlinkIntervalMax` with
`BlinkRandomizeInterval`. Each time, the bot blinks with `BlinkChance` by `BlinkDistanceMin` to
`BlinkDistanceMax` within `BlinkDuration`, with an even speed if the type is LINEAR, and ends 2 cm before
that. `BlinkTowardsMovDir?` takes the direction in which the bot moves, and then there is no blink while
it stands. Otherwise, it draws one of eight directions by weights. The bot does not walk during a blink.
With `BlinkOnHit?`, the timer does nothing.

**Conversion.** Way, time and direction stay the same, and the chance is 1. The shortest interval is the
time until the ability is ready again at a try: a try exactly at the end of a block comes too early, as
in C-010. The longest one adds twice the mean time that the bot does not want to. If the charge is back exactly at a try,
the lengths of the frames decide whether that is in time, so both add half a block (since 2026-12-27, up to 33 scenarios).
For all 78 installed settings, the mean is at most 6% off the game's own functions, or that far off the change between 144 and 480 frames per second. Of several dashes, the one that moves the
bot the farthest over time counts.

**Counts.** 115 scenarios have a target that dashes with a duration and without being hurt, or would if
it were used. 92 of them blink now, 80 of 87 along the keys and 12 of 31 forward or back. The others are
16 with one dash forward and one back, which only the distance to the player tells apart, 4 that only
dash when hurt, 2 whose flying bots can only dash on the ground, and 1 that does not use its bot.

**The longest time of a blink (2026-12-26) [read in the code of the game of 6 December]** (`AB_M_BOT.txt` L3398-3407, L6094-6098).
A bot whose `GameVersion` is 2.0 or later draws the time of each blink between `BlinkDuration` and `BlinkDurationMax`.
An older one always takes `BlinkDuration`. New bots from AimPort have version 1.8 and had no `BlinkDurationMax`, so they
blinked in the right time. But the editor of the game shows a missing value as 0, and saving such a bot there raises its
version. After that, each blink took a random time between 0 and the right one. Now both times are written, and they are
the same.

**Lost, and in the report.** The limits for distance, angle and health (64 scenarios), the first dash
right at the start (64), the speed after a dash (42), dashes after a hit (12), and the vertical part
(32). Since 2026-12-28, the report also names a bot that is slower than by itself after a dash, because a blink never stops it, and
one that goes on falling during a dash, because a blink is level. The Blueprint sets no speed after a blink. `MoveComponentTo` of
the engine only sets the place and the rotation of the capsule in each frame, without a sweep, and never a speed **[read]**
(`Aimbeast-Win64-Shipping.exe`, the update of its action at 0x142a1cbc0, which calls 0x142bb9d40). So the bot keeps the speed that it
moves with. Nothing in `AB_M_BOT` stops the movement or the gravity for a blink either **[read]**, so a bot in the air gains the speed of its
fall meanwhile and has it right after the blink **[inferred from the engine]**. LDDH Fixed only dashes from 15 m on, but its player starts 29 m away. In 13 scenarios, the interval
is 30 s or more, so their targets will hardly ever blink. Pushes up, single pushes, sprint and weapon
abilities are not converted.

**Aimbeast to KovaaKs (2026-12-20).** A blink becomes a dash with the same way, time and direction. Its
pause has the same shortest and mean time as the interval with its chance. KovaaKs has no directions that
are drawn by weights, so such a dash follows the movement of the bot. Random ways, random times and an
uneven speed become their means, and dashes stay level. Until 2026-12-27, `AIReuseTimer` was 0, so the bot tried its dash only
once, and never dashed if it had to wait for its first charge. Now it is 0.001 s. A bot that only blinks when it is hit does not
dash. All of this is in the report. Nothing of it was tried in the game.

**Dashes end at walls [read].** Before a blink, Aimbeast moves the capsule of the bot along the whole way (`CapsuleTraceSingle`, `AB_M_BOT.txt` L3382).
The blink ends at the first thing that is solid, with as much less time. KovaaKs moves its characters with the check of the engine for this. The
simulation only looked at the end of each frame, so until 2026-12-27 a dash of 377 cm in 0.025 s could get through a wall of 96 cm, and the bot
fell out of the map there (LDDH Slow and LDDH Fixed). Now no step between two looks is longer than the radius of the body.

## C-032: Searching the best jetpack for each target

**State.** Since 2026-12-20, each conversion does this search for each target that pushes keep between
floor and ceiling. The formula of C-010 is its first candidate, and stays if nothing is better with new
random numbers. How it became faster and closer since then is in C-036, and the tables here are from
before that. 68 of the 1,889 installed scenarios of KovaaKs have such a target. Only
their jetpack, gravity and highest speed of a fall change.

**Why.** The formula only sets the two clearances, and Aimbeast's jetpack must also do the work of the
pushes. Near the floor, KovaaKs speeds VT Controlsphere Intermediate S5 up with 588 cm/s², and Aimbeast
with 188 if the force stays the same. No pair of clearances can make up for that.

**What else the jetpack of Aimbeast can do [confirmed]** (`AB_M_BOT.txt`).

- Each start draws a force between `JetpackForceMin` and `JetpackForceMax` with `JetpackRandomizeForce`
  (L197-215).
- Each frame, it adds force times time to the speed up, but not beyond `JetpackMaxSpeed` (L4456-4485).
- While it is on and the bot falls, `JetpackFallingBrakingSpeedSpin` brings the speed towards 0 with
  `FInterpTo` (L8043-8062).
- `LimitTerminalVelocity?` only acts on falls. With `TerminalVelocityDrag` 0, it is a hard limit
  (L8026-8041).
- `GravityScale` of the bot is free, too.

**Simulation.** Both games are played from event to event: the end of a timer, the edge of a zone, the
top speed, the floor. Between two events the height is a parabola, so nothing is played frame by frame. A
run of 60 s takes 2.4 µs on one core, and 48 to 56 µs in the older simulator with 120 frames per second.
That one was written independently. For the 42 targets, both agree in the mean speed up or down within
3.3%, and in the time near the floor or the ceiling within 1.8 points.

**Comparison.** The height is written down every 0.2 s. From these patterns come the distributions of the
height, the speed, and the way and the time of each move up or down, and the shares of time near the
floor, near the ceiling and in the lower half. The distance between two distributions is the area between
their sums. That is the least that must be moved to turn one into the other, so the simplest case of a
min-cost flow. The height counts twice, way and time of the moves half.

**Search.** Differential evolution over 14 numbers: both clearances, the range of the force, of the time
on and of the time off, both chances, the top speed, gravity, the terminal velocity and the brake. All
candidates play the same random numbers, so luck decides nothing. One that is much worse in the first
quarter of the runs does not play the rest. The best 8 play again with new random numbers. The formula is
one of the first candidates. The same scenario always gives the same result.

**Results [simulated].** The older simulator judged the winners with random numbers that the search had
not seen. All 42 targets got closer to KovaaKs than with the formula. The first four columns are medians.
The sum adds these four for each target, and the table has its mean and its worst tenth:

| Settings | Height, of the room | Speed, of the mean | Near the floor, points | Near the ceiling, points | Sum | Time for a target |
|---|---|---|---|---|---|---|
| formula of C-010 | 1.9% | 9.2% | 0.7 | 0.6 | 19.9, 32.3 | none |
| search: 48 candidates, 60 rounds, 150 runs | 1.1% | 3.9% | 0.4 | 0.2 | 6.6, 8.8 | 3 s |
| search: 96 candidates, 200 rounds, 300 runs | 0.9% | 2.9% | 0.2 | 0.2 | 5.0, 7.1 | 33 s |
| KovaaKs with other random numbers | 0.1% | 0.6% | 0.1 | 0.0 | 0.9, 1.3 | |

The times are for one core. Without range of force, top speed, gravity, terminal velocity and brake, the
mean sum stays at 11, and targets like WhisphereRawControl stay 22 to 29% too slow. More rounds help much
less than these settings. Five times the weight on the height brings the time in the lower half closer
(1.9 instead of 3.6 points off in the median), but makes the speed worse (5.1% instead of 3.9%).

VT Controlsphere Intermediate S5, which a user saw too often in the lower half in the game:

| | Lower half | Median height | Near the floor | Near the ceiling | Speed |
|---|---|---|---|---|---|
| KovaaKs | 51.8% | 1052 cm | 8.8% | 4.0% | 342 cm/s |
| formula of C-010 | 54.5% | 1015 cm | 8.6% | 6.5% | 323 cm/s |
| large search, time in the lower half counted twice | 52.6% | 1053 cm | 9.2% | 4.5% | 335 cm/s |

**Check by the replay [simulated].** `core/tests/replay` plays the written files frame by frame, with its
own reading of both games, other random numbers and its own measure (0 is the same movement). For all 68
targets:

| | Formula | Search | `--thorough` |
|---|---|---|---|
| mean gap | 17.7 | 6.8 | 5.1 |
| worst gap | 151.9 | 11.1 | 8.0 |
| time in the lower half, points off, median | 4.2 | 1.3 | 1.0 |
| the same, worst target | 49.4 | 4.4 | 3.5 |

No target is worse than with the formula. 14 of 68 are up to 2.3 worse with `--thorough` than with the
usual search, by this measure. For VT Controlsphere, the time in the lower half got closer for 28 of 39
targets, and for 11 only the movement as a whole did.

**Limits.** Nothing of this was measured in the game. Single runs differ much more than these means: in
KovaaKs, 8 of 10 runs of 60 s have a mean speed between 262 and 427 cm/s. Gravity and terminal velocity
also act on jumps, pushes up and knockback, so they have to stay as in KovaaKs for targets that have any
of these. The searched jetpack can be quite different from the one in KovaaKs: for the target above,
gravity is 1.9 times as high, and the force is drawn between 1.2 and 2.1 times the one in KovaaKs.

## C-033: Places, sizes and rotations, checked again

A user asked whether a target looks smaller or bigger because of the scale of the map, the distance or
the rotation. This was checked with a script that works the corners out by itself from both files.

**VT Controlsphere Intermediate S5.** These are the same in both files: the radius of the target (39.1
cm, size 1.564 in Aimbeast), the distance to the player at the start (1664 cm), the height of the room
(2176 cm), where player and target look at the start (0° and 180° yaw), the allowed field of view (103 to
140) and the times of the strafes with `ForwardTimeMult` 1.1. Each scenario allows a range for the field
of view, so a target only looks as big as in the other game if the player uses the same one in both.

**Rotation of blocks [confirmed by the corners and the code].** KovaaKs writes a rotation as roll, pitch and yaw in
degrees (`FUN_1409de310`), reads three numbers in this order (`FUN_1409db4e0`, `FUN_1409e2c90`) and turns by roll, then pitch, then yaw as `FRotator` does
(`FUN_1415501f0`), and a cube turns around its location, which is one of its corners: it goes from there 100 cm
along x, y and z, times its scale and `MapScale`. The cube of Aimbeast goes from its place along x, -y
and z, and has a quaternion. So the converter has to move the place when it turns a cube.

76 installed maps have cubes that are turned by other than quarter turns, 44 of them around two or three
axes. In 37 of the 40 with the most turned cubes, 1033 turned cubes and 620 others are at the same place,
and no corner is off by more than 0.01 cm. The other 30 cubes have no single cube as a counterpart: 22
were reshaped in KovaaKs' editor (`procedural`) and become other blocks, 7 are clips in 3 maps whose
report says that invisible walls are built from several boxes, and 1 only stops shots and is reported as
left out. The other 3 maps could not be compared: 2 have no converted map under the expected name, and 1
has no cubes in it. Blocks other than cubes are checked in `core/tests/replay/shapes.rs`.

**Origin of movement.** The middle of the body, in both games. C-018 says where it appears, C-021 where
the eyes of the player are, and C-012 which way is forward for a bot.

## C-034: Pushes up of bots

**KovaaKs [run].** A movement ability whose `AbilityDuration` is 0 is one
push: `UpVelocity` up, and `MainVelocity` along the keys or the view. The level part adds to the speed of the bot. With
`NegateGravityForDuration`, `UpVelocity` takes the place of its speed up. Without it, the new speed is `UpVelocity` and **twice** the
speed up that the bot has, because the game adds that in `FUN_1411debe0` and once more in `FUN_1411df9f0`. So a push in the air
throws a bot that rises much higher, and one that falls fast goes on down. On the ground, that speed is 0. The game's own function
gave this in 5,000 random pushes. Aimbeast only has pushes that replace the speed, and the report says so (since 2026-12-27; until
then, such a push replaced it in the simulation too). Of 1,728 installed scenarios, this matters for one, Emotional Damage. The bot tries it like a dash
(C-031), so after `AbilityUseTimer`, with `UseAbilityFrequency`, and when the ability is ready. 45
installed scenarios have a target that pushes itself up by a timer, 35 of them only up and 10 also along.
Until now, the conversion left that out.

**Aimbeast [confirmed]** (`AB_M_BOT.txt`). An event with the trigger TIMER and the effect JUMP lets a bot
jump with a power of its own after each `EventInterval_1` to `EventIntervalMax_1`, but only on the
ground. From `GameVersion` 2.2 on, a movement profile has `JumpTimer` to `JumpTimerMax` for jumps off the
ground, and `InAirJumpTimer` to `InAirJumpTimerMax` for those in the air (L1068-1070, L6405-6410). No
installed file has the last three keys.

**Conversion from the ground, only up (`AIUseInAir` false, `MainVelocity` 0).** An event with its own
timer does it, so changes of the movement profile do not disturb it, and the jumps keep their own speed.
After an event, a bot has no jumps in the air. So bots with those (9 files) use their own jumps for the
pushes, with both timers. 36 installed scenarios change. Take-offs per minute and the share of time on
the floor, played by the replay:

| Target | Before | Now | KovaaKs |
|---|---|---|---|
| Ground Tracking Flicker 3/4 | 0, 100% | 11.1, 82% | 11.5, 81% |
| Overwatch 2 and Houston Outlaws, Ground Tracking | 0, 100% | 23.1, 80% | the same |
| Smoothbot Voltaic | 14.0, 24% | 18.5, 3% | 18.3, 1% |
| SmoothBot Perfected | 15.9, 24% | 19.2, 3% | 20.7, 1% |
| VT AirStrafe Advanced (with a jetpack) | 12.5, 5% | 12.7, 3% | 38.6, 12% |
| 1w2ts Pasu Perfected (with a jetpack) | 0.9, 0% | 0.9, 0% | 27.0, 7% |

**Still different.** 18 targets that also have a jetpack fly much too high, as before (closer since C-096). Aimbeast's jetpack
never runs out of fuel, starts without a jump, and cuts off pushes that are faster than its top speed.
KovaaKs played with such a jetpack gives the values of Aimbeast, so this is the whole difference.

**Pushes that also lead along (2026-12-20).** They become a leap with its own timer. A leap starts as a
normal jump, and shortly after that it sets the whole speed of the bot. With an interval of 0, the bot
leaps once, right after it appears. That stands for a push that kills the bot the second time. 7 installed
scenarios changed: LDDH (3) and Skeet Tracking (4). LDDH Fixed is on the floor 71% of the time instead of
87% (KovaaKs: 70%), and Skeet Tracking moves as in KovaaKs **[simulated]**. The report says what a leap
cannot do: the jump shows before it, and a bot that can push itself as soon as it appears has to wait. No
bot that comes with Aimbeast leaps, and nobody has seen these two in the game yet.

The jump comes 0.2 s before the leap (`AB_M_BOT.txt` 62610-62624), and the leap then replaces the whole speed (15117). From the ground, the bot is
already higher by then, so the leap has less speed up. In the air, a bot without jumps there does not jump, so its leap has the
whole speed of the push. AimPort takes a bot to be in the air if its push also comes there and lasts longer than the mean pause (since 2026-12-28).

**Corrections.** A missing `ChargesOnSpawn` means 1. Pasu Viscose Entry Small and Pasu Revosect do not
stay on the floor, as an earlier replay said: it did not know `JetpackJumpBeforeActivation`. 20 files with
endless jumps in the air have the same gap, also all of VT Pasu S5.

## C-035: Heights and speeds together, and other ways to move a target

Tried outside the repository on 2026-12-19 and 20, with the 42 different targets of C-032. Nothing here
is in the converter. These simulations let all bots start their keys anew when their profile changes,
which is wrong for the 15 of the 68 targets that take their profiles in order (C-023), so their distances
are only rough.

**Measure: a min-cost flow.** C-032 compares heights and speeds one after the other. A target can match
both and still be fast where it should be slow. So here, each pair of a height and a speed is a node with
its share of the time, and the measure is the least work that turns the shares of one game into those of
the other, with the prices of C-032 (a height counts twice). KovaaKs against itself with other random
numbers has 0.6 in the mean.

**Limit: what an ideal jetpack could do.** The same graph, with edges for all that gravity and force
allow in 0.4 s, is the flow of a target over time. The solver (HiGHS in scipy) finds the switching that
comes closest to KovaaKs. For VT Controlsphere Intermediate S5:

| | Distance |
|---|---|
| formula of C-010 | 16.8 |
| large search of C-032 | 10.1 |
| ideal switching with the force and gravity of KovaaKs | 12.3 |
| ideal switching with 1.5 times the force | 4.9 |
| ideal switching with 1.9 times the force and 1.45 times the gravity | 1.9 |
| KovaaKs with other random numbers | 0.5 |

So the force of KovaaKs is not enough for any switching, which is why the search takes more. What remains
is the switching itself: the jetpack of Aimbeast only knows timers and two heights, and not the speed.
The flow cannot choose its settings, because no setting says "switch at this height and speed".

**The measure as a goal of the search.** A fast form of it looks at heights and speeds together from four
slanted directions. All 42 targets with 48 candidates, 60 rounds and 150 runs, by the distance of the
flow:

| Weight of the joint measure | Median | Mean | Closer than without it |
|---|---|---|---|
| 0 | 10.7 | 10.9 |  |
| 1 | 9.7 | 10.1 | 28 of 42 |
| 3 | 9.0 | 9.4 | 34 of 42 |
| 8 | 8.4 | 9.0 | 38 of 42 |

The usual sum of C-032, judged by the independent simulator, gets a bit worse at the same time: 6.4, 6.6,
7.2 and 7.6 in the mean. So a small weight is a small gain. It will be tried in the converter, with the
replay as the judge.

**The second flying system of Aimbeast [confirmed]** (`AB_M_BOT.txt` L1990-2100, L2168-2212, L4265-4268,
L8302-8360). `Fly System` `V2 (LMP)` has times up and down, and its own acceleration, braking and top
speed for each way, much like the keys in KovaaKs. Within `Up Wall Detection Range` or `Down Wall
Detection Range` of a ceiling or a floor, it flies away from that, and the time of this way starts when
it has left (offsets 4391 to 4544, looked at every 3 frames). With `FlyIgnoreWallDetection`, it does neither (102038 and 23650).
That is probably why it fits less: in KovaaKs, a target may turn again at any time after a
push, but this one goes on for its whole time **[inferred]**. After searches of the same size with the
weight 1 above, the 42 targets are 13.5 away from KovaaKs in the mean, and 10.1 with the jetpack. The
flight is closer for 6 of them, and by more than a fifth for 2. It has no gravity, and nobody has checked
its simulation with a second one. So pushed targets keep the jetpack.

**Other ways to breed.** With the same number of runs (48 x 40 x 150), L-SHADE (it learns how far to
step, and ends with few candidates) has a mean sum of 7.5, 7.3 and 7.4 for three seeds, the search of
C-032 7.5, 7.6 and 7.5, and the worst tenth is 10.3, 9.9, 11.3 and 11.8, 10.9, 10.6. That is too close to
change it. CMA-ES, which learns what must change together, has 13.0 and 12.7, and L-SHADE followed by
CMA-ES 8.0 (one seed).

## C-036: Fast conversion of many scenarios

**State.** Since 2026-12-20, `aimport convert-all <folder> <folder> --to scen` converts a whole folder on
all cores but two. All 1,887 installed scenarios of KovaaKs, 13,388 new files, on 8 cores with 16 threads:

| | Usual | `--thorough` |
|---|---|---|
| one `aimport convert` after another | about 3 min | not measured |
| first version of `convert-all` | 5.3 s | 27.7 s |
| with the topological order | 3.7 s | 18 s |

The files and reports are the same as from single conversions. This was checked by comparing all of them
for the first version, and the files and lines of the report of each later version with the one before.

**Solved targets.** Similar targets need similar settings. `constants/aimbeast/solved.json` has the best known settings of 40
different targets, and each search starts with all of them, with the formula, with relatives of that and
with random ones. To find out what the table is worth for new targets, the same 40 were searched with
their own row left out, and with all rows of their family left out. Distance to KovaaKs times 100, judged
with 4,000 new runs, and thousands of runs for each search:

| | Distance | Runs |
|---|---|---|
| formula alone | 42.5 | 0 |
| search without a table | 13.2 | 226 |
| target in the table | 8.7 | 30 |
| own row left out | 10.3 | 85 |
| whole family left out | 11.9 | 205 |
| `--thorough` without a table | 10.3 | 2,689 |
| `--thorough`, target in the table | 8.6 | 306 |
| `--thorough`, own row left out | 8.8 | 957 |
| `--thorough`, whole family left out | 9.8 | 1,651 |

The table depends on the simulation. If that changes, it has to be made again.

**Patience.** A search ends after some generations in a row that gain less than 1%. There are more of them
the farther it still is from the distance that searches rarely get below, 7: `patience x (lowest cost -
0.07)`. So a search that starts with a good solution is over at once, and a new kind of target gets time.
The best 4 play again with new random numbers, not the best 8. Before both changes, the usual search for
a known target took 42 thousand runs, with the same result (8.8). Counting from 8 takes 22, but is worse
for new kinds of targets (12.2 instead of 11.9).

**Braking.** A jetpack that brakes a fall was played in steps of 1/60 s. The speed of such a fall is an
exponential function, so now its end is computed exactly. A run with a brake takes 3.9 instead of 15.1 µs,
and the search can use the brake properly: the distance went from 13.7 to 13.2 without any other change.

**Topological order.** Reading a scenario, each search, and writing the files are the steps of a graph. A
scenario that needs no search is written at once. Each different search is done once, and a scenario
follows as soon as the last search that it needs is done (Kahn's algorithm). No thread ever waits for
another one. A search shares out its own work, so cores that have nothing left to do help the last ones.

**Disk.** Windows creates files in a folder one after the other: 13,384 files take 3.7 s with one thread,
2.9 s with 4 and 3.0 s with 14. With 14 folders, it is 1.5 s. So 4 threads only write files, and all others
go on computing. Without the disk, all scenarios take 2.4 s, and 0.8 s without searches.

**Plain conversion.** On one core, all scenarios took 9.0 s without searches, and 6.6 s now. What helped:

| | Before | Now |
|---|---|---|
| files: one compressor for each thread, not for each file | 2.0 s | 1.7 s |
| spawn points that bots block: points in order along an axis, and an end as soon as the answer is sure | 1.2 s | 0.4 s |
| settings: a table of keys instead of a search for each | 0.8 s | 0.5 s |
| places of bots: the sides of an area worked out once | 0.6 s | 0.4 s |

Corners of walls are a set of bits in one number, boxes need no search for their sides, rays skip walls
whose box they miss, and the writer of save files fills in sizes afterwards instead of copying each part.
That and the above cut the number of allocations from 108 to 47.6 million.

**Memory.** Then values were borrowed and moved instead of copied, and buffers used again. All scenarios
without searches, kept in memory:

| | Allocations | 14 threads | One core |
|---|---|---|---|
| before | 47.6 million | 0.74 s | 8.1 s |
| text of KovaaKs files borrowed | 37.0 million | 0.71 s | 7.7 s |
| maps borrow their text, names of the program are not copied, one buffer for each save file | 17.3 million | 0.55 s | 6.6 s |

The times of one core are from a busier computer than those above, so only compare them with each other.

**Code that runs in each frame (2026-12-25).** Bots and rooms play much more by now, so that quick conversions of all
KovaaKs scenarios allocated 131 million times again. Now it is 28 million times, and a sample of 219 scenarios converts in
6.6 s instead of 10.1 s, with the same output to the byte. Before, 28% came from the outlines of everything at the height of a
bot, of which only the near ones were used, 28% from lists of the pads near a bot on a track, and 14% from reading the slots
of the bots for each pair of them. The files with such code deny lists and texts that are new in each frame (AGENTS.md).

**What did not help, or is not used.**

- An arena that starts over for each scenario instead of the allocator of Windows: 29% faster at first,
  21% with 47.6 million allocations, and at most 3% with 17.3 million, which is within the noise. As the
  allocator of the whole program it needs unsafe code, and nothing would check that the memory of a
  scenario is not used later. An arena like `bumpalo`, whose memory the compiler checks, only helps for
  what is put there, so it can save even less.
- Threads that wait for the same search and lend their core meanwhile. With the topological order, none
  has to wait.
- A faster way to look for entries in a report: it only has 12 to 46 of them.
- A longer search first: all cores are busy until the last 0.2 s, so no order can save more than that.
- Vector instructions (SIMD) for a single run: each step depends on the one before. Several runs side by
  side would be possible and are not tried yet.

## C-037: Friction in the air

**What it does [confirmed, see C-002].** `AerialFriction` turns the speed of a falling character to the
direction of its keys, so it turns around faster. It does not slow down one that keeps its direction. Without
a key, it takes the speed away. Aimbeast has nothing like it. **This only holds for a character that floats or flies [run].** One that
jumps or falls has no friction unless it is faster than its highest speed (C-100), so since 2026-12-27 it keeps its acceleration. The
measurements below are from before that, with the friction in every jump.

**What can stand in for it [simulated].** 112 different bots in 188 scenarios jump and have this friction.
They were played with the same keys in both games. A genetic search then looked for the best settings, once
for each combination of five settings, for the 24 bots that were off the most. What was left of the difference:

| Settings that may change | Left |
|---|---|
| acceleration | 58% |
| control in the air | 77% |
| speed | 86% |
| friction on the ground | 96% |
| times of the keys | 101% |
| acceleration, speed | 47% |
| acceleration, friction on the ground | 51% |
| acceleration, control in the air | 52% |
| acceleration, speed, friction on the ground | 41% |
| acceleration, speed, friction on the ground, control in the air | 37% |

So the acceleration does most of the work, and the best one only depends on `x`, the deceleration by friction
at full speed compared to the acceleration. That gives a formula, and no search for each scenario:

- A turn with friction takes `(t + 1) / 2` of the time without, where `t = ln(1 + 2x) / 2x`.
- The way that it costs is `(t + d + 1/2) / 2` of that without, where `d = (1 - t) / 2x`.
- The acceleration grows by the geometric middle of both, `2 / sqrt((t + 1)(t + d + 1/2))`. That is 1.06 times
  for `x = 0.1` and 1.42 times for `x = 1`.

`AirControl` gets the factor first, because it only counts in the air, but it cannot be more than 1. Then
`MovementAcceleration` grows. `GroundFriction` gets smaller so that turns on the ground stay as they were, and
`BrakingFriction` gets larger by as much, so that stops do, too.

| With the same keys | Before | Formula | Search for each bot |
|---|---|---|---|
| mean difference of the speed | 2.3% | 1.2% | 0.9% |
| mean difference of the place after one second | 23.5 cm | 14.5 cm | 10.3 cm |
| in the worst tenth | 58 cm | 20 cm | 15 cm |

Bots that walk most of the time and have no friction on the ground get up to 0.2% worse. A player only gets
more control in the air, so walking stays the same. What is still lost: friction does not slow down a character
in the air that uses no key, which the report says. Nothing of it was tried in the game.

## C-038: The distance that bots keep

**KovaaKs [run].** A bot with `MinTargetDistance` and `MaxTargetDistance` moves ahead while it is
too far away, back while it is too close, and by its own times in between (`FUN_1411d9b10`). If the shortest distance is longer than
the longest one, the shortest one counts. Its times go on
outside. So it often turns around in the middle, and if its time is longer than the way to an end, it rests
there. It trembles then, because it turns around in every frame, but nobody sees that. The distance is the one between the
middles of both bodies, with their heights (`FUN_142b657c0`), as `VSize` measures it in Aimbeast.

The first way ahead or back after a spawn or a change of the movement profile lasts for a time between `MinFBTimeChange` and
`MaxFBTimeChange` as they are (`FUN_1411d6cd0`). Only later ones count `ForwardTimeMult` or `BackTimeMult` (`FUN_1411d8620`). The
first way to a side counts its factor (`FUN_1411d6320`). Of 1,728 installed scenarios, 141 have such a factor ahead or back. An
Aimbeast bot has no time of its own for its first way, so the report names that. In a scenario for KovaaKs, the time without a
factor is that of the first direction if it is known, and else the longer one. `c038_returns.tsv` has the ways of 60 bots by the
game's own functions, and a test compares them. The searches below also let the new bot of Aimbeast begin with the first time of
the old one, which its file cannot have. At a change of the movement profile, the game draws new times (C-013).

**The same numbers [run, 2026-12-27].** The simulation and the functions of the game got the same scenario and the same random numbers, 4,000
random bots that keep a distance for 20 s. 3,954 pressed the same keys all the time while the game had 2,400 frames per second, and 3,999 with
more frames. The last one is in C-013. With the 60 steps per second of the app, the mean distance of a bot is off by 1.8 cm in the middle and by
14.65 cm at most.

**Aimbeast [run in the interpreter]** (`EnvironmentCheck`, `UpdateNextMovementFB`). A bot that was outside once
remembers the end, and then moves to the other one whatever its times are. So it sweeps from end to end, and
never rests. A pause by `FB Swap Pause Chance` comes before each turn, also before those at the ends. The table
`kept_distances.tsv` has both for seven ways of the player, and a test compares them with the rule of the
converter.

The turn comes late. A look that finds the bot beyond an end waits for 0.05 s until the bot chooses its way (offsets 68103 and 68426), and
the game looks at that end again another 0.05 s later (6865 and 6957). A bot that comes back inside chooses at once (67811). Each choice
begins the bot's own time anew. So it gets farther out at both ends: 90 random bots are outside for 49% of the time in the game,
for 43% in the simulation until 0.1.0-beta.9, and for 50% now. `late_turns.tsv` has 24 ways of the player at 480 frames per second, and a
test compares them. At 144, the turns are the same. Bots with a recording do not wait (C-089). With a `Wall Detection
Horizontal Force Swap Threshold` of exactly 1, the game does not wait and turns the bot around at once [run, `walks.json`]. The simulation knows that as `Passage::delay`. Conversions have that share since 0.1.0-beta.10 (C-039).

**Rests [run, 2026-12-27].** All of that is so for a bot that has to take a direction, or that may take the same one twice. With `AvoidRepeatingDodgeDirections` on and `ForcedFB?`
off, it may also choose to go nowhere (`walk.json`). It is not allowed to take the way that it just came from, because that leads out of its distance, and nothing forces it to take the other one:

- Each time that it chooses, it rests if it moves, and moves on if it rests. It chooses after its own times, as soon as it is back in its distance, and every 0.1 s while it is outside. So it only
  comes back at about half of its speed.
- A rest is as long as one of its ways ahead or back. After one within its distance, it goes on to the other end, or rests again with a chance of 1 in 4 (`safe.goes_ahead` and `safe.goes_back` in `walk.json`).
- Beyond the other end, it turns around at once.
- Without a weight for ahead and back, it goes on after each rest, because the game still takes the end where it was last for close, and rests before it turns around. Without a time for them, it never
  goes on, and stays where it came back in.

32 of the 118 movement profiles that keep a distance are like that. Until then, the converter let them go from end to end without a rest. Before the bot is outside of its distance for the first time, it
still has only its own times in a conversion. `rests.json` has 16 bots of the game's own code, whose distance changes by itself.

**The frame rate matters here [run].** The game chooses every 0.1 s outside of the distance, and as soon as the bot is back. At a low frame rate, both often fall into the same frame, and then the bot stays
at its far end. A bot of GroundTrack, which keeps 5 to 10 m, played by the game's own code four times for 20 s:

| Frames per second | Nearest 5% | 25% | Half | 75% | 95% |
|---|---|---|---|---|---|
| 60 | 7.0 m | 9.8 m | 9.9 m | 10.0 m | 10.0 m |
| 75 | 5.4 m | 8.7 m | 9.9 m | 10.0 m | 10.1 m |
| 120 | 4.7 m | 6.3 m | 8.1 m | 9.8 m | 10.8 m |
| 144 | 4.8 m | 6.2 m | 7.8 m | 9.5 m | 10.6 m |
| 240 | 4.7 m | 6.3 m | 8.0 m | 9.6 m | 10.6 m |
| 960 | 4.8 m | 6.3 m | 8.0 m | 9.6 m | 10.6 m |

A conversion gets what the bot does from 120 frames per second on, where the rate no longer matters. KovaaKs has no rests between ahead and back, so its bot moves more evenly between the ends.

**What the converter does.** Other ends and pauses let the bot move about like in the source. It plays both games
(`core/physics/src/distances.rs`, 60 frames per second, with the acceleration and friction of the engine), and
searches for five numbers: both ends, the chance of a pause, and its shortest and longest time. Each search
begins with 24 sets that are good for many bots (`constants/aimbeast/distances.json`). With `--thorough` it is larger.
The result is compared with the old formula in runs that the search has not seen, and the better one is
written.

**The difference** is that of heights (C-035): how often a bot is at each place, its speed, the way and time of
each visible move, and how long it is near the ends. The speed to the sides counts as well. For 445 bots of the
workshop, in percent:

| | Formula | Two ends | Ends and pauses |
|---|---|---|---|
| half of the bots are below | 14.7 | 8.0 | 6.7 |
| mean | 18.5 | 11.9 | 7.9 |
| nine of ten are below | 39.8 | 30.1 | 14.3 |

These numbers are from before the late turns above. With them, 1,737 bots of all installed scenarios are 9.4% off on average. The 24 sets were
chosen anew then: of the best sets of all these bots, those that come closest for all together before the search goes on. That makes it
9.1%, and 7.8% instead of 8.3% for half of the bots.

Longer own times help by another 0.1 to 0.3, so they stay as they are. What the best settings have in common:

- If the way in the mean time is below half of the distance, the bot only covers a part of it. The new ends are
  close together, near the place where it starts. One bot went from 73% to 7%.
- If it is more than five times the distance, the bot rests at the ends. Then the pause matters most: 43%
  without a change, 35% with other ends, and 16% with pauses.
- A bot that keeps a single distance got pauses until 0.1.0-beta.9, because it moved past it on both sides. Now it turns around at once there and needs none.

**A trap.** A first version counted every change of direction, so it also counted the trembling, and the search
found tiny distances in which a bot trembles as often. The numbers looked good (19% to 5%), and the movement was
wrong. The spectrum of the speed showed it. It is not part of the search, so it is a good check: it differs by
2.7% in the middle now and by 5.3% with the whole distance.

**Bots without times of their own ahead and back** stop as soon as they are back in their distance, so they
keep all of it. They do not sweep. Aimbeast only does that by chance [run in the interpreter, 2026-12-27]: while such a bot is too far away, it goes ahead
and rests by turns, 0.05 s each. If it rests in the moment in which it comes back, it then goes ahead for good, up to the player. In
the game's own code, 6 of 9 such bots did that, and 33 of 60 in ours. So a conversion gives them a time of 0.05 s ahead and none back. After it, the bot rests,
half of the time for good, and else it goes on for another 0.05 s. All 9 and all 60 stopped then. How far inside of their distance that was, and when they came
there:

| Time ahead | Go on to the player | Come back after | Stop inside by (middle, most) |
|---|---|---|---|
| none | 33 of 60 | 1.04 s | |
| 0.01 s | 0 | 1.70 s | 17 cm, 121 cm |
| 0.03 s | 0 | 0.91 s | 35 cm, 248 cm |
| 0.05 s | 0 | 0.96 s | 64 cm, 258 cm |
| 0.08 s | 2 of 60 | 1.04 s | 86 cm, 796 cm |

Bots in the air never stop, so for them it counts how often they push ahead. That is why 0.05 s is better than 0.03 s over all: the 364 installed
scenarios with such bots and enough friction have a mean of 90.8% without a time, 94.1% with 0.03 s, 94.2% with 0.05 s, 94.0% with 0.08 s and 93.8%
with 0.15 s, and the 18 of VT Air among them 85.3%, 88.3%, 91.4%, 91.1% and 91.0%.

A bot that starts too close gets that time for its way back instead. One with a friction below 1 gets none, because it slides on
whatever its keys are: in the 122 installed scenarios with such bots, the time made 8 worse and 4 better, and VT Snake Track Entry S5 fell from
75% to 55%. Limit: if it leaves its distance at the other end later, which needs a player who
moves, it can still go on from there to the other one.

Until 0.1.0-beta.2, they got the short part of it that they reach in 0.1 s, as if they
swept, and stayed at its far end: "Air Voltaic Bot 7 Only" was 2096 to 2701 cm away instead of 894 to 2587 cm. Now it is
1048 to 2570 cm away.

**Walls.** The search above knows none. In a room, a bot often rests at a wall before it reaches an end of its distance.
Then ends behind that wall seemed good, and the bot stayed at the wall: "Leapstrafes Control Medium" moved ahead and back
with 126 cm/s instead of 861 cm/s. So the bot is played once more in its room, with all rules of the map
(`Judge::distances`, 4 runs of a minute). If it does not reach an end there, and the found settings differ by more than 8% in
that room, the search starts again with only the part of the distance that the bot reaches. The best settings of both
searches, also with a far end that is 5, 15 or 30% nearer, are played in the room, and the closest one is written. Where no wall
is in the way, the settings of the first search differ by 1 to 6% in the room, and by 44 to 60% where one is. So the limit
of 8% is not critical. Without it, six scenarios such as "Smoothsphere" got worse by chance.

**Jumps.** The search moves a bot that jumps as on the ground. In the air, it may have 5% of that control. Then it goes on along a
straight line during a pause and gets away from its distance: "VT Poptrack Intermediate S5", which jumps all the time, was up to
33 m away instead of 26 m. So the bot is also played in its room if no wall is in the way. If
the settings differ by more than 8% there, the best ones of the search are tried again, each also without its pauses, and the closest one
is written if its difference is at least 10% smaller. Since 2026-12-24, 32 scenarios are closer because of that, such as those of VT Popcorn, VT
Poptrack and VT Raw Control, and 14 are farther off. With 0, 20 and 35% instead of 10%, it was 37 and 21, 23 and 8, and 19 and 4. If the search also moves bots that always hold
the jump key as in the air, 36 are closer and 27 farther off, so it does not.

**Several distances.** Each movement profile of KovaaKs has a distance of its own, but an Aimbeast bot has one for all of them.
It gets the mean of both ends, by how long the bot uses each profile. Only profiles whose distance overlaps with that of the
one in use most count, because a mean of 5 m and 30 m would fit neither of them. Until 2026-12-24, the bot took the distance of the
profile in use most. Of 40 scenarios that this changes, 20 are closer now and 2 are farther off. With the mean of all profiles, 23 were closer, but 12
farther off. The near end is 13% off on average instead of 18%, the middle 12% instead of 16%, and the far end 9% instead of 6%.
The pauses still come from the profile in use most.

**Back to KovaaKs.** The neutral scenario says that a bot moves from end to end (`Pattern::crossing`), with its own times
until it has left its distance once, and the chance and time of its pauses. A KovaaKs bot cannot do that. It turns around
by its times, and rests at an end until they are over. Until 0.1.0-beta.2, its time was the way between the ends divided by
its speed. A real bot needs longer, because it has to gain speed and gets beyond the ends, so the new one turned around before
it was there. The same search as above now looks for five numbers of each movement profile, which has a distance of its own in
KovaaKs: both ends, the shortest and the longest time, and how much longer the time back is. Of 45 scenarios with a distance,
the speed ahead and back was more than 25% off in 11 and is in 9 now, and the time between turns ahead and back in 19 and is in
13 now (C-092). The search knows neither walls nor jumps, so bots that jump are still off, such as those of JUMPTRACK V2 INT. A bot
with recorded movement goes from end to end too (C-089), and gets the same search.

**Bots that jump all the time [open, 2026-12-28].** The search moves only bots that float as in the air (`Body::new` in
`core/physics/src/distances.rs`). JUMPTRACK INT jumps with 1000 cm/s every 0.2 s by a timer, so it is in the air for 95% of the time,
where it has a quarter of its acceleration. A simulation of the rules above with its values needs 1.58 s for a way between its ends on
the ground, which fits the 1.51 s of the search, but 3.05 s with its jumps. So the converted bot turns about twice as often as it should.
10 of the 73 installed bots that keep a distance and move ahead and back jump like that with an `AirControl` below 1: JUMPTRACK INT, JUMPTRACK and 8 of
BOUNCETRACK.

**Open.** The player stands still here. A bot that floats has its friction and control in the air here, but the search still moves one that jumps as
on the ground. A bot whose movement
profiles have distances far apart only keeps that of the profile in use most. Nothing of it was tried in the game.

The conversion of 1,539 workshop scenarios takes 5.1 s instead of 4.3 s.

## C-039: Turns at walls

**KovaaKs [read in the code].** There are two rules, and a bot has at most one of them. Both only change between
left and right, also if the bot moves ahead and back.

- `CounterStrafeOnCollision` (`FUN_1411d3ca0`): at each touch, the game compares the keys of the bot with the
  opposite ones. If the opposite ones lead better away from the wall, the bot turns around after a time between
  `BlockedMovementReactionMin` and `Max`.
- `BlockedMovementPercent` (`FUN_1411d9a20`): every 0.02 s, the game looks whether the speed is below that
  share of `MaxWalkSpeed`. If so, the bot turns around after the same time (`FUN_1411d3a80`), and the game does not look
  for 0.35 s. The 0.02 s are a beat that begins once with the bot (`FUN_1411c9d30`) and goes on through all of its lives. So the
  first look after the 0.35 s comes at the next beat. Until 0.1.0-beta.9, the simulation drew it by chance. `MaxWalkSpeed` has the
  factor of the keys that the bot uses (C-008), such as `StrafeSpeedMult`, and none in a pause. The simulation did not know that
  until then, which matters for 57 installed scenarios. `MaxWalkSpeed` also goes down with a bot that crouches (`FUN_1410390f0` and
  `FUN_141072160` in 3.9.16, C-022), so a bot is not slow only because it crouches. Until 2026-12-28, the simulation compared with the speed
  of a standing bot, so one whose `MaxCrouchSpeed` is below that share turned around again and again while it crouched. 15 installed
  files have such bots, such as Close Fast Colosseum Robots and MSS Insanity Raspberry.

**Pauses and both rules [confirmed, run outside of the game, 2026-12-26].** A turn of any kind first draws the pause between
`StrafeSwapMinPause` and `Max` (`FUN_1411d8710`). Only at the end of that, the bot goes to the other side and draws the time for it
(`FUN_1411d65d0`), a turn that is still to come because of the speed is dropped, and the game does not look for 0.35 s
(`FUN_1411cba40`). So:

- The game also looks during a pause, in which every bot is slow. The pause then begins anew, but the bot still turns around only
  once. A pause of 0.25 to 0.3 s with a reaction of 0.125 to 0.2 s lasts about 0.45 s.
- If a pause is longer than 0.35 s, the game looks again before its end, and it begins anew once more. In TrackStop Easy, with pauses
  of 0.35 to 0.4 s, one in five gets through, and the others make the target stop for up to several seconds.
- The time to one side goes on while a pause begins because of the speed. If it ends in that pause, that begins anew too.
- A touch does the same as being slow (`FUN_1411d4330`): it makes a pause begin anew, and the end of a pause drops one that waits. Only
  the 0.35 s do not follow. A bot that still rolls into a wall after its pause has begun touches it too, with the side from which it
  comes. That a bot which rests at a wall does not touch it is [inferred], because it does not move into it.

Until 2026-12-26, AimPort let the 0.35 s begin with the pause, and turned the bot around each time that its pause began anew. The
target of TrackStop Easy stood still for 98% of the time. Until later on that day, it also forgot at the second new beginning of a pause
that the time to the last side was still to end, and did not count touches in pauses.

**How this was checked.** The functions of the game played 300 random bots for 12 s, frame by frame, with timers like those of the Unreal
Engine. `c039_turns.tsv` has 120 of them, the same in 3.9.10 and 3.9.16, and a test plays them again. A copy of the timers, which gave the
same keys, then played 1,500 other bots for 12 minutes each, next to our rule:

| Bots whose turns per second are off by more than 10% | of 1,500 |
|---|---|
| AimPort before | 104 |
| AimPort now | 25 |
| the game with 144 frames per second instead of 480 | 28 |
| the game with 60 instead of 480 | 71 |

So AimPort is as close to the game as the game is to itself on another computer. Bots whose pauses last about as long as the game does
not look stop for longer or shorter times with other frame rates. The simulation has 60 steps per second, and a turn is seen at the
next one. Until 2026-12-26, the time after the turn began there too, so every bot of both games turned around 1 to 2% less often than
it should. Now it begins at the exact time of the turn.

**What goes on and what ends [run, 2026-12-27].** Until 0.1.0-beta.9, the simulation had none of these:

- A bot that is about to turn around because it was slow, and because it touched a wall, does both, each at its own time. A profile change
  ends neither, and the time that was drawn stays that of the old profile.
- A touch counts for the profile in which it happens, and at once.
- A dead bot stands still, so it counts as slow. The game goes on looking and drawing times, but does not turn it around. The 0.35 s go on
  too, also into the next life. A bot that appears looks at the next beat all the same, and forgets a turn that was still to come because
  of the speed.
- If a look and the end of the 0.35 s fall on the same time, the look comes first and finds nothing to do. That is the usual case for times such
  as 0.23 s, because 0.23 + 0.35 is a multiple of 0.02.
- A turn of a profile without pauses does not end a pause of the profile before it. The bot turns around at once, and once more when that is over.
- A pause that would have begun anew in the old profile does not do that if the profile changes before.

**The same numbers [run, 2026-12-27].** Like in C-038, 4,000 random bots with walls, touches, deaths and up to three profiles played for 20 s. 3,455 pressed
the same keys all the time while the game had 2,400 frames per second. The others were played again with 19,200 and 76,800, and 24 still differed.
Each was looked at, and none of them shows a rule that is missing:

| Bots | Why they differ |
|---|---|
| 10 | two events less than 0.04 ms apart, a speed just at the limit, or many turns in a row that each come a frame later in the game |
| 8 | they react within 0.01 s and draw a new pause in each frame, so the game is not like itself either with other frame rates |
| 6 | the test hands the touches of our bot to the game, one frame before the game changes the profile that led to it |

The distance to the player that a bot keeps is that between the middles of both bodies, also in height (`FUN_142b657c0`, called by `FUN_1411d9b10`). Until
2026-12-28, the search for the turns of a conversion left the height out.

**`NoAiming` at a touch [read in the code]** (`FUN_1411d3ca0`, bot+0x42b). A bot that moves neither ahead nor back still counts as one that moves ahead, until its time ahead or back
is over for the first time (`FUN_1411d04d0`, `FUN_1411d8620`). Until then, a wall that is not across its way can turn it around, or not, against the rule above.
The simulation leaves that out.

One thing is left out: the game sets the highest speed for the keys every 0.02 s, and the simulation does it at once. It only matters with
`StrafeSpeedMult` or `BackSpeedMult`, so in 153 of 1,928 installed scenarios, and very little: in the runs below with 4,800 frames per second,
half of all moments are 0.41 cm apart instead of 0.27.

**Corners [run, 2026-12-27].** The game tells a bot about each wall that it touches, so a bot in a corner reacts to both. Until then, the
simulation only knew the last one. If that was the wall behind the bot, it missed the one that it ran against and stayed there for longer.

**Whole runs [run, 2026-12-27].** In the tests above, both sides got the same places. Here the functions of the game also moved the body, with the
ground, the falls and the jumps, and only the room with its four walls and its floor was ours. So each small difference grows with
the time, also between two runs of the game itself. 800 random bots with turns, pauses, up to three profiles, distances, walls, jumps and crouches played for
20 s, with the same numbers on both sides:

| Compared with the game at 240 frames per second | half of all moments | bots that are never over 1 m apart | other height |
|---|---|---|---|
| the simulation with its 60 steps | within 17 cm | 271 of 800 | 9% of the time |
| the game at 60 frames per second | within 25 cm | 194 of 800 | 19% of the time |

With 960 on both sides, it is 3.4 cm for the simulation, and 3.3 cm for the game between 480 and 960. So the simulation is as close to the game as the game is to
itself with other frame rates, and closer than that at 60. The bots that part first were looked at one by one. Two showed a mistake, the corners and the jump key at a
change of the profile (C-023), and the others decide in the same instant as another event or one frame later. Not in these runs: dashes,
ramps and edges, other bots, and hits. They were only run on their own (C-008, C-011, C-014 to C-017, C-027).

The second rule does not know about walls. Three things follow from that:

- The speed counts in three dimensions. A bot that jumps at a wall is fast enough, so it stays there. Pasu Track
  Extrasmooth TE shows it, and a creator found the same in the game: its bot jumps with 1200 cm/s and turns below 950, so it rides
  along a side wall for up to 0.7 s, about once a minute. With a jump of 900 cm/s, or with an own turn every 3.05 s, it
  never does. The simulation gives the same for all three versions, and `fast_jumps_ride_walls` keeps it. The bot in Aimbeast turns
  before it touches the wall, so its conversion loses these rides.
- A bot that is slow for another reason turns around too, for example after each turn ahead or back.
- With a share of 1, the rounding of numbers alone makes a bot at its whole speed count as slower, in 14% to 75%
  of the looks. Such bots turn around about every half second. 52 scenarios of the workshop have them.

**Aimbeast [run in the interpreter]** (`EnvironmentCheck`). A bot looks for a wall in four directions, each with
its own range (`Left Wall Detection Range` and so on, 300 cm in a bot that says nothing). While a wall is within
the range, the bot does not turn to it by its own times. If the distance is below a share of the range (`Wall
Detection Horizontal Force Swap Threshold`, 0.2), it turns away after 0.05 s, and again every 0.1 s. A share above 1
makes the whole range do that, and a range of 0 switches a direction off. A bot with ranges of 0 still keeps its distance to the player.
With a share of exactly 1, there is no delay: it turns away at once, and looks again after 0.05 s. 142 of 225 installed bots with this setting have 1. The table `walls.tsv`
has 40 cases, and a test compares those with a share of 1 with the rule of the converter.

**Bots that are caught by a wall [run, 2026-12-27].** The delay is a trap for a bot that needs some time to turn. It goes to the other side, but still rolls on, so the wall is still close when the game looks
again. That plans a second turn. When it comes 0.05 s later, the wall is no longer close, so the game takes the opposite of the way in which the bot goes now, back to the wall. The code of the game with
walls at 18.24 m, 60 cm of range, a speed of 1800 and an acceleration of 27,400, as in Hewchy's VAI 90, for 8 s:

| Share | Turns |
|---|---|
| 0.2 | 5 |
| 0.9, 1.1 and 2 | 45, 46 and 46, all at the first wall |
| 1 | 5 |

Conversions had a share of 2 until 0.1.0-beta.9. Now they have 1. That changed 1,256 installed scenarios of KovaaKs that can be compared. They match their originals by 92.47% on average instead of 91.86%, and
76.4% of them by at least 90% instead of 72.1%. 66 are better by more than 5 points, Hewchy's VAI 90 by 42, and 18 are worse by that much.

**The whole rule [run with the same random numbers, 2026-12-27].** The 3D view plays all of that together with the choices, pauses, distances, changes of the
profile and events (`constants/aimbeast/walk.json`, docs/app.md). Random bots walked for 8 s in the game's own code and in ours, both with
960 steps per second, and with the same numbers:

| Bots | Always within 8 cm |
|---|---|
| with walls, distances and pauses | 58 of 60 |
| the same, with changes of the movement profile | 54 of 60 |
| the same, with events that switch the direction or change the speed | 59 of 60 |

In the others, a time of the game ends in its next frame, up to 1 ms later, and that close to a wall it draws another random number. So they differ like the game
does from itself at another frame rate.

**What the converter does.** Ahead and back, the ranges are 0, because KovaaKs never turns there. For the sides, it
plays both games in the room of the bot (`core/physics/src/walls.rs`), and tries three ranges: half of the radius, which
is where a round body touches a wall that it meets at an angle, 0, and 60 cm, which is what each bot had
before. Each is tried with the own times of the bot, and with the times that it really has in KovaaKs, with every
turn at a wall or while it was slow. Other times have to be better by 2 percent, so that chance does not decide.
`--thorough` does the same with 16 runs of a minute instead of 8.

A bot that jumps, falls or flies meets other walls at other heights. So its room has layers (`Layer` in `walls.rs`), one
for each 25 cm of the heights that it can reach, and neighbors with the same walls are one layer. Before, a falling bot
had the walls at the floor from its start on. The one of "ClockTrack Small" begins 18 m above a niche that is 2 m wide,
and seemed to turn around 5.9 times per second in there, instead of 0.4 times in the open. Bots that fly along a slope
(C-073) keep the walls at the height of their start, because this simulation does not join their two movements.

How often the player sees the bot turn around between left and right counts too, with a weight of 0.4 (`TURNS`), as the
difference of both numbers divided by the higher one. Places, speeds and ways alone hardly tell a bot that turns around
half as often from the right one, if both are about everywhere in the room. Turns of the keys that do not move the bot
do not count: at a wall, they can be 12 per second. For a bot that others push, the turns do not count either, because
its speed matters more there.

**The difference** is that of C-035 and C-038, for the places across the room and in its depth. For 1,363 bots of
the workshop, in percent, in 32 runs that the choice has not seen:

| | Chance | Before | Now | `--thorough` | Genetic search |
|---|---|---|---|---|---|
| half of the bots are below | 2.1 | 2.8 | 2.4 | 2.2 | 2.2 |
| mean | 2.3 | 6.4 | 3.4 | 3.3 | 3.2 |
| nine of ten are below | 4.0 | 15.8 | 6.9 | 6.9 | 6.8 |
| bots above 20 | 0 | 94 | 19 | 16 | 12 |

Chance is the difference between two sets of runs of the same bot. The genetic search had seven numbers, the
times and the range, and took 3 to 6 times as long for almost nothing, so it is not in the converter.

The four best choices are compared once more as the player sees them in the app, which can overrule the order (C-084).

**What was chosen** for the movement profiles of all installed scenarios: 1,568 look for walls, 311 are
better without that, and 411 have the times that they really have.

**Two traps.**

- A bot that started far from every wall never met one later, because the simulation only looked at what was near
  at its start. The numbers looked better (3.2 instead of 3.7) and were wrong. A unit test found it: a bot between
  two walls has to cross the room in the time that its speed says.
- With 8 runs, chance chose other times for bots that were fine, and 42 became worse by more than 3. The 2 percent
  above leave 9 of them.

**Open.** A bot that always moves for the same time keeps the place of its first turn. In KovaaKs, that turn can
come early because the bot is still slow, so its whole way is beside that in Aimbeast. The numbers call that 25
percent. The place differs, and until C-079 the direction did too. A bot with several movement profiles has one range,
which fits the profile that it uses most. The player stands still. Nothing of it was tried in the game.

**Back to KovaaKs,** a bot that looks for walls gets `CounterStrafeOnCollision` without a delay, because it turns
before it touches the wall in Aimbeast.

That only turns it around to the sides. Nothing turns a bot of KovaaKs around ahead of a wall or behind it, so it runs on into that wall and rests there until its time is over. A bot of Aimbeast
that looks for walls there turns around 1 to 3 m before. So a bot without a distance of its own gets one (`kovaaks/src/distance/walls.rs`), whose ends turn it around instead of the walls:

- The reader of Aimbeast plays the bot in its map just like the app does, with the rules of the game for walking and flying, 4 runs of a minute. The neutral scenario keeps how far from the player it was
  (`Pattern::trail`). If the bot dies meanwhile, its next life follows. The neutral scenario alone would not do: in it, a bot only turns around by its times ahead and back.
- The writer first writes all bots without such ends, reads that file again with the reader of KovaaKs, and plays what it finds there. So the search knows what the format cannot say: a bot of SMOOTHTRACK
  MAIN moves ahead with 0.7 of its speed while it strafes and back with 0.1, and KovaaKs has one number for both, 0.4. So its time back has to be shorter.
- It tries four settings one after the other (`distance_walls` in `constants/kovaaks.json`): how much closer the far end is than the 5% farthest distances of the old bot, how many times longer its time
  back is, the share of its times, and how much farther the near end is than the 5% nearest distances. A bot goes on for a while behind an end, because it has to slow down, so the best end is often closer
  than the wall. A search with more values in two rounds, 37 settings instead of 12, was not better: 95.65% instead of 95.58% for the 116 REVENGE scenarios, with 95.10% before.
- The best settings are written if their difference (C-038) is at least 10% smaller than without.
- Only for a player who stays in place, because the ends move with the player and the walls do not.

**How much it helps.** 77 of 419 installed scenarios of Aimbeast change. They match with 89.9% instead of 87.9% on average. 16 gain more than 5 points, such as REACTIVE STRAFER 3 with 14, and one loses 6 (AVOID SWITCH EZ).

**Limits.** The distance is measured from the player, so its ends are arcs and not lines. The report says that ends take the place of walls.

The conversion of the workshop scenarios takes 7.7 s instead of 5.2 s, and 28 s instead of 23 s with
`--thorough`.

## C-040: First directions

**KovaaKs [read in the code].** `FUN_1411d0050` begins the movement at each spawn and at each change of the
movement profile. What it does with `InitialRightMovementState` and `InitialForwardMovementState` depends on
`InitialLeftRightStrafeResetBehavior` and `InitialForwardBackStrafeResetBehavior`:

| Setting | The first direction comes back |
|---|---|
| `InitialSpawn` | only in the first life; later, the bot goes on in the direction in which it died, for a new time |
| `EverySpawn` | at each spawn, and at each end of the time of a movement profile (C-013) |
| `SwapDodgeProfile` | never. The first life always begins to the right and ahead, whatever the settings say |

**[run]** in 3.9.10 and 3.9.16 for the 90 bots of `c013_renewals.tsv`.

**Aimbeast [run in the interpreter].** After a spawn, `NextMovementLR` and `NextMovementFB` are "None", and only
then the weights decide. With both `ForcedLR?` (or `ForcedFB?`) and `AvoidRepeatingDodgeDirections`, each later
direction is the opposite of the last one, whatever the weights are. Nothing else sets the direction back
during a life. So the weights 1 and 0 set the first direction exactly, and only that one.

Left and right are divided by their own sum, but ahead and back by the sum of all four weights. If the first
direction ahead or back is known, the weights of the sides are therefore 0.001, which leaves a chance of 0.1% for
another one. `record_first.py` made the table `first_directions.tsv` with 28 cases.

**What the converter does.** It sets the weights if the bot begins each life in the same direction, or if
the player cannot kill it within the run. A bot that dies and has `InitialSpawn` begins at random, and the report
says that the direction of its first life does too. This is not so if the time in the first direction is at least 60 s and
neither a wall nor a hit turns the bot around: it dies in the direction in which it began, so that this is the first one of
each life (since 2026-12-23). Many bots like those of Pasu always move ahead for 100 to 1000 s. Before, half of their lives
went back, where they press against the far wall. Back to KovaaKs, weights that are nearly sure become the first
direction with `EverySpawn`.

That leaves 447 of 1,887 scenarios with a note about first directions instead of 1,082. In those, only the first
life of each bot differs.

## C-041: Launch pads, teleporters and zones that hurt

**KovaaKs [read in the code].** `Hurt`, `Teleporter` and `JumpPad` are boxes that nobody sees. A box is 100 cm
times its scale times `MapScale`, and begins at the object's place. Maps with a version before 1.0.0 have the
object in the middle of the box (`kovaaks-sce-format.md`, 4.8).

| Object | What it does to whoever gets in |
|---|---|
| `Hurt` | `Kill` kills at once. Otherwise `Damage` is taken away at once, and again after each `Cooldown` |
| `Teleporter` | after `TeleportDelay`, the middle of the body is its whole height above the waypoint, and looks like it |
| `JumpPad` | a speed with which the middle of the body is at the waypoint when it is highest |

A jump pad gives nothing if the waypoint is lower than the character, or to one without gravity. Whoever stands in
a zone that takes away health when it appears gets the first damage only after one `Cooldown`.

**Checked with the game's own functions [run]**, in 3.9.10, whose code is the same in 3.9.16: 3,000 throws are the same. Three things were not, until 2026-12-27:
a jump pad stopped a body without gravity, which keeps its speed in the game. A teleporter that waits for its delay blocks all others. And the pauses of a
`Hurt` follow each other without the rest of a frame between them, as long as the body stays. Our shape of a zone is a bit larger at its edges, so 3.9% more ways get
in, 3.3 cm earlier on average.

**Aimbeast [run in the interpreter].** `record_zones.py` made `launch_pads.tsv` and `teleporters.tsv`.

- A launch pad gives a fixed speed: the up direction, turned by `DirectionX` (roll), `DirectionY` (pitch) and
  `DirectionZ` (yaw), and then like the pad, times a random number from `MinHeight` to `MaxHeight`. These are
  cm/s, not heights. It replaces the whole speed.
- The two angles between `MinAngleX` and `MaxAngleX` and between `MinAngleY` and `MaxAngleY` are random too **[read in the code]**
  (`LaunchPad` 1125-2193, `Main_GI` 61210-61266). In maps of version 1.9 or later, they turn the throw first: X is a pitch, and Y a roll. In older
  ones, they add a speed instead, before the direction and the pad turn it: 15 cm/s for each degree of Y to the right, and of X back. AimPort takes
  the middle of both, and the report says so if they are random.
- A teleporter moves the middle of the body to the way out of another one. That is 40 cm + 10 cm times the scale
  ahead of its place, and 100 cm times the scale - 30 cm above it. `OutIDs` has the numbers of the other ones,
  which are counted from 1. With `ResetVelocity`, the body goes on with 25 cm/s.
- A teleporter begins to work when somebody touches its box, not while they stay in it. A use closes it and the one with its way out, and each of both opens
  again after 0.1 s, the first one counted from when somebody leaves its box [read: `Teleporter`, 854 to 904, 2076 and 3858]. Whoever touches a closed one stays, and has
  to come again. Without `ResetVelocity`, the body goes on with its whole speed along the way out. With several numbers in `OutIDs`, it takes one after the other. AimPort plays no closed
  teleporters: no installed map of Aimbeast has one that leads anywhere, but 25 installed scenarios of KovaaKs have teleporters [later].
- A launch pad only throws whoever begins to touch it, also if others are in the box [read: `LaunchPad`, 2976 to 3289]. It does not throw the player before the start of the run (`Player Frozen`,
  `LaunchPad`, 0 to 283). When that ends, `LaunchpadFix` lets the pads throw all in their boxes (`AB_C_Trainer`, `Toggle Freeze Character`, 776).
  `DisablePlayerMovement` is another setting, which no pad asks for.
- `Kill_Block` kills the player, and everybody sees it. Nothing hurts bots, and no teleporter waits.
- All of them also work for a player who may not move: that only switches off the keys.

**What the converter does.** It plays each bot and the player in their room for 60 s, 16 times, with their own
movement (`zones.rs`, `walking.rs`). That tells which zones somebody gets into, how fast they are thrown, and when
they die. Zones that nobody gets into are left out, unless the player can walk.

| KovaaKs | Aimbeast |
|---|---|
| `JumpPad` | invisible launch pads, see below |
| `Teleporter` without a delay | two invisible teleporters, of which the second one has 1% of the size |
| `Teleporter` with a delay | left out |
| `Hurt` that kills bots | `LifeTime` of the bot, the mean time until the zone kills it |
| `Hurt` that seldom kills a bot | left out |
| `Hurt` that kills the player | `Kill_Block` |

**One pad or many.** A jump pad aims at its waypoint from wherever the body is, and a launch pad gives everybody the
same speed. If all throws of a zone differ by less than 10%, one launch pad gives their mean. Otherwise the zone is
divided, seen from above, into smaller launch pads (`divided` in `aimbeast/src/zone/parts.rs`). Each one gives the speed from
its own middle.

- All zones of a map share 96 launch pads, and none is smaller than twice the radius of the smallest body.
- They end 0.7 radii before the place where they would meet. So a body always touches one, and seldom two.
- The report says "a launch pad cannot throw to a point in Aimbeast, so smaller ones share the place", and also
  names the speeds if a throw is still more than 10% off.

The player has another size in Aimbeast, and its eyes have another height in the body. So a zone that only a still
player gets into moves until the new body touches it at the same moment, and the player starts so that its eyes are
where they were. A player who is thrown before it lands gets no ground to stand on.

**A way that is too low.** In the "Anti-Centering" scenarios, jump pads throw a player without keys back and forth between
an invisible floor and an invisible ceiling, along an invisible round wall. The body is 64 cm high there and the way 160 cm,
but every body in Aimbeast is 170 cm high. So a player who cannot walk, whom a zone catches and who has no room gets a
tunnel. It is as long and as wide as the way of the player, with room for the new body and 1 m more to each side, because
that body turns around a bit elsewhere. It is so high that the eyes get as low and as high as in the source, within 2 cm.
It is cut out of the invisible blocks that are wholly below the lowest feet or above the highest body of the source, because
these never stopped it from the side. All others stay, so they still guide the player. The player starts beside them, not
in them, where a wall pushes the body of the source to at once. In three of the five, that is 54 cm away, and the report says so.

- There is no tunnel if something visible is in its way. Then the player may be stuck, and the report says so.
- The tunnel is a box around the way, also if the way is round. A bot that stands on the same invisible floor would fall
  into it.
- What is left of a floor below the tunnel carries the player. If nothing is left, the player falls to what is below.
- The new body is wider, so its middle is up to 24 cm farther away from the wall.
- Walls threw the player of the source back without a loss (C-042). Here a wall only stops the part of the speed that leads
  into it. The round wall has 16 flat sides, so 8% of the speed is lost at each of its corners. Until 2026-12-24, the player
  was 5 to 6% slower because of that, and the still bot seemed slower. Now an invisible box cuts off each corner of a round
  wall on the way of the player, 50 cm from the corner on both sides, so 4% are lost. Over 60 s, the mean speed is 0 to 1.2%
  higher than in the source in all five scenarios. Two or more boxes for each corner make the player 2 to 6% too fast, and
  their size hardly matters. The report says that walls do not throw the player back.

**Back to KovaaKs,** a launch pad becomes a jump pad whose waypoint is the highest point of the way of somebody
who stands in it. One that does not throw up, or only characters without gravity, is left out. Both installed maps
with launch pads have such a player.

**How it was checked.** All 59 installed scenarios with zones were converted and read back, and both versions were
played with the same numbers. Who gets into which zone, and who dies when, is the same, or the report says why not.
`wide_pads_throw_to_their_point` and five more tests compare the pads to the recorded tables.
`low_ways_get_a_tunnel` plays a way that is too low in both versions.

**Open.**

- Teleporters with a delay (3 scenarios), and damage that does not kill.
- "Vertical Nirvana": its player walks, so nobody knows from where it gets into a zone. Its pads use the speed from
  their middle.

Nothing of it was tried in the game. No installed map in the Reflex format has teleporters or jump pads, so these are only reported.

## C-042: Walls that throw bots back

**KovaaKs [read in the code and in the Blueprint `FPSCharacter`].** With `BounceOffWalls`, whatever a character hits while it does not stand mirrors
the speed that it had at the start of the frame (`FUN_1412104e0`). Nothing of the speed is lost, and ceilings do it
too. A character on the ground never bounces, and landing on a floor counts as standing.

115 scenarios have moving targets with that setting. Only 86 of them have one in the air, and there it matters
little if the target gains its speed quickly. In 40 of them, a turn in the air takes 0.5 s or longer.

**Aimbeast.** Nothing mirrors a speed. A launch pad replaces all of it, and the event for a collision can only
turn the bot around between left and right. So a wall stops the bot, and it has to gain its speed again.

**What the converter does.** Bots in the air are now played with the physics of the air (`Body::go` in
`walking.rs`). Before, the search for turns at walls used those of the ground for everybody. A bot that bounces is
always played in its room, also if it never turns around at walls by itself. The search (C-039) tries two more
things for it:

- wider ranges in which it sees walls: 120, 200 and 350 cm, which a thorough search also tries for all others;
- a control in the air that is 2, 4 or 12 times stronger. Above the whole control, the acceleration grows
  instead, and less friction makes up for that on the ground.

The ten best choices of 8 runs are compared again in 32 other runs, because chance decided before in some cases.
Other times and a stronger control only win if the gap gets smaller by 2 percentage points for each of them.

Until 2026-12-22, a bot was played without its room if no bot of the scenario turned at walls, flew or pushed, because the
converter did not collect the walls then.

A bot that only wobbles, less than 1 m in each direction, is compared as well now. Before, it kept its own times, so
it could cross the whole room.

**How close it is.** The gap between the bot and its source in 32 runs that the search has not seen, in percent.
Chance is the gap between two sets of 32 runs of the source itself.

| | Bots | Chance, mean | Before, mean | After, mean | Above 10 |
|---|---|---|---|---|---|
| Bounce, and hit a wall at least once a minute | 83 | 7.3 | 8.8 | 4.3 | 13, now 8 |
| All that bounce | 147 | 5.7 | 6.3 | 3.6 | 13, now 7 |
| Others in the air that turn at walls | 596 | 2.9 | 4.1 | 4.0 | 36, now 29 |

"Before" has the old ranges with the new physics. The last two rows had the wider ranges for all bots. They are only
for bouncing bots now, because the others hardly gain anything from them.

**Counts.** 122 scenarios have a bot that walls throw back, 6 of them with a stronger control, and 6
have such a player. These are more than the 86 above, because a hit can also push a walking bot into the air.

**Open.**

- Targets that hit walls hundreds of times a minute, such as VT Penta Bounce, "Quaker Bot Long Strafes" and "Hand",
  are still 4 to 12 percent off.
- The simulation of jetpacks (C-034) does not let a bot bounce at the ceiling. 8 scenarios have a jetpack and
  bounce.
- Three scenarios such as "Floating Heads Timing 400%" have targets with neither gravity nor control in the air. They
  stand still here, and nobody knows what makes them move in KovaaKs.

Nothing of it was tried in the game.

## C-043: Targets that kill themselves after a time

Authors let a target vanish after a time with an ability that shoots a weapon (`[Weapon Ability Profile]`). What
it shoots explodes next to the target and hurts it too.

**KovaaKs [read in the code].**

- A bot tries its abilities in steps of `AbilityUseTimer`, the first time one step after each spawn (C-031). A use needs
  a charge (`ChargesOnSpawn`, one more each `ChargeTimer` s, at most `MaxCharges`), and `DelayAfterUse` must be over.
  Each try blocks the next ones for `AIReuseTimer`, also if it did nothing. `BlockAbilityOnStartDuration` only counts
  for the player.
- A use pulls the trigger for 0.1 s (`FUN_1411e15f0`). The weapon shoots as soon as `TimeBetweenShots` after its last
  shot is over, if that is within these 0.1 s, and then `DelayBeforeShot` later.
- An explosive projectile explodes `DelayAfterSpawn` s after its shot. A shot without a flight ignores that and
  explodes at once, at the place that it hits.
- Everybody in the radius takes from `DamageAtCenter` to `DamageAtEdge`, the shooter that times
  `SelfDamageMultiplier` (`FUN_14122b330`).
- The damage that the player has taken is counted before the game asks whether the player is invincible
  (`FUN_14120c3a0`). So `ScoreLossPerDamageTaken` takes points away with `InvinciblePlayer` too.

**Aimbeast.** A bot has a `LifeTime`, and an event at its end can take points away (`ON DESPAWN`, `POINTS PENALTY`, C-098).

**What the converter does.** `kovaaks/src/weapon/fuses.rs` plays the tries and the shots until the bot has no health left. That is
its life time in the neutral scenario, as a loss of health for each second. Blows in the first 0.15 s, before anybody
can hit it, are taken off its health instead, so it needs as many hits as before. If an explosion reaches the player and
costs points, an event takes them away at the end of the life (C-098). All points of a scenario are multiplied by
the same factor, as always. It only does so if the bot dies like that whatever the player does: it always uses the
ability, and neither a distance nor its health nor damage decides about it.

| The weapon is called | Life time |
|---|---|
| selfdamage 250, 300, 400, 450, 500 ms | 0.36, 0.41, 0.51, 0.56, 0.61 s |
| explode250ms, explode350ms, explode960ms | 0.35, 0.45, 1.0 s |
| Fireworks | 2.11 s |

The first try after 0.1 s makes most of them 0.1 s longer than their name says.

**Counts.** 29 targets in 25 scenarios have a life time now, and 2 of these scenarios take points away. 19 more scenarios
than before lack nothing.

**Open.**

- Targets that fly at the player and blow up are in C-044.
- Aimbeast never lets the score fall below 0.
- About 8 scenarios have explosions that hurt nobody, or that only follow damage.

Nothing of it was tried in the game.

## C-044: Targets that fly at the player

In "Pressure Aiming", "PulseShot" and "shimPressure", targets fly straight at the player. They blow up on arrival, or
fly back once they are near and blow up far away. Both cost points.

**KovaaKs [read in the code and in the files].**

- These bots have no speed, no gravity and no friction. One ability (`MainVelocity`, `EndVelocityFactor=1`) sends them
  off, and they keep its speed afterwards. A second one throws them back below a distance.
- Weapon abilities hurt the bot itself at some distances and with some health. They share the tries and the charges
  of C-043. A shot without a flight explodes at `MaxHitscanRange` at the latest, so a range of 0.1 cm hits the shooter.
- A weapon with `ExplodesOnContactWithEnemy` kills the bot as soon as it touches the player.
- A bot shoots the weapon in its hands only while the angle to its aim is below `ShootFov` (`FUN_1411d7ba0`). The angle
  is never negative, so 0 means never. Each slot of `WeaponProfileNames` has the aim profile in the same slot of
  `AimingProfileNames` (`FUN_1411d89c0`).

**Aimbeast.** Bots walk level, so a flight at the eyes would drift on the screen. But a bot can change its size evenly
in three steps (`EnableSizeShifting?`, `SizeShiftingType` = `SEQUENCE`): from the first size to the second, to the
third, and back to the first.

**What the converter does.** `kovaaks/src/flight/read.rs` plays the flight along the line to the player, from the mean distance
of the places where the bot appears. That gives the parts of the flight, the life time and the damage to the player.
The bot then stays in its place and grows (`aimbeast/src/body/growth.rs`): a ball that is so many times nearer looks so many
times larger. A short search chooses the sizes and times that come closest. It dies and takes points away like in C-043.

It only does so if the player cannot move, nothing else moves the bot, and it dies within 60 s. Bots that never
shoot have no note about that any more. The note about health that goes down in steps is gone where every weapon of
the player kills with one hit.

| Scenario | Life time |
|---|---|
| shimPressure, EASY, HARD, Micro | 2.05, 2.08, 1.91, 4.03 s |
| PulseShot | 8.19 s |
| Pressure Aiming, smallflicks | 4.61 s |
| 1w4t Pressure Revosect Entry, Int, normal | 5.61, 5.01, 4.61 s |

**How close it is.** On average, the size is 12 to 13 percent off in flights that end near the player, and 2 percent in
one that stays far away. The last moments are the worst, because a real flight grows ever faster. A long random search
found nothing better with three even changes.

**Counts.** 28 scenarios have such targets. Five of them are installed twice, so 33 converted targets grow now. No other
converted file changed.

**Open.**

- A target close to the side of another may overlap it while it grows. In KovaaKs, both fly on their own lines.
- The time that a bot needs to turn to the player before its first use is not known, so the flight starts one try
  after the spawn.
- Aimbeast never lets the score fall below 0.

Nothing of it was tried in the game.

## C-045: Pushes of other bots to the side

In VT Raw Control, VT Pasu, cloverRawControl, Flower and others, invisible helpers push the target away from the
walls (C-010). Aimbeast bots cannot push.

**KovaaKs [read in the code and in the files].**

- A helper that moves flies forward along its aim, up and down too (`FlightObeysPitch`), until an invisible wall
  stops it. So it stays right opposite the target, on the other side of its wall. One that does not move stays
  where it appears.
- The push is the flat push of C-010, away from the root of the helper, while the target is within the reach of
  its ball and the line between both is free. That line only looks for `WorldStatic` and `WorldDynamic` **[confirmed]** (0x1410a4b10, whose filter at
  0x144d054e0 is 3). `Clip` and `WeaponClip` have types of their own (`DefaultEngine.ini` L206-207), so neither blocks it. In the Pasu maps,
  each helper looks out of a slit, so it reaches a wedge of the room: narrow at mid height, but up to the middle
  near the floor and the ceiling.
- A push can make the target faster than its highest speed. With the keys in the same direction, only braking
  slows it down then, and not below that speed (`FUN_1411e1a30`, as in the engine: too fast means more than 1%
  over the square). Almost all of these targets have `Friction=0`, so they keep the speed until
  they turn or hit a wall. In Pasu Revosect, the target is faster than its own top speed most of the time.
- The ball hangs in front of the eyes, and a helper with `NoAiming` looks the way of its spawn point (C-010). `pushing.rs` does the same since
  2026-12-28; a helper that looks for others is taken to look right at the middle of the target.
- A helper only pushes bots of other teams. Pushes that reach nobody are now left out when the file is read.

**What the converter does.** `pushing.rs` puts the helpers into the room simulation of C-039 and C-042, but only
on the side of the source. There, `walking.rs` now also has speeds above the highest one, jetpacks, pushes up and
down, and the highest speed of a fall. The search then chooses for the Aimbeast bot, one after the other: how far
it looks for walls at its sides, how far ahead and back, how much faster it is (up to twice), and both ranges once
more. This is nearly as good as all combinations (6.7 against 6.6 percent) and takes 0.05 to 0.35 s per bot.

**Judged as the player sees it (2026-12-23).** That gap says nothing about how fast a target moves, so many
conversions were too slow, above all those of VT Pasu. Now the judge of C-084 plays the target with its helpers, and
the Aimbeast bot with the pushes up and down only, because its jetpack stands in for those (C-032). Starting from the
choice above, it tries the speeds, the range at the sides and the range ahead and back, one after the other, and up to
three times the speed. Another one is only taken if the target then looks clearly more like the original, as in C-084.

The app had shown many of these targets wrongly before, and it now plays them by the rules of `docs/app.md`: keys in
turns, jetpacks of Aimbeast with their own times and clearances, and walls as far as a bot looks. The mean gap of
C-084 for all 44 different pushed targets, in 6 runs of 60 s that no search has seen, is 0.32. Without the judge it is
0.41, and between two sets of runs of the original it is 0.13.

| Targets | Between runs of the original | Without the judge | Now |
|---|---|---|---|
| VT Pasu Intermediate, Speed, Hard | 0.08 to 0.11 | 0.79 to 0.82 | 0.22 to 0.55 |
| VT Pasu Novice Tracking | 0.10 | 1.48 | 0.63 |
| Curvesphere, Altered Easy | 0.33, 0.49 | 0.80, 0.78 | 0.36, 0.21 |
| VT Raw Control, 10 kinds | 0.02 to 0.37 | 0.25 to 0.56 | 0.11 to 0.41 |
| VT Pasu Elite | 0.05 | 0.32 | 0.43 |

The heights are 2.7 m from those of the original in the mean, and 1.2 m between two sets of its runs.

**How close it is without the judge.** The gap of C-039 in 32 runs that the search has not seen, in percent. Chance is the gap
between two sets of runs of the source.

| Targets | Chance | Before | Now |
|---|---|---|---|
| all 42 different pushed targets, mean | 2.2 | 11.4 | 5.8 |
| VT Raw Control, 9 kinds | 0.6 to 1.5 | 5.9 to 11.0 | 3.0 to 5.1 |
| VT Pasu Intermediate, Advanced, Elite | 2.1 to 4.0 | 4.8 to 6.9 | 3.4 to 4.9 |
| Flower, Curvesphere | 1.0 to 2.2 | 9.6 to 12.2 | 2.8 to 8.4 |
| Pasu Revosect, Palace, VP, VT Pasu Viscose, with a higher speed | 1.9 to 4.8 | 10.8 to 14.3 | 5.9 to 11.3 |
| VT Pasu Novice, Novice Tracking | 3.9, 4.1 | 12.4, 18.5 | 12.0, 16.9 |
| cloverRawControl, RawControlSphere, Whisphere, MacroTrack | 1.1 to 2.5 | 2.6 to 7.4 | the same |

Stronger control in the air and other times hardly helped and are not tried. The last row hardly depends on the
pushes: the helpers reach little beyond the walls there.

**Counts.** 53 scenarios have targets that others push to the side; their 142 notes about lost pushes are gone.
6 targets are faster. Other bots in the air get slightly other turns at walls because of the new physics.

**Open.**

- The novice versions of VT Pasu stay far off, because their targets are often much faster than their top speed: up to
  48 m/s for a short time, where pushes add up near the floor and the ceiling. An Aimbeast bot has one top speed. In
  VT Pasu Novice S5, the target is also 7 to 9 m higher than in the original.
- The judge changes nothing for Pasu Palace, Pasu VP, SnowClick Revosect Int and VT Pasu Viscose Advanced, which stay
  0.47 to 1.09 away. A search that goes on from each best choice brought some of them closer, but others farther
  away, and was not better in the mean (0.32, and 0.33 with more runs for the last decision), so it is not used.
- VT Pasu Elite, RawControlSphere Easier and AmareRawControl look a little less like the original than without the
  judge (0.43, 0.21 and 0.25 instead of 0.32, 0.13 and 0.10).
- Some targets of AmareRawControl fall out of the map in the app, in the original and in the conversion. Whether they do
  in KovaaKs is not known.
- FlowerRawControl Easier keeps 24 m from the player and follows a path, so the pushes hardly reach it.
- A helper that slides along walls at an angle is taken to be in a box around its place (Curvesphere).
- Pushes up and down that nothing stands in for are left in 3 scenarios (ControlTrack, TornadoTrack,
  WALLHACK - VertTrack).

Nothing of it was tried in the game.

## C-046: Dashes at hits

**KovaaKs [run]** (`FUN_1411cd490`, `FUN_1411f4840`, `core/tests/recorded/c046_reactions.tsv`, the same in 3.9.10 and 3.9.16). With
`AIDamageReaction`, hits make a bot use an ability:
- The damage of the hits adds up. `AIDamageReactionResetTimer` after the last hit, it is forgotten. With 0, it is never forgotten [read].
- When it reaches `AIDamageReactionThreshold`, it begins anew, and with `AIDamageReactionIgnoreChance` nothing else happens.
- Otherwise the ability comes after a random time from `AIDamageReactionMinDelay` to `AIDamageReactionMaxDelay`. The next reaction starts
  that time again. So a bot with a low threshold only dashes in a pause of the hits that is longer than the delay.
- After the delay, it needs a charge, and `DelayAfterUse` must be over. Its other limits do not count: distance, health, ground or air.
- **Without any delay, nothing happens at all**, because the timer of the engine ignores a time of 0 (`FUN_1431b3f30`).
- `AIDamageReactionCooldown` only sets a mark that nothing on this way reads.
- Hits count before the game checks whether the bot is invincible, so invincible bots dash too (ADJUSTTRACK) [read].

14 targets in 10 scenarios have a dash that nothing else uses: no use in combat or out of it, or `UseAbilityFrequency=0`.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L1941-1945, L3506-3508). After each hit that does not kill, the bot calls
`Blink()` if `BlinkOnHit?` is set. That draws `BlinkChance` and blinks, unless a blink is still going on. There is no
delay and no cooldown, and the timer of the blinks does nothing then.

**Conversion.** A dash that only hits make becomes a blink at hits, with the same way, time and direction, and the
chance that this has for each hit. If the weapon of the player goes on shooting while the button is held, AimPort plays 200,000 shots, of
which 60% hit, and the chance becomes the share of the hits with a dash. For other weapons it is
`1 - AIDamageReactionIgnoreChance`, because nobody knows how fast the player clicks. Of several, the longest one counts.
The report says that the dashes come at random hits, or names a delay above 0.02 s, a charge or `DelayAfterUse` that is
longer than the dash, and a damage threshold. Back to KovaaKs, a blink at hits becomes an ability that only hits use, with
a delay of 0.01 s and a charge as long as the dash. Until 2026-12-27 the delay was 0, so these bots never dashed.

**Counts.** 14 targets in 10 scenarios blink at hits now. A bot that dashes by itself keeps its timed dash, and hits
still do not make it dash.

**Lost, and in the report.** Of several dashes of one bot, only one is converted, because an Aimbeast bot blinks in only
one way (5 scenarios, such as the MSS Insanity Raspberry ones). Nothing of it was tried in the game.

## C-047: Sprints of bots

**KovaaKs [read]** (0x1410407d0, 0x141072160, 0x141073850). A `[Sprint Ability Profile]` multiplies the highest speed of a bot by
`SpeedModifier` for `AbilityDuration`, or without an end if that is 0. The bot tries it like a dash (C-031). The keys `45DegreeSprint`, `90DegreeSprint`,
`135DegreeSprint` and `180DegreeSprint` allow it ahead and sideways, sideways, back and sideways, and back. Straight ahead it always works.
Its own acceleration limits how much faster or slower a bot gets within one sprint. A bot has one sprint at a time: a new one replaces the last one, and the end of
any of them (0x141040760) ends the one that goes on. With `TapToSprint` (0xd94, read at 0x1411b9f00), a sprint also ends as soon as the keys lead where it does not work, or nowhere (0x141064380).

**Aimbeast.** A bot has no sprints. The event `SPEED UP/DOWN` changes the speed for good, and no event ends it after a
time.

**Conversion.** The bot gets the mean speed in each direction for good. A sprint adds `share * (factor - 1)` to the
speed, where the share is `AbilityDuration` over the mean pause of C-031, at most 1, and the factor is at most
`1 + acceleration * AbilityDuration / speed` (or at least `1 -` that). The tries of a bot with several sprints are played for 600 s, which gives each its share and how
long it goes on until another one replaces or ends it (3 scenarios). A sprint that only works
on the ground does nothing for a bot that floats, and one only in the air does nothing for one that does not.

**Hits** start sprints by the rule of C-046, whatever the sprint needs otherwise (`FUN_141054270`, 0x141054c90 and `FUN_141054810` of 3.9.16), also those of
invincible bots. If the weapon of the player goes on shooting while the button is held, its shots are played with the tries, of which 60% hit, and the
sprints that they start count for the mean speed. Simulations use that speed too. An event of Aimbeast at hits cannot do it, because nothing would end the sprint.

**Counts.** 14 scenarios. The MSS Insanity Raspberry targets strafe, and their sprints allow no side, so they hardly
change. LDDH sprints for 0.05 s every 3 s. VSFSI Raspberry 85% and MSS Raspberry v2 have a sprint of 500 times the speed
for 0.025 s, which their acceleration cuts down to a few percent.

**Lost, and in the report.** The bursts themselves, `TapToSprint`, a missing `45DegreeSprint`, because the neutral scenario has no speed of its own ahead and sideways, sprints at the hits of other weapons, that the player does not hit all the time, and the limits for distance, angle
and health. Nothing of it was tried in the game.

## C-048: Abilities that take health, and the other abilities

**Abilities that take health.** A movement ability without a speed and with a negative `HealthRestore` takes that much
health at each use (Valorant Reflex Flick Strafing, Inclined Static Tracking). It becomes a life time like C-043: the
tries are played until the bot has no health left. A bot that only uses it by a chance gets the mean time, and the
report says so.

**Each ability on its own.** The report used to say "abilities are not converted yet" for a bot as soon as its character
had more than one ability, even if all were converted. Now each ability is either converted, or does nothing, or has a
reason of its own:

| Ability | Reason |
|---|---|
| a dash, push up, sprint or life time that is converted | none |
| one the scenario lacks, that the bot never uses, or only where it never is | none, it does nothing |
| melee pushes of a helper (C-010, C-045) | none |
| other melee hits, which reach the player or other bots | lost: Aimbeast bots cannot hit or push anybody up close |
| a weapon ability that does not kill the bot itself (C-043) | lost: Aimbeast bots have no abilities that shoot, and their weapons do not explode |
| a weapon ability whose shots do not fly, do not explode and reach less than 1 cm | none, it does nothing |
| a second dash | another one is converted instead: an Aimbeast bot blinks in only one way |
| any other movement ability | not converted yet |

**Counts.** 193 scenarios had the old note, and 33 still have it, 7 of them for targets. Those 7 push their targets
once, without a duration: the Reactive Flick scenarios, Inclined Static Tracking, Flip off Flick Random and PulseShot
Valorant Adapt push targets without gravity, or at hits, and Emotional Damage pushes a target with a jetpack. Melee
hits are lost in 13 scenarios, shots of abilities in 10, for example the "smooth jump weapon" of the Whisphere
scenarios. Nothing of it was tried in the game.

## C-049: Pushes up and stops by a timer, and several abilities

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L1153-1160, L721, L7856-7861, and docs/aimbeast-decompiled-gaps.md, section 4).
An event with the trigger TIMER and the effect FREEZE sets the speed of the bot to 0, waits for its power in seconds,
drawn between both powers with `EventIsRandomized_i?`, and then sets the speed back to `MovementSpeed`. JUMP (IN AIR)
sets the speed up to its power (`LaunchCharacter` that only replaces Z) if there is room above the bot, and JUMP does so
only on the ground. The timer starts when the bot appears, so the first event needs a whole interval. The pictures of the app
play each event as the game does (docs/app.md), and what follows is about the conversion.

**KovaaKs [read in the code of 3.9.10, not run]** (C-031, C-034). A movement ability with a duration sets the speed to
`MainVelocity` for that time, so 0 keeps the bot in place, and with `NegateGravityForDuration=false` it still falls. One
without a duration is one push up by `UpVelocity`, which replaces the speed up with `NegateGravityForDuration` and else counts on
top of twice that speed [run]. A
character lists up to four abilities, separated by `;`. The bot tries each of them at every try, and its wish to use
them, drawn by `UseAbilityFrequency`, is the same for all.

**Conversion.** A timer push of a bot that falls becomes a push up of the neutral scenario, and a timer stop becomes a
new stop: its length, its pause, and whether it waits. With a chance below 1, the pause keeps its shortest time and gets
the mean of the interval over the chance. Back to KovaaKs, the dash, the push up and the stop each become an ability of
the character. They share the step of the tries, of which a whole number fits into the shortest pause, and the chance,
which the least random pause decides. The charge of each ability is its mean pause less the mean wait and half a step,
so each keeps its mean time. With only a dash, all values stay as they were. A stop lasts its mean time. Between two
Aimbeast files, a stop stays a TIMER and FREEZE event with its mean time as the power. The new scenario property
`ScorePenaltyPerWeaponReload` is converted since C-095.

**Counts.** 2 Aimbeast scenarios change: ODB MFSI, with a push up at 1200 cm/s every 4 to 5 s and a stop of 0.2 to
0.45 s every 2 to 4 s, and APEX BOT MID NLT, with a stop. Still lost of the events: speed changes at hits (5 bots) and by
a timer (2), stops at blinks (4), and events for time and points.

**Lost, and in the report.** Stops of random length all last their mean time, random pauses are random in another way
with the same mean, and a bot that moves stops at once and not by braking. A push that only comes on the ground comes
sooner after a landing. Nothing of it was tried in the game.

**Left.** The KovaaKs reader does not read an ability with a duration and no speed as a stop yet.

## C-050: Points for distance and strafes

**KovaaKs [read in the code of 3.9.10, not run].** The score adds `ScorePerDistance` times the distance that the player
has moved, but at most `MaxDistanceTraveledScore` if that is above 0 (`FUN_14141bb20`). The distance is the sum of the
level moves of the player's body at each tick (`FUN_1412d8840`, field `+0x5f4` of the character). With `MBSEnable`, a
strafe starts when the player holds a key to a side, or ahead or back with `MBSFBInstead`. Its time grows while the key
is held, up to `MBSTime3`, and with `MBSRequireEnemyAlive` only while a bot is alive. Letting go keeps it. It ends when
the player holds the other key, and then the score gets its time times `MBSTime1Mult` below `MBSTime1`, `MBSTime2Mult`
below `MBSTime2`, or else `MBSTime3Mult`, but at most `MaxMBSScore` in all if that is above 0 (`FUN_14121cb00`,
`FUN_14121c3c0`, `FUN_14121b240`, `FUN_14121b950`). What `DistanceScoreCondition` does was not read.

**Aimbeast [confirmed]** (`AB_C_Trainer.txt` L1612-1632, docs/aimbeast-decompiled-gaps.md section 4). DISTANCE TRAVELED
adds 20 points for each second in which the level speed of the player is at least its walk speed, but at most
`DistanceTraveledLimit` if that is above 0. MOVEMENT BASED (L/R) or (F/B) checks every `MB_CheckInterval` and adds
`MB_BonusPoints` times the factor of the first range whose end the time of the current strafe has not passed, while
that time is between `MB_MinValidTime` and `MB_ValidTimeLimit`. The time starts anew when the player is slower than its
walk speed. Since version 2.2 [read in the code], `StrafeMovementSpeedThreshold` is the share of the walk speed that it needs for both. It was
always 0.9999 before, and is so in a file without it. MOVEMENT PENALTY (L/R) is new in 2.2 too: it takes `MP_PointsPenalty` points every
`MP_PointsPenaltyInterval` while the player strafes too long, too briefly or in another direction (docs/aimbeast-semantics.md).

**Conversion.** Points for distance become DISTANCE TRAVELED. At full speed v, the player gets `ScorePerDistance` times v
points in a second in KovaaKs and 20 in Aimbeast, so all other points get the factor 20 / (`ScorePerDistance` × v), and
so does the limit. Points for strafes become MOVEMENT BASED, with the same ends of the ranges, and the last end as the
limit. In each range the points grow evenly, so that a strafe that ends at the end of a range has the points that it
has in KovaaKs. Their points for each check of 0.05 s must be whole, so they take part in the choice of the factor of
all points. If both are on, the distance takes the only scoring system. Back to KovaaKs, both are written as they are.

**Counts.** 50 scenarios had a note that their points for distance or movement are not converted, and none has it now:
27 use the distance system, and 23 the movement one. 21 of those lose a limit of the points for strafes, 11 a condition
for the distance, and one scenario has both kinds of points. Of 3 scenarios in which every run scored 0, one gets
points now.

**Lost, and in the report.** The distance only counts at full speed. Strafes are paid while they last, so one that ends
between the ends of two ranges has other points. Their time only counts at full speed and starts anew when the player
slows down, their points have no limit, and they also count while no bot is alive. Points of a strafe never shrink
while it lasts. A condition for the distance is not converted. Nothing of it was tried in the game.

**Left.** The Aimbeast reader does not read its scoring systems into the neutral scenario yet. The report names the system and each of its
settings that differs from a new scenario, also those of version 2.2. New files leave these out, so the game uses its usual values.

## C-051: Paths along waypoints

**KovaaKs [read in the files; how a bot follows confirmed by runs, see below].** A spawn point of a JSON map can have `Path`, a list of
waypoint names, and `LoopingPath`. A bot whose movement pattern has a `WaypointLogic` other than `Ignore`
(`FollowAimAtWaypoint`, `FollowAimAtTarget`, `FollowUntilCombat`) heads for the first waypoint, then for the next one,
with its own speed and acceleration, and with `LoopingPath` back to the first one after the last. With `FollowUntilCombat`, it only does that
while it has no target [run, 2026-12-27]. A bot that looks for the player has one as soon as it sees them, so AimPort leaves its path out, and the report says so. One with `NoAiming` has none until the first hit that hurts it
(C-071) and keeps its path. All other paths in the corpus have `BotPauseTimeMin` and `BotPauseTimeMax` at 0. 38
scenarios have such bots: 17 go to and fro between two waypoints (the VAI scenarios, 4BK AD Strafing), 4 go round four
(TSK Box Tracking), World Map goes round 1,089 and the Flow Fix Osu sliders 10 to 19, and 2 go once to a single one
(the Fireworks scenarios). In 5, no spawn point has a path, so the bots follow nothing.

**Aimbeast [confirmed].** Bots and maps have no paths, and the other limits are in docs/aimbeast-semantics.md, section
6.1. `SpawnInOrderID?` uses all spawn points in their order. The spawner checks 50 times a second whether a bot has to
appear, and spawns it at once without a custom delay. The end of a `LifeTime` hides the bot without any effect.

**Conversion to Aimbeast.**
- To and fro between two waypoints: a movement to and fro. Each way takes the way at the bot's speed, and twice the time
  to reach that speed under its acceleration, because the bot turns around at each end. Seen from where the player
  appears, the sideways, ahead and up parts of the way get the same parts of the speed and the acceleration. The bot
  starts at the lower waypoint and first moves up. That is exact while the acceleration is steady.
- Round along three waypoints or more: a path of the spawn group in the neutral scenario, with the speed of the bot,
  which has no movement patterns of its own then. If a round through the spawn point takes at least as long as a run,
  the path starts at the spawn point, so that the bot first moves to the first waypoint as in KovaaKs, and only comes
  back to the spawn point after the run. Otherwise it starts at the first waypoint, and the report says so. Aimbeast
  gets spawn points along it, as far apart as the bot moves in 0.04 s and used in their order, and a bot that stands
  still and dies after 0.033 s. So it appears again at the next point at every second check, 25 times a second. A path that
  would need more than 5,000 points gets longer hops, each a whole number of checks. This only works if the bot is the
  only one, because the order covers all spawn points.
- The life ends 0.007 s before its check, because the game counts it in whole frames (`Delay`, `AB_M_BOT.txt` offset 62699), and the check is a timer. A
  life that ends in a frame after that of the check costs another 0.02 s. With the 0.039 s until 0.1.0-beta.9, a hop took 50 ms at
  240 frames a second. With 0.033 s it takes 40 ms from 144 to 4,000 frames a second, 41 at 100 and 43 at 60 [simulated, with the order
  of the Unreal Engine: first the bot, then the timers]. The bot is there for 83 to 98% of the time.

**Conversion back to KovaaKs.** The Aimbeast reader reads a scenario with `SpawnInOrderID?`, a single bot, at most one
at a time, at least three spawn points, and a `LifeTime` below 0.1 s, as such a path. Its points are the spawn points in
their order, and its speed is the mean distance between two of them over the life time rounded up to whole checks of
0.02 s. The KovaaKs writer writes a path as waypoints and a spawn point with `Path` and `LoopingPath`, and gives the bot
the speed of the path, an acceleration of 1,000,000 cm/s², and a movement pattern with `WaypointLogic` at
`FollowAimAtWaypoint`. It first drops every point that lies within 2 cm of the straight line between the points that it
keeps (Douglas–Peucker), so that only bends get waypoints. A path from KovaaKs comes back the same way. A movement to
and fro between two waypoints stays one, as strafes. A bot that hopped appears at all spawn points in turn, and one that
follows the path starts at the first one and then moves along all of them, which the report says.

**Benchmark: World Map.** Its bot goes round 1,089 waypoints at 810.9 cm/s on a map with `MapScale` 3.15, which takes
134 s, one run. Along its waypoints, before the curves below, that was 3,359 spawn points 32 cm apart in Aimbeast, and
974 waypoints at 806.8 cm/s back in KovaaKs.

**Reaching a waypoint [confirmed, but for the point below the middle: the functions of 3.9.10 and 3.9.16 were run along the 45 paths of 21 scenarios].** Ten times a second
(a timer of 0.1 s, `FUN_1411d0050`), `FUN_1411cabb0` decides whether a bot has reached its waypoint: when the waypoint is nearer than its
reach to a point below the middle of its capsule. That point is lower by half of `MainBBHeight` (`+0x6f4`), or for a ball by half of
`MainBBRadius` (`+0x6f8`), and by twice the head radius and the head offset if the body has a head (field names after
porting-open-questions.md) [read in the code: `FUN_141206790`, 0x141066280 in 3.9.16. It asks the entry `+0x1c8` of the table at `+0x4c0` for
the shape, which is 0x141066260 and returns the `MainBBType` at `+0x6f0`: 0 and 1 are cylinders and boxes, 2 is a ball. The runs did not check
this distance, because a stand-in answered for the function]. The capsule holds the head too (C-015), so its middle is half of the head's
part above the middle of the body, and the point is half the height and half the head's part below that. The reach is twice
`MainBBRadius` (`+0xd48` is 2, set only by the constructor), and three times that while the bot climbs (below). Any bot, flying or not, also
arrives once it is within half its reach on the level, however high the waypoint is ("Arrived horizontally"). Then it waits for a random time
between `BotPauseTimeMin` and `BotPauseTimeMax` of that waypoint (`+0x238`, `+0x23c`, `FUN_1411d1fa0`; no wait if the least is 0
or the most is smaller), and heads for the next one, or the first one again with `LoopingPath`, or stops. Each time it looks, it moves on
by one waypoint at most. So a bot turns up to 0.1 s after it arrived, at every frame rate.

**Steering [confirmed in the same runs; climbing only read].** `FUN_1411da570` takes the direction from the middle of the body to
the waypoint, and its angle on the level from where the bot faces. It presses one key: ahead within 45°, right or left
from 45° to 135°, and back beyond that (`+0x750`, `+0x754`). With `FollowAimAtWaypoint` and `FollowUntilCombat`, `FUN_1411c95f0` turns the
bot by at most `WaypointTurnRate` degrees a second, from the point below its middle to the waypoint. So a bot that flies moves that point
along the waypoints, and its middle above them. With `FollowAimAtTarget` it faces the player [inferred from the name]. If the direction is more
than 30° above the level and the bot flies without `FlightObeysPitch` or has a jetpack, it climbs with its jump key (`+0x7ec`,
`FUN_14156dea0`), which ends at the next waypoint or below 30°. No installed bot with a path does.

**Curves at waypoints.** AimPort plays a round of the path step by step, in frames of 1/240 s, with the rules above and
the movement of the bot: its key adds its acceleration to its speed, up to its highest speed, and its friction on the
ground turns its speed toward the key while it walks [inferred, as in the Unreal Engine]. One that flies moves along
where it faces, up and down too, if it has `FlightObeysPitch`: its keys lead along the axes of its view, and all of them together count as one key
(`FUN_14106ce50` of 3.9.16) [read]. Without it, they lead along the axes of its body, and the engine leaves out their part up and down
(`FUN_142b34b30`, because such a bot is in the walking mode) [read]. So it stays at its height until it climbs. Until 2026-12-28, AimPort let it follow its view. 5 installed scenarios may have
such bots: Easy XYZ Strafe, Flower 50cm, Flower Easier, Flower Hard 50cm and FlowerRawControl Easier. While it climbs, AimPort still moves it along its view, which only approximates its jump key. One that walks stays at the height of its
spawn point, and the report says so if its waypoints are higher or lower. The tenth round, when the bot
has settled, or the one in which the run ends, gives the points of the path, one each 1/60 s of the middle of its body. If a round
from the spawn point takes at least as long as a run, that first round gives them instead, as before.
- So the bot in Aimbeast follows the curves that it takes in KovaaKs: a bot heads for the first waypoint beyond its reach,
  so it cuts each corner, and its acceleration rounds the corners further.
- Compared with the runs of the game's functions, 17 of the 21 scenarios differ no more than the game at 144 frames a second differs from itself at
  480. The others are Flow Fix Osu Sliders, Flow Fix Osu Finger Sliders, TSK - Box Tracking 3D and ZigZag Tracking, some of whose paths never settle
  in the game either. How a body moves between two looks is the flight of C-055, not a run of the game.
- World Map: its tracer is a ball of radius 64.9 cm that flies with `FlightObeysPitch`, at 810.9 cm/s and 9,731.1 cm/s²,
  with `WaypointTurnRate` 100,000, so it faces each waypoint at once. Its outline lies upright, with waypoints 101 cm apart.
  It heads for a waypoint 129.8 cm away, so it cuts the corners of its outline. A round takes 130.8 s, as in the runs.
- The report says so if the bot slows below 90% of its speed in a sharp turn, which the path loses, because it has one
  speed. A bot that does not come round within four times the time of a round, such as one that circles a waypoint that
  it cannot reach, follows its waypoints instead, and the report says so.
- A movement to and fro between two waypoints takes its time and its lower end from such a round, too. It lets
  a bot without gravity move up and down as if it flew [later].
- Waits at waypoints (`BotPauseTimeMin`, `BotPauseTimeMax`) are not read yet, and the report does not mention them [later].
  Only 1wXts Enhanced has one, of 100 s, and its bot sees the player, so it follows nothing.
- Back to KovaaKs, the points of the path are thinned as before, and each gets the waypoint that makes up for the reach
  (below), so that the bot turns where the path does. The bot flies, without gravity and friction and with
  `FlightObeysPitch`.

**Waypoints that make up for the reach.** The builder (docs/builder.md) and conversions put a path into a KovaaKs scenario whose bot should turn at given points. The bot
moves the point below its middle straight to its waypoint, so the waypoint of a point lies as much lower, and farther along the same line by as
much as the bot arrives early:
- That is the reach, or half of it on the level for a way steeper than 60°. The bot turns up to 0.1 s after it arrived, so the waypoint
  lies the way of 0.05 s nearer. It turns too early as often as too late then, by up to a twentieth of a second at any frame rate, and the report says so.
- A bot that moves straight up or down would arrive at once, because it is within half its reach on the level. So no way is steeper than 80°: its end
  moves to the side to which the path goes on.
- The bot takes one waypoint at each look, so waypoints are at least 1.2 times as far apart as it moves in 0.1 s. Points in between are left out.
- With an acceleration of 1,000,000 cm/s², it turns within a frame. In the simulation, balls with a radius of 15 to 55 cm stay within 60% of their way in 0.1 s
  of circles with a radius of 200 and 500 cm, at 200 to 800 cm/s: 9 to 48 cm.
- The body appears above its spawn point (C-018), so the character of the path has the same negative spawn offset as in conversions.

**Courses of bots in turn, such as the Flow Fix Osu sliders.** A rotation brings a hit circle, then a slider, then the
next circle, one at a time. Each slider is a bot of its own that follows a path of 10 to 50 waypoints. In Flow Fix Osu
Sliders, a slider has 100,000 health and loses some 44,000 to 79,000 a second by itself, so it disappears after its
time, 1.3 to 2.3 s, whatever the player does. In Flow Fix Osu Finger Sliders, it has 265 to 1,429 health and no loss,
so only the damage of tracking kills it, after one or two rounds. Hops as built cannot do either, because bots in turn
move on to the next bot at every spawn, and every hop is a new spawn with full health. These paths stay lost. A list of
bots that repeats a slider once for each hop, with the spawn points in the same order, could give the sliders that end
by time their right course, but it needs thousands of entries, and the longest known list has 188.

**Counts.** Of the 38 scenarios with bots that follow paths, 14 get a movement to and fro, 8 get hops, World Map among
them, 2 lose paths that do not come back, and the 2 Flow Fix Osu scenarios lose theirs. The other 12 have no path to
follow. Before, all 38 had a note that paths are not converted.

**Lost, and in the report.** The bot hops instead of moving smoothly, keeps its speed in corners, and a kill only moves
it on to the next point. A bot follows its path even while it fights. One that falls does not move up and down along
its path. Paths that do not come back, paths that only some movement patterns follow, and paths of a bot that is not
alone are lost. Nothing of it was tried in the game.

## C-052: Tracks of launch pads

**Aimbeast [confirmed]** (`core/tests/recorded/aimbeast/launch_pads.tsv`, C-041). A `LaunchPad` is a box of 96 × 96 ×
13.2 cm at scale 1, from 3.4 cm to 16.6 cm above its place, which grows with its scale and turns with it. When a body
begins to touch the box (`ComponentBeginOverlap` of its trigger box), the pad replaces the whole speed of the body,
level and up, with `MinHeight` to `MaxHeight` cm/s in its direction: up, turned by `DirectionX` (roll), `DirectionY`
(pitch) and `DirectionZ` (yaw), and then like the pad. So a pad that is turned like the way and has `DirectionY` -90
sends the body along the way. With `ShowinGame?` off, nobody sees it. It works for bots and the player alike. A body in
the air without gravity and without keys keeps its speed, because nothing slows it down (C-037).

**The track.** A bot that follows a path (C-051) gets no gravity, appears in the air, has no movement of its own, and
keeps its health. Invisible launch pads lie along its way, one after the other, each turned like the way where it lies
and with `MinHeight` and `MaxHeight` at the speed of the path. Each pad sends the bot on along the way, so it moves
smoothly at that speed, and stays one bot with one spawn: hits add up, and bots in turn work. That covers the Flow Fix
Osu courses too, and several bots, as long as each one has its own track.
- The pads lie at points along the path, as far apart as the way that the bot moves in a frame at 60 frames a second
  and 10% longer, so that no frame crosses two of them, but at least 40 cm, and at least the width of the body, the
  thickness of a gate and 10 cm, so that the body never touches two gates at once, also where it appears. Each pad is a gate across the way from
  the point before: a thin box that stands across that way, a radius of the body past its point, so that the body
  touches it just when its middle reaches the point, whatever the turn there. It sends the bot on to the next point.
  The check counts the body as a ball of its radius.
- A gate is 20 cm thick, and only as wide and as high as the drift that the check allows, 2 × 10 cm, so that a bot
  beside the line still touches it at its point. A pad that lies along the new way instead would stick out sideways
  in a corner and turn the bot early, and a bot that comes round a corner of 90° or more would never touch it.
- The engine sweeps the body along its way in each frame and reports each box that it crosses [inferred], and the
  new speed counts from the end of that frame, so the bot turns at most a frame late.
- A bend of more than 135° at a gate would let the bot touch the gate before it again on its way back, which would
  send it back. So before the layers, each point at such a bend is left out and the points are spread evenly again,
  until no bend is that sharp. That only cuts off spikes narrower than about two gates, which the gates could not
  follow anyway. A bend of more than 170° is a way back, such as at the end of a slider: it stays, and the layers move
  the way back away from the way there, so that its turn goes through the depth.
- In a bend, each pad turns a little from the one before. So a bend takes as long as the pads that it spans, and its
  shape follows the points of the path. The points come from the round that KovaaKs plays (C-051, curves), so the
  bot rounds each corner as in KovaaKs.
- The bot appears a centimetre past the first point of its path along the way that leads there, where it touches the
  first gate and no other, so that this gate fires at once [inferred: the game also fires the overlap of a body that
  appears inside the box].
- A path that comes back has a track that comes back. One that does not could end at a pad with the speed 0, so that
  the bot stops at its last waypoint, as in KovaaKs [not built yet: such paths stay lost, C-051].

**Staying on the track.** A pad gives a direction, not a place, so a bot that touched one a little late goes on beside
the line. Each pad corrects that again, but a frame later or earlier each time, so the bot may drift. A step by step
check moves the body through the pads at 60, 144 and 240 frames a second, with a frame time that varies by 10%.
Players of aim trainers run them fast. At fewer frames, the bot turns later, and on a curve each late turn takes it a
little farther out, so it may leave the track, which the report says. The
bot stays on the track while it touches every gate in turn, and its middle stays within the drift plus its radius of
the way from the last gate to the next one, so that it can touch that. Tuned gates (see below) aim beside that way, so on a long one
the aim counts too. If it leaves the track even with tuned gates (see below), or if the map would get more launch pads
than the limit, hops (C-051) stand for the path instead. Rows of gates beside the middle row that aim back to the line at a small angle, like a guide
rail, could keep such a bot on the track [not built yet].

**In the real map.** That check looks at the pads near the last one and at nothing else. So each finished track is also
played for 60 s with the walls, zones and all pads of the map, by the same simulation that plays zones
(`simulation/src/zones.rs`), with the bot moved like in Aimbeast, where nothing slows it down between two pads. The bot
has to get from each pad to the next one, and never leave the box around its track by more than the drift and its radius.
In a sharp turn it may touch the pad before once more, which sends it the right way again. If a track with gates at the
bends fails this, the one with evenly spread gates gets its turn, and then the hops.

This matters most for paths that somebody exports from a stretch of a bot's movement, because they have many turns close
together. In a test with 652 such paths from 368 scenarios, 100 got a track before, and 7 of these lost their bot. Now 90
get one, and 4 lose it. The likely reason is that a bot close to a wall or a floor touches it a little earlier or later than
in the check. More room beside the walls would cost half of the tracks, mostly those just above a floor, so it is not
asked for.

**When pads are used.** Only if no other character can get into the track: the player cannot move, no other bot moves
by itself, no spawn point of another bot lies near a gate, and, if two bots can be there at once, near the way of a
track, and no two tracks come close, after the layers in depth below.
Close is nearer than a body can reach a gate: twice the radius and the drift, and the thickness of a gate. That also
holds for two parts of the same track that are more than one gate apart. Whether a player who can move ever
gets there is not checked yet, so such a player keeps the hops. Otherwise hops stand for
the path if the bot is alone, or it is lost.

**Gates at the bends only.** On a straight way, a gate sends the bot on in the direction that it already has, so it
changes nothing. So AimPort first tries a track with gates only where the path bends.
- Points within 2 cm of the straight line between the points that stay are left out (Douglas–Peucker, as on the way back
  to KovaaKs). Each of the others gets a gate. The first point always stays.
- Two gates in a row keep the distance above, and no other part of the way comes closer to a gate than the radius of the
  body, the drift that the check allows and half of the diagonal of the gate. Only gates need that room, so ways may
  cross each other or lie side by side between them.
- While a gate does not have that room, one of those is left out: the one without which the track stays closest to the
  path, but at most 20 cm beside it. The report says how far the track lies beside the path.
- If gates without room remain, the points get layers in depth as below, but here the ways between the gates count too.
  The bot of ZigZag Tracking comes back along the same corners, and a gate cannot tell where a bot comes from. So its
  whole way back lies in one layer, 66 cm nearer, and it only changes the layer on the legs at both ends.
- A bend may be as sharp as it likes, up to a way straight back, because the gate before it is far away.
- The path keeps its place and its corners, with fewer launch pads and no layers. The check below still decides whether the
  bot stays on it.
- If that does not work for all paths of a scenario, the evenly spread gates and the layers stand for them, as before.

In ZigZag Tracking, the legs lie so close to each other at each corner that evenly spread gates needed four layers there.
The target stood nearly still in the view while it changed its layer, its corners were cut by up to 80 cm, and it left
the track after 1.4 s because its farther layers were in the wall behind it.

**Why layers are needed.** A launch pad fires whichever way a body crosses it, so a path that runs back over itself
cannot have a track as it is: the gates of its way back stand on its way out. The loops of the Flow Fix Osu sliders
do that. A big body needs gates far apart, and a path that comes back near itself would let it touch the gates of
another part. World Map has a body 130 cm wide, so its gates are 160 cm apart, and its outline comes that close to
itself at many coasts. The layers in depth below move such parts apart.

**Layers in depth.** The player sees a track from far away, so a point that moves along the line from the player's
eyes keeps its place in the view, and the bot there only looks a little smaller. So the points of the tracks get
layers: in layer k, a point lies k times a step farther away along that line, and the step is a reach of a body and
the drift, 2 × (radius + 10 cm) + 20 cm + 10 cm.
- The points of all tracks get their layers one after the other, along each track. A point keeps the layer of the one
  before if, moved to that layer, it lies farther than a reach from every point that came before it, more than one
  gate back on the same track or on another track, where that one was moved to. Otherwise it takes the lowest layer
  where that holds. A point that moves along a slanted line of sight also moves sideways, so only the moved places
  count. Spawn points of other bots count too, where they are, with their radius added.
- So the way back of a slider moves away from its way out, a slider that crosses another one moves behind it, and the
  coasts of World Map that come close to each other move apart. Where a track changes its layer, the bot moves a
  step away from the player or towards it between two gates. The last gate leads back to the layer of the first one.
- **Pace.** The way between two gates takes as long as without layers. Only where the path turns back between two gates, so that they were at almost the same place, the bot keeps its speed. So the gate gives more speed where the way got
  longer, as on the way to another layer, and less where it got shorter, as in a nearer layer. The player sees the bot
  move as on its path. A track that cuts corners is shorter than its path, so all its ways get as much less speed that
  a round takes as long as in the original. Before, the target nearly stood still in the view where it
  changed its layer.
- **Scenery.** What everybody sees but nothing touches becomes a wall in Aimbeast (C-024). Where a track leads through
  such a piece, it is left out instead, and the report says so.
- **Walls.** The body must not touch anything solid on its track. A bot that steers to its waypoints comes back after a
  touch, but one on a track slides along the wall and misses its next gate. The path of TSK WHAT THE Tracking leads into a
  letter of its map, so it keeps the hops. ZigZag Tracking has a wall 16 cm behind
  its target, where the bot was pressed against the wall, missed the next gate and flew away for good. A point far below
  the eyes also gets lower with each layer, and may end up in the floor. If anything is in the way, the layers go towards the
  player instead, by the same steps, and the bot looks a little larger there. A layer never lies nearer than half of the
  distance to the player. If that is blocked too, the path keeps the hops.
- At most 4 layers. A track that needs more keeps the hops. The report says how much farther the farthest part lies.
  The Flow Fix Osu sliders are balls 3 m wide, so a layer is 3.4 m deep there, and their courses would need 8 layers,
  which makes the farthest sliders look about a quarter smaller. They keep their fallback.
- At the distance of World Map, 93 m, a step of 170 cm makes the bot look about 2% smaller.
- An Aimbeast bot changes its size only over its life, over the session, or with its health, never by its place, and
  no event changes it. So a bot cannot grow where it lies deeper. A bot that is larger by half of the depth of its
  layers would look at most half as far off, about 2% for World Map [later].

**Tuned gates.** A bot turns up to a frame late at each gate, and on a curve each late turn takes it a little farther
out. A genetic search (differential evolution, `heights/search.rs`) tunes two numbers for each track: how far each
gate stands before its point along the way to it, from 0 to the way of a frame at 60 frames a second, and how much it
aims to the inside of its bend, from 0 to half of the turn there. Its cost is the largest drift of the step by step
check at 60, 144 and 240 frames a second, or a large one if the bot misses a gate. Untuned gates are the first try,
so the search never makes a track worse.

**Limits.** How many launch pads Aimbeast handles in a map is not known. AimPort gives the zones of a map at most 96
(C-041), which is its own choice. A track of World Map with pads every 40 cm needs about 2,700 of them in its middle row.
Every pad throws whoever touches it, which the rule above keeps away from the track.

**Counts.** 3 scenarios get tracks: World Map with 619 launch pads along the curves of its round (C-051), of which the
farthest lie 360 cm farther away, ZigZag Tracking with 31 and TSK 8 Tracking with 28. TSK WHAT THE Tracking and four TSK Box
Tracking scenarios keep the hops, because their paths touch a wall. The Flow Fix Osu scenarios need more layers and keep
their fallback.

**In the view of the player,** over 40 s at 60 frames a second, the target of all these is mostly within 0.2° to 1° of the
nearest point of its original way. Before 2026-12-24, it left its track in six of them and ended up 20° to 120° away,
because nothing looked for walls. At 60 frames a second, late turns let it fall behind by up to 1 s in a run, and at more
frames by less.

**Back to KovaaKs [later].** A floating bot without its own movement that touches a chain of invisible launch pads is
read back as a path along the middles of the pads, and the KovaaKs writer writes it as waypoints (C-051).

**Lost, and in the report.** The bot turns where it touches a pad, at most a frame late. Until the track of KovaaKs is
simulated, it takes corners as sharp as the points of the path. Nothing of it was tried in the game.

## C-053: Drawings in the editor of KovaaKs

**KovaaKs [confirmed in the files].** A brush can carry its own mesh in `procedural`: sections of vertices, each with
a `location`, and `indices`, three for each triangle. A vertex at v lies at the place of the brush plus v times
`MapScale` and the scale of the brush, turned like the brush, in units of the map. Cut cubes show it (their full sides
are 100 / `MapScale` long), and so does World Map, whose drawing lies around the waypoints that it draws: its middle
is within 2 units of theirs, and it is about 6% larger in both directions.

960 brushes in 24 installed scenarios have more than 32 corners, more than a convex body may have, and
all of them stop nothing (`DefaultNoCollision`). 29 of them, in 16 scenarios, are flat: drawings such as the outline
of World Map, the courses of the two Flow Fix Osu scenarios, and two in each of 13 Flow Fix scenarios. The other 931,
in 21 Flow Fix scenarios, are bodies with up to 9,560 triangles.

**Conversion.** A mesh whose corners all lie within 0.1% of its size from one plane is a drawing. Of the installed scenarios,
only those 29 are flat. Shapes that somebody imports (docs/builder.md) can also be flat with fewer corners.
- One that fills the rectangle around it without a hole, such as an imported photo, becomes one box as large as that. Holes are
  looked for at 100 × 100 places, so one that is smaller than a hundredth of the drawing can be missed.
- Otherwise its triangles pair up across their longest side, as a strip of quads has them: each triangle in turn takes the
  first free one there, else its next longest side, else it stays alone.
- A pair becomes one thin box, the smallest rectangle around it in the plane, if that is at most half again as large
  as the pair. That holds for the pieces of a line, which are nearly rectangles, and never for a pair shaped like a
  triangle, whose rectangle is twice as large.
- Other triangles stay as they are: thin flat bodies, which Aimbeast builds from wedges.
- Boxes and triangles are 1 cm thick, around the plane of the drawing.
- What stops nothing in KovaaKs becomes a wall in Aimbeast, or is left out where it would stop shots at the bots
  (C-024). The drawing of World Map lies 447 cm behind the path of its bot, and the deepest layer of its
  track (C-052) 360 cm, so it stays.

**Counts.** The drawing of World Map takes 1,858 blocks in Aimbeast, 1,277 boxes and 581 wedges, that of the Flow Fix
Osu Sliders 2,133, and that of the Flow Fix Osu Finger Sliders 6,035, where 2 more would stop shots at the bots and
are left out. A box of World Map sticks out by about 7 cm in the middle, and by at most about 24 cm, on lines 38 cm
wide that the player sees from 97 m. Each of these scenarios converts in less than a second.

**Limits.**
- Aimbeast blocks have one look, without the colours of KovaaKs, so a drawing stands out from a wall behind it only
  by its depth. That of World Map lies 25 cm in front of its wall. Whether that is enough to see it was not tried in
  the game.
- A box sticks out of its pair where a line bends or gets wider, and covers up to half again its area.
- Each piece is a block of its own, so a drawing can need thousands of them. How many blocks Aimbeast handles well is
  not known. Joining the boxes of a straight stretch into one [later] would need fewer.
- Bodies with more than 32 corners stay out, and the report says so: they would need a block for each side [later].
- Back to KovaaKs, a drawing is boxes and wedges, not one mesh. No map of Aimbeast has a drawing anyway.

## C-054: Bots that react to the movement or the sight of the player

**Following the strafes, KovaaKs [read in the code]** (`TargetStrafeOverride`, `FUN_1411c7920`, `FUN_1411d8710`,
`FUN_1411d9b10`). The bot remembers the key for left or right of its target, the player. After a change of that key, it
takes over the new one after a time between `TargetStrafeMinDelay` and `TargetStrafeMaxDelay`. The pause of its movement profile
(`StrafeSwapMinPause` to `StrafeSwapMaxPause`, `FUN_1411d68b0`) comes on top of that [confirmed: the functions were run], and the bot stands still in it.
- While the remembered key is left or right, `Mimic` presses the opposite key each frame and `Oppose` the same one. The
  bot faces the player, so `Mimic` moves to the same side of the room **[inferred]**. Its own strafes run on unseen.
- While the player presses neither key, the bot strafes by its own times and pauses, like one with `Ignore`.

So the setting only shows while the player strafes. 283 scenario files have it in a movement profile of a target. In 259 of
them the player has a `MaxSpeed` of 0 and no reason to press these keys, so nothing is lost. In 3 more, the bot has no
speed itself. 21 files with 19 names are left: Ground Plaza Easy, 5 of Ground Plaza Voltaic, 5 of VT Plaza and VT Ground
Varied, OW Mirror, OW Mirroring Easier, Easy Throne Strafe, Kindaclose long stop strafes, LDDH V2 Reupload, iiTzTimmy -
Amphi LG 1v1 Easy, lgc3 Reborn and lgc3 Reborn Easy.

**Aimbeast [read in the code]** (`UpdateMovementTDS`, `AB_M_BOT.txt` L3259-3461; `CheckIfIdle`, `AB_C_Trainer.txt`
L4144-4195). A recorded movement (`.tds`) has a track for each of the 8 directions of the player, and nothing else in a
bot reads the keys of the player. It cannot stand in for this: once a file has these tracks, a player who stands still is
`Idle`, which has no branch there, so the bot stops changing its direction for good. A bot also has either recorded
movement or movement profiles, not both. No known file uses the tracks.

**Conversion.** The bot keeps its own strafes, which it really has whenever the player does not strafe. The report only
says so if the player and the bot can both move.

**Hits on such a bot [read in the code]** (`FUN_1411c81a0`, `FUN_1411d83b0`). `DamageReactionChangesDirection` turns it
around left and right at once, and it takes a movement profile that does not follow, if it has one. The turn is the
event `ON HIT` of C-014 now, and only the change of the profile is lost, if one does not follow. 24 files have such a
turn. It comes without the usual pause in KovaaKs and with it in Aimbeast.

**Sight of the player, KovaaKs [read in the code]** (`FUN_1411d9410`, `FUN_1411c7500`, `FUN_1411da570`). Each frame the
bot asks whether something is between it and the player.
- `LOSReactKillBot`: from the first sight on, it dies after `LOSReactKillBotTimerMin` to `...Max`, whatever comes then.
- `LOSReactType=ReturnToSpawn`: after `LOSReactInitMin` to `...Max`, it walks back to its spawn point for
  `LOSReactDurationMin` to `...Max`. Then it goes on, and reacts again once `LOSReactCooldownTime` is over too.

**Conversion.** Nothing in an Aimbeast bot asks for its sight of the player **[read in the code]**.
- A bot that dies at the sight of the player gets the mean of that time as its life time (C-043), from when it appears. 2
  scenarios: Valorant Fireworks Flick Horizontal - Far (0.8 s) and Avasive Micro Reflex Adapt (0.7 s).
- A way back that lasts less than a frame shows nothing, so it is no loss: ADJUSTTRACK - VALORANT and its Easy version
  have 0.00001 s.
- A longer way back is lost: Aimerz+ hopClick Easy S1 and Med S1 (5 s) and Aimerz+ PTI Med S1 (1 s). The bots keep
  their own strafes. A steady movement with the same times would stay at the spawn point nearly all the time if the
  player sees that point, and behind cover for good if not, so it would take the target away.

Nothing of it was tried in the games.

## C-055: Cooldown of a movement profile, and movement rules of other games

**Cooldown, KovaaKs [run, 2026-12-27]** (`FUN_1411d8060`, `FUN_1411d4ee0`, `FUN_1411d5480`, `FUN_1411db000`). When a
movement profile ends, its `CooldownTime` starts.
- With `RandomizeDodgeProfiles` and `RepeatDodgeProfileEntries`, the next one is drawn by weight from the list of those without a
  cooldown, or from all if every one has one. But the game then takes the profile at that place in the list of all, so it may be one with a
  cooldown or without a weight. With two profiles that both have one, the first repeats for good once it came. If only
  those without a weight are left, the bot keeps its profile, and its time begins again.
- With `RandomizeDodgeProfiles` alone, the cooldown does not count, and each profile comes once before any comes again [confirmed: the
  function was run]. It takes the weight of the drawn one away, and gives all of them theirs back when none is left. So the weights only
  decide about the order, and all profiles come equally often. A death changes nothing about which ones are left. The playback does the
  same. A file without the setting has repeats (18 scenarios, C-102), so the weights and the cooldowns count then. In a fixed order, a cooldown does nothing: the game
  looks at the same next profile again and again, and then takes it.
- With a single profile, nothing changes.

The functions of the game started the cooldowns, counted them down and chose in 80,000 changes of 200 bots with two to four profiles, in 3.9.16. All of them follow these rules.

**Conversion.** Aimbeast has no cooldown. AimPort plays 20,000 changes with fixed dice and gives each profile the weight
with which it comes as often as there. A fixed order loses nothing. Profiles that each come once get equal weights, and the
report says that they come by chance in Aimbeast. 79 scenarios have such bots, and the weights in 8 of them are not equal: raspTS Click had
53, 30, 9 and 9%, and has 25% each now.

3 scenarios have one. Bouncesphere Smoothness has two profiles of 10 to 14 s with a cooldown of 10 s, so its bot repeats the first one, "Long Strafes Jumping Left". Until 2026-12-27,
AimPort made an order of the two. It still leaves out that the first 10 to 14 s can have the other one. In loli prediction cancelling, "SL VSS" is the last one and comes less often. In
AMS Avasive Easier, it is the only profile.

**Movement rules, KovaaKs [read in the code]** (`FUN_1411e1a30`, which replaces `CalcVelocity`). On the ground, with `a` as
`Acceleration`, `F` as `Friction`, `B` as the factor for stops, which is always 1 (C-096), `D` as `BrakingDeceleration` and `c` as
`ContinuousGroundFriction`:
- `c` always takes away `c * speed` each second, also while a key is pressed. So the speed ends at `a / c` if that is below
  `MaxSpeed`. This does not need `EnableQuakeMovement`.
- `EnableQuakeMovement` without `ClampVelocityToInputSpeed` does not cut the speed to `MaxSpeed`. Above that, `F * B` and
  `D` brake too, so it ends at `(a - D) / (c + F * B)`, if that is above `MaxSpeed`.
- `JumpSkipsFriction` leaves out the rest of the frame in which the character lands, which nobody sees.

**Conversion.** The neutral scenario and Aimbeast have a highest speed, and an acceleration that stays the same until
then. A speed that ends at `v` by itself with a rate `r` gets there late by the way `v / r`, and one with an
acceleration `A` by
`v * v / 2A`. So `A = v * r / 2`, which is half of `a`, or of `a - D` above `MaxSpeed`. A turn adds
the friction: `F` becomes `F + c / 2` below `MaxSpeed`, and `(c + F * B) / 2` above.

The bots of TRACKHEAD VALORANT REGEN and trackhead practice had 540 cm/s and 1,875 cm/s², and have 493 cm/s and 938 cm/s²
now. In Valorant Fireworks Flick Horizontal - Far, `ClampVelocityToInputSpeed` is on and `a / c` is 2,632 cm/s, so the rules
change nothing there, and the helper of 360 Tracking OW2 has no speed. These two have no reason in the report any more.

**Limits.** Characters that fly, the movement in the air (`MaxAirSpeed`, `ContinuousAirFriction`), `StopSpeed` and
`ScaledGroundAcceleration` are not part of it. No body of a target in the known scenarios has a `ScaledGroundAcceleration`.
`EnableQuakeJump` keeps the speed on slopes in jumps, no known scenario has it, and it is reported as lost. Nothing of
it was tried in the games.

## C-056: Bots that shoot

**KovaaKs [read in the code of 3.9.10, not run].** A bot decides in each frame whether it shoots the weapon in its
hands (`FUN_1411d7ba0`). It does if all of this holds:

- `UseWeapons` is on, and a slot of its weapons has a weight above 0 (`FUN_1411cb410`).
- It has a living target of another team, or of none.
- The angle between its view and the point that it aims at is below `ShootFov`.
- Its time to react and a delay from `MinShootDelay` to `MaxShootDelay` are over since it saw the target.
- The spread of the weapon is small enough for the distance.

Only the function that aims calls that one (`FUN_1411c75c0`), and the tick of the bot (`FUN_1411d9410`) leaves that out
if a flag at +0x42b of the bot is set. That flag is `NoAiming`: the profile has it 0x17 bytes after `UseWeapons`
(`FUN_14132a110`), which is at +0x414 of the bot. So a bot with `NoAiming` **never shoots**, whatever its weapons are.
The style `Simple` turns straight to the target in each frame and has no delay and no limit for angle and spread.
Damage that the player takes costs `ScoreLossPerDamageTaken` even with `InvinciblePlayer` (C-043).

**Aimbeast [read in the bytecode].** With `CanShoot?`, a bot loads `Trainer/Weapons/<Weapon>.weap`. A timer of 60 /
`FireRate` seconds starts when it appears (`AB_M_BOT.txt` L3955-3969) and shoots each time that a line from the head or
the middle of the bot reaches the player. There is no time to react, no way to turn and no range.

- **Hits.** The shot goes to the middle of the player. Its line ends at the direction times 500,000, without the place
  of the bot added (`AB_M_BOT.txt` L859-938). So it is off by about the distance of the bot from the origin of the map
  times the way to the player / 500,000, such as 4 cm for a bot 20 m from the origin and a way of 10 m. With the
  chance `AverageAccuracy` it is at most 10 cm off along each axis, else 150 to 300 cm. `AverageCritRate` is the chance
  that a hit does `HeadDamage`.
- **Damage.** A shot is one bullet whatever `BulletsPerShot` says, and does its damage once (L56-104). An invincible
  player takes none, but is pushed.
- **Projectiles** start with the velocity that leads to the chest of the player, and `Shot By Bot` lets them hurt the
  player, also by their splash (`AB_Projectile`).
- **Pushes.** `GroundKnockback` or `AirKnockback` times 100 is added along the shot, for a player on the ground or in
  the air.
- **Death.** The player starts again at a random spawn point with full health, or the run ends (`OnPlayerDeath`).
  Nothing in a scenario takes points away for damage or for a death.
- `CanShoot?` is off in all 78 installed bots, so no file shows how that plays.

**Conversion.** `kovaaks/src/weapon/gunfire.rs` reads the first weapon that the bot may shoot, and `aimbeast/src/weapon/guns.rs` writes
it into a file of its own. All bullets of a shot become one, and every weapon goes on shooting by itself.

- A bot whose aim profile has no errors (`TrackError`, `FlickError` and `MaxError` are 0) and one with the style
  `Simple` hit always. For others, the chance is not known without a simulation of the whole aim model, so they
  get 35%, the number of every installed Aimbeast bot. The report says that this is a guess.
- `AverageCritRate` is 0, because bots aim at the middle of the player.
- The report names what else is not the same: no time to react, no points for damage, no range, pushes along the shot.

A bot gets no note and no weapon if its shots change nothing: with `NoAiming`, or if they neither hurt the player, nor
cost points, nor push a player who can walk. Three kinds of shots stay lost, and the report says so:

- Bots only shoot at the player in Aimbeast. Shots that hurt other bots are lost (10 files, such as 1w1t Race).
- A bot that aims farther above or below the player than the body reaches (`VerticalAimOffset`) shoots at the ground
  there. An Aimbeast bot cannot aim beside the player (3 Leapstrafes Control, 2 with a Revolverbot).
- A projectile of at most 1 m/s hardly leaves the bot (Pole Centering Dodge). The balloons of C-044 have such shots
  too, but those count as a part of their flight.

**Counts.** The reports of 80 scenarios said that bots do not shoot yet. In 53 of them, all armed bots have `NoAiming`
and never shoot, and in 6 their shots change nothing for an invincible player. Those have no note any more. In 16, the
shots are lost for one of the reasons above. In five scenarios, bots shoot now: Aimbeast Arena, D2 SMG Static Pressure
Tracking, Close Fast Colosseum Robots, Revolving Tracking and its slow version. No other new file changed.

**Limits.** Nothing of this was tried in the game. In "Aimbeast Arena", the only scenario in which shots can kill the
player, the bot turns with a limited speed in KovaaKs, so the player can outrun its aim. In Aimbeast every shot with a
free line hits, about 230 damage a second for a player with 500 health. In D2 SMG Static Pressure Tracking and
Close Fast Colosseum Robots, the player loses points for damage in KovaaKs but none in Aimbeast.

## C-057: Misses that explode at walls

**KovaaKs [read in the code of 3.9.10].** A projectile with `Explosive` explodes at every wall (C-029). The explosion
hurts everybody within `Radius` whom a wall does not cover, also the player who shot, by the damage at that distance
times `SelfDamageMultiplier` (`FUN_14122b330`). The "NeverMiss" scenarios use that: `ExplodesOnContactWithEnemy` is off,
the radius is 100 m, and the damage is far above the health of the player, who has one life (`PlayerMaxLives=1`). So the
first miss ends the run. In e1se Bardpill, four misses do. In VT 1w4ts Novice S5 Diagonal, each miss costs 5 points
(`ScoreLossPerDamageTaken`).

**Aimbeast [read in the bytecode].**

- The splash of a shot of the player only looks for bots (`AB_Projectile`, 4294-5770), so an explosion never hurts the
  player.
- A shot that touches something that lets no projectile through (the tag that `AllowedTags` names) counts as a miss and
  then has its splash (5771-5811). Anything else destroys it first (7158-7258), and only the miss counts. No block of a
  map has the tag [read in the files] (C-028), so nothing explodes at a wall, and the report says so. Launchers from Aimbeast explode at walls
  in KovaaKs, which the report says too. No installed scenario has one.
- Shots without a flight have no splash.
- `EndGameOnMiss?` ends the run once there are `EndGameOnMissCount` misses, and an event takes points away for each
  miss (C-028).

**Conversion** (`kovaaks/src/weapon/backfire.rs`). A miss counts like the explosion that it causes:

- If the player can die once and the explosions kill the player after some misses, that many misses end the run.
- Else, if damage costs points, each miss costs the points for the damage of one explosion.

It only does so for a projectile that explodes at walls and not at bots, with the same damage in the middle and at the
edge, a player who cannot walk, and bots whose places are within `Radius` of the player on average. A player with
`BlockSelfDamage` cannot die that way, but the damage still costs points (`FUN_14120c3a0`).

**Counts.** 14 files have such weapons of the player. In nine, the first miss ends the run now, among them
Controlsphere NeverMiss and SHIM 1wall6targets TE NeverMiss Level 4. In e1se Bardpill the fourth one does, and in VT
1w4ts Novice S5 Diagonal each one costs 5 points. No other new file changed.

**Limits.**

- A miss that no wall stops, or whose wall is farther away than `Radius`, counts too. The report says so.
- The explosion of a miss would also hurt all bots nearby. That stays lost, but does not matter if the first miss ends
  the run.
- In Midair Mix, the rocket explodes near the player who can walk, with less damage at its edge. That stays lost: there is
  nothing in Aimbeast that hurts the player for it.
- The explosion also pushes the player who shot [read in the code of 3.9.16]: by the flat push of the weapon (0x141063300), and by
  its damage to the player × `KnockbackFactor` (`KnockbackFactorAir` in the air) × `DamageKnockbackFactor` of the player (0x141063480). A splash of Aimbeast
  only looks for bots. So the report says that the push is lost, unless the first miss ends the run. Of the installed
  scenarios, only Midair Mix has such a push. In 1w2ts NeverMiss and e1se Bardpill, the factor of the player is 0.
- An explosion that hurts bots counts as one hit, however many they are (0x14108aca0). In
  Aimbeast, each bot that a splash hurts is a hit (`AB_Projectile` 5214, `AB_C_Trainer` 34408). The report says so if hits or misses change the
  score. No installed scenario has that with explosions at bots.
- In 1w2ts NeverMiss, nothing can kill the player, so only the damage to other bots is lost.
- In 1 wall no bitches, bullets without a flight explode, with 0.001 damage to every bot within 100 m. That stays lost
  too. Nothing of this was tried in the game.

## C-058: Details of weapons

What the settings do was read and recorded before; `weapon-details.md` has the evidence.

**Ammunition [recorded].** Every bullet of a shot takes one round in Aimbeast, but a shot of KovaaKs takes
`AmmoPerShot` for all of its bullets. So `AmmoCount` and the bullets that a kill puts back are shots times the bullets
that a shot has in the new file, and a magazine is read back as `AmmoCount` divided by `BulletsPerShot`. An
automatic weapon, whose bullets become one, needs one round for each shot.

**Points of such bullets [read in the code].** KovaaKs counts each bullet of `ShotsPerClick` as a shot and as a hit
(`FUN_14122f580`), and gives `ScorePerHit` and takes `ScoreLossPerMiss` for each (`FUN_141423c70`). So if the bullets
become one, its hit and its miss get the points of all of them, and the report says so. No installed scenario has that.

**Speed of the shooter [read in the code]** (0x14108d9e0, +0x16a0). A projectile starts with its own speed and `InheritOwnerVelocity` times the
speed of whoever shoots it. No setting of Aimbeast does that, so the report says so, for the player and for bots that shoot at them. 52 installed
scenarios have a projectile weapon with it, but the characters with such a weapon can only move in 2 of them, and both times these are bots.

**Bullets of one shot.** With `UsePerBulletSpread`, bullet i flies `PBSi=radius,angle` off the crosshair, which is
radius × sin(angle) up and radius × cos(angle) to the right. If any of them is not at the crosshair, the weapon gets
`EnableRecoil?` and `RecoilType = "PREDICTIVE (Multishot)"` with one point of `RecoilPattern` for each bullet, at
500 × tan(angle) with X to the right and Y up, and `BulletsPerShot = 1`. Automatic weapons shoot all of these bullets
too, so nothing becomes one bullet there.
- The first point is always the crosshair, so the bullets are sorted by their distance from it. If none is in the
  middle, the first one flies there instead of to its place, and the report says so.
- The spread and the random recoil of the weapon still apply, as in KovaaKs.
- Without a bullet off the crosshair, `UsePerBulletSpread` does nothing and has no line in the report.

**Recoil patterns.** With `UsePerShotRecoil`, each shot adds its entry `PSRi=up,right`. `RecoilPattern` then has the
sums of the entries, from (0, 0) on, at 40 units for each degree with X to the right and Y **down**.
- KovaaKs turns the view by `PSRViewRecoilTracking` of the recoil and lets the bullets fly by all of it. Below 0.75 the
  type is `PREDICTIVE (CSGO)` with half of each sum, because there the bullets fly by the turn of the view once more, so
  they hit the same places and the view turns by half of the recoil. From 0.75 on it is `PREDICTIVE`, where both turn
  by all of it. The report says so unless the share is exactly 0.5 or 1.
- `RecoilLoopRangeStart` = `PSRLoopStartIndex` + 2 and `RecoilLoopRangeEnd` = entries + 1.
- `RecoilSpeed` = 0.2 / time, with the time `PSRTimeToPeak`, but at most 0.9 of the time between two shots, because the
  next shot drops what is left of a turn.
- With `PSRAutoReset`, the way back takes the largest recoil / `PSRResetDegreesPerSec`: that of one entry if the view
  is back before the next shot, else that of all entries together. It starts at once in the first case. In the second
  one, it waits until 1.1 of the time between two shots is over, so that it never starts while the button is held.
- `PSRCrouchScale` and `PSRADSScale` become `RecoilScaleCrouch` and `RecoilScaleADS`, and their product
  `RecoilScaleADSCrouch`.
- A weapon with a pattern has no random recoil in Aimbeast. KovaaKs adds both, because each shot draws the random
  recoil without a look at the pattern (`FUN_141237cf0`) [read in the code]. The report has a line if the source has
  both.

**Sights.** Aimbeast's player can always aim down the sights, and the player's own settings decide about the zoom. A
weapon with `CanAimDownSight` gives `ADSMovSpeed` and `ADSCrouchMovSpeed` the factor `ADSMoveFactor`, and
`RecoilScaleADS` the factor `RecoilADSScale`. `SpreadADS` is one factor for standing and moving in Aimbeast, but KovaaKs
has a spread of its own for each (`SpreadSSA`, `SpreadMSA`). So it is the share of the spread while moving, or while
standing without one, and the report says so if that is not right for both. Without such a difference
`CanAimDownSight` has no line.

**No lines for what does nothing.**
- `ADSShoot` without `CanAimDownSight`, and second weapons that neither hurt nor push anybody, such as the "Effect
  Helper" of 13 tracking scenarios, which only shows something.
- Aim assistance that shooting does not start, or that has no strength, speed, angle or direction: it only starts with
  `AAMode=1`. Everything else needs the key for it, which works with nearly every weapon.

**Impossible [read in the code].**
- `Pierces`: Aimbeast's `Fire` follows each bullet with one `LineTraceSingle` and hits what that finds first. No setting
  changes it.
- Projectiles that bounce or home in: a weapon of Aimbeast has the speed, gravity, size and explosion of its
  projectiles and nothing else (`schema.rs`).

**File format.** A list of `Vector2D` is stored as the header of every list of structs and then two 32-bit numbers for
each point, without names. This is how Unreal Engine 4 stores such structs. **[inferred]** No known file has a filled
list of `Vector2D`, so that Aimbeast accepts it was not seen. Its own maps store `Vector` and `Rotator` in lists this
way (aimbeast-sgo-format.md §9.7). If it did not accept one, the 8 scenarios with patterns and the 14 with places
would have a weapon that shoots straight at best.

**Counts.** 11 scenarios have 8 bullets on a ring of 0.5° and 2 in the middle, 2 a ring of 0.7°, 1 a ring of 0.12°. 8
have a recoil pattern. 2 players get slower in the sights (Surge Tags 0.66, Valorant 360 botmap 0.8); that of
Windowmaker cannot walk at all.

**Limits.**
- The pattern of an automatic weapon starts again as soon as the view goes back. In KovaaKs it only does so once the
  button is released. This differs for weapons with more time between two shots than a turn takes, if the player holds
  the button, and the report says so.
- The view goes back in a fixed time instead of at a fixed speed.
- AimPort reads places and patterns back from Aimbeast files, but does not write them for KovaaKs [later]. The report
  says so.

**Tests.** `bullet_places.tsv` and `recoil_patterns.tsv` were recorded from the game's own code. The places that AimPort
reads agree in all 40 rows without aiming and crouching, and the turns in all 16 rows in which a turn ends before the
next shot and the view does not go back in between.

## C-059: Health for a hit or a kill

**KovaaKs.** `HealthRegainedonkill` gives a character health for each kill, and `LifeStealPercent` a share of the damage
of its hits. A hit adds `LifeStealPercent` / 100 of its damage to the health of the shooter, up to the full health, also
if the target is invincible (`FUN_14120c3a0`, `FUN_141212770`) [read in the code]. A kill adds `HealthRegainedonkill` in
the same way (`RegenHealthFromKill`, `0x141210b80`) [read in the code]: it takes the number at +0x7ac of the character,
whose profile begins at +0x610 (`mCharacterProfileNative`), and `HealthRegainedonkill` is read into +0x19c of a profile.

**Aimbeast [read in the code].** Only four things write the player's `Health` in `AB_C_Trainer`: damage takes some of
it, and loading the character, a new run and a new life at a spawn point set all of it. A weapon and a character have no
setting for it, and none of the events of a scenario or a bot changes the player's health. The `Lifesteal Multiplier` of
Aimbeast belongs to its arena mode, which has files of its own. So this is **impossible**, and the report says that the
player gets no health back.

**No line** where it does nothing: for a character that is invincible, for a bot that does not shoot, and for a player
whose health does not go down by itself and whom no bot can hurt, because none shoots or has an ability that shoots or
hits. A player whose own explosions hurt has no line either, because the report already says that this damage is lost.

**Counts.** 9 scenarios have the settings, and only one keeps lines: "Aimbeast Arena", with 500 for a kill and 75% for
the player and a bot that shoots. The player of "eth Triflick Speed" is invincible. In the other 7 (4 "Balanced Strafes",
"Humanoid Strafe Flat", "Close Tappy Strafes Easy" and "Glider GOATED Easy") no bot can hurt the player.

## C-060: The other objects of KovaaKs maps

**What was left out (2026-12-21).** 72 scenarios had objects that AimPort did not know: 5 meshes of brushes that go
around a corner, 27 kinds of props that stop something, and 5 kinds of objects that do nothing. 21 Flow Fix scenarios had
931 brushes with their own mesh that is not flat and has more than 32 corners.

**Shapes [confirmed in the files].** The corners were read from the game's own meshes (`KMC/Brushes/SM_*` and
`KMC/Props/*/SM_*` in its package), with the pivot where the brush or the prop is placed. A brush is measured in
metres, and a prop with the scale 1 is as large as its mesh. That fits the maps: the strut of 32 cm with the scale 41
is a floor of 1,312 cm. Which mesh belongs to which prop is in two tables of the game, `KovaakMapCreatorPropTable` and
`AnimeMapCreatorPropTable`. They have 207 props, and AimPort knows the shape of all of them.

| Object | Built from |
|---|---|
| `Pipe90`, `Pipe180` | 4 straight pieces for each quarter, each from two crossing slabs |
| `Dome` | a dome of the same size with 6 rings of 16 flat pieces (see below). `SM_Dome` is half of a ball around its place, 100% of its height outside and 90% inside **[confirmed in the files]**. Until 2026-12-26 the lid began at 85%, so the player of "REVENGE - LinearClick", who starts at 88.5%, stood in it and only saw a wall |
| `Trim90In`, `Trim90Out` | 3 pieces, each from a slab and a narrower one on it instead of the slope |
| `StairsSpiral` | the pillar and its 22 steps |
| `Column`, `Barrel`, `FrostingSnowman`, `HellSingleDoorFrame`, `AnimeTilesStraight`, `FrostingTreeA` and `B` | a few pillars, balls, slabs or a cone |
| The other 200 props | 1 to 22 boxes in their mesh (`constants/kovaaks/props.json`) |
| `Water` | a box as scenery, 200 cm times its scale around its place |
| `TextLabel` | nothing, because letters without a known size are no shape |
| `SmileyPoint`, `SmilePoint`, `Eye` | nothing: the program of the game does not contain these names, unlike `TextLabel` and `JumpPad`, so they are marks of the program that made the map **[inferred]** |

**Domes in Aimbeast.** Its editor has balls, but no half balls, and nothing round that is hollow except for a tube. So a dome becomes:

- **a ball**, whose lower half is on the other side of the flat side of the dome. That looks and feels the same, unless somebody gets to the
  other half, sees it, or starts inside. AimPort looks for that along straight ways with one turn, like for scenery (C-024). Nearly all of the 310 domes in
  the 85 installed maps that have some are such bumps on a floor or a ceiling.
- **plates** otherwise, one for each flat piece. They follow the round outline.

In AimPort itself, a ball has as many flat sides as two domes: 12 rings of 16. Until 2026-12-27 it had 4 rings of 8, so the hills of "REVENGE - AIRTRACK" looked like pyramids, and
bots touched them up to 1.5 m too late. The games always had round balls, in their own maps and in conversions.

An invisible dome in the same place as a visible one is left out, because everything visible is solid in Aimbeast.

Until 2026-12-27, a dome became 5 upright rings of 16 boxes and a lid, which looked like stacked pillars. The lowest ring was as high as 42% of the dome. A bot
that flies over it in Aimbeast is not held back by anything on its way to the side (C-076), so it got into these steps, and out of the map on their
other side. That happened in 12 of 120 REVENGE scenarios in 3 minutes of the simulation.

**How the boxes were found.** A script outside this repository fills the mesh with up to 44 small cells along its
longest side. It then adds the box that covers the most empty places of the mesh and the least air, again and again. It
stops where another box makes the outlines from three sides hardly more alike. So doors, arches and the gaps of fences
and railings stay open, and the space below a table is free. One box is enough for a floor, and for a prop with full
outlines that has one collision shape in the game.

A `Window` is closed: its material `MI_UV_Windows` and the parent `MM_UV` have no blend mode, so the panes are painted
and nothing is seen through them **[confirmed in the files]**.

**What a prop stops.** The meshes have simple collision shapes, which nearly always fill the same places as the boxes. Only
`TallTree` is different: just its trunk of 4 to 8 cm times its scale stops something. So a solid one is a trunk that is a
wall, and leaves that are scenery.

**`Water` [inferred].** Its mesh `water_cube` goes from -100 to 100 cm. In "REVENGE - 2Click Pressure", that times its
scale is 1,296 x 1,104 cm around the middle of a panel of 1,280 x 1,088 cm. It has no waves in Aimbeast.

**Large meshes that are not flat.** Their triangles are split into parts that share corners. The 931 meshes have
21,625 such parts, 20,065 of them with 10 or 13 corners: the strokes of letters. Each part becomes one box: it lies on the
largest triangle of the part, with a side along that side of a triangle that gives the smallest box. A part with more
than 32 corners (65 of them, the largest with 5,074) is cut into up to 8 slices across its longest direction, with a
box for each. So such a map gets 972 to 1,122 more blocks, less than for a drawing (C-053), and no limit is needed.

**Props that stop nothing.** 122 scenarios have props without `EnableCollision`, of 54 kinds. They get the same shapes, as
scenery: in Aimbeast that is solid, or left out where it would stop shots at the bots (C-024). KovaaKs lets shots pass, so
a prop near the eyes would stop shots at bots that move behind it later. So a prop stays out if the player starts in it or
less than 60 cm away from it. A part of it that is nearer than 5 m, or of which half of the size is more than half of its
distance, needs a flat side that has the player and all places of the bots in front of it, or the prop stays out too. Within
5 m, it may also not hide a bot that is 15 degrees further to the left or right. So nearly everything beside, below, above and
behind the player is built, and also what is behind the bots: 20 "rx" scenarios and "Aimerz+ Week #11 - 1w4ts Clean" have a
`Window` as a dark board 24 to 230 cm behind the targets.

**Counts (2026-12-23).** 45 scenarios changed. 34 lacked props near the player, and 8 still do: "Aimerz+ Week #4 - B180TI",
"Cata IC Pizz Plz LighthawkFPS", "Iron - Tracking Warzone", "Night Lantern", "Surge Tags Training Clicking", "rx 3Dot
Switch", "rx 6Dot Click" and "rx 6Dot Switch". In 9 scenarios, C-024 leaves out blocks that would stop shots, as before.

**Check against the meshes.** Rays from the place of the player through 142 scenarios hit the meshes of the game and the
boxes in the same 99.7% of the view on average, before anything is left out. The worst are "Iron - Tracking Warzone" with 86%
and "Night Lantern" with 93%, where the boxes cover a little more than the leaves, rocks and sandbags.

**`Effect` in Reflex maps.** 397 of the 410 are reflection probes and 7 are skies. They change the light or the sky, and
there is nothing to build.

**Limits.**
- Decoration has no colours, textures and pictures in Aimbeast. The game has image planes, but its editor only shows
  them to verified users, so AimPort does not write them (docs/aimbeast-sgo-format.md, section 9.8).
- Round and sloped things have steps. Most of the slanted ring of an `Arch` and the ends of leaves are missing.
- Aimbeast has nothing that is visible without being solid. So bots and a walking player cannot pass through decoration as
  they do in KovaaKs, and shots that miss end at it.
- Boxes have no round corners and no letters with curves, and a figure of thousands of corners is only 8 boxes.
- `StairsSpiral` is a small `FullClip` brush in 12 scenarios. Each takes 264 invisible boxes, which shots pass in
  Aimbeast like any other invisible wall.
- Round and sloped things have edges. The two slabs of a pipe stick out of it by up to 1.4% of the size of the brush.
- Nothing of it was seen in the game.

## C-061: Single pushes of floating bots at hits

**KovaaKs [read in the files, inferred].** The targets of Reactive Flick, Reactive Clicking Hard and Reactive Flick v3
Micro float and have no speed of their own. Their ability has no duration, takes 20 or 48 health, and works by itself
only with at most half of the health, but also at each hit (`AIDamageReaction`). So the first hit pushes a target
along its keys, and up or down. No gravity and no friction in the air (`AerialFriction` 0) slow it down, so it drifts
evenly. When the ability is ready again after `ChargeTimer`, 0.5 or 0.8 s, the next push takes its last health.

**Aimbeast [read in the code, not tried in the game]** (`AB_M_BOT.txt`). A leap at hits (`LeapOnHit?`, L1944) sets the
speed of the bot 0.2 s after the hit (L620, L2535-2542). That speed would stay for good: nothing in `Disable Bot` (L5605)
or in the code of a spawn (L5475-5530) sets it back, so the next bot with the same body would drift from the start, like
after a knockback (C-005). A blink at hits (C-046) moves the bot evenly for a time and leaves no speed.

**Conversion.** The push becomes a blink at hits that is as fast as the push along the keys and lasts for `ChargeTimer`.
The health that the push takes is taken from the start, so a target still dies at the second hit: in Reactive Flick 20
health and 10 for each hit instead of 40, 10 and 20 for the push.

**Counts.** 21 targets of these 3 scenarios drift now, 5 of them exactly along their keys, and 16 also up or down in
KovaaKs.

**Lost, and in the report.** The part of a push up or down, because a blink is level: most of these targets drift
diagonally. A target that nobody has killed stops after its drift and does not die.

**Not converted, with the old note "abilities are not converted yet".**
- Inclined Static Tracking: its pushes come by a chance while the target is hurt, on top of its own speed of 512 cm/s.
- Flip off Flick Random: 4 pushes at 15,000 to 30,000 cm/s that a hit draws from. No blink draws its speed.
- PulseShot Valorant Adapt: a push at 1,000 cm/s to the player. It is converted since C-087.
- Emotional Damage: a push up of a bot with a jetpack, which never runs out in Aimbeast (C-034).

## C-062: Spawn groups

**KovaaKs [read in the code].** A bot profile has a `SpawnGroup`, 0 by default. If a bot with another one dies, the game
does not bring it back. It looks at all other bots of the same group (`CheckForSpawnGroups`, 0x141204630, called at
0x141205adb): as long as one of them has health left, nothing happens. Once all are dead, each bot of the group comes
back, after a delay that is drawn for each one from the range of the bot that died last (C-102). A group does not choose spawn
points.

**Aimbeast [read in the code, not tried in the game]** (docs/aimbeast-decompiled-gaps.md, section 2.5 and L230-232).
The spawner looks every 0.02 s whether there are fewer bots than `BotNumber`. With `Enable Spawn Bots Threshold?` and
`Spawn Bots Threshold` 0, it goes on only if there is none, and dead bots do not count. With the `SpawningSystem`
`INSTANT` it then adds all missing bots at once, and with `NORMAL` one each 0.02 s until all are there. The groups of the spawn points (`AISpawnPointsGroups`) only say where a
kind of bot appears.

**Conversion.** If the bots of all slots have the same group, those three records make them come back together. They
have no delay then, and the report says so if it was longer than 0.1 s. The threshold counts all bots, so it cannot do
this for some of them: a bot that shares its group with a bot of another slot, while other bots do not, comes back at
once, and the report says so. A group whose bots are never there at the same time does nothing, and is no loss.

**Counts.** 8 scenarios have spawn groups. In Scattershot 45 Pokeball (5 bots), Amare JaguarTS (2) and StrawberryClick
Revosect Entry (6), all bots come back together now. The simulation plays every group since 2026-12-27. In shimtracking, LineClick and TSK - Varied Centering 90 Trio, the
group does nothing. In shimcluster (4 clusters of 4 to 8 balls) and VT Miniphase Valorant, some bots still come back too
early.

## C-063: Aimbeast bots that would appear inside a block

**Aimbeast [read in the code].** `SpawnCollisionHandling` goes to `AdvancedActorTeleport` as the engine's rule for a body
that would appear inside something (docs/porting-open-questions.md, question 4): 1 always spawns, 2 adjusts the place but
always spawns, 3 adjusts it and does not spawn if that does not help, 4 does not spawn. An unknown text is 1. What
collides is the capsule of the bot, not its target, which can hang above it.

**KovaaKs [run].** It has no such rule. It tries a spawn again in the next frame if a trace hits another character (C-027),
but the trace does not ask for walls.

**Conversion.** AimPort knows the map, so it applies the rule itself, once for each spawn point and each bot:
- The capsule of the bot stands on the ground below the point, or has its middle at the point for a bot with
  `SpawnInAir?`. Its size is the one of the bot. A block touches it if it reaches more than 1 cm into it.
- `DO NOT SPAWN` drops the spawn points where a block touches it.
- The two rules that adjust the place move it like the engine does [inferred, from the engine's `FindTeleportSpot`]: the
  shortest ways out of all blocks that touch it are added up, and the bot moves up or down by that, or else sideways, or
  else both, whichever is the first that is free. If none is, one rule drops the point and the other one keeps it as it is.
- A bot whose points would all be dropped keeps them, because KovaaKs needs one, and the report says so.

**Limits.** The distance to a block is exact for upright boxes. Next to an edge of a slanted or round block it can be too
short by a part of the radius. Other bots and the player are no blocks. The random size of a bot counts as its mean. A bot
that only comes into a block later, by falling or by its movement, is not checked in either game.

**Counts.** 20 of the installed scenarios have such a rule. None of their spawn points puts the capsule of a bot into a
block, so their conversions stay as they were, and only the loss in the report is gone.

## C-064: Runs that end at a miss

**Aimbeast [read in the code].** `EndGameOnMiss?` ends the run once the misses reach `EndGameOnMissCount`, cut to a whole
number.

**KovaaKs.** It has no limit for misses, but authors build one. In the 9 installed Nevermiss scenarios, such as VT
Controlsphere Novice S5 NeverMiss, the player has one life (`PlayerMaxLives=1`) and a weapon that shoots very fast
projectiles, which explode at a miss and kill the player [confirmed in the files]:
- An explosive projectile explodes at a wall in any case, but at a bot only with `ExplodesOnContactWithEnemy` (C-029)
  [read in the code].
- The explosion does `DamageAtCenter` to `DamageAtEdge` within `Radius`, times `SelfDamageMultiplier` to the player who
  shot (C-029) [read in the code].
- The run ends when the player has no life left (docs/kovaaks-decompiled.md, section 9.3).

**Conversion.** The weapons that shoot at once get the values of these scenarios: `Type=Projectile` with 1,000,000 cm/s,
`Explosive=true`, `Radius=10000`, `DamageAtCenter=DamageAtEdge=100000`, `SelfDamageMultiplier=10`, no explosion at a bot,
and `ProjectileEnemyHitRadius=1`. A weapon that already shoots projectiles keeps their speed, gravity and size, and gets
the explosion. The player can be hurt and has as many lives as the source has misses, or fewer if it had fewer lives.

**Lost, and in the report.**
- The shots are projectiles, although they need only 0.01 s for 100 m.
- With more than one miss, each miss brings the player back to a spawn point.
- The explosion also hits every bot within 100 m. Whether kills by the last one still count is not checked. If so, the
  score of each run that ends that way is higher by the bots that were alive.
- A shot that hits nothing at all, such as one into an open sky, does not explode [inferred].
- Anything else that kills the player costs one of the lives too.

**Counts.** 3 scenarios: NEVER MISS, SIXSHOT NEVERMISS and SPHERE FRENZY BAZ 10S 1SHOT, all with one miss.

## C-065: Bots that stop after a blink or a change of direction

**Aimbeast [confirmed, 2026-12-28]** (`AB_M_BOT.txt`). The event `FREEZE` sets the speed of a bot to 0 for the time that its power
gives (offsets 27174 to 27348), and then to `MovementSpeed` (17504). Another one within that time starts it anew, because the
wait is a `RetriggerableDelay`. It can come from `ON BLINK`, which fires at the end of each blink (13370 to 13381), and from
`ON DIRECTION CHANGED (L/R)` or `(F/B)`, which fire when the next direction differs from the one before (`Check Next Movement
Changed`, called at 66013). In the air, that needs `ForceMaxAirAcceleration?` (67292). A pause between two ways is a direction as
well (55143), so such a turn fires twice, at the start and at the end of its pause. A bot without `EnableBlink?` never blinks, so
an event from its blinks never comes.

**KovaaKs.** Nothing starts an ability of a bot after another one or at a change of direction [inferred: the change of
direction only starts its own timers again]. A bot can stop again and again by itself (C-049).

**Conversion.** All such events of a bot together become one stop by itself that comes as often on average. The rate is the
sum over the events of `chance * rate of what starts it`. Blinks come once in each mean pause of the bot (C-046), and a
movement profile changes direction twice in each round of its two directions and their pauses. The rates of several
profiles are weighted by the share of the time for which the bot has them. The shortest time between two stops is the
longest stop, and the mean time is `1 / rate`. The length of a stop is the mean of the events, weighted by their rates.
**Limit:** a turn with a pause counts once and not twice. No installed bot with such an event has pauses.

**Lost, and in the report.** The stops come at other moments than the blinks and the turns. Blinks that only hits start
have no rate, so their stops stay lost.

**Counts.** 11 bots in 9 folders of the workshop: GROUND DEMONIC (twice), CONSECUTIVE TRACKING (twice), STRAFE DEMON, BEE NEWCOMER,
AIR 2 CLOSE MAIN, AIR 2 FAR MAIN, AIR 3 MAIN, DECEPTIVE MAIN and DECEPTIVE NEWCOMER. Their stops last 0.2 s at most. DECEIVING
STRAFES (twice) and deceiving strafes 2 have such an event too, but they have no blinks, so nothing is lost there, and the report
says why.

## C-066: Bots whose timer changes their speed

**Aimbeast [read in the code].** The event `SPEED UP/DOWN` sets the speed of a bot to `MovementSpeed` times its power,
drawn anew between both ends each time. It does not build up, and holds until the next event, the end of a stop, or the
next spawn. Crouching and standing up set the speed as well (offsets 102649 to 102805), so only the last one of both counts, and they are never
multiplied.

**KovaaKs [read in the code].** A bot has one highest speed, `MaxSpeed` of its character. Its dodge profiles have none, so
a change of the profile cannot change the speed. A sprint can (C-047), but only again and again for some time.

**Conversion.** A bot with such a timer always has its speed times the mean power, whatever the chance is, because the
speed holds until the next event. A bot with several events that change its speed keeps its own one, and the events stay
lost.

**Lost, and in the report.** The changes themselves, and the first interval, in which the bot has its own speed.

**Counts.** 2 scenarios: AIR BOT SMOOTH RNKD (power 0.95 to 1.2) and thinSausageRasp (0.9 to 1.25).

## C-067: Bots that get another speed at each hit

**Aimbeast [read in the code].** The same event with `ON HIT` draws a new speed at each hit. Nothing limits how often.

**KovaaKs [read in the code].** An ability with `AIDamageReaction` counts the damage of all hits (`FUN_141054270` of 3.9.16). When that reaches
`AIDamageReactionThreshold`, it begins anew at 0, and unless a number by chance is below `AIDamageReactionIgnoreChance`, a timer for the delay starts.
Below the threshold, each hit starts the timer of `AIDamageReactionResetTimer` again, which sets the damage to 0. `AIDamageReactionCooldown` only sets
a flag that nothing near the abilities reads. That holds for dashes and for sprints alike. 11 installed scenarios have bots with such a sprint: LDDH (3), Smoothair
Voltaic (2) and the Raspberry scenarios of MSS, MSSI and VSFSI (6). When the delay is over, the ability only needs a whole charge and the end
of `DelayAfterUse` (0x141054c90 in the installed exe, and `FUN_141054810`). These functions read none of its settings for the air, distances and angles.
What AimPort does with them is in C-047.

**Conversion.** As in C-066: the bot always has its speed times the mean power. All five bots with this event cannot die and
live for 15 s, so a player who tracks them hits them soon, and from then on that is their mean speed.

**Lost, and in the report.** The changes themselves, and the bot's own speed until the first hit.

**Counts.** 2 scenarios: PASU RCT AIR BOT 1 to 4 (mean factor 1.5 to 2.25) and PASU RCT BOT 1 2EZ (1.25).

## C-068: Changes to the sides that also turn a bot ahead or back

**Aimbeast [confirmed, 2026-12-28]** (`AB_M_BOT.txt`, offsets 27572 to 27678 and 100345 to 100800). The event `ON DIRECTION CHANGED
(L/R)` with `SWITCH DIRECTION (F/B)` turns a bot from ahead to back or the other way by a chance, unless it moves in neither.
The time of its way goes on. A movement profile that has weights but no times ahead
and back takes one of them at first and never changes it by itself [inferred: the engine starts no timer for 0 s].

**KovaaKs [read in the code].** The timers for the sides and for ahead and back do not depend on each other.

**Conversion.** Such a profile gets its own times ahead and back. A turn comes after `1 / chance` runs to a side on
average, so both times start at the shortest run and have the mean `mean run / chance`. The bot starts ahead or back at
random.

**Lost, and in the report.** The bot turns ahead or back at other moments than to the sides.

**Counts.** 1 scenario, REACTIVE SHOT, whose bot moves ahead and back again. Before, it only moved to the sides, and the
report did not say so. The bot of CONTROLTRACK XYZ has such an event and times of its own ahead and back, so it keeps these, and the
event stays lost.

## C-069: Points and new bots by a timer, and what stays lost

**Points that a bot loses while it lives.** In 143 DOUBLE SPEED, a bot gives 150 points when it appears (`ON SPAWN`, `POINTS
BONUS`) and takes 2 points each 0.02 s (`TIMER`, `POINTS PENALTY`) for its life of 1.5 s. So a kill after t seconds is worth
150 − 100 t points, and a bot that nobody kills 0 [read in the code].

KovaaKs gives points for damage (`ScorePerDamage`), and with `EnableOverDamage=false` only for the health that the bot has
left [read in the code of 3.9.16] (0x141084a50). Each bullet of a shot is capped alone, by the health before the shot, because the
damage of all of them is taken once every bullet has its hit (0x14108ef50). Projectiles and explosions do their damage first (0x1410786b0, 0x141078a10,
0x14108aca0), so they are capped by the health after it: one that kills gives nothing. So the points below are only given to a weapon with
one bullet and no projectile. 55 installed files with points for damage have the setting off, and 255 do not have it, which means on. None of
the 55 has several bullets, projectiles or explosions.
A bot with a life time already loses its health evenly (C-028), so the health that a kill takes shows how long the bot has
lived. The points for the damage are the bonus divided by the health of the bot. That is only done if every bot that gives
points has both events with the same result, the penalties of a whole life add up to the bonus within 5%, and a hit kills
each bot at once. If not, both events stay lost.

KovaaKs takes health away each 0.1 s, so the points fall in steps of 10 here. The game also shows no bonus when a bot
appears, only the sum at the kill. That a bot which loses its last health by itself gives no points is [inferred] from the
many scenarios with such targets.

**New bots only once few are left.** With `Enable Spawn Bots Threshold?`, Aimbeast waits until at most `Spawn Bots Threshold` bots
are there. That opens a gate (`AI_Spawner_Manager`, 4981 to 5277), which only closes once there are `BotNumber` bots again (5949 to 5970)
[read in the code]. So all missing bots come back, one in each tick of 0.02 s with the `SpawningSystem` `NORMAL`, and at once with
`INSTANT`. With a threshold of 0, that is a spawn group of all bots in KovaaKs (C-062). With a higher one, each bot comes back by itself
there, and the report says so. All 3 scenarios with the switch have a threshold of 0, such as 143 DOUBLE and 143 DOUBLE SPEED. Until 2026-12-28,
AimPort took the threshold for the most bots at a time, so these had one bot instead of two.

**Impossible: time penalties** (PRESSURE BALANCE and PRESSURE BALANCE - 1.25X). The event `TIME PENALTY` takes a second away
for each bot that nobody has killed after 2.99 s. The scenario settings of KovaaKs have a time limit and time that a kill
adds (`TimeRefilledByKill`), but nothing that takes time away [confirmed in the list of its settings].

**Recorded movement** (8 scenarios). A `.tds` file is not one way that a bot follows. The game picks a random place in the
recording, plays 6 steps from there, and then picks another place [run in the interpreter]. A recording of KovaaKs always starts at its
first step. So the bot moves at random with the same distribution of times, as before, until C-089 is built. A bot without any
speed does not move in either game, so nothing is lost there (both PRESSURE scenarios), and the report no longer names it.

## C-070: Players who only glide

**KovaaKs [read in the files, played in a simulation].** The player of Revolving Tracking and of its slow version has no
acceleration, no friction and no jump. It falls down a slope into two rings that are open to each other, and glides in
a figure eight around the two bots. The wall between the rings only stops shots. Each bend of a wall takes away the
part of the speed that leads into the wall. The bots shoot projectiles at the place where the player is, which mostly
explode at the wall behind it, so each one pushes the player forward. A simulation of the circuit gave a mean of 985
cm/s, whatever the first speed was.

**Aimbeast.** The friction is 0 there too. But a hit of a bot pushes the player along the shot (C-056), so here into the
wall. In the same simulation the player has 142 cm/s left after 24 s. The user saw that in the game on 2026-12-21.

**Conversion.** The reader plays the glide with the explosions (`glides.rs`), and takes one round of it after 10 s. Zones
at every metre of that round give the player its mean speed along the way, and 8 degrees to the wall, so that the
player stays at the wall. They become launch pads (C-041). There are none where the round comes near another part of
itself, such as at the crossing, where the player just glides on. The bots do not shoot any more, since their shots
would only slow the player down. The player starts in the ring, 1 m above the zone that is nearest to its spawn point,
and not at the top of the slope.

This only applies if the player cannot do anything else than glide, there is a slope below it, bots that stand still
push it with projectiles that explode, and its way comes back to the same place.

**Checked.** The zones that were written for Revolving Tracking, played with the body of Aimbeast at 60, 144 and 240
frames a second for a minute, keep the player at 872 to 983 cm/s, 965 on average, in the figure eight.

A round takes 6.06 s with these zones, and 6.12 s in the simulation of KovaaKs, so the player goes around the bots equally
fast. The speed itself is 2% lower, because the wider body of Aimbeast glides 19 cm nearer to the bots, on a shorter way.
The push of an explosion was read in the code (`FUN_14122b330`, `FUN_1412038d0`): 45 cm/s away from it at any distance
up to its radius. **[run]** Its level part always has that whole length, straight away from the explosion as seen from above, also if that is higher or
lower: 5,000 random pushes by the game's function in 3.9.10 and as many in 3.9.16. Until 2026-12-27, such a push was too weak.

**Limits.** The speed changes less than in KovaaKs. The
user also fell off the map a few times before this change, probably at the slope at the start [inferred].

## C-071: Bots that do not look at the player

**KovaaKs [read in the code].** The directions of a bot follow the yaw of its own aim (C-012). Only the function that aims
turns that, and the tick of the bot leaves it out with `NoAiming` (C-056). So such a bot looks the way of its spawn
point for its whole life, and strafes along a straight line. Any other bot looks at the player, so it strafes around the
player on an arc.

**It does not know the player either [run]** (3.9.10 and 3.9.16, 3,000 random bots). A bot looks for the player with its eyes, which
`NoAiming` turns off (`FUN_1411d3520`). Without a target, `MinTargetDistance` and `MaxTargetDistance` do not count (`FUN_1411d9b10`): it only
moves ahead and back by its own times, or not at all. The first hit that hurts it gives it the player as its target. 178
installed scenarios have such bots with a distance, and in 21 they visibly move in another way than with the distance from the start.

**It keeps to its team until then [read in the code]** (`FUN_141038ae0` of 3.9.16, `FUN_1411d9410` of 3.9.10). A bot of a team that has no target
takes one of the other characters of its team that are alive, all with the same chance, and `FUN_1410391e0` applies `MinTargetDistance` and
`MaxTargetDistance` to the way between the middles of both, up and down included, from the same frame on. When that one dies, the bot has no target
for one frame, and draws again in the next one. The first hit by an enemy that it survives replaces it with that enemy (`FUN_14102f050`), and a hit that
kills it comes to nothing before that (`14106.c` 8035). In the frame without a target, the game also presses no keys, which AimPort leaves out. A bot that follows a path takes nobody. 63 installed scenarios have such bots with a distance and
others in their team, and 35 of these have a shortest distance above 300 cm or a longest one below 3000 cm. With 100000 for both, as in "1w4t Pasu
Raspberry Master", a bot always goes back while another one lives.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L2458-2460). With `LockRotationOnSpawn?`, each frame turns the bot back to the
rotation of `InitialSpawnTransform`, and its goals to the left, right, ahead and back turn with it. 23 of 78 installed
bots have it. It is the rotation of the spawn block without its roll (`AI_Spawner_Manager`, `GetNextSpawnPoint` 1178-1957).
The behavior tree of each bot has a service that turns it to the player, but with this switch it looks at the goal ahead
of the bot instead (`SetTargetFocus` 730-816).

**Conversion.** `NoAiming` and `LockRotationOnSpawn?` are the same flag of a bot in the neutral scenario, in both
directions. The simulations of turns at walls (C-039) and of zones (C-041) take the direction of the spawn point for
such a bot. If each hit of the player kills it, it loses its distance to the player. Otherwise it keeps it, and in Aimbeast it does that from
the start, which the report says. The distance to others of its team is a value of its own (`Pattern::mate_distance`), and a run of the scenario
plays it (`simulation/src/stage/mates.rs`). A bot of Aimbeast only knows the player, so a conversion leaves it out and says so.

**Why it matters.** 279 KovaaKs scenarios have bots with `NoAiming` that move. Until now, all of them went around the
player. In "KovaaKs Sandbox Intro Scenario", the bot came down the front of the stairs on the right that way, which the
user saw on 2026-12-21, and in KovaaKs it never leaves its line.
A simulation of its strafes over the stairs came down the front in 8 of 32 runs before, and in none now.

**Limits.** Searches for the distance that a bot keeps (C-038) still take the way ahead for the way to the player. A bot that does aim also takes one of
its team until its eyes find an enemy, but how often they look was not read. Neither was whether the player counts for bots of the player's own
team, so AimPort only takes other bots. It leaves the frame without a target its own times instead of no keys. A bot whose slots have different teams keeps
to nobody.

## C-072: Check of how bots move

**What it does.** `cargo test --release -p aimport-tests --test movement -- --ignored bots_move_the_same --nocapture` plays the bots of all
installed KovaaKs scenarios and of their conversions, which it reads back, 24 times for 15 s with the engine for zones
(C-041). It prints a line for each bot: its speed, how often it falls more than 1 m, and how far its places are
apart from those of the conversion. Next to that is how far two sets of runs of the same bot are apart, which is chance.
All 1,888 scenarios take 40 s.

**What it does not play.** Turns at walls, bounces, jetpacks, dashes, pushes, paths, and the player. It takes the readers of
AimPort for both games, so it cannot see a setting that both leave out.

**Found on 2026-12-22.** 335 of 1,167 scenarios with bots that move differed by more than chance, 60 of them with bots that
have nothing of the list above. Two mistakes were behind them, which are fixed: tilted spawn points (C-073) and bots
that block each other (C-074). What is left looks like known limits, but not each of the 60 was looked at: the first direction is
random (C-040), and the distance to the player has other ends (C-038). GliderTrack was a mistake of the check, which
went on after a deadly zone had killed the bots.

**Settings without a line of their own.** 272 settings of bots, characters, dodges and weapons are only part of the sentence about
details in a report. Of those that no section here explains, only `DisableCharacterCollision` changes how many scenarios
play, and 9 scenarios with projectiles have another hitbox for these (`ProjBB...`).

## C-073: Bots that fly along a slope

**KovaaKs [confirmed].** A body takes the whole rotation of its spawn point, with its roll and pitch
(`c018_turned_place.tsv`). A bot with `NoAiming` keeps it (C-071), and with `IsFlyer` and `FlightObeysPitch` it moves along its
own axes, which are those of its view [read: `FUN_14106ce50` of 3.9.16; the "Hewchy's VAI" maps turn the spawn point so that the bot flies as many
degrees off the vertical as their names say]. So the left and right of such a bot can lead up and down.

**Aimbeast.** The movement of a bot to its goals is level, and its flight up and down has times, speeds and weights of its
own. The weights `FlyUpWeight` and `FlyDownWeight` choose the first direction as those of the sides do (C-040).

**Conversion** (`kovaaks/src/movement/tilts.rs`). The one movement of the bot, to the sides or ahead and back, is split into its level part and its
part up and down, with the speed and the acceleration of each. If the bot is faster to one side (`BackSpeedMult`,
`StrafeSpeedMult`), so is its flight in that direction. Both take the times of the movement, and begin in the direction
in which the slope leads. The spawn point is stood upright so that its axes lead along the level part. A
bot whose movement lasts at least a minute always begins the same way.

**One movement.** In KovaaKs, both parts are one movement between left and right. So what stops a part of it, also a floor
or a ceiling, slows the bot down, and it turns around as a whole (C-039). `Pattern::slope` in the neutral scenario says
that the parts belong together, and which of their directions. Until 2026-12-22, it was missing there. The conversion
was right, but the picture of the original in the app only turned the level part around, "Hewchy's VAI 0" stayed at the
ceiling, and the report said that the original waits there.

**Turns by time.** When the time of a direction is over, the level part always takes the opposite one, but the part up and
down only does so with `FlyAvoidRepeatingDodgeDirections` (C-075). Until 2026-12-22, that was missing. A bot that waits for
its first hit has its times run out as well: after 99 s, "Hewchy's VAI 45" pointed up and left instead of down and
left, and after 198 s up and right again. The user saw it start to the top left. Scored runs end after 60 s, but
practice has no end, so a bot can wait that long there.

**Turns at walls** (`aimbeast/src/wall/slopes.rs`). A bot of Aimbeast looks for walls to each side and above by itself, so its parts
turn around at different moments, and the first version of this conversion left its slope at the first wall. What has
to hold: a hit starts both parts at once (C-016), and both turn around in the same frame. So each range is the
distance at which its look hits a wall across the slope, when the bot still has the way that it needs to slow down.
The share of the ranges is 1, because any other one delays only the level turn by 0.05 s (L2850). The bot has the version 1.9,
because the looks of older ones have a fixed end (L8508). The invisible walls at both ends of the slope get larger, so
that both looks hit them. Only characters notice that.

**Played from the written files** (60 s, with even and uneven frames). All bots of the "Hewchy's VAI" maps stay
on their slope from 10 to 170 degrees. "Hewchy's VAI 45" turns around 18.1 m from its start on both sides, as in KovaaKs. The unit
test `bots_stay_on_their_slope` plays the same rules. None of this was seen in the game.

**Limits, and in the report.** At a wall that is not across the slope, only one part turns around, so the bot leaves it.
If the times are random, both parts turn around at different moments. If the first direction is
random, the bot may begin along the opposite slope, unless it is divided as below.

**Several slopes.** All bots of a kind share its speeds, so a bot of Aimbeast has one slope. A bot whose spawn points are
tilted by different angles becomes several kinds, one for each angle of its first direction above or below the level. Each
has the spawn points with this angle, and appears as often as their share of all spawn points, because KovaaKs takes one
of them at random for each spawn. If the first direction is random and both last equally long, every spawn point belongs
to two kinds, one that begins up and one that begins down, with the spawn point turned around for one of them. So the kinds
know their first direction, also if all spawn points have the same tilt. "VT Frogtagon" has spawn points tilted by 20, 40,
60 and 80 degrees to both sides and becomes 8 kinds with names that end with "(slope 20 up)" and so on,
"tamAngleSmoothness" has steps of 5 degrees and becomes 37.

- The angles are rounded to 1 degree. If that needs more than 40 kinds, they are rounded to 2, 5 or 10 degrees, and the
  report says so from 5 on.
- A map with places that are not single points gets at most 2,000 spawn points, which the kinds share. If that leaves a
  place fewer than 8 points, it gets 8, or all that it needs if these are fewer, as long as the map has at most 5,000 then.
  If it has more than 2,000 places, each gets at least one point, also up to 5,000. "Frog House Smooth" has 266 places after
  the division, most of them the same cube of 12 m, and its bots would all begin in the middle of it otherwise.
- A bot is only divided if it is the only target that the scenario has, because Aimbeast chooses the kinds by their
  weights and not in turns. Otherwise it flies level, which the report says.

Until 2026-12-22, all bots of 16 such files flew level: those of "VT Frogtagon", "tamAngleSmoothness" and "REVENGE -
2Click Pressure", "AmareAngleSmoothness", "Multi Angle Smoothness" and "Frog House Smooth". Played by the app with 8 seeds,
the bots of "VT Frogtagon" now spend the same shares of their time at each angle as in KovaaKs, and in their first 0.8 s
they get as far to the sides and up (within 2%). If they live longer, they get about a third farther, because they
leave their slope at the walls of the octagon, which are not across it. "Frog House Smooth" has helpers besides its target,
of which the app shows a random number in the original since then.

## C-074: Bots that block each other

**KovaaKs [read in the code of 3.9.10].** `DisableCharacterCollision` is off unless a scenario says so. It is at +0x231 of the
character profile, so at +0x841 of the character. If it is off, `FUN_141211f50` and `FUN_1412036e0` let the capsule block the
kinds 2 ("Pawn") and 7, and ignore them otherwise. In the engine, two bodies only block each other if both want to, so one
character with the switch passes through all others.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L6757). With `EnableBotCollisions?`, the capsule of a bot blocks others of the kind
"Pawn". 1 of 78 installed bots has it.

**Conversion.** It is on if several bots are there at once, one of them moves, and this one blocks others in KovaaKs. Back to
KovaaKs, `DisableCharacterCollision` is on for every bot without `EnableBotCollisions?`. The app plays such collisions
between bots (`docs/app.md`). The searches of the converter do not, because they play one bot at a time.

## C-075: Up and down in turns

**KovaaKs.** With `AlterateJumpCrouchInput`, a flying bot takes up and down in turns, for a time from
`ToggleUpDownMinTime` to `ToggleUpDownMaxTime` each.

**Aimbeast [run in the interpreter].** When the time is over, `UpdateNextMovementUD` takes the opposite direction only with
`FlyAvoidRepeatingDodgeDirections`. Without it, the weights choose again (`AB_M_BOT.txt` L4213-4231), whatever the last
direction was. With the same weight for both, that is the same direction once more in about every second case, and
with the weights 1 and 0 the bot never turns around by itself. Near a wall it always takes the other direction, with and without the switch.

**Conversion.** Every bot that flies up and down gets the switch, so the weights only count for the first direction, as
those of the sides do (C-040).

**Why it matters.** 268 bots in 190 KovaaKs scenarios fly up and down. In 162 of them, the times end within a minute, and
until 2026-12-22 these bots chose their direction at random each time.

**Limits.** The movement check (C-072) could not see it, because the reader for Aimbeast took both directions in turns
whatever the switch says. It reads the switch since C-077.

## C-076: Floors and ceilings for flying bots

**KovaaKs.** Only left and right change at walls (C-039). A flying bot that reaches a floor or a ceiling is stopped by it,
and stays there until its time up or down is over.

**Aimbeast [run in the interpreter]** (`AB_M_BOT.txt` L3205-3230, L2168-2212, L1990-2010, `Resolve Next Fly Location`). A flight up or down moves the body of
the bot with `K2_SetWorldLocation` and without a sweep, so nothing solid stops it. Only the look for walls does, once in a frame: within `Up Wall
Detection Range` or `Down Wall Detection Range` (50 cm in a bot that says nothing), the bot flies the other way, and it gets no closer to the
surface than 2 cm. That limit holds for all bodies, and only for a surface that the last look has met. So a bot only gets through one if it flies further
than the whole range in a single frame, or if it moves level under a ceiling that comes down faster. `DisableWallDetection?` switches the look off,
and then the bot flies through floors and ceilings. Until 2026-12-27, this said that nothing but the turn stops a bot.

**Sloped surfaces [run in the interpreter].** When a round ceiling has come down to the target, the limit pushes the target down by 2 cm in each frame. That is
120 cm/s with 60 frames per second and 600 with 300. A bot that goes 1620 cm/s to the side under a slope of 20° needs 570, so it gets through that slope with 60 frames, and not
with 300. In a pause between up and down, the limit only holds until the target stays at the same height for one frame. From then on, nothing moves it until the pause is
over, and it gets through at every frame rate.

What moves is only the component that everybody sees and hits: `c_middle_c`, `sphere_c`, `box_c` or `Mesh`, by the type of the bot (offsets 78277,
78658 and 79038). The capsule of the bot, which walks and bumps into things, stays at the height where the bot began. So nothing solid stops the
visible bot when it moves to the side at another height. A round ceiling just comes closer, for which the range and the 2 cm are enough. An edge
that is higher than the way to the floor or the ceiling is around the middle of the bot at once, and then the bot can come out on the other side.

**Older bots** only are too close to a floor or a ceiling if their look, which ends at a fixed point before version 1.9, meets it (offsets 52340, 53268, 53533 and
54398). With the usual 50 cm, that is the same for all but tiny bots.

**One speed for both [read in the code].** With `FlyNormalizeMovementSpeed` and the Fly System `V2 (LMP)`, `Update Movement Speed` (offsets 27 to 1739) sets
the speed on the level to `sqrt(speed² - v²)`, or 0, where `v` is how fast the bot flies up or down now. It does so after each step of the flight
(78559), and a bot that is faster then loses the rest at once. With accelerations by share, `v` is 0 as soon as the bot wants to go neither up nor down. 14 installed
bots have the switch, 12 of them with this Fly System, such as DIAG (450 cm/s, of which 360 up and down leave 270). A run of a scenario plays that by
the rules in `constants/aimbeast/flight.json`. KovaaKs has nothing like it, so a conversion gives the bot the mean of its level speeds over the
times that it flies up, flies down and rests, without its accelerations, and says so. Until 0.1.0-beta.10, these bots had their whole speed on the level.

**Conversion.** A bot that flies up and down always looks for walls. If walls at its sides should not count, their
ranges are 0. Until 2026-12-22, 21 bots in 15 scenarios did not look at all.

**How close the bot gets** (`aimbeast/src/flight/floors.rs`). A bot that turns around still needs a way to slow down, and nothing solid
stops it. With 50 cm, most bots pass through a floor that they reach. Below it there is no floor to look for, so many
never come back. A look is only as long as its range in bots of version 1.9 or later, and older ones look to a fixed
point (L8508). So the converter writes:

- `Down Wall Detection Range` and `Up Wall Detection Range`: the way in which the bot slows down from its speed `v`, which is
  `v² / (2 · deceleration)`, and the way of a frame of 0.1 s, because the game looks once in a frame. Until 2026-12-27, that was one of
  1/60 s, and a single longer frame could let a bot fall out of the map.
  With 60 or 30 frames in a second, the 120 REVENGE scenarios of KovaaKs play the same with both. With 15, the bots of five fly through a floor or a
  ceiling with the way of 1/60 s, and none with that of 0.1 s.

  **Why 0.1 s.** Both games stutter at times, and this does not copy that. The bot of the source turns around by a rule of its own game,
  which a long frame cannot skip. The two ranges only exist because Aimbeast has no such rule, and it looks at them once in a frame. If a single
  frame takes so long that a fast bot passes a range in it, the bot is gone for the rest of its life. So the ranges have room for the longest
  frame that a computer that stutters has now and then, whatever its frame rate is otherwise. That costs little: with 1/30 s, only 2 of 247
  scenarios with flying bots would be different.
- `GameVersion` 1.9.
- A lower speed if the full one does not fit in the room. A bot has to gain its speed and lose it again in the free height
  `h` between floor and ceiling, of which 9/10 count, so `v² / (2 · acceleration) + v² / (2 · deceleration) <= 0.9 · h`. Between
  both ranges, there is still the way of a frame of 0.1 s. Without that, a bot could be close to the ceiling in one frame and to the floor in the
  next one, and the game would let it fly on through the floor, because it only turns a bot around that was not close to anything
  before. 26 of 632 bots are slower than before because of that, by 23% in the median. `h` is the least one of all places
  where the bot appears. Without a floor or a ceiling, the speed stays.

**Pauses between up and down.** In KovaaKs, a flying body that presses no key up or down stops at once, slows down by
`AerialVerticalBreakingFriction` with `UseAerialVerticalFriction`, or by `AerialFriction * 1000` cm/s² with `FlightObeysPitch` (C-100), and
`BrakingDeceleration` is for walking. A flight in Aimbeast has one deceleration for its pauses and for turning around. Until
2026-12-22, that was `BrakingDeceleration` for a bot with a pause. With 0, as in "VT Aether", such a bot never turned around and
flew away. Now it depends on how much of its speed the bot loses in a mean pause:

- Less than half: the pause becomes a part of the time before it, and the bot turns around with the acceleration of its next
  direction, as without a pause. Without any friction, that is the same movement at full speed.
- Half or more: the pause stays, and the deceleration takes away half of the speed as soon as the friction does.
- A bot that has no acceleration in one direction ("VT Smoothbot") keeps `BrakingDeceleration`, because it could not turn around with
  the other values.

**Few pauses.** Until 2026-12-27, each bot that slows down faster than it speeds up had a pause of its own in each turn, so that turns are the same at every
frame rate (C-100). Under a round ceiling, bots went through it in these pauses. Now only those with much stronger brakes have one. In the 120 REVENGE scenarios of KovaaKs, bots went through a
surface in so many of them, in three runs of 60 s [simulated]:

| Frames per second | 0.1.0-beta.9 | with domes as balls (C-060) | and with few pauses |
|---|---|---|---|
| 60 | 15 | 7 | 9 |
| 120 | 21 | 4 | 6 |
| 240 | 16 | 3 | 1 |
| 960 | 14 | 2 | 0 |

These scenarios are also more like the original: 94.4% instead of 93.6%, and 95% instead of 86% for the speed up and down (docs/app.md).

**Checked** with a playback of all 275 bots of the installed KovaaKs scenarios that fly up and down (207 scenarios). It takes the
numbers from the written files, the rule of the game, and the column of the real map in which the bot appears, and plays 8 runs of
60 s each. Before, 150 bots were outside of their room for more than 5% of the time. Now 2 are: "Easy XYZ Strafe" and "cAt
purrTrack Intermediate", whose bots appear inside of a solid. In 3 more, "Hewchy's VAI 5", "10" and "15", the bot gets up to 12 cm into
the floor or the ceiling for a moment. A limit by the time of one way up or down was tried too. It made bots that turn around every
0.02 s far too slow ("VT EddieTS"), so it is not used.

**Limits, and in the report.** The bot turns around before a floor or a ceiling instead of waiting there. One that appears closer to a
floor than its range flies up first. A bot with a lower speed is in the report as well. The playback only knows the column
in which the bot appears, not steps in the floor beside it. A bot that cannot slow down by itself keeps the 50 cm.

**What else changed.** The converter only collects the solids of a map if a bot needs them, which now includes flying ones. In "VT PGT
S5", the search for the wall ranges of 5 bouncing bots (C-042) had run without walls because of that, and now has them.

**How it was found.** `scripts/switch_graph.py` lists for each setting of a bot which other settings have to be on
before it counts. Of the 359 settings that the game loads, the converter does not know 137. Most of them depend on
a switch that is off in new files.

## C-077: Switches of Aimbeast bots that the reader ignored

Found with the list of C-076, in the 38 installed bots of Aimbeast that have these switches.

**Turns at profile changes [confirmed]** (`AB_M_BOT.txt` L6460-6464, L2559, L2256). At each change of the movement profile,
`ChooseOppositeDirectionOnSwapLR?` makes the next direction to the side the opposite one, also if the profile does
not have `AvoidRepeatingDodgeDirections`. The choice of the next direction ends that. `ChooseOppositeDirectionOnSwapFB?` does
the same ahead and back. With `FinishDodgeBeforeSwap?`, the time of the current direction goes on, and its end takes the opposite one if the profile
has changed in the meantime. A forced bot surely does that, and another one with the share of the weight of that direction (62949 to 63676). Without a change, the profile of the
way is still there and draws again. So what counts is for how long the bot keeps this profile, and how long its own ways last, not those of other profiles.

- If the longest time of the profile is no longer than its shortest way, the bot always takes both directions in turns.
- Otherwise, a part of the ways has a change in it. If a way of the time *t* begins at any moment, the profile is still there after it in the part
  ∫ₜ^∞ P(*S* > *u*) d*u* / E[*S*], where *S* is the time for which the bot keeps it. The mean of that over the times of the ways gives how often the bot has to turn around. That
  a way begins at any moment is an approximation, because each way begins where the last one ended.

Until 2026-12-28, only the first case counted, with the longest time of all profiles. "MICROSPHERE V2" changes its profile every 0.6 to 2.4 s, with ways of 0.4 to 0.7 s, and turned 26% too seldom.

**Resting with one profile [run in the interpreter]** (`LoadMovementProfile`, offsets 8450 to 8491). With `FinishDodgeBeforeSwap?`, a change of the
profile chooses no direction. Only the end of the time of the last one does. In a profile without a direction, that time was 0, and the game
never ends a time of 0. So the bot stood still for the rest of its life, also with the profiles that move it. Left and right, and ahead and
back, have times of their own, so each can stop alone. Now a conversion has 0.05 s there if the bot moves that way with another profile.
`resting_profiles.tsv` has both, and a test compares them. This changes 26 conversions of KovaaKs scenarios: in six, a bot
stopped for good (such as "e1se Braking Reflex Flick" and "Vertical Nirvana"), and in the others, it did not move ahead and back
again until it was outside of its distance (such as "LDDH Fixed" and "Flicker Plaza"). **Limit:** a bot that keeps a distance and was
outside of it moves ahead or back for about half of the time while it should rest, because the game leads it to the other end
then (C-038). Pauses do not change that.

**Up and down [confirmed]** (L4213-4231). `FlyAvoidRepeatingDodgeDirections` with `FlyForcedUD?` lets the bot take up and
down in turns, and then a weight of 0 only means that the first direction is the other one. The reader gave such a
direction no time. Without the switch, the bot chooses at random each time, which is in the report now. 1 of the 2
installed bots with such a flight does that.

**Cooldown [confirmed]** (L7959-8024). With `EnableJoinDirectionsBelowCooldown`, a change that would come shortly after another
one comes at once with it, not later. The report says which one it is.

**Dashes [confirmed]** (L567-585). With `Override Movement Dir To Blink Dir?`, a bot goes on in the direction of its dash. KovaaKs has
nothing like that, so it is in the report. 2 bots have it.

**First direction up or down, and waiting flights.** If only one of `FlyUpWeight` and `FlyDownWeight` is above 0, the
bot always begins in that direction. A bot that does not move level can wait for a hit with its flight alone, by the two
events for it (C-028). The reader did not know either, so "Hewchy's VAI 0" began downwards and at once when its
conversion was read again.

**Without a loss.** `EnableLeapWallDetection?` only counts for a bot that leaps, and none of the 5 with it does.
`FlyUpSpeedRandomize?` was read already.

**Limits.** If the profile changes less often than the shortest time of a direction, only some turns are sure, and the
report still calls the directions random. Both installed bots choose the first direction up or down at random.

## C-078: The first direction after a restart

The user saw "Hewchy's VAI 45" start to the top left instead of the top right in some runs, also after C-075.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L2830-2884, L5768-5820, L3059-3064; `AI_Spawner_Manager.txt` L1127-1160). When a wall is within the
range of the look to the right, `RightActionMultiplier` becomes 0 and `LeftActionMultiplier` 1000. The weights of the
directions are multiplied by them. Only the next look without a wall sets them back to 1. A restart does not make new bots, but
takes the old ones again, and `Reset Bot Variables` leaves these two as they are. The first direction is chosen before the
first look. So if the last life of a bot ended close to the wall at its right, the weight of right counts as 0. The one of
left is 0 as well, and then `ForcedLR?` chooses at random: half of these starts go left. It is the same at the left, ahead and
back. Up and down have no such factors.

**How often.** After the first hit, "Hewchy's VAI 45" always takes the same way, so the time of that hit decides where the
run ends. Played from the installed files, 4% of all times are close to the right wall. A run of 60 s ends there if the
first hit comes 0.51 to 0.66 s after its start, which many first hits do [inferred, not measured in the game].

**Conversion** (`aimbeast/src/movement/restarts.rs`). A bot that waits for a hit, has one movement profile and always begins in
the same direction gets a second profile before it. That one has no direction and lasts 0.1 s, and the other one never
ends. The looks of these 0.1 s set the factors back, and the change of the profile then chooses the first direction
(`FinishDodgeBeforeSwap?` is off). The bot stands still until the hit anyway, so nothing else changes. The game's own code gives
right in every case with it. The reader leaves such a first profile out. Of all installed KovaaKs scenarios, 25 bots in
24 of them get it.

**Limits.** A bot that does not wait would stand still for 0.1 s in each life, so it stays as it was. If it looks for walls and
always begins in the same direction, the report says that it may begin in the other one after a life that ended close to a
wall. The same is true for a bot that waits and has several movement profiles.

## C-079: Bots that turn around at their start

The user saw that "Smooth Thin Strafe Always Left" always goes to the right in its conversion, and "… Always Right" always
to the left.

**KovaaKs.** Their bots are called `Thin Left` and `Thin Right`, and begin to their own left or right. Seen from the
player, that is the wrong side for the names of the scenarios. But they have a `BlockedMovementPercent` of 0.5 (C-039)
and appear in the air, where they gain speed slowly. The game takes a slow bot for a blocked one, so they turn around
after 0.125 to 0.2 s [follows from the code of C-039]. Their time for the other side is 1000 s, so they never turn
around again, and the names are right. "Bouncesphere Always Left" shows the same rule from the other side: its bot has
the same 0.5, but a time of 0.01 s for the wrong side, so that this turn is over at once. "TSK - Always Left" only turns
around at touches, and its bot begins in the direction of its name. The game looks every 0.02 s since it has made the bot, whatever
its spawns are [read in the code]. So the first look comes up to 0.02 s after a spawn by chance, and a bot that is fast enough by then
does not turn around. Until 2026-12-26, the converter took the start itself, where every bot is slow.

**Conversion** (`Walker::begins_opposite` in `walls.rs`). For a bot that turns around because it is slow, and always
begins in the same direction, the converter plays the first 2 s in its room, 16 times with this rule and 16 times
without it. If its mean way to the side leads to the opposite side with the rule, the conversion begins in the opposite
direction, and the report says so. A bot that turns around several times before it is fast enough needs this. A
comparison of the times alone chose the wrong side for some of them.

**The short way before the turn** (since beta 4). The user noticed that it was missing in "Centering I Easy" and "Smooth Thin
Strafe Always Left".

Aimbeast **[confirmed]** (`AB_M_BOT.txt` L5516-5549, L4012-4021, L6456-6474, L2550-2565). A bot that swaps its movement
profiles without `RandomizeProfileOnSpawn?` begins each life with the first one, and the time of that begins anew. It is
chosen between the `MovementProfile01SwapTimeMin` and `...Max` of the bot. At the change, a bot without
`FinishDodgeBeforeSwap?` chooses its next directions at once, and with `AvoidRepeatingDodgeDirections` this is the opposite
one, for a new time and after its usual pause. KovaaKs does the same at its early turn.

So such a bot gets two movement profiles, as in C-078 (`aimbeast/src/movement/restarts.rs`). The first one is like its own,
but begins in the direction of the source and lasts as long as the reaction of the source, 0.125 to 0.2 s for the bots above. The
second one never ends. Bots with a random first direction get this too, if they are soon on the other side whichever way
they begin. The scenario has the time as `detour` of the movement profile, and the reader finds it again.

331 of 1,470 scenarios of the workshop have such bots: 131 that began in their later direction before, and 200 with a
random first direction. In 63 of them, played with 4 seeds, the way from the start in the first second is
off by 52 instead of 114 cm on average. 53 are closer and 3 are farther, whose bots turn around by chance or
are pushed at their start. "Smooth Thin Strafe Always Left" and "… Always Right" are at the same places as in KovaaKs in that second.
The bot of "Centering I Easy" goes 110 instead of 60 cm before its turn, because it has more control in the air in Aimbeast.
"TSK - Always Left" has no short way, because its bot only turns around at touches.

**Limits.** A bot with several movement profiles, or one that waits for a hit, still begins in its later direction, and the
report says so. A bot that turns around several times before it is fast enough only does that once. The change also ends the
first way ahead or back, which goes on in KovaaKs. If its direction is known, the bot only begins it after the short
way. The timers of jumps and crouching begin anew at the change, up to 0.2 s later. If the time until the turn
and the own time are about as long, chance decides in KovaaKs, and the conversion always takes the more likely way. Without a
place for the bot in the map, nothing changes.

**Near ties.** The simulated bot counted as slow in its first frame since beta 4, as in the app. For 7 scenarios, that tipped the
choice of C-039 to long own times with a look for walls instead of the times that the bot really has. "VT AngleStrafe
Intermediate" turned around 0.4 instead of 1.1 times per second. The layers and the turns of C-039 correct that: it is
0.9 now, and 1.0 instead of 1.15 for "VT AngleStrafe Advanced". The penalty for changed times (`CLEARLY`) stays.

Of the 350 scenarios that change with both, 134 are closer to their originals and 67 are farther, in turns per second,
width and speed together, as the app plays them. Clearly farther are:

- "Skisphere": its bot mostly circles in one direction, although the simulation finds as many turns as in the original.
- "PTXS Small XXFast" and "PTXS XSmall XFast": 0.9 instead of 0.5 turns per second.
- "VT PGT Advanced S5": 59 instead of 38 degrees wide.
- "TSK - Wavy Tracking" and "TSK - Wavy Tracking Small", whose originals tremble at a wall in the app.

**Counts** (before beta 4). 214 scenarios begin in the opposite direction now. Of 1,943 scenarios, 25 still begin on the other side of the
original with each of 5 seeds, seen after 0.8 s. Most of them only lack the way before the turn, and are on the same side
later. The others have a random first direction, a dash or a teleporter at their start, or a start in a wall.

## C-080: Several lists of bots, and boxes around bots

The user saw that the targets of "143 LINEAR CLICK" are almost always on opposite sides in Aimbeast, but not in the
conversion.

**Order.** The scenario has two targets at a time and a list of 143 that come in order, from far to near and back. A
slot of KovaaKs goes through a list of its own, so the converter writes two lists, with every second target in each. The
reader took several lists for a random choice. Now lists of the same length become one list again: the first bot of
each, then the second of each, and so on. This is only the same as long as the bots of all slots live equally long, and
the report says so. Lists that choose at random or have different lengths still count as a random choice.

**Rotations of KovaaKs [confirmed in the code of 3.9.16]** (`FUN_14102ad60`, which runs at each spawn, with the rotation of the slot at
bot+0x488). Each slot has its own state.

| `Randomized` | `AllowRepeatEntries` | Next bot |
|---|---|---|
| false | no effect | the next entry of `ProfileNames`, from the first one on (`FUN_141032a70`). The weights are never read |
| true | true | any entry by its weight (`FUN_1410a63e0`) |
| true | false | an entry by its weight among those that are left in the round. Its weight becomes 0 in a copy of the list (bot+0x4e0), and the copy is filled again once nothing is left |

So without repeats, each entry comes exactly once in a round, also one with a small weight, which only tends to come later. The same
bot can only come twice in a row at the end of a round, or if the list has it twice. Both values are true in a new
rotation (`FUN_140d083e0`). Which value a file without them gets was not read. No installed file lacks `Randomized`.

**Rounds of Aimbeast [read in the code]** (`AI_Spawner_Manager`, offsets 1510 to 3080 and 3765 to 3829). `CycleBotProfiles?` comes before
`SpawnInOrderBots?`. It draws any bot of the list that is left, each one alike, and takes it out once it has appeared. An empty list is
filled again with `RESET CYCLE`, and ends the run with `END SESSION`. There is one list for all bots of a scenario.

**Conversion.** The neutral scenario has `Rounds` besides the random choice and the turns. A rotation without repeats in all slots becomes
`CycleBotProfiles?`, and the other way around. That is the same rule for one slot with equal weights. The report says if weights
only change the order in a round, or if several slots share one round in Aimbeast. Before, AimPort drew each bot by its weight: in "VT
PatStrafe Advanced", 2 of 12 bots with the weight 0.3 came in 2.8% of the spawns each instead of 1 of 12. 14 installed scenarios of KovaaKs
have such rotations, among them "VT Popcorn Advanced S5", and 4 of Aimbeast have rounds. "REVENGE - BounceTrack Newcomer" has turns with
weights that differ, which AimPort took for a random choice. Four versions of "EvoClick Revosect" have such turns too, but in slots
beside those of a bot, so they stay a random choice, now of equal weights.

**Limits, and in the report.** A rotation without repeats beside other bots is a random choice of equal weights. No installed
scenario has one. With `Cycle Bot Profiles Only with Events?` and events, a spawn never chooses the next bot, only the
event `CYCLE BOTS` does (offsets 1553 to 1620). "143 LINEAR CLICK" has that, with a step each 0.32 s. In AimPort, each spawn takes the next bot.

**Boxes.** `SpawnOverlapProtectionShape` 1 blocks all points in a box around a bot, here 10,000 cm deep and 250 cm to
the sides, up and down. The points of the scenario are 400 cm wide and 350 cm high, so the next target is on the other
side of the one that is still there, or above or below it, at each depth. KovaaKs only has a radius around a body
(`BlockedSpawnRadius`), so the converter takes the narrowest side of the box. At the same depth that is nearly the same
rule. At another depth it blocks nothing. The neutral scenario has the box besides the radius (`free_box`), and the app
uses it for the original.

## C-081: Bots that change between two speeds

The user found "33 - Smooth Thin Strafe Always Left s2ena order" wrong. There were two reasons, this one and C-082. Its
bot moves at 480 cm/s for 10 s, then at 960 cm/s for 10 s, and so on. The conversion always moved at 720 cm/s.

**KovaaKs.** The bot holds its keys for jumping and for crouching in turns (`AlterateJumpCrouchInput`, C-022), each for
`ToggleUpDownMinTime` to `ToggleUpDownMaxTime`. It cannot jump, and crouching only changes its speed.

**Aimbeast [confirmed, 2026-12-28]** (`AB_M_BOT.txt`, offsets 88727, 95747 and 26898 to 27150). Crouching there has a chance and no
fixed times. But the timer of an event starts anew after each event, also after one that its chance prevented, and `SPEED UP/DOWN` sets the speed to `MovementSpeed` times its power until the next one (C-066).

**Conversion.** Two events: one sets the other speed after each time T, and one sets the own speed after each 2 T + 0.05
s. At T only the first one comes. At 2 T both come, and the own speed wins because it comes later. A timer loses up to a
frame each time that it starts anew, and the first one starts twice as often. The 0.05 s make up for that down to 60
frames per second. The Aimbeast reader takes such a pair for the same change of speed.

**Limits.** This needs a bot with one movement profile that crouches in turns without pauses, always for the same time
of at least 1 s, that does not get lower, does not fly by itself, does not wait for a hit and does not stop by a timer.
All others keep the mean speed. The own speed comes back 0.05 s later in each round, which the report says.

**Counts.** 3 scenarios: the one above, Bipolar Centering 360 and Bipolar Centering 360 Easy. 4 others with lost
crouching stay as they are.

## C-082: Spawn points without a team

**KovaaKs [read in the code of 3.9.10 and 3.9.16].** `FUN_1412bfe00` (`FUN_14111ab10` in 3.9.16) lets a character use a spawn point if the
number of its team and the `TeamMask` of the point have a bit in common, or if the character has team 0. The number itself is the
mask, so team 3 uses the points of the teams 1 and 2, and only team 4 has the next bit for itself. No installed scenario has a team above 2. So nobody with a team appears at a point with the mask
0. The reader took such a point for one that all use. In "33 - Smooth Thin Strafe Always Left s2ena order", the only one
is 27 m above the player. The bot often appeared there, fell down next to the player, and stayed there.

**Bots without a point [run].** The game looks for a point again in each frame, and such a bot never appears (55 of 55 runs). The rules for the team and for
`PermittedCharacterProfiles` are the same as ours in 65,536 and 3,000 cases, in 3.9.10 and 3.9.16. In the "ClickTrack" scenarios for 2 and 3 targets, that is on purpose:
they have 6 slots for bots, but points for only 2 or 3 of them.

**Reader.** A point with the mask 0 is only for characters of team 0. A slot whose bots have no point is left out, with a line in the report
(`read/absent.rs`, 17 scenarios). Until 2026-12-27, these bots took the points of others. They still do if no bot of the scenario has a point (2 scenarios),
and then those of the player if there are no others. A player without a point takes any.

**Limits.** By the code, a character of team 0 can also appear at the points of the player. The converter leaves them out,
because the player blocks the one at the own place.

**Counts.** 42 of 1,888 scenarios have such a point. In 19 of them, a bot with a team used it, mostly in Spherical and
Bipolar Centering.

## C-083: Slopes that can be walked up

**KovaaKs [read in the code of 3.9.10].** The movement component has the walkable floor of the engine, whose constructor
(`FUN_142c97550`) sets it to a height of 0.71 for each step of length 1, which is an angle of 44.765 degrees. Only the two
functions for blueprints change it (`FUN_142cb2490`, `FUN_142cb24d0`), and nothing in the program calls these. No other
code writes a fitting pair of an angle and a height to their places. No blueprint of the game names them either, and no
profile has such a setting. So every player and every bot walks up slopes of up to 44.765 degrees, and none that are
steeper.

**Aimbeast [confirmed].** `MaxWalkableFloorAngle` of a bot and `MaxWalkableAngle` of a character are that angle, 40
in new files, which is what the converter wrote until 2026-12-22.

**Conversion.** The angle is part of the neutral scenario (`Movement::steepest_slope`). KovaaKs has no setting for it,
so the report says that others can walk up a slope than before if the map has one between both angles and somebody walks
there.

**In the app.** A body slides down a floor that is too steep for it, without friction, and cannot go up there (`docs/app.md`).
The judge (C-084) plays with the same code. The search before it does not know the angle: a body goes up a slope there if
each piece of the way is no higher than its highest step. This changed 17 of the about 13,900 files that the installed
scenarios become, of about 11 scenarios such as "Curvesphere" and "VT ArcStrafe Advanced" (2026-12-24).

**Limits.** Nothing of it was tried in the game.

**Counts.** Of the maps of 1,888 scenarios, 299 have slopes of up to 40 degrees, 266 have steeper ones than 44.765 degrees,
and 24 have some in between, not counting balls, cones and cylinders. Most of these are tiny. Large ones that
somebody can walk on are in "Movement Clicking Bounce", "Switching Humanoid" and "Houston Outlaws - Click and Survive".

## C-084: The last choices are played as in the app

After C-079, six scenarios turned around too rarely or too often, although the simulation of C-039 found about as many
turns as in the original: "Skisphere", "PTXS Small XXFast", "PTXS XSmall XFast", "VT PGT Advanced S5", "TSK - Wavy
Tracking" and "TSK - Wavy Tracking Small".

**Why.** That simulation is simple, so that it can play many choices, and it was wrong about these rooms:

- A bot began ahead or back at random, also if it always begins ahead (C-040). In half of the runs, the bots of PTXS
  and TSK pressed against the far wall instead of the near one. They are slow there and turn around twice as often, so times
  that are too short seemed right. Now the first direction ahead or back is that of the bot.
- The floor is the one below the start of the bot, for the whole run. The bot of "Skisphere" appears above the rim of a
  bowl and slides down 13 m, to where the walls are others. The floor of "VT PGT Advanced S5" is slanted.
- Several choices were nearly equal there, and very different for the player. With a range of 57.5 cm, the bot of
  "Skisphere" circles in one direction for good, because it reaches each end of the bowl with the same speed along the
  wall. With 60 cm, it does not.

**Conversion** (`core/simulation/src/judge.rs`). The four best choices of the simulation are played again by the code that plays
bots in the app (`docs/app.md`), with all floors, ledges, slopes and first directions of the map: 8 runs of 24 s, with other
seeds than those of the app. Three numbers count, all as the player sees them: turns to the side per second, the spread of
the angle to the side, and its mean speed. The gap to the original is the sum of the differences of their logarithms. Other
times or a stronger control in the air cost 0.1 each. The first choice of the simulation stays, unless the gap of
another one is smaller by at least 0.2 (`OVERRULED`). Of 187 scenarios in which the smallest gap alone chose something else, 31
became better and 33 worse. With the 0.2, it was 16 and 11.

**The distance to the player (2026-12-23).** The judge and the app played new bots with the rule of KovaaKs for distances
(C-038), not with the one of Aimbeast. This mattered most for fast bots with little control in the air: a target of VT
Popcorn Advanced S5 Speed seemed to come 7 m closer to the player than in the original, and it is 4 m. Now both use the rule of
Aimbeast that is compared with its code (`core/physics/src/distances/crossing.rs`), and the judge knows the ends and pauses that the new
bot gets. The gap of the 40 bots of VT Popcorn is 0.138 in 24 runs. It was 0.146 with the judge before, and 0.141 before
C-045 judged pushed bots, so nothing is left of what looked like a side effect of that. By chance it is 0.038.

82 installed scenarios change with this. The mean gap of their 166 bots goes from 0.49 to 0.43. 29 bots are clearly closer
in it and 17 clearly farther. The most are "Smooth Vertical Tracking" (3.81 to 0.95) and two "Leapstrafes Control Phantasy"
(2.8 and 2.5 to 0.4). Among the 17 are bots of Popcorn Voltaic and Popcorn Goated, which circle around the player, so that their
gap differs by up to 0.5 by chance. Three times as many runs of the judge did not help them (all 66 bots of Popcorn: 0.337
before, 0.340 now, 0.336 with more runs).

**Heights count too (2026-12-24).** Until then, the judge and the app measured the distance to the player along the floor.
Both games measure it with the heights (C-038). That matters for bots that jump or fly near the player, and changes 148 of
about 13,900 new files, such as those of Popcorn and Air Angelic. The search before the judge (`core/physics/src/distances.rs`) still
measures along the floor.

**Counts.** All six are close to their originals again, as the app plays them. Of 362 installed scenarios that change with this
and with C-040, 75 are clearly closer in the three numbers and 39 clearly farther. The farthest were both "Leapstrafes Control
Phantasy", "Pasu Palace Easy", "Pole Centering Dodge" and "mccoyfrozentrack". The first three have other ends of
their distance or other bots that push them, which the judge did not know then.

**Limits.** Only the four best choices are played, so a good one that the simulation puts further back is not found. Each
movement profile is judged alone, with the first direction that the bot has in KovaaKs, also if C-079 turns it around. Bots that others push are judged since 2026-12-23 (C-045). Bots that wait for a hit are judged as if they had been hit. The original is what the
app plays, which was never compared with the running game.

## C-085: One speed for bots that are faster in one direction

An Aimbeast bot has one speed (C-008), so it gets the mean of those in the directions that it takes, by how long it does.
Until 2026-12-23, that counted ahead and back by their mean times alone. But a target that dies soon mostly shows its first
direction. The one of "REVENGE - 2Click Pressure" moves ahead at 500 cm/s for 2.3 s, and then back at 1000 cm/s. One shot kills
it, and it dies by itself after 3 s, because it loses 3.495 of its 10.485 health per second. It had 750 cm/s.

**Measured in KovaaKs.** The damage of each kill in the statistics tells how old that bot was. In 10 runs of both versions with
1,663 kills, they lived for 1.2 to 1.6 s on average, and 4 of them for more than 2.3 s. With those that died by themselves, their
mean speed was 501 to 506 cm/s. If nobody shoots, it is 617.

**Conversion** (`Pattern::shares_in_life`). If the first direction ahead or back is known (C-040), the mean only counts the
expected life of the bot, in which it takes both directions in turns with their mean times. A bot that the player cannot
kill lives as long as the run. Any other one lives until the player has aimed at it for 1 real second (`AIMING`), which is longer in a
faster game, and enough shots have hit it, or until it dies by itself.

**Counts.** 168 installed scenarios have bots that can move ahead and back and are faster or slower back. 9 of them get another
speed. Both "REVENGE - 2Click Pressure" now have 500 cm/s, and the others change by at most 0.1%, because their bots live much
longer than they move in one direction.

**Limits.** The second is a guess. If there are several targets at once, some live longer. Zones that kill a bot do not
count, and neither do its reactions to hits. A bot whose first direction is random keeps the mean of both.

## C-086: Targets that shrink and grow with the player (put off)

Not built. The user put it off on 2026-12-23, because Aimbeast has no setting for it. This is what is known, and an idea for later.

**KovaaKs [fits own runs].** With `IsTargetSizeActive`, all targets have a factor for their size. It starts at
`TargetSizeBaseMultiplier`. Each `AdjustmentInterval`, the game compares the performance of the whole run so far with
`PerformanceTarget`. If it is better, `AdjustmentRate` is taken from the factor, and if it is worse, added, within
`MinTargetSizeMultiplier` and `MaxTargetSizeMultiplier`. The performance is the accuracy, the part of the damage that hit, or
kills per second (`PerformanceMetricType`). `IsTimeDilationActive` does the opposite with the speed of the targets. The
statistics of a run have the mean factor. In 34 runs of "Avasive DomiSphere Slow Adapt" it is 0.76, and the rule gives 0.755. In
3 of "Controlsphere Avasive Adapt" it is 0.649, and the rule gives 0.648. In the few runs with kills per second, the steps seem to be up to
1.5 times larger if the player is much better than the target. Why is not known.

**The score [read in the code]** (0x141297d80 of 3.9.16; docs/kovaaks-decompiled.md). At the end, it is
divided by the factor for the size and multiplied by the one for the speed, if these are on. Aimbeast has nothing for a factor that
only the run decides, so the report says that it is lost. All 8 installed scenarios start with a factor of 1, so there is no fixed one to
convert.

**Aimbeast [read in the code, not tried in the game]** (`AI_Spawner_Manager`). Nothing changes the size of a living target. But a
target gets its profile when it appears, and with `Cycle Bot Profiles Only with Events?` only events choose the next one from the
list of bots: `CYCLE BOTS` goes one place `FORWARD` or `BACK`, and from one end of the list to the other.

**Idea.**
- A target performance of 0 is always reached, so the targets shrink in the same way in each run (3 scenarios). All of them could
  have the mean size of a run.
- With kills per second, the list of bots could be a ring of all sizes, one `AdjustmentRate` apart. It starts at the first size,
  gets smaller to the smallest one, goes on with the largest one, and gets smaller again up to the start. Each kill goes one place
  forward, and a timer goes one back after the time that a kill may take. So the size stays the same if the player is just as
  good as the target. If several bots take turns, each size has all of them. A kill then goes to the next bot, and
  the timer goes back by a whole size after as many kills as there are bots.
- The smallest and the largest size are in the list often enough that a player with 1.5 times the wanted kills, or half of
  them, never jumps from one to the other.

**What the idea cannot do.** The size would follow how many kills the player is ahead of the target, and not only whether there are
more. It would change when a target appears, and not while it lives. If the performance is an accuracy above 0 or a part of the
damage, or if the speed changes, nothing could adapt (4BK - AD Strafing Mixed Adapt, Smooth Horizontal Tracking Adapt and
PulseShot Valorant Adapt).

## C-087: Second weapons, recordings and the last pushes

**Second weapons.** A KovaaKs weapon can name another one that shoots with it (`AlsoShoot`), or in the sights (`ADSShoot`). An
Aimbeast character has a single weapon, so there are three cases that become one:
- *Both shoot straight at once* (1w1ts flick pressure Test). If both hit at once with one bullet and without spread, explosion or loss of
  damage, their damage and pushes are added. A shot then counts as one hit, not two.
- *Only the weapon in the sights does something* (Reflex Flick - Windowmaker). If the projectiles of the first one vanish
  within 1 m, the player gets the weapon for the sights, and does not have to aim down the sights for it.
- *The weapon in the sights does the same* (Multi-FOV Warmup). With the same damage, bullets and pushes, and up to a fifth more
  or fewer shots, nothing is lost.

**The game [read in 3.9.16].** Each shot shoots every weapon of `AlsoShoot` in the same call, whatever its own `TimeBetweenShots` is
(0x141091260). `ADSShoot` is a single name. In the sights, the weapon becomes that one as a whole, also with the `AlsoShoot` of that one
instead of its own (0x141090980, 0x141094140), and without such a weapon it stays as it is. So one that does no damage counts as lost too. None of 2,044 installed files has a second
weapon with damage that has a longer pause than the first.

Any other second weapon that hurts or pushes is still lost, and in the report. Of the installed scenarios, only Multi-FOV Warmup has
one, for weapons that the player would have to choose first.

**Recorded movement** [read in the code]. The recordings are in a `.bin` next to the scenario, and all nine installed scenarios
that use one have it (`kovaaks-decompiled.md` §10).
- `stop strafe` (Plaza Palace Easy, Easy Bot 3, Easy Bot 5 Only and copies, 6 scenarios): the bot stands still while the profile
  lasts. A recording that never presses a direction becomes a movement profile without directions, which lasts as long as
  before. This only holds with `OverrideMovement` and the mode `Input`, and if the recording lasts as long as the profile or
  starts again. It presses the second ability at its start, which these bots do not have. If a bot with such a profile has
  an ability, the recording counts as one of the others. Without the `.bin`, the report says that the recording is missing.

  Aimbeast's own code does stop such a bot **[run in the interpreter]**: Palace 3 of Plaza Palace Easy stands still for 0.2 s after
  each of its long strafes, 13.7% of 40 s. The times of KovaaKs give 13.3%. Until 2026-12-24, it went ahead or back meanwhile.

- `What the!` (AAAA TrackStop) moves the bot from the moment it appears, because the character of the bot has it as
  `PlaybackOnSpawn`. It takes the place of all movement profiles, so it also moves a bot with `NoDodging`. It has 17 seconds of keys with
  111 changes, and becomes a `.tds` like that of a player (C-094): Aimbeast plays 6 directions in a row from a random place, then 6 from
  another one, so the strafes last as long as before, but come in another order. The view, the jumps and the crouching of the recording
  are left out, and the report says both. Until 2026-12-26, this bot stood still. `AvasiveStrafes` (both Revolving Avasive Easier) moves
  the player (C-094).

A recording of Aimbeast with 7 entries always plays the same 6 steps, and a bot can have 10 movement profiles in order. So about 60 steps
could be repeated exactly [read in the code, not tried]. No recording with directions in a movement profile is installed. The report says
that such a one is not converted, and the bot keeps its own times.

**Pushes that stay lost** (C-061). The dash in Flip off Flick Random lasts 0 s, and its character has a highest speed of almost 0 in
the air. How far that moves it is not known. The pushes in Inclined Static Tracking come by a chance while a target is hurt, and no
setting of Aimbeast does that.

**Targets that fly at the player and stay there** (PulseShot Valorant Adapt). The limit of 2 degrees in C-061 is the angle
between the view of the target and the player. The target aims at the player, so it flies off right away, like in C-044. A bot that has
nothing that kills it stays where it touches the player. In Aimbeast, it grows in its place like the others and then keeps its last size,
and its melee hits are lost. Until C-098, PulseShot Valorant Adapt was converted like that too, but a teleporter in front of the player
takes its targets to a zone that kills them.

## C-088: Looks of guns

**KovaaKs.** A weapon names its gun (`WeaponModel`), its skin, its animation and its effects. Of 1,643 weapons of players in the
installed scenarios, 1,261 have the `Heavy Surge Rifle` of every new weapon, 170 the `KovaaKs Rifle` and 82 none (`Blank`).

**Aimbeast [read in the code]** (`AB_C_Trainer.txt`). There are two guns, `SMG` and `PISTOL` (`LoadWeapon`). The settings of the player
choose one of them for each of the categories automatic, semi automatic and burst (`Weapon Model Auto`, L3669-3671), and can hide
it (`HideWeapon?`, L3668). A `.weap` file has nothing about the gun. So no scenario can choose or hide a gun, and none is converted, in either
direction. This is a limit of Aimbeast. Skins, muzzle flashes and sounds have no setting there either.

**Projectiles.** A weapon only decides whether its projectiles leave a trail (`ProjectileShowTrails?`). They do so in Aimbeast if they have
one in KovaaKs (`ParticleProjectileTrail`, or `ProjectileTrail` in older files). 16 converted weapons have none there, but had one in
Aimbeast before. Rockets become balls, because the only shape in Aimbeast's files is `BALL`. From Aimbeast to KovaaKs,
projectiles have no trail, because the names of the trails in KovaaKs are not known.

## C-089: Recorded movement of Aimbeast in KovaaKs

**Aimbeast [run in the interpreter]** (C-069). A bot plays 6 steps from a random place of its recording, then 6 from another
one, and so on. A step is a direction and how long it lasts. The place can be the first step, which also lasts its whole time, and
the last step of all is never played. The setting `Array Chunk Max Lenght` is 5, but the game plays the step at that end too (`UpdateMovementTDS`,
offsets 82995 to 83311 and 10457). `recorded_steps.tsv` has 19 recordings, and a test compares them. Until 0.1.0-beta.9, AimPort took 5 steps and never the first one.

**Only if the user wants it.** Recordings are the last resort. A setting that both games have comes first, then random movement that
comes close, and recordings only if neither is enough. So a conversion has the random movement of C-069, one file, and bots that turn
around at walls, unless the option "Use recordings" is on (`--recordings` in the program). The report of a bot that the option brings
closer says so. All of the following is about conversions with this option.

**KovaaKs [read in the code]** (`kovaaks-decompiled.md` §10). A recording always starts at its first step. But a bot can
have several movement profiles, each with a recording of its own, and changes between them at random.

**Conversion.** The 6 steps from a place where Aimbeast can start are a part. One or more parts in a row become a piece: a recording in
the `.bin` next to the `.sce`, and a movement profile of its own that lasts just as long. When a piece is over, the bot takes any of
them again, with the same chance for each. With one part in each piece, that is exactly what Aimbeast does.

| Setting | Value |
|---|---|
| `PlaybackMode` | `Input` |
| `OverrideMovement` | true; the view, the weapons and the abilities stay with the bot |
| `MinProfileChangeTime`, `MaxProfileChangeTime` | both the length of the piece |
| `LoopUponCompletion` | false; the last direction is held a little longer than the profile lasts, so that no gap can show |
| `RandomizeDodgeProfiles`, `RepeatDodgeProfileEntries` | true, so that each choice is free of those before |

The 26 installed recordings have 52 to 849 such places, with parts of 0.2 to 15 seconds. The code has no limit for the number of
profiles where it loads and chooses them [read in the code], and AimPort sets none either. No installed scenario has more than
24 for a bot, so what else in the game happens with so many is not known.

**Several recordings.** Aimbeast changes between them after a fixed time and starts a new part then. A piece is then what the bot
does until that change, or during one round of all recordings if they come in order. The parts after the first one
are chosen at random when the scenario is converted. The choice depends on nothing but
the files of the scenario, so it always becomes the same one. The weight of a piece keeps the share of time of its recording.

**Bots that fly up and down.** Going up and down in turns never asks whether a recording plays (`FUN_1411c98e0`), so these bots
keep doing it [read in the code]. But each change to another profile turns them around and starts the time up or down anew (C-023).
With pieces of a few seconds, that would happen far too often. So a piece of such a bot goes on with further parts, chosen like
those after a change, until it lasts at least 10 times the mean time up or down. The bots of PASU TRACK EVO and SUMO AIR TS need this.

**Number of pieces.** The places are shuffled and dealt out like cards, over all parts of all pieces. There are as many pieces as it
takes until each place was used, so no part of a recording is missing, and all are used about equally often. Only the recordings
decide that number, and AimPort has no limit for it. A bot with one recording that does not fly has one piece for each place. The
pieces of a flying bot are long and use many places each, so it has fewer: 63 or 96 in PASU TRACK EVO, and 51 in SUMO AIR TS.

**Bots that keep a distance.** A recording ignores the distance of its profile, so such a bot could leave it and not come back until
the next piece. These bots keep the random movement of C-069 for now: CLOSE LONG STRAFES - S 15S and GROUND PLAZA.
In Aimbeast, such a bot follows its recording only until it was outside of its distance once. From then on, it moves from one end to
the other like a bot without a recording (C-038), but without pauses, and its recording only leads it to the sides [run in the
interpreter]. `EnvironmentCheck` notes at which end the bot was last, never clears that inside of the distance, and
`AdjustMovementTDS` turns the way ahead or back to the other end after each look. `taped_distances.tsv` has 40 recordings with and
without a distance, and a test compares them. Until 0.1.0-beta.9, the simulation only pushed such a bot back at the ends.

**When recordings are closer [simulated, 2026-12-24].** 35 scenarios of the Steam Workshop with recorded movement were played for 4
runs of a minute: how many degrees their bots move to the sides in a second, and how far around their middle, as the player sees
it. With recordings, 14 of them are closer to the original, such as HELL TRACK 180 (8% off instead of 36%), SUMO AIR TS (5% instead of
27%) and HIGH GROUND TRACKING CLOSE (7% instead of 36%). In 21, random movement is closer, such as Q AIM POPCORN ARENA (1% instead of
53%). The bots mostly move too wide there, probably because a recording does not turn around at walls [inferred]. So the option is
off at first, and its text says that it is not closer in every scenario. The test `recordings_come_closer` keeps 9 of the 14.

**Tapes with corrections (planned, not built).** A plain recording of such a bot leads it away from the player, because it slides
outwards while it circles: in CLOSE LONG STRAFES, its middle distance is 720 cm instead of 500 cm. So the bot is first played in
the simulation, on an empty floor, with its recording and its distance. The keys ahead and back that it presses there to keep the
distance become a part of its recording. A normal profile that moves at random and keeps the distance comes in between for a short
time, because small errors add up. All parts come in a random order, as in a fixed one players could learn each run.

A search decides for each bot how much of its time is recorded, from none to all, and how long the normal profile lasts each time. It
compares how the player sees the bot, and its distance, with Aimbeast's bot in the simulation. Measured in 12 runs of 60 s
for CLOSE LONG STRAFES [simulated, not seen in the game]:

| | Turns each second | Width | Speed | Middle distance | Longest 5% of the strafes |
|---|---|---|---|---|---|
| Aimbeast | 0.61 | 209° | 83°/s | 500 cm | 3.5 s |
| Random movement, as without the option | 0.70 | 86° | 81°/s | 502 cm | 2.0 s |
| 90% recorded, normal profile for 0.5 s | 0.66 | 185° | 83°/s | 499 cm | 3.3 s |

In GROUND PLAZA, recordings do worse than the random movement: the inner bots get up to 230 cm too close, and an outer one 140 cm
too far away. Probably, the bots push each other there [inferred], which no recording can answer. So these bots may keep the random
movement.

**Limits, for the report.**
- The bot does not turn around at walls while a recording plays, as Aimbeast's bot does (`CheckWallDistance`).
- If a piece has several parts, what follows on its first one is always the same.
- The scenario has two files, and a player needs both in the same folder.

**Not needed for it.** `AbsolutePosition` can carry any movement, also leaps and changing speeds, but it is the same in every
run and stays at one place of the map. It would fit bots on fixed paths. No rule uses it yet.

**Checked with the game's own code** [confirmed for 3.9.10, the analysed build]. CLOSE LONG STRAFES - S 15S was made this way by a
script, with 120 pieces. These functions of the game then ran in an emulator:
- The loader (`FUN_1412f5430`) reads the whole `.bin`, all 202,088 bytes of its plain part, without an error.
- The reader of the movement profiles (`FUN_14134d640`) finds the recording of all 120, with their times and options.
- The player (`FUN_1411e9310`, `FUN_1411e9c10`) ran each piece with 60, 144 and 240 pictures a second of uneven length. In 170,662 of
  170,663 pictures, it presses the direction that Aimbeast's recording has at that moment. In the other one, it changes one
  picture away from it.
- The choice (`FUN_141246b80`) between 120 profiles is even: 3,600 choices, chi square 103 for 119 degrees of freedom.

**Not checked:** the installed build 3.9.16, the change from one piece to the next, which may have no direction for one picture
[inferred], the compressed part of the file, for which only our own reader was used, and the rest of the game with so many
profiles, such as its menus.

## C-090: Points for headshots

**Aimbeast [confirmed]** (`T_HUD`, `AB_C_Trainer.CalculateHit`). A hit on the body adds `ScorePerBodyHit`, and one on the head
`ScorePerHeadshot`, also if that is 0. A bot has a head if it is `HUMAN`, or a `CAPSULE` without `CapsuleHideHead?`. Balls and
boxes have none.

**KovaaKs [read in the code, 3.9.16].** The score is `ScorePerHit` for each hit and `ScorePerDamage` for each point of damage
(`kovaaks-decompiled.md` §8.3). The damage of a hit (`0x141084a50`) is the number that the bot loses, with `HeadshotMultiplier`. With
`EnableOverDamage`, the hit that kills counts in full. Hits on invincible bots count too.

**From Aimbeast to KovaaKs.** `B` and `H` are the points for the body and the head, `d` and `e` the damage.
- If no bot has a head, only `B` counts, and nothing is lost.
- `ScorePerDamage = (H - B) / (e - d)` and `ScorePerHit = B - ScorePerDamage * d` give exactly the same points, as long as neither is
  negative. No installed scenario has negative points, so AimPort does not write any.
- If that does not work, the damage to the head becomes `d * H / B`, with `ScorePerDamage = B / d` and no points for each hit. That is
  only done if it changes nothing else: each bot with a head is invincible or dies from any headshot, before and after, and
  hits do not push.
- Both need one weapon, or several with the same damage, and no loss of damage with the distance.
- Otherwise, headshots give the points of body hits, and the report says so.

**Counted [2026-12-24]** in 300 scenarios of the Steam Workshop: 172 have different points for the body and the head. In 124 of them
no bot has a head, in 42 the bots are human, and in 6 they are capsules with a head.

## C-091: Human bodies

**Aimbeast [read in the game's files].** A shot at a `HUMAN` bot hits only its mesh, not the capsule with which it moves (45 cm radius, 180 cm
high, times `HumanBodyScale`). The mesh has 17 rounded parts (`Char_arena_rigged_Physics_Simple`). As the skeleton stands without an
animation, and with a scale of 1:
- The head has a radius of 12.9 cm and is 32 cm high. Its middle is 170 cm above the feet, and its top 185 cm.
- The body below ends at 162 cm. From the front, it is 65 cm wide at the chest and 55 cm at the hips. From the side, it is narrower.
- Seen from all sides, the mean visible area of the body is 0.69 m² without the arms and 0.79 m² with all of the arms spread.

**From Aimbeast to KovaaKs.** The body becomes a cylinder of 162 cm with a radius of 23 cm, so its visible area is 0.75 m². The bots hold a rifle in front
of the chest, so their arms add only a part of their area [inferred]. The head becomes a ball with a radius of 14.4 cm, which has the visible area of
the real one, 8 cm above the top of the body. A cylinder has the same width everywhere, so the chest is too narrow and the legs are too wide. Before, the
cylinder was as wide as the capsule, 90 cm, and had no head.

## C-092: Distance, speed and turns side by side

A creator of Aimbeast scenarios wrote that conversions do not feel right because "Keep distance from player" works in another
way, and that distance, speed and changes of direction are the hardest to copy. This is what differs, and by how much.

| | KovaaKs | Aimbeast | What the converter does |
|---|---|---|---|
| Outside of the distance | moves back evenly, while its own times go on | moves back, and then on to the other end, whatever its times are | searches for other ends and pauses, or for other ends and times on the way back (C-038) |
| The same without times ahead and back | moves back evenly, then stops | moves back in short pushes, and only stops by chance | keeps both ends, and gives it a very short way back (C-038) |
| Distances of movement profiles | each has its own | one for all | takes the mean of those that overlap with the one in use most (C-038) |
| Walls before an end | the bot rests there until its time is over | the same, but it only turns around behind the end | chooses ends before the wall (C-038) |
| Speeds ahead, back and to the sides | one each (C-008) | one for all | the mean of those in use (C-085) |
| Acceleration and friction | those of the engine | the same | copies them, on the ground |
| In the air | friction and control of its own (C-002, C-012) | control only | a stronger or weaker control (C-037) |
| Pauses between ahead and back | none | a chance and a time, also before turns at the ends | used by the search above |
| Turns at walls | after a wall has stopped the bot | before a wall | ranges and times (C-039) |
| First direction | fixed or random | random after a new profile | C-040, C-078, C-079 |

**How it was measured.** All installed scenarios with a distance and their conversions, each in 4 runs of 45 s in the simulation of
the app, with walls and with a player who does nothing. Distances are those seen from above. All bots of a scenario that has the
same names in both count together, without helpers that nobody sees. The ends are the distances below and above which a bot is for 5%
of the time. Speeds are over 0.2 s, and a turn counts from 2% of the distance on. Differences of places are shares of the way
between both ends, all others are shares of the higher value. "By chance" compares the original with itself in four other runs.

KovaaKs to Aimbeast, 959 scenarios:

| | Mean | By chance | Nine of ten are below | By chance | Scenarios above 25% | By chance |
|---|---|---|---|---|---|---|
| near end | 9% | 3% | 21% | 9% | 65 | 12 |
| middle | 6% | 3% | 15% | 7% | 38 | 12 |
| far end | 6% | 2% | 16% | 6% | 43 | 10 |
| speed ahead and back | 7% | 3% | 19% | 7% | 59 | 3 |
| speed to the sides | 3% | 2% | 7% | 5% | 9 | 1 |
| time between turns ahead and back | 10% | 4% | 22% | 11% | 69 | 20 |
| time between turns to the sides | 7% | 3% | 15% | 9% | 46 | 4 |

Aimbeast to KovaaKs, 45 scenarios. "Before" is without the search for the way back (C-038):

| | Mean before | Mean now | By chance | Scenarios above 25%, before | Now | By chance |
|---|---|---|---|---|---|---|
| near end | 12% | 12% | 3% | 9 | 7 | 1 |
| middle | 9% | 10% | 3% | 4 | 3 | 1 |
| far end | 9% | 9% | 2% | 3 | 4 | 1 |
| speed ahead and back | 20% | 16% | 4% | 11 | 9 | 1 |
| speed to the sides | 5% | 5% | 3% | 1 | 1 | 2 |
| time between turns ahead and back | 23% | 19% | 4% | 19 | 13 | 0 |
| time between turns to the sides | 5% | 5% | 3% | 1 | 1 | 0 |

**What is left from Aimbeast.** The conversion itself makes at least one of the seven more than 25% off in 14 of the
45, instead of 20 before: eight scenarios with recorded movement, and bots that jump.

**What is left from KovaaKs**, on 2026-12-24. At least one of the seven is more than 25% off in 221 of the 959
scenarios: a place in 125 of them, and only speeds or times in 96. Some of that is chance, because bots with little
friction move differently in each run. So the original and the conversion of the 125 were played six more times, with
slightly changed starts. In 59 the conversion stays within what the original does itself, in 64 it does not, and two
could not be compared. The 96 were not checked like this.

Of the 64, the cause is known in five:

- The three "Auto Balanced Strafes" are wrong in the pictures only: the player falls through a gap there
  (docs/app.md).
- TornadoTrack: the measurement takes another bot of the original, which stays at the place of the player.
- High Ground Tracking a+ Easy: the eyes of the player are 5 m below the middle of the body. The distance counts from
  the middle, but the conversion only keeps the place of the eyes.

The cause of the other 59 is open, the largest difference first: e1se Braking Reflex Flick EASY, Narrow Strafe Test,
e1se Braking Reflex Flick, Pasu Revosect Int, Pasu Revosect Entry, e1se One Tap EASY, VSFSI Raspberry 85%, Switching
Spheres, SnowClick Revosect Int, PlazaStrafes, Polarized Hell Easy 20% Slower, CB AerialTrack, Close FS Easy Dodge,
Close Fast Colosseum Robots, XYZ AirTrack, kinTS Voltaic, kinTS Voltaic Easy, Close Mid Strafes Dodge Low Ground,
Close Mid Strafes Dodge High Ground, TP Track the Floating apex, cA REACTIVE Easy S1, Overwatch 2 - Vertical Tracking,
Flicker Plaza Final Bot, VT Poptrack Novice S5, RawControlSphere, Centering II 90 No Strafes Fixed, inovaTrack, VT
Poptrack Advanced S5, loli prediction cancelling, Flicker Plaza no strafes invincible 7, Smooth Thin Strafes Raspberry
Easy, CatClick Medium, LDDH Fixed, Amare DotTrack, lgc3 Reborn, Smooth Thin Strafes Raspberry, VT evaTS Intermediate,
lgc3 Reborn Easy, RawControlSphere Easier, Air Tracking 180, VT Smoothbot Advanced, ReactiveSphere, LDDH V2 Reupload,
VT Smoothbot Novice, Aimerz+ Week #4 - B180TI, Prediction Cancelling - Far I, VT Smoothbot Novice but 50% THICCER,
Whisphere Viscose, VT Plaza Novice, Flicker Plaza no strafes, Centering I 90 no strafes, FuglaaXYZ Voltaic Easy, VT
Smoothbot Intermediate, SmoothBot Perfected Easier, VT PGT Novice S5 Bot 2, VT Aether Intermediate S5 Bot 2, Houston
Outlaws - Blink Tracking OW2, Smooth Vertical Tracking, Swing Tracking Easy 80%.

**Everything together, on 2026-12-26**, for the notes of beta 7. All installed scenarios and their conversions, each in 4 runs of 40 s
as above, but as the player sees them ("Similar" in docs/app.md): 1,665 from KovaaKs and 294 from Aimbeast. In scenarios for clicking, each
target dies after 1 s. For each measure, the lower value is a share of the higher one, and "Mean" is the mean of all rows. A scenario only
counts in a row if the original has enough of it: 1 degree for the area, 1 degree a second for the speed, 0.2 turns a second, and 20 cm or
20 cm a second for the heights. "By chance" compares the original with itself in four other runs.

| | KovaaKs to Aimbeast, scenarios | Beta 5 | Beta 7 | By chance | Aimbeast to KovaaKs, scenarios | Beta 5 | Beta 7 | By chance |
|---|---|---|---|---|---|---|---|---|
| number of targets at once | 1,665 | 100% | 100% | 100% | 294 | 100% | 100% | 100% |
| size | 1,663 | 96% | 97% | 99% | 294 | 94% | 94% | 98% |
| distance | 1,665 | 96% | 97% | 99% | 294 | 95% | 95% | 97% |
| speed across the view | 1,529 | 93% | 95% | 98% | 277 | 91% | 92% | 97% |
| area | 1,634 | 89% | 93% | 94% | 284 | 90% | 91% | 93% |
| turns | 1,165 | 86% | 90% | 96% | 243 | 89% | 90% | 95% |
| height from the lowest to the highest place | 1,372 | 80% | 93% | 96% | 191 | 92% | 95% | 95% |
| speed up and down | 917 | 79% | 88% | 97% | 116 | 86% | 89% | 95% |
| Mean | | 90% | 94% | 97% | | 92% | 93% | 96% |

87% of the scenarios from KovaaKs are at least 90% like the original, instead of 66%, and 39 are below 75%, instead of 102. From Aimbeast, it is
79% instead of 77%, and 22 instead of 25. Four scenarios were left out, because no target is seen in the original in some of the runs. The two
tables above are older than C-096 and C-097, and were not measured again.

**The same for beta 9, on 2026-12-26**, after the pauses of C-039, the recordings of C-087 and the domes of C-060. Beta 8 converts like beta 7,
but its conversions were compared with the corrected movement of the originals. 1,668 scenarios from KovaaKs have a mean of 94% with both, and 294
from Aimbeast 93%, with the same files as before. 472 of 1,928 conversions from KovaaKs changed. In the 415 of them that were played, the area
rose from 88.1% to 89.0% and the turns from 86.0% to 86.6%, and nothing else moved by more than 0.3 points. TrackStop Easy rose from 52% to 96% and
AAAA TrackStop from 36% to 79%. The largest loss, 92% to 66% in odb MFSI, is chance: the bot falls off the map in 2 of 60 runs of the
original, and in 1 of 60 of the conversion.

**The same for beta 10, on 2026-12-27**, after the whole simulation was compared with the code of both games. All numbers are from the corrected
simulation, so those of beta 9 are lower than the ones above. Each scenario ran 4 times for 40 s.

| | Scenarios | The original with itself | Beta 9 | Beta 10 | At least 90%, beta 9 | Beta 10 | Below 75%, beta 9 | Beta 10 |
|---|---|---|---|---|---|---|---|---|
| KovaaKs to Aimbeast | 1,786 | 97.6% | 91.9% | 94.0% | 71.7% | 81.7% | 101 | 37 |
| Aimbeast to KovaaKs | 383 | 96.6% | 88.3% | 91.2% | 58.2% | 68.7% | 67 | 41 |

328 scenarios are better by more than 5 points and 44 worse. Those 44 ran 40 more times: 23 stayed worse by that much, and the others were mostly chance. Of the
gains, the 28 largest ran 40 more times as well, and all of them stayed, with 27 to 56 points.

**Limits.** This compares two simulations, not the games themselves. Their rules for the distance are read in the code of both games
(C-038). The player does nothing, so it says little about scenarios in which the player walks.

## C-093: What KovaaKs makes of old maps

**KovaaKs [read in the code]** (`FUN_1412bd450`, `FUN_1412bc140`, `FUN_1412bdbf0`, `FUN_1412bca80`, `FUN_1412bd180`, `FUN_1412becd0`). The loader of
the map editor reads an old Reflex map into the same objects as a map of now:

| Old | New |
|---|---|
| `brush` | a brush. One that is a box along the axes is a `Cube`, any other one gets its sides as a mesh of its own |
| `entity` `PlayerSpawn` | `SpawnPoint` with `position`, `angles`, `teamA` and `teamB` as `TeamMask`, `path` and `loopingPath` |
| `entity` `Target` | `Waypoint` with its `position` and its `name` |
| `entity` `JumpPad`, `Teleporter` | the same, with `target` |
| any other `entity` | nothing |

- **Materials.** Only the last word of a face matters, and only for four materials, compared as a whole path without regard to case:
  `internal/editor/textures/editor_clip`, `…/editor_fullclip`, `…/editor_weaponclip`, and `common/materials/misc/blackout`, which makes
  a box a `Hurt` zone that kills and leaves out any other block. No installed map has the last one. The last face with one of the four
  decides about the whole block, so a single clip face makes it a clip. All others, and the number for the colour before them, have
  no effect.
- **Blocks.** `global` never ends: a line only closes the block above if it is less than two tabs deep (`FUN_141118160`, table at
  0x143e0ca50). So the blocks of a `prefab` behind it count, and only those before it don't.
- **Objects without a position** (`FUN_141119b50`, `FUN_141119c60`). A `PlayerSpawn` or `Target` without the line `position` is at
  0, 0, 0. In files up to version 2.4 it is 3340 cm lower (0x143e0ca90, 0x143e0ca94), after `MapScale`. The version is the text of
  `GameVersion` before its second dot, read as a number (`FUN_1411168a0`): "2.0.5.3" is 2.0, "v2.8.2" is 0, and a text without a second
  dot counts as new. The reader writes `GameVersion` at +0x2d0 of the header (`FUN_1411b4c40`), `FUN_1411de7c0` and `FUN_1411e8e00` copy
  the header to +0x30 of the scenario (`FUN_141162690`, `FUN_141162090`), and the function reads that text at +0x300.
- **Faces.** A face has three or four corners. One with any other number ends the list of the faces of its block, so it is missing
  together with all later ones (`FUN_141116e50`). The mesh has only the faces that were read (`FUN_141118900`), and so has the
  collision: its component starts with `bUseComplexAsSimpleCollision` (`FUN_1409f84f0`, +0x478), so the body collides by its triangles,
  from both sides (`FUN_1409fee80`, `FUN_140a09e90`), and nothing in the code adds a convex body to it (`FUN_1409fa9e0`). 10 installed
  scenarios have such blocks. Each block misses one or two faces, of which the first has five corners.
- **Surfaces.** The sides of a block that is no box get a surface of the first group by the upward part z of their
  direction: ground above 0.9, ceiling below −0.9, wall from −0.1 to 0.1, and ramp for all others.
- `WorldSpawn` with the sky, `Effect` and `CameraPath` are among the entities without any effect.

**AimPort.** The reader follows the paths of old maps as those of new ones (C-051). 242 spawn points in six installed scenarios
have one: "3D Switching", "e1se Far Angle Smoothness EASY" and four versions of "Fireworks Flick". "Update this map" of the builder writes what the
table says (docs/builder.md, "Old maps"), with the lower place of old objects as their position. A block with missing faces becomes a plate
of 1 cm behind each face that it still has. All other installed blocks are closed, so they stay solid bodies.

Seven installed scenarios have a lower player, all of them versions of "6 Sphere Hipfire" and "10 Sphere Hipfire". Their
`VerticalSpawnOffset` of 3000 makes up for it: the player is at −338 cm, between the targets at ±1151 cm. Before, AimPort put the player
at 3002 cm, far above them.

**Limits.** The game shows a face only from outside, and AimPort shows the plates of an open block from inside, too. Of `angles`, only the yaw is read. Two installed maps have other ones, for bots, which stand upright anyway. Jump pads
and teleporters are reported and not converted, and so are blocks that kill. No installed old map has any.

## C-094: Possession, a player whom a recording moves

**Aimbeast [read in the code of the game of 6 December 2026]** (`AB_C_Trainer.txt` L1786-2260). With `EnablePossession?`, the player's
character moves like a bot with the recording `PossessionMovProfile` (`.tds`): 6 steps from a random place, then 6 from
another one (C-089). The directions are seen from where the player looks. Meanwhile, the player's own keys for moving, jumping
and crouching do nothing. `DisablePlayerMovement?` only turns off these keys, so a recording also moves a player who has it. That is
so in 4 of the 5 installed scenarios.

If a wall is nearer than 300 cm, the player moves away from it: to the right if the wall is to the left, else to the
left if it is to the right, else ahead if it is behind the player. The game looks in each frame (`EnvironmentCheck` and `AdjustMovementTDS`,
`AB_C_Trainer` 61992 and 59074), also while a step lasts, and the new direction stays until the next step begins [read in the code]. A step
`Idle` does not stop the player: the place to go to becomes the place of the player, which the game takes for a direction (`AB_C_Trainer`
53872), so the player moves away from the middle of the map, and the report says so [read in the code]. The player also stands still for a random time (`IdleChance`,
only with `GameVersion` 1.9 or higher), jumps (`JumpChance`) and crouches (`CrouchChance`), each asked every 0.2 s. The installed
recordings of players have none of the three. 5 of the 323 installed characters have a possession.

**KovaaKs [confirmed for characters, `kovaaks-decompiled.md` §10.2].** `PlaybackOnSpawn` of the player's character plays one recording
from the `.bin` when the player appears, from its first step on, and repeats it with `LoopUponCompletion`. Walls do not turn
it around. "AngelClick Revolving Avasive Easier" and "Smoothsphere Revolving Avasive Easier" use it, with the settings
that a conversion writes: only the movement comes from the recording, and it repeats. That the player's keys do nothing
meanwhile is [inferred], as they go through the same functions as the directions of a bot.

**To Aimbeast.** The directions become a `.tds`, and equal ones in a row become one step. Aimbeast plays its parts in a random
order, so the player no longer moves the same way in each run, and the report says so. What else a recording has is left
out: its view, shots, abilities, jumps and places (`AbsolutePosition`). A recording that plays only once repeats.

**To KovaaKs.** Each place of the recording is used once, one after another in one long recording, about 9 minutes for those that
are installed. Of 8 random places, the next one is the one that ends nearest to the start, because nothing turns the player around at
walls. The player moves the same way in each run, and the report says so. This does not need the option "Use recordings", because
KovaaKs has no other way to move a player.

**Checked in the 3D view**, 60 s with three seeds. The mean speed of the player and how often the player turns back:

| Scenario | Source | Conversion |
|---|---|---|
| POSSESSION DUELS | 402 to 412 cm/s, 84 to 108 turns | 399 cm/s, 93 turns |
| HELL TRACK 180, HELL TRACK STATIC SMALL | 545 to 571 cm/s, 47 to 64 turns | 546 cm/s, 41 turns |
| LG DUEL HARD | 427 to 448 cm/s, 67 to 77 turns | 467 cm/s, 52 turns |
| Both "Revolving Avasive Easier" | 561 cm/s, 1 turn | 502 to 531 cm/s, 5 to 7 turns |

In LG DUEL HARD, the player gets 1,340 to 1,377 cm away from the start in Aimbeast, and 469 cm in KovaaKs, because of the choice of
the places. Nobody has tried a conversion in either game.

**Not for players whom launch pads throw back and forth** (C-041), as in the five "Anti-Centering" scenarios. A recording there would
press left and right in turns while the player looks at the bot in the middle. But its directions follow the view, and the launch
pads do not. In a simulation of 60 s with the speed of Anti-Centering (1,486 cm/s, 29 m from the bot, 3.7 s for each way), a player who
aims exactly at the bot ends 31 to 37 m away from it. One who always aims 1 degree beside it ends 17 to 23 m or 47 to 51 m away. The
wall that keeps the player on the round way now is behind the player, and nearer than 300 cm, a recording leads ahead. The launch
pads keep the arc from 36 to 145 degrees of the source, with 1,503 instead of 1,486 cm/s and 3.63 instead of 3.70 s for each way,
wherever the player looks.

## C-095: Points for reloads

**Aimbeast [read in the code of the game of 6 December 2026]** (`AB_C_Trainer.txt` L2424-2430, `T_HUD.txt` L1571-1576). When a
reload starts, the game rounds `ScorePenaltyPerWeaponReload` and takes that from the score, which never falls below 0. A
value of 0 or less does nothing. 129 of 461 installed scenarios have the setting, and 49 of them use it, with 25 points.

**KovaaKs [read in the code of 3.9.16].** `ScoreLossPerReload` takes its points for each reload that starts (0x14106db10, called
by 0x141085c50, which begins one). The score can fall below 0. 44 installed files use it: 42 with 25 points, one with 15 (Star
Clicking Micro) and one with 1 (pM 1w5ts Pasu Reload).

**Conversion.** The points are copied. Those that are not whole are multiplied together with all other points, like those for
misses. In a race, where only the time left counts, Aimbeast cannot take them, and the report says so.

## C-096: Gravity, jump heights and fuel

**Gravity [read in the settings of the installed games].** Both games multiply the gravity of a character with the
pull of their world, `DefaultGravityZ` in `[/Script/Engine.PhysicsSettings]` of `DefaultEngine.ini`:

| Game | Gravity 1 | Built |
|---|---|---|
| KovaaKs 3.9.16 | 800 cm/s² | 2026-12-10 |
| Aimbeast | 1350 cm/s² | 2026-12-06 |

No map of either game sets another pull. KovaaKs copies `Gravity` to the character unchanged (0x1410719c4), and
Aimbeast multiplies `GravityScale` with the `GravityMultiplier` of the scenario. The gravity of projectiles works in the same way
**[inferred: both use the projectiles of the Unreal Engine]**.

AimPort took 980 cm/s² for both, the usual value of the engine, and copied the number. So everything fell 1.69 times
as fast in Aimbeast, and each jump got to 59% of its height in 59% of its time. Now the reader and the writer of each
game know its pull, and since 2026-12-28 the neutral scenario has the acceleration itself in cm/s². The gravity 3 of KovaaKs is 1.778 in
Aimbeast. A jump with the speed v gets v² / (2 g) high and takes 2 v / g, so its height and its time are exactly the
same.

| 134 jumping targets of a sample | Height | Time in the air |
|---|---|---|
| before | 59% | 59% |
| now | 100% | 100% |

Only two of them still jump higher than in KovaaKs, WALLHACK - VertTrack and SmoothBot Perfected Easier: one speed stands
for their jumps and their pushes up (C-034). Bots that push themselves up got better, too. Their mean heights over many lives,
each played with the pull of its game **[simulated]**:

| Target | Before | Now | KovaaKs |
|---|---|---|---|
| Smoothbot Voltaic | 762 cm | about the same as in KovaaKs | 1755 cm |
| SmoothBot Perfected | 720 cm | 1580 cm | 1523 cm |
| Skeet Tracking | 46 cm | about the same as in KovaaKs | 133 cm |

685 of the 1692 installed scenarios have targets that fall. Heights and times in older sections of this file were
simulated with 980 cm/s² in both games.

## C-097: The jetpack of a bot, and its jumps beside it

Testers found the jetpack of converted bots too weak. The number in the editor of Aimbeast is right. Two rules for the
jumps beside it were wrong, so some targets stayed on the floor or started too slowly.

**The force is an acceleration in both games [read, and recorded in the table `aimbeast/jetpack_force`].** `Jetpack Apply Force`
(`AB_M_BOT.txt` L4456-4485, called in each frame at L2455) launches the bot with the speed
`min(Vz + Force * DeltaTime, JetpackMaxSpeed)`. KovaaKs adds `JetpackThrust * DeltaTime` while the speed up is below
`JetpackMaxZVelocity` (`FUN_14120cbf0`). Neither uses the mass, and gravity still pulls in both. So the values are copied:

| | KovaaKs | Aimbeast |
|---|---|---|
| Force, cm/s² | `JetpackThrust` | `JetpackForceMin`, `JetpackForceMax` |
| Highest speed, cm/s | `JetpackMaxZVelocity` | `JetpackMaxSpeed` |
| Pull down | `Gravity` | `GravityScale` |

- A new bot of Aimbeast has a force of 4000. KovaaKs scenarios have anything from 100 to 55,200. Those with less than 1000, such as "VT
  Floating Heads", have as little gravity, so the low number is right.
- A force of 0 is right for bots with endless jumps in the air, such as those of "VT Pasu". Their jetpack only stands for
  the jump key (C-011).
- No check of `GameVersion` changes the jetpack, from 1.8 to 2.2. So a bot that is saved in the editor flies as before.
- The presets for bots without a jetpack have the values that most files of the game have: 4000, 500 cm/s and 0.25 s until the
  full force.
- Players of Aimbeast have no jetpack at all (`AB_C_Trainer.txt`), so that of a KovaaKs player is left out.

**Jumps beside a jetpack [read].** The jumps of a movement profile do not look at `Fly System` (L1067-1075, L3440-3456), so a bot with a
jetpack can also jump off the ground. While the jetpack is on, its launch in each frame replaces a jump, and it cuts a
faster speed down to `JetpackMaxSpeed`. KovaaKs does not cut it. `JetpackJumpBeforeActivation` does not help: without
`JetpackAllowJumpInAir`, a jetpack does not start in the air at all (L4445-4455).

**A jetpack without fuel [read in KovaaKs, simulated].** `JetpackFullFuelTime=0` leaves no fuel for the jump key, so the
jetpack does nothing, unless `JetpackFuelRegensInAir` fills it up again. 6 installed scenarios have such a jetpack without
fuel, all with jumps of 1100 cm/s and a thrust below gravity.

**Conversion to Aimbeast.**

- A bot with a jetpack also jumps off the ground, at the times of a bot without one (C-011). Before, it never did.
- A jetpack whose fuel lasts for 0.02 s at most, and does not come back in the air, is left out.
- A jetpack that is never off and weaker than gravity is left out if the bot jumps, because it would swallow each jump. The
  report says so.

**Conversion to KovaaKs.** A bot with a jetpack only gets a `JumpVelocity` if a movement profile or the start of the jetpack makes
it jump. 1 installed scenario had jumps before that the game never makes.

**Results [simulated, 200 runs of 60 s; not played in the games].** Mean height, and take-offs in a minute with their speed:

| Scenarios | KovaaKs | Before | Now |
|---|---|---|---|
| "Leapstrafes Control Medium" and 5 more, without fuel | 482 cm, 23 with 1100 cm/s | never left the floor | 469 cm, 22 with 1100 cm/s |
| "ClusterXY", jetpack never off | 736 cm, 11 with 1100 cm/s | never left the floor | 538 cm, 20 with 1100 cm/s |
| "Avasive Control Track Easy" and 2 more | 348 cm, 10 with 398 cm/s | 29 cm, 36 with 63 cm/s | 370 cm, 16 with 206 cm/s |
| "ddtv xyz far veryslow small" | 134 cm, 4 with 53 cm/s | 28 cm, 4 with 17 cm/s | 138 cm, 8 with 45 cm/s |
| "Smoothbot Switch Robots" | 514 cm, 17 with 1500 cm/s | 162 cm, 26 with 394 cm/s | 303 cm, 25 with 827 cm/s |
| "Air Voltaic Easy Invincible 4 25% Slower" and 6 more | 329 cm, 23 with 800 cm/s | 250 cm, 27 with 394 cm/s | 278 cm, 27 with 501 cm/s |

Over all 87 bots with a jetpack that nobody pushes, the median difference of the mean height falls from 44 % to 20 %. The jetpacks
of pushed targets (C-032) stay the same: 71 of 75 move as before, and 4 differ by less than 1 point.

All of that was simulated with 980 cm/s² in both games. With the pull of each game and the limits of the fuel (C-096), the median
difference falls to 14 %, and that of the speed of a take-off from 19 % to 8 %. Now, compared to KovaaKs:

| Scenarios | KovaaKs | Aimbeast |
|---|---|---|
| "Leapstrafes Control Medium" and 5 more | 588 cm, 19 with 1100 cm/s | 579 cm, 18 with 1100 cm/s |
| "Avasive Control Track Easy" and 2 more | 396 cm, 9 with 398 cm/s | 429 cm, 11 with 219 cm/s |
| "Air Voltaic Easy Invincible 4 25% Slower" | 573 cm, 13 with 799 cm/s | 502 cm, 15 with 495 cm/s |
| "Smoothbot Switch Robots" | 656 cm, 14 with 1500 cm/s | 396 cm, 19 with 824 cm/s |
| "ClusterXY" | 1274 cm, 6 with 1100 cm/s | 661 cm, 16 with 1100 cm/s |
| "WALLHACK - Rinsphere" | 1398 cm | 3790 cm |
| "1w2ts Pasu Perfected 30% Smaller" | 300 cm | 1855 cm |

**Still different.**

- **Fuel that runs out.** Aimbeast has none. A bot that nothing kills uses its jetpack less often instead, if its fuel comes back in the
  air (C-096). The fuel of "WALLHACK - Rinsphere" only comes back on the ground, and the target of "1w2ts Pasu Perfected" can be killed,
  so both still fly as if their fuel never ended. That is too high, but the second one only gets there if nobody shoots it.
- **Slower jumps.** A jetpack that starts during a jump cuts it to `JetpackMaxSpeed`, and jumps and starts come at different times. The
  report says both.
- **Jumps in the air.** A bot with a jetpack and 1 to 99 jumps in the air loses those jumps, because Aimbeast has either.

## C-098: Points for targets that are not shot in time

In pressure scenarios, a target that nobody shoots in time takes points away. Testers reported that this does not become an event in
Aimbeast. That is true for 4 of the 33 installed scenarios of this kind. The other 29 had the event already (C-043, C-044).

**KovaaKs [read in the code of version 3.9.10].** The score has no setting for a target that vanishes. Authors let the target hurt the
player just before it dies, and `ScoreLossPerDamageTaken` takes points for that, also with `InvinciblePlayer`. No setting for points is
negative in the 1691 installed scenarios, and none uses `ScoreLossPerMidairDirected` or `ScoreLossPerAnyDirected`. 37 use
`ScoreLossPerDamageTaken`, and 1 uses `ScoreLossPerDeath`:

| How the player loses points | Scenarios | Conversion |
|---|---|---|
| The target dies by its own explosion, after a time or when it touches the player, and that also hurts the player | 29 | an event of the target, as before |
| The target loses its health within 3 s and gets the charge of a melee ability after 2.98 s (REVENGE - 2Click Pressure, also Newcomer) | 2 | new: the same event |
| The target flies at the player, hits from 5 m on, and gets into a teleporter to a deadly zone 3 m in front of the player (PulseShot Valorant Adapt) | 1 | new: a life time and the same event |
| The target follows a waypoint through a teleporter to a zone that hurts it, which makes it use an ability that hurts the player (VT Widepulse Entry) | 1 | lost, and reported |
| Bots shoot or hit the player all the time (D2 SMG Static Pressure Tracking, Close Fast Colosseum Robots) | 2 | lost, and reported. How many hits there are depends on aim and distance, which no event knows. |
| A missed shot explodes and hurts the player who shot it (VT 1w4ts Novice S5 Diagonal) | 1 | points for a miss, as before |
| Nothing can hurt the player (SmallFlicks Valorant Adapt), or the death that costs points cannot happen, because the player is invincible (1w2ts NeverMiss) | 2 | none is needed, but the report calls the setting lost |

- A bot looks for a target each 0.5 s, but not with `NoAiming` (`FUN_1411d3520`, `FUN_1411dc050`). Then it only gets one when somebody
  hurts it. Without a target, `AIUseOutOfCombat`, its own health and the ground decide whether it uses an ability, and the limits for
  the distance and the angle do not count (`FUN_1411da0c0`).
- A melee ability hits everybody in a ball of `HurtboxRadius` that touches the bot in the direction of its view (C-010).

**Aimbeast [read in the code]** (`AB_M_BOT.txt`). A bot has five events, each with a trigger and an effect.

- `ON DESPAWN` fires when the `LifeTime` is over (L274-282) or when the bot gets into a deadly block (L2115-2123), and not when it is
  killed. `TIMER` fires again and again, first after `EventInterval_N`. A bot that is killed stops its timers and its life time, and both
  start anew when it appears again.
- `POINTS PENALTY` rounds its power, takes the amount without its sign, and never lets the score fall below 0. `TIME PENALTY` takes time
  away, which KovaaKs has nothing for.
- Until now, the converter used a `TIMER` 0.02 s before the end of the life. The engine lets a delay end before it looks at the timers of
  the same frame **[inferred, not tried in the game]**. So the points were only lost if a frame ended within these 0.02 s. With a
  `TimeScale` of 2, that needs more than 100 frames per second, and at 60 about 40% of the penalties do not come. 21 of the 29 scenarios
  have a time scale of 1.8 or more. `ON DESPAWN` does not depend on that.

**Conversion.** The event is now `ON DESPAWN`. It takes the points of all damage that the player gets until the target dies, times the
common factor of all points. Two kinds of targets are new:

- **A hit at the end of a life** (`kovaaks/src/weapon/strikes.rs`, `kovaaks/src/read/strikes.rs`). A target must die by itself, have
  `NoAiming`, use its only melee ability whatever happens, and only hit in the last 0.1 s of its life. The hit must reach the player from
  all places where the target appears, and must not kill the player. In both scenarios, the middle of the ball is 28 m from the player,
  and its radius is 40 m. Where a target moves until then is not checked, and the report says so. Theirs go up to 11.5 m ahead, which
  still leaves 0.4 m.
- **A flight into a deadly zone** (`kovaaks/src/flight/read.rs`, `kovaaks/src/read/flights.rs`). A flight ends where the target gets into
  a zone that kills it, or into a teleporter without a delay that leads to one. Its melee hits until then count when it dies, and the
  report says so. In PulseShot Valorant Adapt, the life time is 2.65 s, and the hit comes at most 0.2 s before its end, for 10 points.

**Counts.** 32 of the 1691 installed scenarios change: 29 only have the other trigger, and 3 have the points now. The report of 9
instead of 12 scenarios still says that melee hits are lost.

**The other direction.** 1 of 452 installed Aimbeast bots has `POINTS PENALTY`, which already becomes a loss of points with the time
(C-069), and 3 have `TIME PENALTY`. KovaaKs could take points at the end of a life with the melee ability from above, but no installed
bot needs that, so the reader still reports such events as lost.

## C-099: Helpers that become a look for walls

Testers saw that "Repel X Bot" and "Repel Y Bot" with the movement profile "Seeking" are "left out" in the report, and proposed
that the target should look for walls instead. It did so since C-045, but only the lines of the target said it. The helper stood under
"Not converted", so it seemed lost.

**What the helpers do [read in the files, 97 installed scenarios].** All of them push with a melee ability that has a flat push and
no damage. None does it by shots, blasts or its body. "Seeking" lets the helper fly towards the target until an invisible wall stops it.

| Helpers | Scenarios | What stands in for them |
|---|---|---|
| push to the side and follow the target along their wall: 12 to 40 cm/s at each hit, with a ball of 111 to 600 cm | 34 | look for walls (C-045) |
| push to the side from a fixed place behind a slit: 500 or 760 cm/s, with a ball of 4000 cm | 15 | look for walls (C-045) |
| only push up or down a target that falls and has a jetpack or jumps in the air | 34 | jetpack (C-010, C-032) |
| only push up or down a target that flies | 8 | nothing, see below |
| push up or down where no floor is in reach, or a target without a lift (ControlTrack, TornadoTrack, WALLHACK - VertTrack) | 3 | nothing |
| are in the team of the target, so they push nobody | 3 | nothing is needed |

8 more scenarios leave out helpers that do not push (C-020).

**How close the look for walls is [simulated].** Both versions were played for 8 runs of 60 s. The table has the mean difference between the
places of the target in both, in percent of its room. Chance is that between two sets of runs of the original.

| 39 scenarios whose targets look for walls | Around the player | Away from the player | Height | Degrees per second |
|---|---|---|---|---|
| chance | 3.0 | 1.5 | 1.4 | 2 |
| original without its helpers | 11.9 | 8.7 | 14.7 | 22 |
| conversion without a search, so without a look for walls | 13.1 | 12.7 | 8.2 | 23 |
| conversion | 4.0 | 5.4 | 4.9 | 8 |

In the other 10 of the 49 scenarios, the search found that the target moves more like before without a look for walls: AmareRawControl,
cloverRawControl, two versions of VT Pasu Intermediate, Pasu Viscose Entry Small and FlowerRawControl Easier. The ranges still come from the
search of C-045 and not from the reach of the helpers: balls of the same size became ranges from 60 to 1000 cm. That is likely because
KovaaKs pushes the target back slowly, and Aimbeast turns it around at once [inferred].

**The report.** A helper whose pushes to the side a look for walls replaces is now "Approximated", with "Wall Detection Range of" and the
names of the targets, and the reason says so. If the search chose no look for walls, the helper stays under "Not converted" and the
reason says why. No converted file changed.

**Targets that fly lose pushes up and down.** This was not in the report, and now it is, in 14 scenarios: the 8 of the table, SnowClick
Revosect Int, MacroTrack and four versions of Flower. The look for floors and ceilings of C-076 is only as long as the target needs to
slow down.

**Plan for these, not built.** A longer look up and down could stand in for the pushes. It was tried with fixed ranges [simulated]. The
numbers are the difference of the heights in percent, as above:

| Scenario | Chance | Original without helpers | Now | Best range |
|---|---|---|---|---|
| Avasphere Euphoric Basic | 4.8 | 15.0 | 20.5 | 2.4 with 600 cm |
| TwisterTrack | 1.1 | 5.0 | 25.9 | 5.3 with 500 cm |
| MacroTrack | 0.7 | 17.4 | 15.8 | 6.1 with 500 cm |
| SwerveTrack | 2.5 | 4.7 | 12.9 | 3.3 with 300 cm |
| CozyTrack | 1.5 | 3.5 | 6.2 | 4.8 with 400 cm |
| SnowClick Revosect Int | 0.3 | 8.8 | 11.5 | 11.5, no range helps |
| WALLHACK - Silksphere | 2.3 | 0.0 | 7.9 | 7.8, the pushes do nothing |
| Pasutrack RCT Evo, 3 versions | 20 | 23 | 19 to 25 | the same, chance is as large |

- No rule that uses only the helpers finds these ranges. The reach and the strength of the pushes give 362 cm for TwisterTrack, which is what
  it has now.
- A range that is 100 cm too long is much worse than none. If the looks up and down meet, the target never leaves them, and flies through
  the floor or the ceiling. That happens in SwerveTrack from 400 cm on, in CozyTrack and MacroTrack from 600 cm on, and in TwisterTrack at
  400 and 600 cm. Under a dome, the room is lower at its edge than where the target appears.
- So it needs a search that plays the target in its room with some ranges, and compares the heights as `Judge` does for the sides. Only 5
  scenarios would gain from it.

TwisterTrack already leaves its dome through the ceiling in some runs of the simulation, because C-076 only knows the height of the
place where the target appears.

**Open.** A helper whose pushes a jetpack replaces still stands under "Not converted". Nothing of it was tried in the game.

**Random heights in KovaaKs [read].** A character draws the speed of each jump off the ground evenly between
`JumpVelocityMin` and `JumpVelocityMax` (0x141045c40). It does so when it gets its settings, and at each jump for the next one
(0x14106e972). If an older file has `JumpVelocity`, that is the only speed. Jumps in the air always have `AirJumpVelocity`.

**Random heights in Aimbeast [read]** (`AB_M_BOT.txt` L3448). `JumpVelocity` is a single speed. An event with `ON JUMP`
comes right after each jump of a bot, while it is still on the ground. Its effect `JUMP` only works there, and replaces the
speed of that jump with its power. With `EventIsRandomized`, the power is drawn evenly between `EventPowerMin` and
`EventPowerMax`, so the event draws the same speeds as KovaaKs, one for each jump. It does nothing in the air, and the jumps
in the air are still counted.

**Conversion.** A bot that jumps gets this event with both speeds, and the way back reads them again. AimPort already used
it for jumps off the ground that are faster or slower than those in the air. A bot has at most 5 events, and none of the 17
installed scenarios with such targets needs more than 4: ClockTrack (6), TSK - DVD Tracking (5), VT Poptrack S5 (3),
Orbitstrafe, inovaTrack and LeapTrack. Before, all their jumps were as high as the highest one.

**Bots that bounce [read]** (2026-12-27). Some bots of Aimbeast cannot jump by themselves, but an event throws them up again as soon as they land: `ON LANDED` with
`JUMP` or `JUMP (IN AIR)`. A short `TIMER` with `JUMP` does nearly the same. Since 2026-12-28, it follows the rule for all timers instead (C-023), because the bot waits for the end
of its timer after each landing. Each time, the power is drawn anew. In KovaaKs, that is a bot that always
holds its jump key, with `CanPogoJump` and the powers as `JumpVelocityMin` and `JumpVelocityMax`. Until 0.1.0-beta.9, such a bot stayed on the floor if its powers were random, or
if `ON LANDED` started them. If `ON LANDED` comes only by a chance, or the bot has a jetpack, the event is still in the report.

**Bots that bounce and also jump by themselves [read]** (2026-12-28). `Jump In Air` only launches the bot, and does not count as a jump. A try of the bot's own in the
air needs a jump before it (offsets 85822 to 85916). So once `ON LANDED` throws a bot up each time, its own jumps never come again, and the event
alone counts. Until 0.1.0-beta.10, the four such bots of BUNNYCLICK and LEAPTRACK REACT always jumped as high as their highest jump.

**Pushes of random strength by a timer [read]** (2026-12-28). A `TIMER` with `JUMP` throws a bot up from the
ground now and then. If the power is always the same, that is a push (C-034). A push of KovaaKs has a single speed, so if the power is random, the bot
jumps instead: its jump key gets the timer and the chance as those of a movement profile without jumps in the air (C-011), and the powers become
`JumpVelocityMin` and `JumpVelocityMax`. The timer of an event goes on when the bot lands or changes its movement profile, so nothing begins it anew.
Until 0.1.0-beta.10, the four installed bots with such an event never left the floor: ASCENDED TRACKING 180 and 90, POP CLICK 180 and cisA Smoothsphere
Intermediate. A bot that also jumps by itself or has a jetpack keeps the event in the report.

**Limits.** The player of Aimbeast has no events, so all jumps of a player are as high as the highest one. A jetpack
that stands for endless jumps in the air has one speed for all (C-011). The report says both.

**Fuel in KovaaKs [read]** (0x14106c440). Each second with the jetpack takes a second of fuel, of which there are
`JetpackFullFuelTime` at first. Without the jetpack, `JetpackFuelIncPerSec` comes back each second, on the ground and with
`JetpackFuelRegensInAir` also in the air. A jetpack that runs dry gets a fuel of -0.25 s, and a timer blocks it for 0.25 s
**[read, 0x14106c6b3 and 0x14106c76a]**. It only works again with a fuel of 0 or more. So with r new fuel per second, the next moment in which it can
work is 0.25 s later, or 0.25 / r s if r is less than 1, and with r = 1 it then runs dry at once as long as the bot holds the key. Only the time without
the key gives it fuel that lasts. A key that is held for 65% of the time then has the jetpack on for about a third of it, not for r / (1 + r), which AimPort took until
2026-12-28.

A jump also blocks the jetpack for `JetpackActivationDelay` (0x14106c810). Only the timer with that time ends the block (0x1410757d0), and it ignores a time of 0. So
with 0, the jetpack only works until the first jump of a life **[read]**, which 2 installed scenarios have (Air Tracking 180, fuglaaXYLongstrafes). Aimbeast has nothing like it, and
the report says so.

**Conversion.** The jetpack of Aimbeast has no fuel. So the fuel of a bot that nothing kills is played for runs with the time limit of the scenario, and the chance of its
jump key becomes the share of a run in which its jetpack is on: about 0.38 to 0.40 instead of 0.65 in the Air Angelic and Air Voltaic scenarios (25 in all, r = 1). Bots that die keep their chance, because they
hardly live for the 13 seconds and more that the first fuel lasts. `fuel/tests.rs` compares the shares with the rule of the game in short frames. Mean heights over an endless life
**[simulated]** with the old share of a half:

| Target | With endless fuel | With a half | KovaaKs |
|---|---|---|---|
| VT AirStrafe Advanced | 906 cm | 374 cm | 288 cm |
| AA4V OW | 561 cm | 217 cm | 204 cm |
| Air Angelic 4 Voltaic | 556 cm | 217 cm | 200 cm |

**Limits.** At the start of a run, the target is lower than in KovaaKs, where the jetpack still has all of its fuel, and later it is a bit higher. Fuel that only
comes back on the ground, or never, ends in the simulation too (since 2026-12-28), where a body burns it whenever it holds its key, also at the highest speed of the jetpack. In Aimbeast, it is still
endless, and the report says so. 7 installed scenarios have such fuel for less than a run, for example the three of Avasive Control Track. Targets like those of 1w2ts Pasu Perfected rise higher the longer they live,
while KovaaKs lets them sink after about 13 seconds.

**Friction [read in both games].** Both use the movement of the Unreal Engine, and the movement of KovaaKs differs from it only as C-055
says. What the number 1 means in each game:

| Value | KovaaKs | Aimbeast | The same? |
|---|---|---|---|
| friction on the ground, for turns | `Friction` (component +0x16c) | `GroundFriction` | yes |
| factor for the friction of a stop | always 1, `BrakingFrictionFactor` has no effect | `BrakingFriction` | **no** |
| deceleration of a stop | `BrakingDeceleration` (+0x1b4) | `BrakingDeceleration` | yes |
| control in the air | `AirControl` (+0x1c4) | `AirControl` | yes |
| more control in the air below 25 cm/s | twice, the default of the engine | twice for bots; players have none, below 15 cm/s | yes for bots, not for players |
| friction in the air | `AerialFriction` (+0x1d0) | none | no (C-037) |
| highest speed of a fall, friction of fluids | 4000 cm/s, 0.3 | 4000 cm/s, 0.3 | yes |

**The factor for stops.** `BrakingFrictionFactor` goes to `BrakingFriction` (+0x1ac) of the component, not to its
`BrakingFrictionFactor` (+0x1a8) as C-002 says. The engine only uses the former with `bUseSeparateBrakingFriction` (bit 0 at +0x1f0), and
each function that applies a profile turns that off (0x14107169f, 0x141071a12, 0x141073d1f). So the braking is `Friction`
times the value at +0x1a8, and the Blueprint `FPSCharacter` sets that to 1. Nothing else in the program writes it. It is
the same in the older build. Nothing of this was measured in the game.

**Conversion.** From KovaaKs, the factor is always 1. Before, targets with a factor of 0 did not brake by friction in
Aimbeast, and those with 2 braked twice as much. That only counts without a key, so in the pauses of bots and when a player stops, or above the
highest speed after a push. In 449 of the 1692 installed scenarios, a target (383) or the player (172) stops in another time than before.
The median from full speed is 0.26 s instead of 0.19 s for the targets, and 0.28 s instead of 0.20 s for the players **[computed]**. 34 scenarios have targets
with pauses among them. To KovaaKs, the factor of Aimbeast is lost, and the report says so if it is not 1.

**Another gravity for what is left? [simulated]** The gravity of single bots was multiplied by 0.4 to 4 in their conversions, to see
whether height, time in the air and speed get closer together:

- **56 bots that others push:** the gravity of now is the best one. Their median gap (C-032) is 6.0, and 5.9 with the best
  gravity for each. With 7% more or less, it is about 11.
- **1w2ts Pasu Perfected:** 1.5 times the gravity gives 252 cm instead of 2744 (KovaaKs: 186) and 4.8 s in the air instead of
  endless ones (3.0), if they live for minutes. But their first fuel lasts for 13 s and more, and they rarely live that
  long. Until then, the gravity of now is the right one.
- **WALLHACK - Rinsphere:** no gravity helps, because its jetpack never lets it fall. Its fuel only comes back on
  the ground, so it hops. Without the jetpack, a jump with 800 cm/s and the same gravity gives 755 cm and 5.7 s in the air, as in KovaaKs (756 cm, 5.7 s).
  5 installed scenarios have such fuel.

So a search for the gravity is not worth it.

## C-100: How characters of KovaaKs move in the air

**KovaaKs [run]** (`core/tests/recorded/c100_movement.tsv`). The game's own functions moved bots with all 1,080 different movements of the installed targets and 6,000 random
ones for 6 s each, in 3.9.10 and 3.9.16, which gave the same to the last digit. Before 2026-12-27, AimPort was right on the ground (0.09% of
the highest speed off, and the game at 144 fps is 0.68% off from itself at 480) but not in the air:

| Way to move | What the game does | AimPort before |
|---|---|---|
| falls or jumps | `AerialFriction` only acts above the highest speed. `SetMoveSpeed` (`FUN_1412128d0`, 0x141072160 in 3.9.16) gives it to the movement every 20 ms only if the character floats, flies or is that fast. | always acted, 10.5% off |
| any, below 25 cm/s | twice the `AirControl`, up to 1 | without that, 0.6% off |
| flies without `FlightObeysPitch`, to the sides | like a character that floats: `AirControl` counts, and `AerialFriction` turns | all of its acceleration, no friction, 7.6% off |
| the same, up and down | see below | 21% off |
| flies with `FlightObeysPitch` | one speed `MaxSpeed` and one acceleration, `Acceleration` + `MaxSpeed` for each second, for ahead, sideways and up together. `FlightVelocityUp`, `FlightAccelUp` and those down do nothing. `AerialFriction` never turns it, and only slows it down by 1000 cm/s² each while no key is used. | 12.8% off |

**Up and down without `FlightObeysPitch`** comes from `HandleJump` (`FUN_1412010e0` and `FUN_1412026b0`; 0x141060b10 and 0x1410620e0):

- Without `UseAerialVerticalFriction`, which is also the default for a file that does not have it (0x1411a9180), each way begins from rest at once, whatever the speed was, and is `acceleration * time` up to its highest speed. So gravity and
  pushes do nothing as long as a key is held. Without a key, the character only stops at once if its `Gravity` is 0. Otherwise it keeps its speed and gravity pulls it.
- With it, the speed loses `AerialVerticalTurningFriction` of itself in a second while the key leads the other way, and
  `AerialVerticalBreakingFriction` without a key (100,000 and 0 for a file without them). Gravity adds to both. What is above the highest speed is cut off at once while a key is held.

Gravity comes from the engine (`PhysFalling`, 0x142b3d020), not from `HandleJump`: such a character is never in the flying mode of the engine, but in the
walking one (0x1410715f0), and so it falls in the air **[read]**. A key that is weaker than gravity does not lift it. Until 2026-12-28, AimPort let no gravity pull without a key, and no row of
`c100_movement.tsv` has both. 21 installed scenarios do, such as VT Smoothbot Novice, Intermediate and Advanced, whose targets go on with their speed up in
their pauses of 0.1 to 0.2 s and lose 1960 cm/s of it in a second.

**The keys of a flight [run, 2026-12-27].** Up is the jump key and down the crouch key, and both at once cancel each other out:

- With `AlterateJumpCrouchInput`, the first way is always up. A later life goes on with the other key than the last one (C-023).
- Without it, each key goes by its own chance and times (`JumpFrequency`, `CrouchInAirFrequency`). 25 of 1,928 installed scenarios have bots with both, such as VT
  psalmTS and Star Clicking, and 13 have ones with only the first. These rise for good.
- A bot that can crouch in the air crouches while it flies down, so it has the speed for that then (about 19 scenarios).
- A bot that comes down to a floor lands and walks there with the friction of the ground, also with no key or the one for down. The next key for up lifts it again.

Until then, the simulation began by chance with up or down, let the two keys by chance go in turns, kept a bot with only one of them at its height, crouched at other times than it
flew down, and let nobody land. With all of that, whole flights were compared like in C-039, 800 bots for 20 s: half of all moments of the simulation are within 11 cm of the game at 240 frames per second,
and 18 cm of the game at 60. With a floor and 960 frames per second, 373 of 400 bots are never over 1 m apart in 12 s, and 371 of the game at 480.

**Conversion.** It still turns keys by chance into ways in turns, and leaves out the only key of a bot that has one, which the report says. Aimbeast has no landing of a flying bot. The
first way up counts for bots that never die, because Aimbeast takes it again in each life.

**In AimPort.** The neutral flight has both frictions. A bot with `FlightObeysPitch` that uses two or three of the directions at once gets `1/√n` of the speed
and the acceleration in each, which is right on average but not in each moment (43 scenarios, 5.9% off, and 0.6% with one speed for all). With `FlightObeysPitch`, the engine also takes 15% of the
speed in each second and turns 15% of it to the keys. AimPort leaves that out, which costs up to 5% of the highest speed.

**Pauses with gravity.** A flight of Aimbeast has none, and slows down in its pauses in the same way after both directions. So after its way up, a bot slows down by
the gravity of the source and its friction. After its way down it would have to go on. If the whole change by gravity in a pause, `gravity * pause / 2` on average, is less than the speed that a stop takes away, the
pause becomes a part of the way before it instead. The report says that the bot does not sink. This limit is a choice of the conversion and not a rule of a game, like the one for friction alone: with
that, a pause belongs to the way before it if the bot keeps more than half of its speed (`flight_write.drifting`).

**To Aimbeast.** A flight there has a steady deceleration, so a bot gets the one that stops it as soon as its acceleration `a` and the friction do
together: `a · x / ln(1 + x)` with `x = friction · speed / a`. If the friction stops it at once, that takes 0.001 s. The speed is the highest one that the
bot reaches, if that is below the one in its file: some have 100,000 cm/s there, such as the bot of SteadyTrack, and would
brake for longer than their whole way. With a pause before each way, that is `a · time` for the longest way. Without one, a way begins with the speed of the last one, which the bot has to brake first.
So the fastest way is the longest one after the shortest one, over and over: `v = a · (longest − w / b)` with `w = a · (shortest − v / b)` for the way before and `b` for the
brakes. In SteadyTrack, that is 627 cm/s instead of 810. Only the very first way, which begins from rest, is faster in KovaaKs. Until 2026-12-27, the converter always
took `a · time`, so the bot looked further ahead for floors and ceilings than it had to.

**The same at each frame rate [read].** Aimbeast steps a speed straight to its target (`FInterpTo_Constant`, `AB_M_BOT.txt` L8328). The frame in which
a bot passes 0 still uses the deceleration, so a strong one would throw it far to the other side, up to its full speed, and more so the longer
the frames are. In a pause, the target is 0, and a speed never goes past its target. So a bot that slows down much faster than it speeds up gets
`FlyPauseSwap` with exactly the time in which it stops, and that much less time for its ways. "Much" is more than a tenth of its speed in a frame of 1/30 s.
Below that, it gets no pause, because pauses have a price at sloped surfaces (C-076). The game starts such a pause with a timer and ends it
with a `Delay` (L2095), so it has at least one whole frame without a direction, however short it is. Tests play this rule at 30 to 4000
frames a second: a turn is never more than two frames off, and never faster than its acceleration.

**To KovaaKs.** Flights get `UseAerialVerticalFriction` with an `AerialVerticalTurningFriction` of 0, so that they turn around by their
acceleration as in Aimbeast, and an `AerialVerticalBreakingFriction` that halves the speed as soon as the acceleration would. That Aimbeast has a deceleration of its own
is lost, as before.

**Counts** of installed scenarios with such targets: 250 fall with `AerialFriction`, 129 fly up and down without `FlightObeysPitch`, of
which 88 turned around more than 0.025 s too late, and 188 fly with it, of which 106 had over 10% too little acceleration.

**Not covered.** `EnableQuakeMovement` has `MaxAirSpeed` in the air (3
scenarios). At exactly the highest speed, the rounding of the game decides whether `AerialFriction` acts.

## C-101: Directions that a bot draws anew each time

**Aimbeast [run in the interpreter]** (`UpdateNextMovementLR`, offsets 62758 to 65410, and `UpdateNextMovementFB`, 69971 to 72455). With `ForcedLR?` (or
`ForcedFB?`) and `AvoidRepeatingDodgeDirections`, a bot takes both directions in turns (C-040). Without one of them, it draws the next one each time
that the last one is over, and can get the same one again, or rest:

- The game asks for both directions, one after the other in a random order. The chance of each is its share of the weights: for left and
  right, of those two, and for ahead and back, of all four. So with four equal weights, a bot goes ahead with 22%, back with 22%, and rests with 56%.
- Left and right are asked for twice. If both miss each time, a forced bot takes any of them, and others rest: for the mean time of both sides. Ahead and back,
  the rest lasts as long as a way ahead or as one back, each with a chance of 50% [read in the code] (71309 to 71348). A conversion takes the mean of both.
- A bot that avoids repeating but is not forced is only asked for the other direction, once. After a rest, it can take both.

`directions.tsv` has the chances of the game, and a test compares them with those of the reader.

**How many.** Left and right: 114 own scenarios of Aimbeast with forced bots that can repeat, and 5 with others. Ahead and back without a distance: 37 and 33.
Conversions from KovaaKs always avoid repeating.

**AimPort.** The simulation of Aimbeast draws like the game. KovaaKs only knows directions in turns, so a conversion gets times that are as long
on average as all in a row in one direction, and pauses for the rests (`draws.rs`). The order stays different, and the report says that. Until 0.1.0-beta.9, both
took the time of a single way, so these bots turned around almost twice as often as in the game.

93 installed bots, 60 s with three seeds, turns per second:

| | Game | Until 0.1.0-beta.9 | Simulation now | Movement in turns |
|---|---|---|---|---|
| left and right, forced (50 bots) | 1.18 | 2.09 | 1.23 | 1.17 |
| ahead and back, forced (14) | 0.58 | 1.02 | 0.55 | 0.54 |
| ahead and back, not forced (27) | 0.26 | 4.47 | 0.31 | 0.44 |
| share of rest there | 91% | 30% | 92% | 91% |

**A time of 0 never ends [run in the interpreter].** The game starts a timer with the time of a direction, and a timer with 0 never fires. So a bot takes a direction
without a time once and keeps it until its profile changes, such as "head click 1", which always goes to one side (`lasting_directions.tsv`). AimPort gives such a direction
10,000 s. Until 0.1.0-beta.9, these bots stood still. 16 own scenarios have some.

**Weights of 0 [run in the interpreter].** A forced bot moves even if both of its directions have the weight 0, and then each has the same chance. It also takes a single direction with the weight 0 now and
then, if the game may miss the other one. A bot that is not forced never takes a direction with the weight 0 by itself. Conversions use each direction that has a chance above 0. Until 0.1.0-beta.9, they
left out all with the weight 0, so some bots stood still. 18 installed conversions to KovaaKs changed. "SHARINGAN AWAKENING" matches its original by 71% instead of 45%, "FMSS RENOVATED - FAT - WCL" by 85% instead of
90%, and targets that stand still in the game also do so in KovaaKs.

**Limits.** A bot that is not forced and only has a weight for one of two directions rests between its ways in the game. Conversions leave these rests out.

## C-102: How long a bot stays away, and the settings that it leaves out

**KovaaKs [confirmed in the machine code of 3.9.10 and 3.9.16]** (`FUN_141205860`, `FUN_141204630` and `FUN_141214b90` of 3.9.10). A dead bot comes back after
`MinRespawnDelay` of its character. Only if its bot profile has `UseMinimumRespawnTime=false`, the game draws a time between `MinRespawnDelay` and
`MaxRespawnDelay`. The setting is on in 3,127 of 3,238 installed bot profiles that have it, and also for those without it.

**Settings that a bot leaves out [confirmed: the functions of the game were run]** (constructor `0x140eb0870` and reader `0x141345b00` of 3.9.10). The asset
`ProfileDefaults` (C-027) has none for bots, so the constructor decides. `RandomizeDodgeProfiles`, `RepeatDodgeProfileEntries` and `UseMinimumRespawnTime` are on, and
all other switches are off. The rows `Bot Profile` of `reader_defaults.tsv` have them, and a test compares them with those of the reader.

**Conversion.** To Aimbeast, the delay is `MinRespawnDelay` twice, unless the setting is off. To KovaaKs, the setting is off if the two delays of Aimbeast differ.

**Until 0.1.0-beta.9**, AimPort drew the time in every case. 197 installed scenarios have such bots with two different delays, such as Ascended Tracking 90 (0.5 s, not
0.5 to 5 s) and Midair Mix (1 s, not 1 to 5 s). In the other direction, bots always came back after the shorter delay of Aimbeast.

## C-103: What brakes a character that is too fast

**KovaaKs [confirmed: the function was run]** (`ApplyTerminalVelocityToCharacter`, `FUN_141203be0` of 3.9.10 and 0x141063610 of 3.9.16, which the Blueprint `FPSCharacter`
calls in each frame before the character moves). If `TerminalVelocity` is above 0 and the whole speed is higher, in any direction, on the ground and in the air, the
character loses the share `DragCoefficient` of it per second, but never gets slower than `TerminalVelocity` that way. So it is no limit for falls only,
as AimPort played it until 0.1.0-beta.9:

- A bot with `MaxSpeed` 1040, `TerminalVelocity` 900 and `DragCoefficient` 18, as in VT Raw Control Novice S5, moves at 900 cm/s and not at 1040.
- One that also goes up or down has these 900 cm/s for all its directions together, so it is slower to the sides meanwhile.
- A jump or a push that is faster dies down to that speed.
- If something accelerates it by more than `DragCoefficient * TerminalVelocity`, it gets faster than that, up to the acceleration divided by `DragCoefficient`. This
  is so for 35 scenarios with bots that fall, such as VT Air Novice, and for the bots that fly at others to push them.

Without the setting in the file, `DragCoefficient` is 10 [read in the constructor]. `c103_drag.tsv` has the function's answers. 337 of 1,474 installed scenarios have bots with a
`TerminalVelocity`.

**Simulation.** It plays the frames as if they were endlessly short, so nothing depends on the frame rate: over a time t, a speed v that grows by a per second and is braked
by the share D becomes `v e^(-D t) + a (1 - e^(-D t)) / D`. The game itself takes `D t` of it in each frame. With a `DragCoefficient` of 100 (16 bots) and fewer than 100 frames
per second, that turns the character around, which nobody can want and AimPort does not play.

**Conversion.** Nothing brakes a bot of Aimbeast to the sides. So it gets the speeds that the drag leaves it there and in flights, both together if it uses both, and slower
jumps that get as high. Its falls are limited to `TerminalVelocity`, or to its gravity divided by `DragCoefficient` if that is more. The report says if
the bot is also slower to the sides in KovaaKs while it jumps or falls fast. To KovaaKs, a limit of falls becomes a `TerminalVelocity` that leaves the bot its level speed and its
jumps, and a `DragCoefficient` from 10 to 30 that holds its gravity if possible.

## C-104: How long a flying bot of Aimbeast really goes one way

**Aimbeast [run]** (docs/app.md, `flight.json`). The times of a flight (`FlyUpMinTime` and so on) are only those after which a bot chooses again:

- As long as it is closer to a floor or a ceiling than `Up Wall Detection Range` or `Down Wall Detection Range`, it goes the other way, whatever it chooses. With 350 cm in a room
  of 10 m, that is most of the time, so its ways are longer or shorter than the times in its file.
- Without `FlyAvoidRepeatingDodgeDirections`, it often chooses the same way again, so its ways are twice as long on average.

KovaaKs has no such rules. Until 2026-12-27, AimPort copied the times, so these bots flew too far or too slowly there: that of DeceptiveTrack Main was in 490 cm of its room
instead of 275 cm, with 66 cm/s instead of 98.

**Conversion.** AimPort plays the flight by the rules of the game in the room where the bot appears, and then in turns with many other times. The bot gets the times with which it flies
most like in the game, by three numbers: how far its heights are apart, how fast it gets up and down, and how often it turns around. They always differ by at least a tenth to each side, so that nobody
can learn its rhythm, although a few bots would be even more like the original with a fixed time. What is tried is in `flight_times` of `constants/aimbeast.json`. The times of the file stay if

- they are almost as good, by less than 3%,
- the bot dies within 10 s if the player always hits, because it rarely gets to a floor or a ceiling then, or
- there is no map, or the bot only has one direction or too few turns.

**Result [simulated].** In the 116 REVENGE scenarios of Aimbeast, 18 change. All of them together are 94.7% like the original instead of 94.4%, and 92% instead of 89% for the speed up and down. The best are
ReactiveTrack (83% to 92%), DeceptiveTrack Newcomer (88% to 96%) and SmoothTrack Main (79% to 84%), and none loses more than 3 points.

**Limits, and in the report.** The room is that above and below the first three spawn points, not that of the places to which the bot moves. The bot of KovaaKs always begins with a way up.

## C-105: Which bots a place of KovaaKs can have

**KovaaKs [confirmed in the code]** (`FUN_14102ad60`, C-080). `AddedBots` has one entry for each place. A `.bot` always comes back to its place, and a `.rot` only brings the bots of
its own rotation there. 86 of 2,044 installed scenarios have places with different entries of which some are rotations, such as "REVENGE - AirTrack", which has a rotation of three targets
and two helpers that push them up and down.

**Until 0.1.0-beta.9**, AimPort put the bots of all places into one list and drew every bot from it. In its 3D view and its numbers, 28 of 100 runs of four such scenarios had no target
at all, 12 had two, and the helpers were missing or there twice. Conversions already had the right number of targets, because they leave the helpers out.

**Now** each bot has a weight for each place in the neutral scenario, and a place only draws from its own bots.

**Limits, and in the report.** Aimbeast has one list for all places. If their targets differ, the number of each of them varies there. The bots of a rotation without a chance appear at random in AimPort,
unless there is only one place or all places have rotations of the same length.
