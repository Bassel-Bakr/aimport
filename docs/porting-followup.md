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
into `CharacterMovement.Velocity`, leaving X and Y unchanged. `FInterpTo` (read in
the exe, 0x141294680) goes `distance * clamp(frame * speed, 0, 1)` toward its target. With a speed <= 0 or a squared distance
below 1e-8 it returns the target, so `TerminalVelocityDrag = 0` is a **hard clamp** to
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
owner+0x660 is `MaxSpeed` [read in 3.9.16: 0x141072160 goes from it to `MaxCrouchSpeed` at +0x664 while
the character crouches]). There is no hard switch at the threshold.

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
   of KovaaKs `TerminalVelocity`. `FInterpTo` returns Target when InterpSpeed <= 0 (0x141294680), so
   `TerminalVelocityDrag = 0` is a **hard limit** to exactly `-TerminalVelocity` on that tick;
   positive drag approaches it exponentially. Corrected in C-002 sections 2 and 3.
2. **[confirmed] Aimbeast's cone vector is the stock UE4 `FMath::VRandCone` distribution.**
   `UKismetMathLibrary::RandomUnitVectorInConeInDegrees` -> `RandomUnitVectorInConeInRadians`
   -> `FMath::VRandCone(Dir, halfAngleRad)`: `Theta = 2*pi*U`, `Phi = acos(2*V - 1)`, then
   `Phi = fmod(Phi, halfAngleRad)`, then the two rotations. This is not uniform in solid angle
   or area; the folded distribution is almost uniform in the angle for small half-angles.
   Read in the exe (0x1412a09c0): the first draw turns, the second one gives the angle, and an angle of 0
   or less leaves the direction as it is. Corrected in C-003's "Degrees and half-angle" paragraph.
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

Who flies along its view has a third key, up or down, which B leaves alone **[read in 3.9.16]** (0x14106ce50, 0x14106db20, 0x14106dc80). The game adds up the three directions of the view with F, R and that key, and cuts the sum to length 1. So B also turns the way between ahead and up, and between sideways and up:
ahead gets longer with B > 1, and sideways with B < 1. AimPort does the same (`weighed`).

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
`IsMovingOnGround` **[read]**, but not while nobody can see the character, so a hit only counts if that has changed since the last tick in which somebody could. Who died on the ground and lands in the first frame of the next life gets no penalty. A bot that lands already walks when
its hit comes, because the engine tells all hits of a frame after the movement (0x142b81740), so landing brings the penalty **[read]**. Whoever somebody else runs into gets the event too (0x142b5ed80), and with `BounceOffWalls` it bounces in the
air like after a hit of its own. The simulation plays that. Only two installed scenarios have both settings: "MSS Raspberry v2" and "VSFSI Raspberry 85%". The simulation plays that
since 2026-12-28. A conversion leaves it out, and the report says so.

**Other factors [read in 3.9.16, 0x141072160].** The weapon in the hands, its charge, its sights, a hit that slows down, and a sprint change the highest speed too. They are the same in every direction except
for that of the sprint (+0xd8c, with a switch for each direction at +0xd90 to +0xd93). Nothing was measured in the running games.

## C-009: KovaaKs knockback of weapons

Addresses in this and the next section are from the analysed exe (built 2026-09-28).

**[confirmed]** `FUN_141203a50(victim, source, a, b)` adds this to the velocity of the victim, in cm/s:

`normalize(victim - source) * damage * factor * DamageKnockbackFactor`

- `a` is the damage of the hit, and `b` is `KnockbackFactor` if the victim stands or walks on the
  ground, or `KnockbackFactorAir` if it falls or flies. `DamageKnockbackFactor` is the victim's
  (character+0x65c).
- The function multiplies by 100 and calls `AddImpulse` of the movement component (the call
  `+0x810`), which divides by `Mass`. The constructor sets `Mass` to 100, so both cancel out.
- The direction has three dimensions. It starts at the middle of the shooter for shots that hit at once, 50 cm below a projectile, and
  100 cm below an explosion [read in 3.9.16] (C-109).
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
damage, the surface and `DamageKnockbackFactor` play no part in this push, and a damage of 0 still pushes. The damage of a melee ability
pushes too, with `HurtboxGroundKnockbackFactor` or `HurtboxAirKnockbackFactor` [read in 3.9.16, 0x14103cac0].

**How often [confirmed].** With all its timers at 0.01, a helper pushes 50 times per second at 100 or
more frames per second, and at half the frame rate below that.

**Whom it reaches [confirmed]** (0x14103c790, 0x14103cac0). Characters of other teams, or without a team, that touch a ball with `HurtboxRadius` in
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

**Off the ground [read]** (0x141041090, 0x1410410f0, 0x1410422a0 and 0x142b3c470, only in 3.9.16). Pushes up and down that come before the same step of
the movement add up, and count as 0 if they lead down together. A target on the ground starts to rise when that is above `Gravity * 800 * max(1/60,
dt)` (C-096). Nothing is left for the next step. 0x1410410f0 would add what is left of the last sum, but right after each step,
0x1410422a0 sets both that sum (+0xbb8) and the pushes that wait (+0xbb4) to 0. Until 2026-12-28, AimPort added up the pushes of all frames, because
0x1410410f0 had only been run by itself. One push is enough in 63 installed scenarios. In 12, the target never lifts: 11 of voidTrack and VT
Raw Control (7.2 with a limit of 12.0), and WALLHACK - VertTrack.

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

Since 2026-12-29, that search plays the target of KovaaKs with the limit for its whole speed (C-103), which its level movement uses up as well. Before that, it only limited its falls, so the
target went up and down too fast in it: in VT Controlsphere Entry S5 with 326 cm/s **[simulated]**, but in the whole simulation with 186, because the target strafes with 978 of 1,020 cm/s. The
search plays such a target frame by frame, with its keys to the sides and ahead by the rules of the whole simulation. It has nothing solid to the sides there.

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
that it can stand on (`FUN_14106fd70`). C-042 says what becomes of that.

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
`UnblockSpawnJump`. That comes 0.11 s after the first appearance. After each respawn, `RespawnAnimationDuration` comes on top, and 0.01 s. The body is hidden, touches nothing and
stays in its place during that time (C-107), and its jumps are blocked that long. 49 scenarios have jumping bots that die, with such a time, mostly 0.5 s. The simulation plays that too. Flyers and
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

**Bots without a movement of their own [read in the code].** `UpdateNextMovementPosition` also runs with `EnableBotMovement?` off (`InitTDS`, 73685). Such a bot
wants to be where it was at the last look, up to 4 frames ago, and walks back there with `MovementAcceleration`, which becomes `MaxAcceleration` (15688). In the air, `AirControl` scales that. So whatever
pushes the bot, it brakes, also where nothing else would slow it down. A bot of KovaaKs without a key has no force of its own. It keeps its speed in the air
unless it floats and has `AerialFriction` (C-100). So a bot without a movement gets a `MovementAcceleration` of 0. Only one that floats with that friction keeps its own, which slows
it down in its stead.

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
- **Not done.** If the random number that chooses the next profile is 1 and rounding leaves a rest after the last weight, the game chooses none and sets no new time, so the bot
  keeps its profile from then on. With `RepeatDodgeProfileEntries`, it keeps its profile too, but its times begin again (0x141037730). The simulation takes the last one of the list.

Both directions are converted. How much of its time a bot takes a profile is its weight times how long
the profile lasts, and this now decides which profiles count most, for example for the only speed of an
Aimbeast bot. An own time of 0 to 0 makes KovaaKs use the time of the bot **[read in the code]** (`FUN_1411cbfa0`). In an Aimbeast file it would
never end **[read in the code]**, because its timer (97116) does not start with 0 s (0x143071620). No known file has that.

**Ways that go on [read in the code].** With `FinishDodgeBeforeSwap?`, a bot of Aimbeast changes its profile on time all the same (`AB_M_BOT`, offset 96970).
`LoadMovementProfile` takes over all values of the new one at once (3514 to 8141), and the time of the next change is drawn after that (97047). Only the
choice of a direction is left out (8450 to 8491, 73572). The time of the way goes on, and its end asks the profile of that moment for the side, the pause and
the next time. So if the changes come faster than the ways end, each way draws a profile by its share of the time. 49 of 607 installed bots do that,
and 28 of them change their profile every 0.1 s.

KovaaKs has nothing like it: `FUN_1411d8060` draws the times of both ways anew at each change. So the conversion (`kovaaks/src/movement/changes.rs`) does one of two things:

- **One profile of all**, if no way is shorter than the longest time of a profile, and the profiles only differ in their ways. Its ways have the mean of all
  that the bot draws, and their spread as far as no way gets shorter than the shortest one. That also holds for a bot that flies or has a jetpack: these timers belong to the bot and go on in Aimbeast. KovaaKs would begin
  them anew at each change, so until 2026-12-29 the jetpack of AIR BEGINNER, whose profile changes every 0.1 s, only flickered. Both directions keep times of their own, and the pauses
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
change neither the offset nor the place, only how the body is turned, also up and to its side (C-112). `MapScale` moves the points, but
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

**Tilted spawn points [read, since 2026-12-29]** (`core/trainers/aimbeast/src/spawn/level.rs`). In KovaaKs, a body takes the whole rotation of its spawn point (C-073), and the keys lead along the axes of that body (0x14106ce50), of which the engine only takes the level part (0x142b34b30). So a bot whose spawn point looks straight up still strafes at its whole speed. In Aimbeast, a spawn point that looks up or down
leans its bot or the player for the whole life, the roll gets lost, and the body hardly walks (0x1429f7220): the enemies of "Infernal Maze" crept with 25 instead of 946 cm/s. So all spawn points become level, but for those of bots that fly. A bot that only strafes keeps the direction of its right side, and all others that of their front. Now these enemies run with 937 cm/s. **Limit:** a tilt below 90° makes a bot slower in KovaaKs, by the part that
leads up or down. That is lost.

## C-019: Hits that put bullets back

**Aimbeast [confirmed]**. `RefillAmmoOnHit?` fills the whole magazine at each hit, and
`RefillAmmoOnKill?` at each kill. Without these switches, `RefillAmmoOnHitAmount` and
`RefillAmmoOnKillAmount` put back a whole number of bullets (C-028).

**KovaaKs [confirmed]**. Only a kill puts bullets back (`AmmoReloadedOnKill`), as many as the setting says.

**Conversion.** To KovaaKs, a hit that fills the magazine becomes a kill that does. This is the same if
each hit kills. If a bot survives a hit, the
report says that something is lost, such as in AIR HOCKEY 360 (NORESET) and TRM APEX ARENA - MID DODGE CLICK, whose
bots never die. To Aimbeast, a kill puts back the same number of shots. 30 installed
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
invincible, unless its bite ends the run. Helpers are left out, and their pushes are converted as before. If a scenario has no other bots,
all of them stay. Bots without points that can be killed also stay, because some have to be shot in turn (VT
PeekShot Valorant). Before, marked targets were left out in GliderTrack, Plaza Pure Revosect Int and others,
and launchers without a mark were kept in about 23 scenarios. `Untargetable` is not written to KovaaKs.
Whether the timers and buffers of a few scenarios should be left out too is open **[unresolved]**.

**Bots that bite [read, since 2026-12-31]** (0x14103cac0). A melee ability hurts whoever is not in the team of its bot, no matter whether that bot can be hurt or gives points. If the bite of a bot takes the only life of the player (`PlayerMaxLives` of 1, and `HurtboxDamage` of all its abilities together at least `MaxHealth`), the player has to
keep away from it, so it is no helper. Until then, the 6 "enemy slower" of "Infernal Maze" were missing, which are invincible and bite like the 14 others. No other installed scenario changes. A bite that only costs health or points still makes no target.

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

**Without gravity, a player of KovaaKs does not simply hang where he appears [read, played in the simulation]** (0x1410458c0, 0x142b3f7f0, 0x142b36920, 0x142b2d710). Each life begins by walking, whatever the gravity is, unless the player flies along his view (`IsFlyer` with `FlightObeysPitch`). So the first step decides:

- A floor up to the larger one of 2.4 cm and `StepUpHeight` + 2.4001 cm below his feet carries him. The body is 2.15 cm above it then. Neither `Gravity` nor `MaxSpeed` counts for that. In B180 Voltaic, the feet appear 70 cm above the floor, and the eyes rest 68 cm lower than they begin.
- Without such a floor, he falls without weight, so he stays there.
- A body in a floor gets out of it, and is 2.15 cm above it after two steps. The first one leads up to 2.275 cm and the depth, of which at most the radius counts. If `StepUpHeight` does not reach the floor from there, he hangs that high for good.
- Blocks whose sides are triangles are hollow. So a tiny body wholly inside of one stays there, as in VT DriftTS Novice S5 Tracking.
- A jump pad or a teleporter at the place where he appears comes before the first step.

**Aimbeast.** Every player is 170 cm high, with the eyes 75 cm above the middle. The game multiplies
`GravityScale` of the character with `GravityMultiplier` of the scenario, so a player without gravity
floats **[confirmed in the bytecode]**. It puts the player at the spawn point, loads the settings and
freezes the player without a wait between these (`Main_GI.txt` L1887-1946). Each start of a run does the
first and the last again, sets the speed to 0, and ends with the own gravity of the player (`T_HUD.txt`
L580-594, L209; `AB_C_Trainer.txt` L2405-2410, L4084-4104). Nine of Aimbeast's own scenarios need this:
the player is more than 1 m above the next block, and in AIR ANGELIC and INSTA CLICK V2 there is none.

**Where the feet of such a player rest [since 2026-12-31]** (`rest` in `core/simulation/src/zones/rest.rs`, `core/trainers/kovaaks/src/spawn/rests.rs`). The reader of KovaaKs lets a body without keys do these steps with the physics of the simulation, among what stops characters in the arena, and gives the spawn point of the neutral scenario the place where it rests. So the writer, the pits, the still
picture and the comparison of both runs all get the same place, and none of them has to know the rule. A player with gravity keeps the place where the fall begins.
To KovaaKs, a player without gravity who hangs near a floor gets a `StepUpHeight` of 0, because the first step would put him onto it otherwise. The report says that if the player can walk.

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

**Pits** (idea of the owner, 2026-12-30, `Place::with_pit` in `core/trainers/aimbeast/src/spawn/player.rs`). If something visible is in the way, that gets a hole too, and the player stands in it as in a pit. In "ZigZag Tracking", a small platform is 72 cm below the eyes, and those of Aimbeast are
160 cm above the feet, so the feet are 88 cm below its top. If nothing carries the player at the bottom, there is an invisible block. The floor cannot take the body in without that, because the engine pushes a body out of everything solid (0x142d53320). This is a choice that is on without any change (`pit`,
C-123): somebody who looks straight down sees the pit.

**Counts [simulated].** 71 of 1,867 installed scenarios have a player who cannot walk with eyes at another height. 45 of them get a pit, among them PGTI Voltaic, BounceSphere and VT PreciseOrb, and their eyes are at most 8 cm beside those of the source after 5 s.

**Limits.** Only a player who cannot walk gets one, because another one could not leave it. The plain floor that a map without anything solid gets has none either. Only boxes get holes, also those of old maps, which only have corners there (`Solid::as_box`): with a round or slanted floor in the way, the eyes stay too high, and the report says so. The same is true if a zone of the map is where the body would be, or if the player of the
source has no room at the start. A bot that walks over the pit meets the body of the player there, and
nobody has tried yet how that looks in the game.

A player whom zones throw about gets a hole along the whole way instead (C-041).

## C-022: Bots that crouch

**KovaaKs [confirmed]** (`range.txt` L4515-4530, L12930-12985, L13407-13452). A bot decides anew after
`MinCrouchTime` to `MaxCrouchTime` whether it holds its crouch key, by `CrouchOnGroundFrequency` or
`CrouchInAirFrequency`. It also decides when it appears for the first time and at each death (0x14102a1f0 in 3.9.16), and it can do so at a change of its dodge profile. With the mean
interval `a` and the chance `p`, it crouches for `a / (1 - p)` at once and stands for `a / p`. Its speed is
then `MaxCrouchSpeed`, its acceleration `CrouchingAcceleration`, and its height
`max(CrouchHeightModifier * MainBBHeight, 2 * MainBBRadius)`. Balls and bots without `CanCrouch` never crouch,
and nobody does so in the air without `CanCrouchInAir`. Only the body gets lower, and the head keeps its size (0x141069620). With `AlterateJumpCrouchInput`, it crouches for
`T / (2 (T + P))` of its time, where `T` is the time of a key and `P` the pause.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L3065, L3525, L4280-4305, L6418-6428, L6474). Each time that
`CrouchTimer` ends, a bot crouches by `CrouchChance` for `CrouchTimeMin` to `CrouchTimeMax`. A success while it
crouches starts that time anew. Only capsules and humans do so. The straight part of a capsule gets
`CrouchHeightMultiplier`, the round ends keep their size, and the head comes down with them. The timer starts
anew with each movement profile. It does not look at `CanCrouch?`, so it goes on with a profile that does not
allow crouching. The body shrinks around its middle (97497 to 97763 only set the size of the capsule), and one on the ground falls onto it then.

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

**The player [read]** (0x140d08460). A character of KovaaKs may crouch in the air unless its file says otherwise (`CanCrouchInAir`, +0x7a), and it may not jump while it crouches (`CanJumpFromCrouch`, +0x7c). The player of Aimbeast can do both. Until 2026-12-28, conversions to
KovaaKs said nothing about them, so the player lost the crouching in the air and the jump out of it without a word in the report. Now both are written, with `IsFlyUpOnJumpAndCrouch`, `AirJumpExtraControl`, and how low the player gets if the source says it. In Aimbeast, only the eyes go down, by 30 cm, and the body keeps its size.
KovaaKs has nothing like it, so there the body gets half as high, and the report says that.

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

**Own jumps that end [read, reckoned with the timers]** (2026-12-28). A bot of Aimbeast tries to jump at the ends of `JumpATimer`, which each change of the profile begins
anew, and a `TIMER` with `JUMP` pushes it up at its own times. If both times fit together, the bot always lands after its last try and before the next push, and
never jumps by itself again. In JUMPTRACK V2 INT, the profile changes every 0.2 s, so the tries come 0.05, 0.1 and 0.15 s after each change, and the push comes with
the change. A push takes 2.963 s, so the bot lands 0.163 s after a change. That begins with the first landing after which all tries fail. In 2,000 runs of 60 s by these rules, a bot jumped 4 times by itself in half
of all runs or less, and 8 times on average. In half of the runs, the last time was in the first second, and in nine of ten within 10 s. A jump key of KovaaKs goes by its own times and
never ends like that, so such a bot gets none, and the report says that its first jumps are left out. Until 0.1.0-beta.10, its key was down for a fifth of all
times of 0.017 s, so it went on to jump by itself for the whole run, without a word in the report. The game has not been watched for this: with few frames, a timer ends up to a frame late, and the last
try is only 0.013 s before the landing.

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

**Times below a frame (2026-12-29) [read in the code of both engines]** (0x143079612; `FUN_1430496d0` and `FUN_143051140` in KovaaKs 3.9.16). A timer that is set at its own end comes in the next
frame at the earliest ([game-logic.md](game-logic.md)). So when AimPort counts jumps, every time above 0 lasts at least a frame of the simulation (`play.beat` in `constants/simulation.json`): the tries of
Aimbeast, the decisions about the key, the pushes by a timer and the times of the profiles. Before that, "B180 Voltaic" with times of 0.01 to 0.1 ms decided 21,000 times in each flight instead of 280
times, and needed 30 s to convert. **Limits:** in both games, a longer timer also ends up to a frame late, half of one on average. The counting leaves that out on both sides, because a conversion
must not depend on the frame rate. The first guess of the timers for a bot of KovaaKs (`jump/tries.rs`) still reckons with more decisions than frames. The counting corrects it, but not for a bot with a jetpack or
an ability that pushes it up, which keeps the guess.

**Plan: counting without dice (2026-12-29) [not built, for the time after the next release].** The number of events (`jump_counts.events`) is not a rule of a game, and with it, a profile that a bot rarely has gets few jumps to count. How often a bot
jumps can be calculated instead: a jump begins the wait for the next one anew, so the rate is 1 divided by the mean time from one jump to the next. How much the calculation has to remember depends on the bot. The shares are those
of the 1,089 different bots of KovaaKs that jump in the installed scenarios, by the settings in their files:

| Bot | Share | What has to be remembered | How |
|---|---|---|---|
| one profile, no jumps in the air | 63 % | nothing | formulas, below |
| one profile, jumps in the air | 14 % | when the bot jumped in the air | sums over these moments, for few such jumps |
| several profiles at random, no jumps in the air | 16 % | the profile and the time until the landing at each change | the probabilities go on from change to change until they stay the same, a few million steps for each profile and round **[estimated]** |
| several profiles in order, no jumps in the air | 5 % | also the time until the next decision, because KovaaKs keeps the key at a change | too slow in frames if both times are drawn **[estimated]** |
| several profiles, jumps in the air | 2 % | also the height and the speed, which jumps in the air make different each time | no exact way known that is quick |
| pushes by a timer besides own jumps | not counted | also the time until the next push, and the height | the same |

With a flight of T, a mean time x between two tries, and m(T) as the mean number of whole times that fit into T, the mean time from one jump to the next is x · (m(T) + 1 + (1 - c) / c) in Aimbeast for a chance of c, or T + x / c if each
landing starts the timer anew. In KovaaKs, for a chance p of the key that must be up once on the ground, it is x · (m(T) + 1 + P(X > T) + p / (1 - p) + 1 / p - 1), where P(X > T) is the chance that the first time is longer than
the flight. m(T) is a division if the time is fixed, and else a sum over the flight. With `CanPogoJump`, the rest of the time at the landing
has to be remembered too.

**Checked [run, outside of the program]:** 48 random cases against 60,000 jumps by dice each, 24 with the key of KovaaKs, 12 with a timer that runs on in the air and 12 with one that a landing starts anew. Flights lasted 0.1 to 1.5 s, the shortest time
was 0.03 to 0.8 s, the longest one up to 1 s more, or the same in every third case, and the chances were 0.05 to 0.95. The largest difference was 2.5 standard deviations, which 48 cases can have by chance. The rows of the table without a formula have not been tried.

**Order of the work:**

1. Bots with one profile and no jumps in the air, by the formulas.
2. Bots with one profile and jumps in the air, by the sums.
3. Bots that take their profiles at random and have no jumps in the air, by the probabilities at each change.
4. All others go on with dice, but until each profile that jumps has enough jumps, and no longer for a fixed number of events. Then `jump_counts.events` is gone.

Each step needs the proof first: the calculated rate against millions of events by dice for random bots, and against `core/tests/recorded/aimbeast/jump_swaps.tsv` where the bot swaps its profiles. It changes nearly every conversion that jumps a little, so all of them have to be
measured against their originals again. The bot of "inovaTrack", whose profile "Close Long Strafes" gets 0.24 instead of 0.86 with 40,000 events, has six profiles at random and two jumps in the air, so it is one of the 2 %, and
only step 4 helps it.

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

**Aimbeast.** Every visible block of the editor that AimPort writes is solid. An image block is solid too **[read in the code]**: its template and its
mesh have the same collision as all other blocks. The editor only offers it to verified users. A block of a container that is visible is solid too: only hiding it can take its collision away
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
the games.

**Bots only where the player looks [read in the code].** With `InvertBlockedSpawn`, KovaaKs first takes the points that are free and within
`BlockSpawnFOV` of the player's view to each side and up and down, or farther away than `BlockSpawnDistance` (0x14111a7a0). It measures from the
middle of the player to the point itself, not to the body above it. Aimbeast has no rule that knows the player's view: `AI_Spawner_Manager` draws
one of the points of the map. So the conversion does this:

- **Bots that never die** appear only once, while the player still looks where it did at the start. For these, the new map only has the points
  that KovaaKs would take then, so that they appear in front of the player as in the original. An example is SmoothBot Invincible Goated, whose
  map has a point on each side of the player.
- **Limits.** If these points are too few for all bots at once, or if there are none, the map keeps all points. It also does if any bot can die,
  because a new one would have to appear where the player looks at that moment. Both are in the report. If the player turns before the bot is
  there, it still appears in front of where the player began.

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

**Bodies that stay behind [read in the code, since 2026-12-30].** A flight of Aimbeast only moves the target and not its body (C-075). So if a bot only flies up and down, `IsAnyBotInRange?` finds its body at its spawn point until it dies, however far away its target is. In KovaaKs, the body flies along, and the point is free again at once. The spawner first
chooses the bot and then waits for a point of that one. So in "Fireworks Flick", where each bot has one or two points, a target was missing for up to a second or more, until another one was shot: 2.3 of 3 were there on average instead of 2.9. If such bodies can block all points of any group, the conversion switches the protection off
(`are_held` in `core/trainers/aimbeast/src/spawn/points.rs`), and the report says so. This is only done for bots whose ways up and down are longer than the radius that they keep free in the source, because others also block the point there. It changes 3 of 1,867 installed scenarios: "Fireworks Flick", "Fireworks Flick Easy" and "Fireworks Flick Small".
**Limit.** Two targets may appear inside each other, if the second one comes before the first one has left.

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
slows down, then does its damage. A death ends a slow-down and gives the bot its own speed back **[read]**: `Disable Bot`
clears the delay that would end it (636) and puts the time line of the crouch back to its begin (1431). That runs the update of
the time line at once (0x1430772c0, 0x143077300), which sets `MovementSpeed` (`AB_M_BOT` 102305 to 102805).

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

- A character of KovaaKs whose `HealthRegenPerSec` is below 0 loses health each 0.1 s, and the game deals that as damage (0x1410703a0, 0x14106bbf0) [read in 3.9.16]. That asks for `InvincibleBots` and `InvinciblePlayer` of the scenario and of the character first (0x1cb and 0x1ca of the challenge,
  0x72a and 0x729 of the character). So such a bot does not die by itself if nothing can hurt it, and gets no `LifeTime`. Until 30 December 2026 it did: 43 installed scenarios have both, among them "TSK - Hewchy's VAI 20", whose bot was away for a second after 14.5 s and began anew in the middle of its line.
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
`ExplodesOnContactWithEnemy` is on (`FUN_141218d00`), and at a wall after `BounceCount` bounces (`FUN_1412186c0`), at once or after `DelayAfterWorldContact` (0x141077e00 in 3.9.16).
`ExplodesOnContactWithWorld` has no reader that we could find. The explosion leaves out the bot that was
hit, but not after a shot with `Pierces` that hits at once. The damage to the others goes evenly from `DamageAtCenter` to `DamageAtEdge` at the distance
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

Two more times of 0 stop a timer [read]. An ability with `AIReuseTimer=0` is only tried once in a run, because the controller of a bot keeps that over its deaths (`+0xc70`). AimPort plays that for the abilities that end the life of a bot, and leaves such a dash, push or
sprint out, which the report says. With `UseAbilityFreqMinTime` and `UseAbilityFreqMaxTime` at 0, a bot draws only once whether it wants to use its abilities (`FUN_1411daf70`). The conversion lets it draw at
each try, and the report says so. No installed scenario has either.

**What the simulation plays [read in 3.9.16, translated].** A scenario of KovaaKs is played with the abilities themselves, by the rules in `constants/kovaaks/wishes.json`
(when a bot tries them) and `constants/kovaaks/abilities.json` (charges, limits, times and hits of each one). It is read without them for that, so none of the
means that a conversion needs are in it.

- **Start of a run.** For `BlockAbilityOnStartDuration` seconds, a bot tries nothing (`+0xc61`, 0x1410294b0). That counts once with the time of its first character, not after a death and not for the next bot of its rotation (0x141032c70). These docs said until 2026-12-28 that it only counts for the player.
- **A try** (0x141039790) goes through the four places in the list of the character, one after the other, and each may block the next ones. The game fills the list with abilities that do nothing (0x141053330).
  Health is compared with both limits included, the distance too, but the angle must be smaller than `AIMaxTargFOV`.
- **Charges** come back evenly in each frame, by the frame over `ChargeTimer`, while there are fewer than `MaxCharges` (0x1410550e0). A kill gives `ChargesRefundedOnKill` back (0x1410532f0).
- **Hits** (0x141054270) add up. As soon as they reach `AIDamageReactionThreshold`, the sum begins anew, and unless `AIDamageReactionIgnoreChance` says no, the bot uses the ability after a time between
  `AIDamageReactionMinDelay` and `AIDamageReactionMaxDelay`, whatever its other limits are. Without another hit for `AIDamageReactionResetTimer`, the sum is forgotten. `AIDamageReactionCooldown` sets a mark that nothing asks for.
- **A single push** (0x14103f120) adds the speed of the ability to the speed of the bot, and without `NegateGravityForDuration` it counts the bot's own speed up twice.
- **A dash** sets the speed in each frame (0x14103e890), before the movement of that frame, because the abilities wait for nothing and the movement waits for its controller (0x14103f0f0, 0x142bd2a20). `AbilityBlocksMovement` keeps the keys as they are and stops all other abilities but those that shoot, `AbilityBlocksTurning` keeps the view.
  `LockDirectionForDuration` keeps the first direction.
- **A wall** ends a dash with `CancelDashOnGreaterThan45Collisions`, if its surface looks back at less than 45° (0x14103deb0). Floors, ceilings and other characters count as well. `CancelDashVelocityFactor` of the speed is left,
  or 0.1 cm/s in each direction with a factor of 0. The angle is that to the single way on which the capsule met it, so the way down from a step ends the dash too. The game tells that after the whole frame (0x142b81740, 0x142b8c3c0), so the
  speed is the one that the wall has already changed (0x142e7d0b0): a dash straight into a wall keeps nothing of it. Whoever another character runs into hears of that too, but with the direction turned around (0x142b5ed80, 0x1429f3ac0), which
  never ends the dash.
- **A sprint** (0x1410407d0, 0x141072160) multiplies the highest speed when the character chooses it, which it does every 0.02 s. It works straight ahead, and to the other directions only with their settings. With `TapToSprint`,
  it ends as soon as the keys lead where it does not work. With `Block45DegreesWhenSprinting`, the keys to the sides stay as they are while the bot goes ahead.
- **Times that are not above 0.** A dash with an `AbilityDuration` of 0 is a single push. One below 0 begins, and ends in the next frame (0x143051fe0). So does a recall with 0 or less.
- **A death** ends none of it (0x141065350, 0x141073910). The charges are `ChargesOnSpawn` again, and the first try comes a whole `AbilityUseTimer` after the bot appears. Everything else goes on, also while the bot is dead:
  `DelayAfterUse`, `AIReuseTimer`, the sum of the hits, and the time until the bot decides again whether it wants to use abilities. The bot of a rotation gets a new character with new abilities (0x14102ad60),
  but the times of `AIReuseTimer` still belong to their places in the list.
- **Order in a frame.** First the body moves. Then each ability lives for the frame, and at last the timers run in the order of their times (docs/logic.md).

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

**State [measured].** Since 2026-12-20, `aimport convert-all <folder> <folder> --to scen` converts a whole folder on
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

The first way ahead or back after the first spawn or a change of the movement profile lasts for a time between `MinFBTimeChange` and
`MaxFBTimeChange` as they are (`FUN_1411d6cd0`). Only later ones count `ForwardTimeMult` or `BackTimeMult` (`FUN_1411d8620`). The
first way to a side counts its factor (`FUN_1411d6320`). Of 1,728 installed scenarios, 141 have such a factor ahead or back. An
Aimbeast bot has no time of its own for its first way, so the report names that. In a scenario for KovaaKs, the time without a
factor is that of the first direction if it is known, and else the longer one. `c038_returns.tsv` has the ways of 60 bots by the
game's own functions, and a test compares them. The searches below also let the new bot of Aimbeast begin with the first time of
the old one, which its file cannot have. At a change of the movement profile, the game draws new times (C-013).
At a respawn, the time ahead or back goes on, and only the one to the sides begins again. With `RestartDodgeProfileTimerOnRespawn`, everything begins again
[read in 3.9.16, 0x14102f7a0].

**The same numbers [run, 2026-12-27].** The simulation and the functions of the game got the same scenario and the same random numbers, 4,000
random bots that keep a distance for 20 s. 3,954 pressed the same keys all the time while the game had 2,400 frames per second, and 3,999 with
more frames. The last one is in C-013. With the 60 steps per second of the app, the mean distance of a bot is off by 1.8 cm in the middle and by
14.65 cm at most.

**A single distance [read, since 2026-12-30]** (`core/trainers/aimbeast/src/distance/tight.rs`). If both distances are the same number, a bot of KovaaKs is never exactly there, so it holds the key for ahead or for back in every frame, besides the one to its side. That leaves it 71% of its speed to the side, and it
trembles by about 9 cm. `StrafeSpeedMult` never counts for it, because that needs an input of exactly 0 for ahead and back, and back with a side has a factor of its own (0x141072160). Aimbeast looks at the distance in every frame (`ReceiveTick`, `CheckWallDistance`, `EnvironmentCheck`), but after a turn at one end it does not look at that end again for 0.05 s (`AB_M_BOT` 6865 and 6957). So a bot with a single number swung by 50 cm at 1,200 cm/s. Now it has a room that is as wide as it gets ahead or back in these 0.05 s. So it cannot leave at both ends while the game does not look, on every computer with more than 20 frames per second. In that room it nearly never needs these keys, so it gets the 71% as its speed. 53 installed scenarios have such bots, such as "TSK - Centering 180 Speed 3". This only counts for a bot that gets to its distance: AimPort plays the source once and looks whether the bot is on both sides of it from one moment to the next (`core/convert/src/arrivals.rs`). One that walls or the end of the run keep from it, such as that of "Bouncesphere Smoothness" with 100 m, always holds the same key in both games, so nothing changes.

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
begins with 24 sets that are good for many bots (`constants/aimbeast/distances.json`). With `--thorough` it is larger. It plays all of its generations. Until 2026-12-29, it ended after the first
one without a gain, mostly the second one, so small changes of the random numbers decided what it found, and `--thorough` changed nearly nothing: "VT Ground Advanced S5 Bot 3" got 10.1% instead of 6.5%.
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
there, measured before 31 December 2026 with timers that ended a frame late:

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

**What KovaaKs does in each frame [read in the machine code of 3.9.16, 2026-12-31].** The controller of a bot asks for the distance between the middles of both bodies (0x1429fa730) in each frame (0x1410391e0). Farther away than `MaxTargetDistance`, the key ahead is 1 (0x141039240 to 0x141039249), and nearer than `MinTargetDistance`,
it is -1 (0x141039256 to 0x14103925f). In between, only a bot with `ToggleForwardBack` gets a key. As soon as the key has gone to the body, it is 0 again (0x1410392f0, 0x1410393ce). So the bot holds it in every frame outside, and in none from the frame on in which it is back. Then the engine brakes it like anybody without a key (0x141041340).

**Nothing in Aimbeast does the same [read, all branches of `UpdateNextMovementFB`, `EnvironmentCheck` and what calls them, 2026-12-31].** Such a bot would have to take ahead at each choice outside, and to rest at the first choice inside.

- **Who chooses.** The end of the own time (72460), the looks at both ends (6851 and 6943), the moment in which the bot is back (67811), an event with `SWITCH DIRECTION (F/B)` (47479 and 48175), a choice to the sides with a cooldown (`Add Movement Dodge Cooldowns` 508) and a new movement profile (73586). An event does nothing for a bot that rests (100494 to 100543),
  a cooldown only counts while a way to the side is about to end, and a profile comes by its own time. So nothing can choose a second time in the frame of a look, and nothing can keep the look away: outside, it comes 0.05 s after the last one (6865 and 6957).
- **With `AvoidRepeatingDodgeDirections` and without `ForcedFB?`,** a bot that goes ahead takes the other direction with a chance of 0 there (68256, 71261), so it rests (71309). Each look outside ends a way like that. This is what a conversion has.
- **With both,** it never rests. Outside, it always goes ahead (70774). But `TooCloseToBack?` stays on once the bot is back, because only a distance below the shortest one or a look at walls ends that (67870 is not reached in range, 68481). So it goes on through its whole distance.
- **Without `AvoidRepeatingDodgeDirections`,** it goes ahead at each look outside (71944), and the sides do not take turns any more, because both share that switch (62911). Inside, the factor for ahead is still 1,000 (68279), so three of four choices lead ahead again (70649), and without weights all of them do (71992).
- **A shortest distance above the longest one** turns both flags on, and asks for two choices in one frame. Then the bot is never in range, and nearer than the longest distance it goes back at each look (72011, 70793).
- **Recorded movement** (`AdjustMovementTDS`) goes ahead in each frame while `TooCloseToBack?` is on (79522), so it does not stop either.

All 280 combinations of the two switches, the version of the file and the weights were gone through with these rules: 210 push without a break outside, and none of these surely stops at the choice as the bot is back. A distance that is no number at all would keep the flags right (0x142d3d1a0), but no setting of the game can have that.

**So the time stays 0.05 s, and it depends on the frame rate how much a bot pushes [read in the machine code].** If its time is over before the game looks again, it rests only for a moment. If the look comes first, that is the rest, and it pushes half of the time. Both last 0.05 s, so rounding decides: a delay takes each frame off what is left in 32 bits (0x1408416dc), and a
timer compares its end with a clock of 64 bits (0x143078f58). At 60, 144 and 480 frames per second the look comes first, and at 120, 240 and 360 the time. The new bot of "Close Auto Balanced Strafes Bot 5" goes ahead and back with 58 cm/s at 60 frames per second and with 147 at 240, and the old one with 82. A time drawn between 0.025 and 0.05 s would be a bit closer on
average (87.2% instead of 86.5% in 424 scenarios), but it is in neither game, so the user has decided against it.

A bot that starts too close gets that time for its way back instead. Limit: if it leaves its distance at the other end later, which needs a player who moves or a bot that slides, it can still go on from there to the other one.

**Bots with a friction below 1 [read, 2026-12-31].** They get the 0.05 s like all others. That number is in the game: outside, the bot chooses its way, and the game does not look at that end again for 0.05 s (`AB_M_BOT` 6851 to 6865). So each push lasts until the next look, and no longer. From 29 to 31 December 2026 they got none, because that only looked at the mean distance, which was 8 times worse and 4 times better with it. But without a time, the bot is not held when it is too far
away, until one long push sends it far past its distance: "VT Aether Novice S5 Bot 2" was 1,561 to 2,357 cm away instead of 1,750 to 2,129 cm, with nearly the same mean. So the nearest and the farthest distance of each run count too now, as a mean over 8 runs. Off in percent of the mean distance, all three added up, for the 127 installed
scenarios and one of our own. The other times are in neither game, so they were only tried and are not used:

| Time ahead | Near end | Off | Closer by more than 3 | Farther by more than 3 |
|---|---|---|---|---|
| none | stays | 18.3 | | |
| 0.05 s | stays | 14.4 | 38 | 3 |
| 0.01 s | stays | 14.0 | 37 | 9 |
| 0.05 s | left out | 17.1 | 37 | 25 |
| 0.02 s | left out | 15.0 | 49 | 18 |
| 0.01 s | left out | 15.6 | 48 | 19 |

With 60 to 2,040 frames per second, 0.05 s was closer than none at each of six rates, in 7 of them. Without the near end, the bots of Pasu come much too close. What is left: a push lasts longer than in KovaaKs, which only holds the key while the bot is outside. A bot that slides keeps that speed, so it can leave its distance at the near end, and
from there it flies out with all of its speed, because it has no time for its way back (`kovaaks_sliding_bot_keeps_its_distance` in our own scenarios).

**Bots that slide [both rules read, chosen by playing, 2026-12-29].** Outside of its distance, a bot of KovaaKs holds its key back all the time, and inside, it holds none (`FUN_1411d9b10`). A new bot
that goes ahead and rests by turns only pushes half of the time, so it needs longer to come back. With friction, that hardly matters. One that walks without friction swings through its distance and out at the other
end again and again, and half of the push makes that much slower: the bot of VT Snake Track Advanced S5 went ahead and back with 376 cm/s instead of 726 on average. With `ForcedFB?` on, weights ahead and back
and the time of 0.05 s, it pushes all the time outside. But then it also pushes on inside, up to the other end, where the one of KovaaKs only slides: the rule remembers the end that the bot has left (`take_any_end` in `walk.json`), and nothing
in it pushes all the time outside and never inside. What is left are the places of the two ends, at which the push turns around. Closer together, they leave less of a way on which it pushes on inside.
Which ends are best, and whether the bot should push on at all, depends on how fast it swings and how wide its distance is, and no setting tells that. So the converter searches for them by playing
("Settings that are found by playing" below), with ends at 0, 1/2 and all of the distance. Of the 71 installed scenarios with such bots, 39 are
at least 2 points better with all of the distance and 14 worse, so it takes a choice. With it, they are 80.2% like the source on average instead of 74.5%, and the 19 of VT Snake Track 90.9%
instead of 76.1%. Longer or more runs choose no better. Of 93 scenarios with flying bots, 8 were better and 61 worse, and of 71 with friction, 7 and 47. So nothing is played for these. Limit: a new bot pushes on inside.

**Settings that are found by playing [chosen by playing, 2026-12-29]** (`core/convert/src/tuning.rs`). Where Aimbeast has no rule like the one of KovaaKs, the converter plays the source and new scenarios by all rules of both games, and takes the settings with which
each kind of bot moves most like in its source:

1. Where it turns while it keeps a distance. A bot with times of its own ahead and back is tried with a near end at 0, 1/4, 1/2 and 3/4 of its distance and a far one at 3/4, 1, 5/4 and 3/2. The search above only knows simpler rules, and chose 2458 to 2750 cm for "Smoothbot Click CRIT",
   which has 800 to 3500 cm in KovaaKs. Played, it was 701 cm from its mean distance on average instead of 1,469 cm.
2. How strong it jumps and how much it is pulled down, if KovaaKs brakes it in all directions together (C-103).
3. Which share of its speed its falls lose in a second then.

Each is played for 40 s, and the source four times, or as often as needed to see as many ways of bots, but at least twice. All settings of a step are played once, and only the best four as often as the source. The comparison adds up how far the distances and heights are off, as a share of the mean distance, which tells how large the bots look and where they are in the view, and the speeds ahead
and back, to the sides and up and down, as a share of the mean speed. A setting is only taken if it is closer by more than chance makes, which is half of the difference between two halves of the same runs. All but the first new scenario are written without searches for anything else, because they are only
compared with each other. Nothing is tried for bots that already are as close as chance lets anything be, for ends if a bot never leaves its distance, or in the browser, where that would take 10 s and more.

All of this is played with 240 frames per second. Players have other rates, and both games move bots a little differently with each. So the best setting is played with 60 and 480 frames per second too (`frames` in `constants/convert.json`), next to the scenario without it. It is only taken if it is closer on average over all three rates by more than chance makes, and
farther at none of them by more than that. Otherwise the next best one gets its turn. Played in 99 scenarios, bots moved like in the source to 80.9 % instead of 77.4 % with 60 frames per second, 85.7 % instead of 82.7 % with 240, and 85.2 % instead of 83.3 % with 960, a rate at which nothing was searched. Converting takes 6.3 s on average for
such a scenario with four at once, and 19.2 s at most.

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

Until 2026-12-29, this look at the room often saw nothing. The map was left out if no bot of the scenario turned at walls, flew, bounced or pushed others, so a bot that only keeps a distance fell for the whole run. And a bot whose
patterns come once each before any comes again had none of them in most of its runs and stood still. All settings were equally good then, and those of the first search stayed.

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

**A bot at exactly its highest speed [confirmed, run outside of the game, 2026-12-29].** The game compares squares: x² + y² + z² of the speed, also the one up and down, with (`MaxWalkSpeed` · `BlockedMovementPercent`)². A bot on the ground or on
its wings gets its speed from its way: (place now - place before) · (1 / time of the frame) (`142b3f7f0`, `142b3e4b0`). All of that has 32 bits, and a place some 10 m from the middle of the map only has steps of about 0.0001 cm. So with a `BlockedMovementPercent` of 1,
the speed is a bit below or above the highest one, on the same side for as long as its direction and the size of its place stay. In 49% of the cases with random places and directions, the bot counts as slow. Until 2026-12-29, the simulation had 64 bits, so such
a bot was never slow. Now it rounds the place, the way and the speed in the same steps for this look, and compares the squares in 32 bits. 60,000 random moves and looks have the same bits as with the instructions of the game, and
`c039_rounding.tsv` has 160 of them. In the air, a bot keeps its speed instead of taking it from its way, unless it flies by its view. There the game only rounds while it cuts the speed to the highest one, which matters for a bot that keeps its height, and the simulation does not do that yet [open]. The way itself comes from a simulation with 64 bits, so a run is not the same as one of the game digit by digit, which also depends on the frame rate there. 76 installed files have such bots without `CounterStrafeOnCollision`,
such as those of Pasu Voltaic. They jump most of the time, so their ways to the sides last about as long as before in the simulation (64 different scenarios, 2 runs of 40 s each).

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

The six best choices are compared once more as the player sees them in the app, and that decides (C-084).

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
| `InitialSpawn` | only in the first life; later, the bot goes on in the direction in which it died, to the sides for a new time, ahead or back for the rest of its time (0x14102f7a0) |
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

**Where that is [read in 3.9.16].** These objects are the Blueprints `SpawnableHurtKillVolume`, `SpawnableTeleporter` and `SpawnableJumpPad`. The arena follows them whole (`core/simulation/src/arena/objects.rs`):

- `Hurt` takes its damage without a push (0x14106fa10, 0x14106bbf0), and less than 0 gives health. It does it as soon as somebody touches it, unless the last `Cooldown` for them still runs. With `Kill`, everybody who has hurt the victim gets the kill.
  `DoNotKillPlayer` of the Blueprint would keep the player from both the damage and the death, but no map can set it: objects only get the properties in the table of the game, and this one is not there (0x1409b6d60, 0x1409dc090). So such a zone always
  hurts the player too, and a conversion of a zone that spares him says so.
- `Teleporter` goes to `MainBBHeight` above its waypoint, whatever size the bot has by then (0x141074f00, 0x1410752b0). For a ball that is twice its radius, as the game sets its height when it reads it (0x141186140). Without a waypoint it does nothing.
  The waypoint is the first one in the map whose name is the same in any case, and two empty names are the same too (0x141115c10, 0x14111d550). The game looks for it again when all objects are there, so their order has no effect (0x1409d2670).
  With a `TeleportDelay` below 0 it never moves anybody.
- `JumpPad` throws once, and again only after the character has left it. What it gives replaces the whole speed (0x14106f620).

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
- `Kill_Block` kills the player, and everybody sees it. A bot that touches one is taken away, which is no kill. A bot
  in an `End_Game_Block` ends the run (`AB_M_BOT`, 51143 to 51294). No teleporter waits.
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
| `Hurt` that takes away more at once than `EndChallengeAfterDamage` | `End_Game_Block` |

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
- On the ground, a wall only stops the part of the speed that leads into it, in both games. The round wall of these scenarios is a `Tube`, whose mesh has 32 flat sides around **[measured in the game's files]**, so 2% of the speed is lost at each of its corners. Since 2026-12-30, the invisible blocks have the same 32 sides. Until then
  they had 16, which stand up to 40 cm farther in, and a box cut off each corner to lose as little.
- In the air, KovaaKs throws the player back from a wall as fast as before (`BounceOffWalls`), as in the "Anti-Centering" scenarios. Aimbeast lets the player slide along it, so each part of the way loses the speed that led into the wall, and a way takes 4.01 s instead of 3.89 s [open]. Until 30 December 2026 there was a workaround, but its sizes, distances and tolerances were made up, so it is gone (docs/constants.md, "Where a number comes from").

**A zone that ends the run [read, 2026-12-29].** With `EndChallengeAfterDamage`, KovaaKs ends the run as soon as anybody has taken more damage than that, bots too, over all of their lives (0x14106bbf0 and 0x1411f1fb0). All 13 installed scenarios that use it have a zone that takes away twice as much at once: a bot runs at the player, and whoever
does not shoot it in time loses, as in "1w1ts flick pressure". Such a zone becomes an `End_Game_Block`, which ends the run for a bot and for the player (`AB_M_BOT` 51258 to 51438, `AB_C_Trainer` 65460), and the bot gets no life time for it. Until 0.2.0-beta.1, the bot just went away after the time that it takes to get there.

- The block can be seen in Aimbeast, unlike the zone.
- Damage by the player counts for the limit too in KovaaKs. That is lost, and the report says so.

**No room where a teleporter leads [2026-12-29].** A teleporter of Aimbeast does nothing if something is in the way of the body where it leads (0x142a4cd20 and 0x142d53320), and the player there is 52 cm wide and 170 cm high. In "TRACKING RITE OF AIMER", the one of
KovaaKs is 4 cm wide and comes out of each door in an invisible tube that holds him in the middle of a room. So nothing happened at the first door. For each teleporter that only the player gets into (`core/trainers/aimbeast/src/zone/arrivals.rs`):

- If the new body has room where the old one gets, nothing changes. The engine moves it a bit if that is enough, as in the game.
- Otherwise the new feet are where the old ones were, or on top of what everybody sees there, and the invisible blocks leave that place free. It is as much wider than the way of the old body to each side as the new body is, and as high as the invisible
  blocks go. On each side on which something held the old body, a new invisible wall takes its place.
- If something visible is in the way, the teleporter stays as it is, and the report says that it does nothing.

**Back to KovaaKs,** a launch pad becomes a jump pad whose waypoint is the highest point of the way of somebody
who stands in it. One that does not throw up, or only characters without gravity, is left out. Both installed maps
with launch pads have such a player. The jump pad takes the speed from the gravity of whom it throws (`SpawnableJumpPad`, offset 789), so that is the gravity of the first character
who can get there by itself. Until 2026-12-29, it was that of the player, also if he stands still, so the bots of Q AIM POPCORN ARENA flew off 1.41 times as fast.

**How it was checked.** All 59 installed scenarios with zones were converted and read back, and both versions were
played with the same numbers. Who gets into which zone, and who dies when, is the same, or the report says why not.
`wide_pads_throw_to_their_point` and five more tests compare the pads to the recorded tables.
`low_ways_get_a_tunnel` plays a way that is too low in both versions.

**Open.**

- Teleporters with a delay (3 scenarios), and damage that does not kill.
- **Pads that throw bots without gravity to KovaaKs [read in the code, not built].** In 10 scenarios, launch pads throw bots without gravity up, down and level: FIREWORKS FLICK (3 versions), MULTI ANGLE SMOOTHNESS - WCL, CLICKING
  ASTRONAUTS - WCL, PRESSURE BALANCE (2 versions), and only level in SMOOTH LINES - WCL and PRESSURE AIMING (2 versions). In FIREWORKS FLICK, MULTI ANGLE SMOOTHNESS, CLICKING ASTRONAUTS and SMOOTH LINES, only the pads move the bots, so they stand still in KovaaKs. A jump pad (`SpawnableJumpPad`, 365 to 1457) does
  nothing for a waypoint below the character. Else it gives the speed up √(2 g h) and the level speed d / t, where t is that speed divided by g. Without gravity, both become 0, because the engine divides by 0 as 0 (0x143176d00), and
  a throw without any speed changes nothing (0x141042fa0). So a pad can never throw anybody down, and it throws level only as part of a throw up. Two ways that follow from this: with a tiny gravity, such as 0.0001, a waypoint far away gives nearly every speed
  that leads up or level, but none that leads down. And who only moves by pads of one speed flies along straight lines, which could become a path of waypoints for a bot that flies.
- "Vertical Nirvana": its player walks, so nobody knows from where it gets into a zone. Its pads use the speed from
  their middle.

Nothing of it was tried in the game. No installed map in the Reflex format has teleporters or jump pads, so these are only reported.

**Bots that push the player around [chosen]** (`core/trainers/aimbeast/src/zone/shoves.rs`, since 2026-12-29). Melee abilities of bots add `FlatKnockbackVertical` and `FlatKnockbackHorizontal` to the speed of a player in their reach (0x141063300). No bot of Aimbeast can push a player without a shot, so launch pads do it. The bots are left out if
they give no points, or if nobody can hit them because they are thinner than 0.1 cm. 12 of 1,859 installed scenarios have such pushes. Two of the ways in which they are used are converted:

- **A room that throws the player back.** In both "Frog House" scenarios and "Bounce House Precise Avasive Easier", an invisible bot at each wall, at the floor and at the ceiling hits a weightless player back into the room, with 1,700 to 2,000 cm/s away from the wall and up to 600 to 700 cm/s along it by chance. `TerminalVelocity` with a high `DragCoefficient` cuts the sum to one
  speed at once. The converter lets a point fly through that room for 20,000 bounces. Each side gets an invisible launch pad with the mean speed away from it, and with random parts that differ as much. It stands where the bot hits the player, and a small one at the start sets the player off. In KovaaKs, the first push comes about 1 s after the start.
- **Small pushes to all sides.** In "Frog Simulator", two bots push a player who jumps on a jump pad by up to 50 cm/s, 50 times per second each. The sum of many random pushes differs more and more, so the player lands `√(q · t³ / 3)` beside the middle on average, where `q` is what the pushes of a second add. A launch pad can do the same with one random speed to the side at the start,
  which differs by `√(q · t / 3)`.

| Player without keys, 40 s | KovaaKs, level and up or down | Until 0.2.0-beta.1 | Now |
|---|---|---|---|
| Frog House Smooth | 852 and 561 cm/s | 0 and 0 | 849 and 528 |
| Frog House Revolving | 690 and 416 | 0 and 0 | 654 and 445 |
| Frog Simulator | 312 and 614 | 0 and 617 | 375 and 615 |

The random angles of a launch pad count 15 cm/s for each degree here, because the maps of AimPort have version 1.8. **Open:** bots that push a player away in one direction (3 "REVENGE - 5Click Depart"), a target that pushes the player by itself (2 "Hell Tracking Static"), and pushes through teleporters ("1 wall no bitches").
- **The way of a run [open].** The player of KovaaKs goes along other ways than with these pads, because each bounce is drawn anew. Until 30 December 2026 there was a workaround, but its sizes, distances and tolerances were made up, so it is gone (docs/constants.md, "Where a number comes from").

**Bots that throw the player into a teleporter [chosen]** (`core/trainers/aimbeast/src/zone/trapdoors.rs`, since 2026-12-29). In "TRACKING RITE OF AIMER", the list has a bot after each boss that gives nothing, dies by itself after 2 s, and has a melee ability with `FlatKnockbackVertical` 100000. It appears where the player is locked in between invisible blocks,
throws him up into the teleporter above, and that leads to the next door. Nothing in Aimbeast throws a player like that at a kill. Without it, the run got stuck after the first boss.

So each such bot is left out of the list, and the player stands on an invisible trapdoor instead: a container with `KILL COUNT` and `DESTROY`. Below it is a teleporter that leads to where the one above led. A trapdoor also works if the player jumps at that moment, unlike a platform that carries him up, because a container pushes nobody away (docs/app.md).
It lies on the floor of the new map and is only 9 cm high together with the teleporter, so that the player looks from nearly the same height. All other invisible blocks in the way of the body, which is wider than that of KovaaKs, are cut there.

It is only done if a single bot is there at a time, all of them come in turn, all others only die by the player, so that the kills tell when it is time, and there is exactly one teleporter above each place within the reach of the ability at which a player can arrive.
**Limits.** The player falls at the kill, while KovaaKs needs 0.1 to 0.3 s to throw him. The list begins again after its last bot, but a container only counts one number of kills, so a second round has no trapdoors.

**The end of the only life [read].** A `Hurt` with `Kill` ends the run in KovaaKs if `PlayerMaxLives` is 1. A `Kill_Block` only begins the next life in Aimbeast, also with `OnPlayerDeath` `END SESSION` (docs/app.md). So such a zone becomes an `End_Game_Block`, unless bots get into it too.
A block only notices who touches one of its sides, because it consists of triangles. So whoever a teleporter leads into the middle of one is only noticed on the way out, and not at all if somebody flies over it. In KovaaKs, the zone counts at once. So the upper side of such a block goes through the middle of the body where it arrives **[played: the run ends in the same frame]**.
That is how "TRACKING RITE OF AIMER" ends for the player, and "1w1ts flick pressure" for its runner: an invisible teleporter in front of the player leads it into the zone behind.

**The version of the character [read].** The capsule of the player only notices `Kill_Block`, `End_Game_Block` and the containers that do the same if the character file has `GameVersion` 1.9 or later (`AB_C_Trainer` 6640 to 6715). Only the pauses of a possessed player depend on that number too (62859). Until 0.2.0-beta.1, new characters had 1.8, so no deadly block of a converted map
did anything to the player. They have 1.9 now.

## C-042: Walls that throw bots back

**KovaaKs [read in the code and in the Blueprint `FPSCharacter`].** With `BounceOffWalls`, whatever a character hits while it does not stand mirrors
the speed that it had at the start of the frame (`FUN_14106fd70`). Nothing of the speed is lost, and ceilings do it
too. A character on the ground never bounces, and landing on a floor counts as standing.

115 scenarios have moving targets with that setting. Only 86 of them have one in the air, and there it matters
little if the target gains its speed quickly. In 40 of them, a turn in the air takes 0.5 s or longer.

The mirror works for the speed up and down too. So a wall that is not upright throws a target up or down: it turns a part of the speed towards the wall
into speed up, and a target between slanted walls gets higher than its jumps alone would take it.

**Aimbeast.** Nothing mirrors a speed. A launch pad replaces all of it. So a wall stops the bot, and it has to gain its speed again. But events can throw it
up: every trigger can have every effect **[read]** (`AB_M_BOT` 25173 to 25547), also those for a collision and for a new direction. `JUMP (IN AIR)` gives the bot a new
speed up, or down below 0, which it draws evenly between two numbers, and leaves its other speeds alone (`Jump In Air` 7856 to 7864). It needs the free height above the bot that
`MinJumpCeilingClearance` says. Until 2026-12-28, this section said that the event for a collision can only turn the bot around, which was wrong.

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

**Heights between slanted walls** (`core/convert/src/rebounds.rs`, `core/trainers/aimbeast/src/wall/rebounds.rs`).

*Turning at the touch.* A bot that looks for walls turns around before it touches them, so nothing happens to its speed up or down. It also turns away from the wall at its left and from the one at its
right by checks of their own (`AB_M_BOT` 68991 and 69481) every 0.05 to 0.1 s, so it zigzags where both are close, such as in a peak **[read]**. So a bot between slanted walls does not look for walls
at its sides. An event turns it around when it touches something (`ON COLLISION` -> `SWITCH DIRECTION (L/R)`), as KovaaKs does. After that, the event does nothing for 0.2 s (28830).

*What the wall does.* The game lets a body slide along what it hits, which takes away its speed into the wall. The mirror of KovaaKs takes away twice that. So a touch changes the speed up and down in the right
direction and by half as much, however the bot arrives, and at any frame rate, because the turn comes in the same frame. There is one exception: a body in the air never goes up faster after it
slid along something (`unboosted` in `core/physics/src/ground/air.rs`), so walls slow a fall and throw a bot down, but never lift it.

*Landing.* The ground is a touch too, but turns nobody around in KovaaKs. So a second event can turn the bot back when it lands (`ON LANDED` -> `SWITCH DIRECTION (L/R)`). But who slides from a
wall to the ground lands while the first event still does nothing, and then only the second one turns it, back to the wall. In VT Penta Bounce Advanced S5, that gave 0.9 quick turns in 10 s instead of 0.3.
So the search tries both. A flat ceiling has no event of its own, so it still turns the bot around.

*Only where something leans.* All of this is only for a map in which at least one side of a solid leans upward. Bots can also throw each other up in the air, as in VT Popcorn Advanced S5 Hard, whose walls are all
upright. Turning at the touch would make that one worse: 2.0 s instead of 3.7 s from jump to jump, with 5.2 s in KovaaKs **[measured in both simulations]**. So its bots keep the look for walls.

*The missing height.* What walls do not lift, the jumps off the ground have to: they get stronger, and gravity may get weaker. No formula knows by how much, so both games play the scenario:

1. **One look at the source.** It is played for 20 s with a player who does nothing, if it has a bot with `BounceOffWalls`, something leans upward, and the new files would be others with a turn at the touch. If a bot that goes up turns around and is more than 6 cm/s faster upward
   after that, a wall has thrown it up, because gravity only makes it slower. If that never happens, nothing else does.
2. **The search** first plays the bot with and without the turn at a landing, and without all that, in three runs each. If the last one is the closest, the search ends. Otherwise it plays three jumps with three gravities in three runs each, and the four best of these in six more. All choices
   have the same seeds, and all runs of a choice count together. The closest one is that with the smallest sum of these differences to eight runs of the source: the heights, the speeds up and those to the side, each
   from the lowest to the highest hundredth and as a share of how much they differ in the source; the turns and the quick ones (within 0.6 s after another one), as a share of all turns; and the time from one jump off the
   ground to the next.
3. **The decision** comes from eight other runs, next to a bot without all that. The choice only stays if it is closer by more than chance makes, and if it has no more quick turns. Chance is half of the most by which two halves of the
   same runs differ, because two halves differ twice as much as all of them together are off.

Nothing depends on the clock, so every computer finds the same. A thorough conversion has four times as many runs.

Bots of VT Penta Bounce Advanced S5, in 16 runs of 20 s with other seeds than those of the search **[measured in both simulations]**. The converter chose 1.1 times the jump and 0.9 times the gravity:

| | KovaaKs | Aimbeast without it | Aimbeast with it |
|---|---|---|---|
| Heights from the eyes of the player in cm: 10%, 25%, half, 75%, 90% | -561, -345, -40, 198, 326 | -570, -385, -156, -8, 92 | -558, -353, -48, 162, 272 |
| Mean difference of the heights to KovaaKs | | 121 | 21 |
| Turns in 10 s | 3.6 | 4.7 | 4.2 |
| Seconds from one jump off the ground to the next | 4.4 | 3.7 | 4.2 |
| Falling bots that still fall after a lower wall | 197 of 201 | 69 of 76 | 103 of 103 |

The mean speed up in cm/s before and after single touches in the same runs. Below 0, the bot falls:

| Wall | Arrives | KovaaKs | Aimbeast with it |
|---|---|---|---|
| Lower | falling | -474, then -166 | -439, then -303 |
| Lower | level | 36, then 260 | 2, then 26 |
| Lower | rising | 307, then 482 | 295, then 280 |
| Upper | falling | -165, then -86 (very mixed) | -105, then -303 |
| Upper | level | 20, then -416 | 6, then -216 |
| Upper | rising | 209, then -499 | 217, then -278 |

With 1.2 times the jump and 1.1 times the gravity, the heights were 36 to 44 cm off at 30, 60, 150, 240 and 480 frames per second, and 51 cm at 1,920 in fewer runs, with 4.0 to 4.4 turns in 10 s.

*Tried and left out:* an event that gives the bot a drawn speed up at some of its turns (`JUMP (IN AIR)`). It gets the heights right on average, but also throws falling bots up again and keeps them in the
peak, where they zigzag. Launch pads along the walls have the same problem, because they replace the whole speed (C-041), so they cannot depend on how the bot arrives either.

A bot with more than three other events, or that never moves to its sides, does not get all that, and the report says so. A quick conversion never plays, so it has none of it either, and neither has one in a browser (docs/web.md). The numbers are in
`constants/convert.json`.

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

**Bots that nothing steers in the air [read].** In the first frame of its controller, each bot of KovaaKs walks that does not fly along its view, also in the air (0x1410392f0, C-108). So one with an `AirControl`, an `AerialFriction` and
a `Gravity` of 0 gets `Acceleration` times that frame as its speed, up to `MaxSpeed`, to where its keys lead from where it looks as it appears. Then it flies straight on, whatever its keys say, and only walls change its way. A frame of 1/240 s gives it 417 cm/s with an `Acceleration` of
100,000, so a faster one depends on the frame rate. Three scenarios have such targets, those of "Floating Heads Timing 400%". In Aimbeast, no bot walks in the air, so until 2026-12-30 they stood still there. Now such a bot has an `AirControl` of 1, holds its first
direction for the whole run, looks where it looked as it appeared (`LockRotationOnSpawn?`), keeps no distance, and has the speed that a frame of 1/240 s gives it (`first_step` in the neutral movement, `core/trainers/aimbeast/src/movement/drifts.rs`). A push takes it off its way, which KovaaKs never takes back, and here its key does. At a wall it turns around, where KovaaKs mirrors its way. One that appears on a floor walks there, such as those of "IcyStrafes", and stays as it is. A `Gravity` that does not lead a bot to a floor within the run counts as none: the targets of "Floating Heads Timing 400% FIXED" have 0.0001.

**Counts.** 122 scenarios have a bot that walls throw back, 6 of them with a stronger control, and 6
have such a player. These are more than the 86 above, because a hit can also push a walking bot into the air.

**Open.**

- Targets that hit walls hundreds of times a minute, such as VT Penta Bounce, "Quaker Bot Long Strafes" and "Hand",
  are still 4 to 12 percent off.
- The simulation of jetpacks (C-034) does not let a bot bounce at the ceiling. 8 scenarios have a jetpack and
  bounce.

Nothing of it was tried in the game.

## C-043: Targets that kill themselves after a time

Authors let a target vanish after a time with an ability that shoots a weapon (`[Weapon Ability Profile]`). What
it shoots explodes next to the target and hurts it too.

**KovaaKs [read in the code].**

- A bot tries its abilities in steps of `AbilityUseTimer`, the first time one step after each spawn (C-031). A use needs
  a charge (`ChargesOnSpawn`, one more each `ChargeTimer` s, at most `MaxCharges`), and `DelayAfterUse` must be over.
  Each try blocks the next ones for `AIReuseTimer`, also if it did nothing. `BlockAbilityOnStartDuration` counts for
  bots too, once at the start of a run (C-031).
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

**A flight straight at the player is one again [read in the code, 2026-12-31]** (`core/trainers/aimbeast/src/path/flights.rs`). A launch pad gives a body that begins to touch it a whole new speed in any direction (`LaunchPad` 2110 to 2248), also one that has just appeared in it (C-052). Nothing slows a bot down that has neither gravity nor `MovementAcceleration`
(C-037), and `Limit Terminal Velocity?` is off. So there is an invisible pad at each spawn point of such a bot, as wide as half of its body, that sends it to where the middle of the player is in the source. Places at which a bot would touch the pad of another one are left out, because the last pad that it touches counts, and the report says so. A pad throws everybody, so they are only there if all bots of the scenario have the same flight, and neither gravity nor friction in the air. In KovaaKs, the bot first waits for its try, so the new one appears farther away by as much as it flies in that time. If something is in the way there, it takes that time for its way too, and is a bit slower.
All other flights, such as those that turn back or end at the player for good, still are a bot that grows.
In 13 installed scenarios, such as "fuglaapressure 2ts evoR" and the "shimPressure" ones, the distance of the balloons varies as in the source now (off by 0.02 of its mean instead of 0.53), and their size is off by 22% on average instead of 30% [played 4 times, with 60 and with 240 frames per second]. In "shimPressure EASY" and "shimPressure HARD", the size is a bit farther off than before.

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
  after the spawn. In the arena, the balloons of the 13 scenarios with pads set off 0.07 to 0.36 s after they appear on average, in seconds of the player [played at 240 frames per second, 2026-12-31], because the bot first needs a target and has to look at it. The pad throws at once. `BlockAbilityOnStartDuration`, which is 1 s if a file leaves it out, only counts for the first life of a run (C-043), and is 0 in all 13.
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
- The line goes from the camera in the eyes of the helper to that of the target (+0x960 of both, 0x14103cac0). That camera is on the axis of its capsule, which gets no nearer to a wall than the radius of its body, or half of its height up and down. So a wall that is no clip stops the push of a helper that
  touches it. `pushing.rs` keeps that distance since 2026-12-28; before that, helpers got as near as a point does, and pushed through each wall that they touched.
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
That needs an `AbilityDuration` of at least 0. The character can attack again then, but its trigger is not pulled anew, unlike at the other ends (0x141071030).

Two more things end a sprint **[read]**:

- **Its key.** With an `AbilityDuration` of 0, it ends as the key is let go of (0x1410405b0). With `TapToSprint`, that only happens if no sprint has begun or ended since one ended by the keys that move. It
  counts for the keys of the player and for those of a recording (0x141053ff0, 0x141054050, 0x141052d50). A bot that uses the ability by itself holds no key.
- **A shot.** With `AbilityBlockedWhenAttacking`, it ends as soon as its character pulls the trigger (0x1410405e0). Its timer goes on, and ends a later sprint too.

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

**Abilities that take health [read in 3.9.16]** (0x14103f120). A movement ability with a `HealthRestore` below 0 takes that much health at each use, whether it moves the character or not. That is a hit by the character itself, without a push (0x14106bbf0), so `BlockSelfDamage` and
`InvincibleBots` keep it from that, and `AIDamageReaction` does not notice it. More than 0 gives health to a living character, up to its `MaxHealth` (0x14106c3d0, 0x141072000). The arena does both.
The charge, the key and reloading come before that, and everything else after it: the push, or what the dash blocks, the weight that it takes away, the trigger and its ball. So if the health was too little, all of that happens to the dead bot, to the next one of its rotation, or to the one that is back without a delay already.

**The conversion** reads only an ability without a speed (Valorant Reflex Flick Strafing, Inclined Static Tracking). It becomes a life time like C-043: the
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

**A weapon that lifts its own bot [not built yet].** The "smooth jump weapon" of six scenarios (Whisphere, its versions 80%, Small & Slow, Small & Slow 75% and Viscose, and Wheirdsphere 67 Radius) shoots a rocket that hardly moves (`MuzzleVelocity` 0.01), so it explodes at the bot and pushes it with
`FlatKnockbackVertical` 40, on top of what its damage gives, times the `DamageKnockbackFactor` 8 of the bot. The bot tries it every `AbilityUseTimer` (0.2 s) while it wants to, which it draws anew after 0.3 to 1 s with a chance of 60% (`UseAbilityFrequency`, C-031) **[read in the files]**. Each use adds about 440 cm/s to its speed up, against a gravity of
1,100 cm/s², and its speed up stays below about 1,400 cm/s **[played in the simulation]**. So the bot goes up and down through 30 m, and in Aimbeast it stays on the ground: these scenarios are 58 to 64% like the original. `Boost` in the neutral scenario gives a bot a speed up instead of adding one, so this needs a push that adds to the
speed that the bot has. Whether an event or the jetpack of Aimbeast can do the same is not looked at yet.

**A weapon with a short range for bites [measured in the simulation, not built].** The way is in C-118: a ball that falls so strongly that it only reaches so far. What a bite needs besides was looked at on 2026-12-31:

- *How far it reaches does not follow from its sizes.* A bot only tries a bite within `AIMaxTargDist` and while the player is within `AIMaxTargFOV` of its view (0x141039790). In "Survive!", the ball reaches 1,000 cm and the limit is 500 cm, but the bite kills a player who stands still only at 79 cm. With an angle of 360 instead of 15 degrees, it does at 483 and 491 cm.
- *A bot that only bites after a hit* (`AIDamageReaction`), as in "Infernal Maze", has no time between two bites: the ball then stays for the 100 s of `AbilityDuration`.
- *A ball takes time.* If it flies as long as the pause between two bites, which is 1.1 s in "Survive!", it hits a player who stands still at 30 to 1,000 frames per second. At 60 frames per second it hits one who walks at 250 cm/s with 2 to 4 of 18 shots, and at 600 cm/s with 1 at most. The bite of KovaaKs hits at once.

Of the 10 installed scenarios whose bots have a bite with damage, 5 have a player whom nothing hurts, one ("Doom") has bites that need 600 s of charge, one is seen from above ("Infernal Maze"), and in one ("Geometry Dash Lvl 1") the bot bites only ahead. That leaves "Survive!" and "PulseShot Valorant Adapt", and in both, the player cannot walk.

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
`FUN_14121c3c0`, `FUN_14121b240`, `FUN_14121b950`). C-107 has what `DistanceScoreCondition` does, and when the distance is measured.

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
appear, and spawns it at once without a custom delay. It also tries once more in the frame in which a bot disappears (`OnBotDisabled`, 10413) **[read]**. The end of a `LifeTime` hides the bot without any effect.

**Conversion to Aimbeast.**
- To and fro between two waypoints: a movement to and fro. Each way takes the way at the bot's speed, and twice the time
  to reach that speed under its acceleration, because the bot turns around at each end. With `FlightObeysPitch`, that is `Acceleration` and `MaxSpeed` together (C-100). Seen from where the player
  appears, the sideways, ahead and up parts of the way get the same parts of the speed and the acceleration. The bot
  starts at its spawn point and first moves to its first waypoint. Until 30 December 2026, a bot with the only spawn point of its path started at the lower waypoint, since the first version of this. Only bots that take turns and those of a run without an end still do.
- Round along three waypoints or more: a path of the spawn group in the neutral scenario, with the speed of the bot,
  which has no movement patterns of its own then. If a round through the spawn point takes at least as long as a run,
  the path starts at the spawn point, so that the bot first moves to the first waypoint as in KovaaKs, and only comes
  back to the spawn point after the run. Otherwise it starts at the first waypoint, and the report says so. In Aimbeast, a
  block or launch pads lead the bot along it, as the next points say. Both only work for a bot that is the only one, or for launch pads if the others stand still.
- **A ride on an invisible block** (`core/trainers/aimbeast/src/path/rides.rs`, since 2026-12-30). This is the first choice for a bot that nobody can kill in a run, before the track (C-052). That also counts for a bot that has more health than all shots of a run can take, such as the one of "World Map" with 1,000,000.
  - **What the game does [read].** Whoever stands on a container goes along with it (0x142a0ac21, 0x1429fdbd0, 0x142a10260), and an `Invisible_Block` lets looks and shots pass. Its timer repeats by itself, so it keeps the time at every frame rate. That of an event does not: it is set anew from the frame in which it ends (`Event_Timer_1` 8110).
  - **The places** are those of the bot in a played run of the source, one for each look of KovaaKs at its waypoint (0.1 s, 0x14102f7a0): only then does it choose another direction. In between, both move straight on.
  - **Each way ends one frame before the next one.** A way only ends beyond its time (0x143079cb0), and a time line that has already run in a frame does not run again in it (0x143069f50). So a way as long as a step loses a step whenever both ends fall into the same frame. The way is
    shorter by the longest frame that the settings of Aimbeast allow, 1/30 s (`FPS_Limit_Background_Spin` in `Settings`, `MinValue`). **Limit.** So the bot is 1.5 times as fast during its way and rests for a third of each step, and below 30 frames a second it falls behind.
  - **The timer** ends twice in a step. While the block moves, that does nothing, so a way that was late once costs only half a step.
  - **The start.** The first end that counts is one step after the begin of the run. So the first way leads over two steps, and the bot is in step from then on.
  - **The block** is a cube as wide as the body of the bot. Its upper side is as far below the feet as a walker usually floats, 2.15 cm.
  - **Floors.** A walker stands on what comes first below it. Where the bot of the source slides along a floor, that would be the floor. So there the new one is as high above it as a walker can float, 2.4 cm.
  - **Walls.** The bot of the source slides around corners. Nothing slides on a block: a wall in the way takes a part of it, and the bot stays behind until it falls. Where the straight way between two places cuts into something, both ends move out of that by as much as it cuts, and by the
    0.1 cm that the engine keeps from everything (`ground.back` in `constants/physics.json`). Since 31 December 2026, every place keeps these 0.1 cm, not only where a way cuts into something. A bot that slides along a wall is less than that beside it, so rounding decided in which frame the new one
    touched it. The engine stops a body up to 1 cm before what it meets, and nothing brings it back to the middle of its block: the bot of "TSK - Box Tracking" touched the right wall at its first corner, was 0.5 cm beside its place from then on, rubbed along the left wall, and fell off its block after 6.7 s [simulated].
  - **When it does not work.** AimPort then goes along all places as the game does (`Walker::ride`). If the middle of the bot is ever beside its block, or if a place had to move by more than the radius of the bot, the path gets a track instead. In "TSK 8 Tracking", the bot appears inside of a wall.
  - **Limits.** A bot that dies begins anew at its spawn point, but the block goes on, so it only carries bots that nobody can kill in a run. For the others, see the next point. The reader does not read a ride as a path yet, so on the way back to KovaaKs such a bot stands on a block that moves [open].
- **Round and round** (`go_round` in the same file, since 2026-12-30). A bot that somebody can kill gets a track if it can, because it begins its path anew on that, as in KovaaKs. Otherwise, the block goes round and round along the last whole round of the played run (`OnTransformsEndCycle` with `LOOP`).
  - After a kill, the next bot appears at the start at once. There it waits on a second invisible block until the first one comes by again. That block is 1.2 cm farther down than the bot can float, so the moving one is the first below the bot, and 2.4 cm wide, so that nothing but the middle of the bot is above it.
  - A path that comes back to its start from below would lead the bot into that second block. Then the round begins at the lowest place of the path: every closed one has such a place, and gets there from above and leaves it upwards.
  - **Limit.** In KovaaKs, the next bot goes on at once from its spawn point. Here, it waits for up to a round, and maybe begins elsewhere.
- **Hops are gone** (30 December 2026). Until then, such a bot died by itself 24 times a second and came back at the next spawn point. The time of a hop and how much earlier the life ended were made up, and hops were too slow below 120 frames a second.
- **The way comes from a played run** (since 2026-12-30, `core/convert/src/trips.rs`). The original is played for a whole run, up to 200 s, and the block follows the places of the bot in that, from its spawn point on. So it begins where it does in KovaaKs, slows down in corners and stops at walls. The steering below knows no walls. In "TSK - Box Tracking",
  the lowest waypoints are 40 cm behind the uppermost ones, at a wall. The bot slides down that wall and never gets within the 30 cm on the level that would count as arrived. The steering let it through the wall and turned it around after a third of the way down.
- The last whole round of that run is also the round for a track (C-052), from the place on where the bot goes like at its begin. If no round comes twice, the steering gives it, and the track is only used if the played bot is never farther beside it than it moves in 0.2 s. The game only looks each 0.1 s whether a bot is at a waypoint, so each round is a little different.

At the same moment of a run, the new bot is so far from the old one, as the mean of the first minute [simulated]. The last column says how far the run of the source at 60 and at 960 frames a second is from its own one at 240:

| Scenario | Means | 60 fps | 240 fps | 960 fps | Source with itself |
|---|---|---|---|---|---|
| TSK - Box Tracking 3D | ride | 225 cm | 229 cm | 230 cm | 375 and 297 cm |
| TSK - Box Tracking | ride | 439 cm | 442 cm | 443 cm | 1,336 and 9 cm |
| TSK - Box Tracking Close | ride | 453 cm | 450 cm | 449 cm | 223 and 263 cm |
| TSK - Box Tracking Small | ride | 405 cm | 407 cm | 408 cm | 207 and 455 cm |
| TSK WHAT THE Tracking | ride | 10 cm | 7 cm | 7 cm | 337 and 27 cm |
| ZigZag Tracking | ride | 7 cm | 6 cm | 5 cm | 128 and 45 cm |
| TSK 8 Tracking | track | 105 cm | 39 cm | 34 cm | 159 and 83 cm |
| World Map, all of its 135 s | ride | 20 cm | 15 cm | 14 cm | 951 and 157 cm |

A ride is the same at every frame rate. With hops, the bot of World Map was 2,392 cm away at 60 frames a second in the first minute. The four of "Box Tracking" run at 99% of the speed. AimPort plays them at 100% with all times changed to that (C-124), so the run that gives the places turns a bit differently at the first corner. That is as far apart as two runs of the source are.

**Straight paths, also of several spawn points [since 2026-12-30]** (`core/trainers/kovaaks/src/path/several.rs`). In 10 installed scenarios, 2 to 180 spawn points have one of their own, such as 3D Switching, Fireworks Flick and Multi-directional Tracking. Their bots move in another direction in each life. So each bot is divided like one with several slopes (C-073):
- There is a kind for each slope, length and first way of the paths, and it is as likely as its share of the spawn points. Nothing is rounded for that: two of them are the same if the game cannot tell them apart, because it keeps places in 32 bits. That makes 1 to 35 kinds. The level direction needs no kind: each spawn point looks so that the left of the bot is
  that direction, and the bot keeps this view (`LockRotationOnSpawn?`).
- A path to and fro between two waypoints becomes a movement to and fro, with the time that a round of the steered bot takes by the rules of KovaaKs. One to a single waypoint becomes a way that lasts as long as the run. The report says that the bot does not stop at its end.
- Most of these bots begin in the middle of their way, so their first way is shorter. In Aimbeast, all ways to one side last equally long. So the first way to the side is a movement profile of its own, and the second profile has the whole ways, begins with the other direction and lasts as long as the run (`CycleMovementProfiles?` with
  `MovementProfile01OverrideSwapTime`, `core/trainers/aimbeast/src/write/middles.rs`). A new bot takes its first direction after 0.15 s, but the time of its profile begins at once, so the first one lasts that much longer.
- **The way up or down** has a clock of its own, which begins once in each life (`InitFlySystem`), and a change of the profile does nothing to it [read in the code, `AB_M_BOT` 72792 and 102072]. So an event `ON SPAWN` with `FLY UP/DOWN` leads it over its first way: it flies as far as its power says, and then the game chooses the other direction for a whole
  way (102834 and 23998). A bot that first flies down needs `FlySpeedScaledAccelerationDeceleration` off for that, because the game never ends such an event on a way down with it (78812). Then the accelerations are shares of a speed, `acceleration × 500 / speed`, which come out the same (`Update Fly V2 Acceleration` 1953 and 2065). The game looks at the time of a flight in each frame, but at that of a way to the side only in every fourth one, so times of their own drift apart: by about 1 s in a minute of "VAI 1 Diamond Accel". So one of both leads the other one (C-073). If that is the flight, the ways to the side have no end, and the event `ON DIRECTION CHANGED (U/D)` with
  `SWITCH DIRECTION (L/R)` turns the bot around with its flight, and it needs no second profile. The first direction of the flight already counts as such a change, because the event at the start has used up the one that the game leaves out in each life (`Reset Bot Variables` 512), so the first side in the file is the opposite one. That was so in each life at 60, 240, 420 and
  960 frames a second. Both parts turn around in the same picture then [simulated]. `bots_fly_straight_lines` in `core/tests/conversions/rides.rs` checks that. Before, such bots flew ovals.
- **Rides to and fro** (`core/trainers/aimbeast/src/path/shuttles.rs`, since 2026-12-30). If the flight leads, the sides turn around later than it: the flight has its new direction at once, but the direction of a step only gets to the movement by a timer of three
  frames, which rings in every fourth one, and one frame after that (`UpdateNextMovementPosition` 65533, `ReceiveTick`). That is 10 to 19 ms at 240 frames a second [simulated], so each turn was a hairpin of 15 to 45 cm instead of 0, and the line wandered, by up to 1 m in a minute. Nothing can make up for that, because it depends on
  the frame rate. So a bot that nobody can kill in a run stands on an invisible block that glides from one end of its line to the other: that is a single movement.
  - **The line** comes from a played run of the source (`core/convert/src/trips/lines.rs`): its ends, the time from one turn to the next, the speed between them and the first turn. A movement counts as such a line if each turn is closer to the mean end than the way between two looks of the source at its waypoint (0.1 s, 0x14102a330), because the source itself turns
    around so much earlier or later, and if the bot is never farther beside the line than that. 61 installed files are like that, among them those of "VAI" and "Hewchy's VAI". `bots_stay_on_their_lines` in `core/tests/corpus.rs` plays all of them for a whole run.
  - **Two blocks.** All ways of a block last equally long, but the bot begins in the middle of its line. So a first block takes it from there to the first end. The second one waits at an end, takes over and goes to and fro for the rest of the run. It is higher than the first one by half of what a walker floats lower than usual (0.125 cm), so it is the first one below
    the feet, and the bot does not move up or down for it.
  - **Where the second one takes over.** A bot that comes from below would run into a block that waits there. So that is always the lower end. If the bot goes up first, the first block also takes it from the upper end to the lower one, in as few equally long steps as fit: three for a bot that begins in the middle. 
  - **At the ends** the bot of the source swings back without a stop. The block follows a curve that is soft at both ends (`EaseInOut` with a power, 0x142d32660), with the power at which it is as fast as the bot in the middle of its way: `speed × time / length`. That is 1.02 for a bot that turns around fast, which is almost an even speed, and 2 for one that
    speeds up for half of its way, which is the same movement. A way only ends beyond its time, and none begins in the same frame, so the block has to rest for a frame. The settings of Aimbeast allow a limit of 60 to 2,000 frames a second while somebody plays (`FPS_Limit_Spin`), so it rests for 1/60 s.
    In that time, the bot of "VAI 1" itself moves less than 1 cm. So the block turns around with the source at each of these frame rates. Its timer does nothing while the block moves, and ends about once in two such rests: a way can be over a frame early, because the whole frame counts in which it begins, and the last end before a turn still has to come before that. The next one is the turn. So if a frame is longer than 1/60 s, the next way begins two rests later and not half a way. Until the evening of 30 December
    2026, the block went evenly and stood still for 0.045 s and more, which looked like a longer bounce.
  - **The first block** rests for the same 1/60 s at its places, and gets to the end a whole frame before the second one leaves. **Limit.** On a computer with fewer than 60 frames a second, the first block can leave before the bot stands on it, and then the bot falls to the ground. With frames twice as long as that, this happens in 3 of the 61 files ("VAI 1 Grandmaster TE" twice and "VAI 15 Grandmaster TE"), whose block leaves right after the start. The second block takes over in all of the others [simulated].
  - **When it does not work.** If something is in the way of the bot or of what carries it, or if somebody can kill the bot, it keeps its movement and its flight as below, with the hairpins. **Limit.** 12 of the 59 installed scenarios of this kind have bots that somebody can kill.
- **How long the first way takes.** It begins from rest, and each later one with a turn that takes twice as long as getting to the whole speed. So from the middle of a path, it takes less than half the time of a whole way. In Multi-directional Tracking, where bots need 0.4 s for their speed, paths were up to 5 m beside the middle before that (`first_time` in `core/trainers/kovaaks/src/path/several.rs`).
- **Volumes** in which bots appear stay as they are, because each bot goes another way from there. An example is VT Widepulse Entry.
- **Floors and ceilings.** A bot of Aimbeast that looks for them turns around before them, and the waypoints of the source do not. So a bot whose body has room on its whole path does not look for them (`core/trainers/aimbeast/src/common/free.rs`). In "VAI 1 Master TE", each way was up to 0.07 s too short before that, and the bot left its line.
- **Turning points.** KovaaKs only looks each 0.1 s whether a bot has reached its waypoint (0x14102a330), and the frames of a real computer are uneven. A fast bot, such as that of "VAI 1 Master TE" with 18 m/s, gets 1.8 m farther between two looks, and its waypoint only counts within 60 cm. So its turning point wanders, and now and then it flies past its waypoint, by up to 1.4 m in
  runs with uneven frames [simulated; a user has seen it in the game]. **Limit.** The conversion always turns around at the usual place.
- What was wrong with these ways before: Until 30 December 2026, the shorter time came back with each round, so a bot that nobody hit flew away: in 3D Switching, it was up to 60 m high after 30 s. Besides, the pattern of the bot kept what its keys do in the source: that its times begin anew with each profile (C-013). The writer
  changed the times of one direction for that, so every second way was up to 0.3 s too long. The waypoints lead such a bot, and its keys change nothing [played by the rules of KovaaKs, also with a new profile each second], so now nothing of the old movement stays (`apply` in `core/trainers/kovaaks/src/path/read.rs`). That also was so for bots with a single
  straight path, in 13 other installed scenarios such as "VAI 1 Easy TE". In 3D Switching, a bot that lives for 40 s gets 24.3 m around at 240 and 960 frames a second, 27.3 m at 60, and 24.2 m in the source [simulated]. **Limit.** Each way ends with a frame, so it can be a frame too long. `bots_stay_on_their_paths` in `core/tests/conversions/rides.rs` allows no more than that.
- Spawn points without a path, or with one around more waypoints, stay with the bot as it is, and the report counts the paths that are lost. If there are several bots of which the same ones always come back, each keeps its place, and only its own parts are drawn there.

**Limits.** Bots that take turns are not divided, because the parts of one cannot take its turn together, and neither are those of a run without an end. If each bot appears once in a round, its parts are drawn by chance instead. Each kind is a file of its own, up to 35 for "Fireworks Reverse".

Until 30 December 2026, there was a workaround like this with at most 40 kinds and slopes rounded to up to 10 degrees. These numbers were made up, and nothing needed them.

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
`MainBBRadius` (`+0xd48` is 2, set only by the constructor), and three times that while the bot climbs (below). A bot also
arrives once it is within half its reach on the level, however high the waypoint is ("Arrived horizontally"), but not if it has a jetpack and something
solid is between it and the waypoint (0x14102a330 in 3.9.16). Then it waits for a random time
between `BotPauseTimeMin` and `BotPauseTimeMax` of that waypoint (`+0x238`, `+0x23c`, `FUN_1411d1fa0`; no wait if the least is 0
or the most is smaller), and heads for the next one, or the first one again with `LoopingPath`, or stops. Each time it looks, it moves on
by one waypoint at most. So a bot turns up to 0.1 s after it arrived, at every frame rate.

**Steering [confirmed in the same runs; climbing only read].** `FUN_1411da570` takes the direction from the middle of the body to
the waypoint, and its angle on the level from where the bot faces. It presses one key: ahead within 45°, right or left
from 45° to 135°, and back beyond that (`+0x750`, `+0x754`). The other of both directions keeps the key of the movement profile or of the limits for distances
[read in 3.9.16, 0x141039c40]. With `FollowAimAtWaypoint`, and with every other choice while it has no target, `FUN_1411c95f0` turns the
bot by at most `WaypointTurnRate` degrees a second, from the point below its middle to the waypoint. So a bot that flies moves that point
along the waypoints, and its middle above them. With `FollowAimAtTarget` it faces its target if it has one [read in 3.9.16, 0x141038ae0]. If the direction is more
than 30° above the level and the bot flies without `FlightObeysPitch` or has a jetpack, it climbs with its jump key (`+0x7ec`,
`FUN_14156dea0`), which ends at the next waypoint or below 30°. The jetpack only counts for a bot that does not fly. No installed bot with a path does.

**Curves at waypoints.** AimPort plays a round of the path step by step, in frames of 1/240 s, with the rules above and
the movement of the bot: its key adds its acceleration to its speed, up to its highest speed, and its friction on the
ground turns its speed toward the key while it walks [read in 3.9.16, 0x141041340]. One that flies moves along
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

**Counts** (30 December 2026, 1,867 installed scenarios). 11 get a movement to and fro, 7 a ride (World Map, ZigZag Tracking, TSK WHAT THE Tracking and the four of TSK Box Tracking), and TSK 8 Tracking a track. None hops any more. The 2 Flow Fix Osu scenarios lose their paths, because
their bots take turns. In 10, such as 3D Switching and Fireworks Flick, each of several spawn points has its own path, and there is a bot for each direction of them.

**Lost, and in the report.** The bot moves on ten times a second and rests in between, and one that goes round and round keeps its speed in corners. After a kill, the next one waits for its block. A bot follows its path even while it fights. One that falls does not move up and down along
its path. Paths of a single spawn point that do not come back, paths that only some movement patterns follow, and paths of a bot that is not
alone are lost. Nothing of it was tried in the game.

## C-052: Tracks of launch pads

**Aimbeast [confirmed]** (`core/tests/recorded/aimbeast/launch_pads.tsv`, C-041). A `LaunchPad` is a box of 96 × 96 ×
13.2 cm at scale 1, from 3.4 cm to 16.6 cm above its place, which grows with its scale and turns with it. When a body
begins to touch the box (`ComponentBeginOverlap` of its trigger box), the pad replaces the whole speed of the body,
level and up, with `MinHeight` to `MaxHeight` cm/s in its direction: up, turned by `DirectionX` (roll), `DirectionY`
(pitch) and `DirectionZ` (yaw), and then like the pad. So a pad that is turned like the way and has `DirectionY` -90
sends the body along the way. With `ShowinGame?` off, nobody sees it. It works for bots and the player alike. A body in
the air without gravity and without keys keeps its speed, because nothing slows it down (C-037).

**The track.** A bot that follows a path (C-051) gets no gravity, appears in the air, has no movement of its own, no `MovementAcceleration` (C-012), and
keeps its health. Until 2026-12-30, it kept its acceleration, braked after each pad and stood still before the next one or crept past it. Invisible launch pads lie along its way, one after the other, each turned like the way where it lies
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
- The engine sweeps the body along its way in each frame and reports each box that it crosses, one after the other [read, 0x142b9bcc1 of Aimbeast], and the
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
  first gate and no other, so that this gate fires at once **[read in the code]**. All bots are made at 0, 0, 0 before the run and lie
  disabled there (`Add Bots To Pool` in `AI_Spawner_Manager` 34 to 38). A bot that appears is one of these, made anew or not: its collision is
  switched on (`AB_M_BOT` 5478 and 5499, 0x142a494b0, which compares its touches at 0x142a495c6), and then it is put at its place
  (5480 and 5501, 0x142a497a0 called at 0x140b71040). That ends all touches of before and tells it all that it touches there
  (0x142b9bbd0, then 0x142b81170 and 0x142b78780) before anything else happens. The pad keeps the new speed for its next movement (0x1429fd730), and
  nothing until then takes it away. A pad that is made after a body compares its own touches as it begins (0x142a3498e in
  0x142a34810), so the order in which both are made does not matter.
- It fires each time that the bot comes back, also if the bot never left the box: as the bot dies, its collision is switched off (5613), and
  that ends all of its touches (0x142b9bc6a to 0x142b9bc71, 0x142b9c7d0, 0x142b7a2c0). So nothing is left from the last life.
- All that comes from the timer of `Spawn AI` (`AI_Spawner_Manager` 295), after all movement of a frame (0x143078ec0 at 0x142d60503). So the bot moves
  with the speed of the pad from its first movement in the next frame on, and the simulation does the same (`Came::Appears` in `core/simulation/src/stage/fields.rs`).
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
than the limit, a block that goes round stands for it instead (C-051). Rows of gates beside the middle row that aim back to the line at a small angle, like a guide
rail, could keep such a bot on the track [not built yet].

**In the real map.** That check looks at the pads near the last one and at nothing else. So each finished track is also
played for 60 s with the walls, zones and all pads of the map, by the same simulation that plays zones
(`simulation/src/zones.rs`), with the bot moved like in Aimbeast, where nothing slows it down between two pads. The bot
has to get from each pad to the next one, and never leave the box around its track by more than the drift and its radius.
In a sharp turn it may touch the pad before once more, which sends it the right way again. If a track with gates at the
bends fails this, the one with evenly spread gates gets its turn, and then the block that goes round.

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
gets there is not checked yet, so such a player keeps the block. Otherwise a block stands for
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
  letter of its map, so it kept the hops of that time. ZigZag Tracking has a wall 16 cm behind
  its target, where the bot was pressed against the wall, missed the next gate and flew away for good. A point far below
  the eyes also gets lower with each layer, and may end up in the floor. If anything is in the way, the layers go towards the
  player instead, by the same steps, and the bot looks a little larger there. A layer never lies nearer than half of the
  distance to the player. If that is blocked too, the path keeps the block.
- At most 4 layers. A path that needs more keeps the block. The report says how much farther the farthest part lies.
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

**Counts.** Since rides come first (C-051), only TSK 8 Tracking still gets a track, with 28 launch pads. Before that, World Map had one with 619 of them, of which the farthest lay 360 cm farther away, and ZigZag Tracking one with 31. The Flow Fix Osu scenarios need more layers.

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
`MapScale` and the scale of the brush, turned like the brush, in units of the map (0x1409d8f60). Since 2026-12-28, that goes for all of them here. Before, a cut block became as long as its highest corner, and one without a corner above 0 had no solid. Cut cubes show it (their full sides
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
  bot faces the player, so `Mimic` moves to the same side of the room **[read in 3.9.16]** (0x141035f80). Its own strafes run on unseen.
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
  `LOSReactDurationMin` to `...Max`. Then it goes on. The end of a reaction also ends `LOSReactCooldownTime`, so it can react again at once
  (0x14102af60 in 3.9.16). A duration of exactly 0 never ends (0x141030e00).

**Conversion.** Nothing in an Aimbeast bot asks for its sight of the player **[read in the code]**.
- A bot that dies at the sight of the player gets the mean of that time as its life time (C-043), from when it appears. 2
  scenarios: Valorant Fireworks Flick Horizontal - Far (0.8 s) and Avasive Micro Reflex Adapt (0.7 s).
- A way back that lasts less than a frame, but not exactly 0, shows nothing, so it is no loss: ADJUSTTRACK - VALORANT and its Easy version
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
- The angle to the side between its view and the place where it expects its target is below `ShootFov`, and a move of its hand goes on.
- Its time to react is over since it saw the target. Only the style `Sniper` also waits for `MinShootDelay` to `MaxShootDelay` (0x1410317d0 in 3.9.16).
- The spread of the weapon is small enough for the distance. The limit is drawn anew each time that the bot expects something new (C-108).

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
- **Bullets.** With `SEMI AUTO`, each pull shoots `BulletsPerShot` times at once, each time with its own chances (`AB_M_BOT` 35894 and 32022).
  With `BURST`, it shoots `BurstBulletsCount` times, `BurstInterval` apart (29663 and 80 to 341). Any other weapon shoots once (326).
- **Damage.** Each of these does its damage once (L56-104). An invincible player takes none, but is pushed.
- **Projectiles** start with the velocity that leads to the chest of the player, and `Shot By Bot` lets them hurt the
  player, also by their splash (`AB_Projectile`).
- **Pushes.** `GroundKnockback` or `AirKnockback` times 100 is added along the shot, for a player on the ground or in
  the air.
- **Death.** The player starts again at a random spawn point with full health, or the run ends (`OnPlayerDeath`).
  Nothing in a scenario takes points away for damage or for a death.
- **When.** It pulls the trigger in the moment in which it appears (`InitializeBot` 72750), and then every 60 / `FireRate` seconds. Each pull sets the
  timer anew (95867 to 95932), so the time is always a whole number of frames. A pull does nothing if the first thing on the line from the muzzle to the
  middle of the player is not the player (`IsBotInCover?`), but the timer goes on.
- Of the 829 bots in the installed scenarios and their folders, 2 may shoot (2026-12-28). In "CHASE BOT TRACKING MIYU TSUKI", such a bot stands behind a wall at the
  end of the way, and only shoots once the player gets there. In "ZOMBIE VIJIVANIE", all bots are `HUMAN`, whose muzzle is not known, so they do not
  shoot here.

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

**KovaaKs [read in the code of 3.9.10].** A projectile with `Explosive` explodes at a wall when it has no bounces left (C-029). The explosion
hurts everybody within `Radius`, with `BlockedByWorld` only those whom a wall does not cover, also the player who shot, by the damage at that distance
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
- Projectiles that bounce (they never home in in KovaaKs either, C-109): a weapon of Aimbeast has the speed, gravity, size and explosion of its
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
| `Dome` | a dome of the same size with 8 rings of 32 flat pieces (see below). `SM_Dome` is half of a ball around its place, 100% of its height outside and 90% inside **[confirmed in the files]**. Until 2026-12-26 the lid began at 85%, so the player of "REVENGE - LinearClick", who starts at 88.5%, stood in it and only saw a wall |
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
- **plates** otherwise, one for each flat piece. They follow the round outline. The wall of a flat dome is aslant, and a box is not, so the ends of its plates stick out by up to 4.4% of its height, if it is 8 times as wide as high **[measured]**.

In AimPort itself, a ball has as many flat sides as two domes: 16 rings of 32, like the one of KovaaKs. Until 2026-12-30 it had 12 rings of 16, and until 2026-12-27 it had 4 rings of 8, so the hills of "REVENGE - AIRTRACK" looked like pyramids, and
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

**Water stops looks [read].** The part of the object that shows it has the usual settings of its class, which stop everything (`BlockAllDynamic`, 0x142ba2cc0), because neither its own class (0x14111e810) nor its Blueprint changes that (`MapCreatorWaterInstance` only chooses the mesh `water_cube` for it), and it does not take the milder ones of its mesh
(`bUseDefaultCollision` is off). But `water_cube` has no simple body, only 12 triangles. So characters and shots go through it, and what asks for triangles ends at it from outside, such as the looks of bots. AimPort plays it like that, and the report of a conversion says that it gets lost.

**Large meshes that are not flat.** Their triangles are split into parts that share corners. The 931 meshes have
21,625 such parts, 20,065 of them with 10 or 13 corners: the strokes of letters. Each part becomes one box: it lies on the
largest triangle of the part, with a side along that side of a triangle that gives the smallest box. A part with more
than 32 corners (65 of them, the largest with 5,074) is cut into up to 8 slices across its longest direction, with a
box for each. So such a map gets 972 to 1,122 more blocks, less than for a drawing (C-053), and no limit is needed.

**Props that stop nothing.** 122 scenarios have props without `EnableCollision`, of 54 kinds. Until 2026-12-28, all of them were
scenery. Now only those are for which the file says `false`: the setting is on by default (C-107). 44 installed scenarios have props that do
not say anything, most of them the prop `Window`. They get the same shapes, as scenery: in Aimbeast that is solid, or left out where it would stop shots at the bots (C-024). KovaaKs lets shots pass, so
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
`INSTANT` it then adds about half of the missing bots at once and the rest in the same way 0.02 s later (docs/app.md), and with `NORMAL` one each 0.02 s until all are there. The groups of the spawn points (`AISpawnPointsGroups`) only say where a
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
collides is the capsule of the bot, not its target, which can hang above it. Its middle is at the bare place when the game asks: `CapsuleHeightMin` above the ground,
without half of its height, which only comes on top afterwards (0x140b70d15, 0x140b70e09 and 0x140b70f06 ask, 0x140b70dc6, 0x140b70f6e and 0x140b70fc9 add it). So a bot without `SpawnInAir?` is
always halfway in the ground then: rule 4 never lets it appear above any ground, and rules 2 and 3 move it out of the ground and do not add anything.
The simulation does that since 2026-12-28. The conversion below does not yet: it still asks for the place with half of the height.

To the side it only tries the first of the eight places, because the bots wait in a pool and have begun to play before that (0x142d53591 and 0x142d536bf, `AI_Spawner_Manager` 34 to 39).
Close to the seam of two platforms, the rounding of the library decides where the bot goes (see "Way out of triangles").

**KovaaKs [run].** It has no such rule. It tries a spawn again in the next frame if a trace hits another character (C-027),
but the trace does not ask for walls.

**Conversion.** AimPort knows the map, so it applies the rule itself, once for each spawn point and each bot:
- The capsule of the bot stands on the ground below the point, or has its middle at the point for a bot with
  `SpawnInAir?`. Its size is the one of the bot. A block touches it if it reaches more than 1 cm into it.
- `DO NOT SPAWN` drops the spawn points where a block touches it.
- The two rules that adjust the place move it like the engine does [read in the code, 0x142d53320 and 0x142d4ee50]: the
  shortest ways out of all blocks that touch it are added up, and the bot moves up or down by that, or else sideways, or
  else both, whichever is the first that is free. If none is, one rule drops the point and the other one keeps it as it is.
- A block is one mesh in the game, but AimPort cuts some into several bodies, such as a ball into 12 slices. Only one way out counts for all of them: the shortest one with which the bot is in none of them. If there is no such way, all are added up. Before 2026-12-29,
  they always were, so the target in the middle of GRIDSHOT 5X5 - STATIC - DYN SIZE, which begins in a small ball, was 4.2 m in front of its spawn point. Now it is 65 cm in front of it, and 52 cm in the original **[played in the simulation]**. No other of the 418
  installed scenarios from the Workshop changes.
- A bot whose points would all be dropped keeps them, because KovaaKs needs one, and the report says so.

**Bots of KovaaKs that only fly up and down.** Where a bot begins in a wall, its first movement gets it out in KovaaKs, and in Aimbeast too if it moves to the sides. But a flight of Aimbeast only moves the target, without its body and without a sweep (`FlyUp/Down_TL`, `AB_M_BOT` 78277 and 78658)
**[read in the code]**. So a bot that does nothing else never leaves the wall, and nothing solid stops it. It only looks for walls above and below along a line from the middle of its target (`LineTraceSingle`, 52204 and 53397). The bots of six "TSK - SYV" scenarios begin with their middle 0.002 cm before the side of a wall. KovaaKs puts them 40 cm away from it, and they
turn at the edge of the ceiling, which ends 8 cm before that middle. In Aimbeast, the line missed that edge, and they flew on, up to 713 m away. Since 2026-12-29, AimPort writes the spawn point of such bots where KovaaKs puts them: out of everything that stops characters there. Blocks that stop nothing in KovaaKs do not count, although they are solid in Aimbeast, and a target that never flies stays where it is. These six are 79 to 87% like the original now, instead of 24 to 29% **[played in the simulation]**. They still turn around up to 5 m before the
floor and the ceiling, because their conversion looks that far ahead for a wall (C-075). Nobody has looked at that in the game itself **[not confirmed in the game]**.

**Limits.** The distance to a block is exact for upright boxes. Next to an edge of a slanted or round block it can be too
short by a part of the radius. Other bots and the player are no blocks. The random size of a bot counts as its mean. A bot
that only comes into a block later, by falling or by its movement, is not checked in either game.

**Counts.** In 24 of the 418 installed scenarios from the Workshop, blocks move bots away from their spawn points (2026-12-29), such as DMR, ICY STRAFE and VAL ASCENT [A] DEFENSE STRAFE. In ICY STRAFE, bots appear within 2 cm of where they do in the
original, seen from above **[played in the simulation]**.

## C-064: Runs that end at a miss

**Aimbeast [read in the code].** `EndGameOnMiss?` ends the run once the misses reach `EndGameOnMissCount`, cut to a whole
number.

**KovaaKs.** It has no limit for misses, but authors build one. In the 9 installed Nevermiss scenarios, such as VT
Controlsphere Novice S5 NeverMiss, the player has one life (`PlayerMaxLives=1`) and a weapon that shoots very fast
projectiles, which explode at a miss and kill the player [confirmed in the files]:
- An explosive projectile explodes at a wall when it has no bounces left, but at a bot only with `ExplodesOnContactWithEnemy` (C-029)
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
- A shot that hits nothing at all, such as one into an open sky, does not explode: it is just gone after `MaxTravelTime` [read in 3.9.16, 0x141079750].
- Anything else that kills the player costs one of the lives too.

**Counts.** 4 scenarios: NEVER MISS, REFLEX CLICK 10 TRIES, SIXSHOT NEVERMISS and SPHERE FRENZY BAZ 10S 1SHOT, all with one miss.

## C-065: Bots that stop after a blink or a change of direction

**Aimbeast [confirmed, 2026-12-28]** (`AB_M_BOT.txt`). The event `FREEZE` sets the speed of a bot to 0 for the time that its power
gives (offsets 27174 to 27348), and then to `MovementSpeed` (17504). Another one within that time starts it anew, because the
wait is a `RetriggerableDelay`. It can come from `ON BLINK`, which fires at the end of each blink (13370 to 13381), and from
`ON DIRECTION CHANGED (L/R)` or `(F/B)`, which fire when the next direction differs from the one before (`Check Next Movement
Changed`, called at 66013). In the air, that needs `ForceMaxAirAcceleration?` (67292). A pause between two ways is a direction as
well (55143), so such a turn fires twice, at the start and at the end of its pause. A bot without `EnableBlink?` never blinks, so
an event from its blinks never comes.

**KovaaKs.** Nothing starts an ability of a bot after another one or at a change of direction [read in 3.9.16: only one place in the frame of its
controller tries its abilities, 0x14102fd40 and 0x141039790]. A bot can stop again and again by itself (C-049).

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
and back takes one of them at first and never changes it by itself, because the game starts no timer for 0 s or less (`K2_SetTimerDelegate`
0x142a18700 only warns, and 0x143071620 clears the old timer and adds none).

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
appears, only the sum at the kill. A bot which loses its last health by itself gives no points: that damage is
its own (0x1410703a0 hands the bot itself to 0x14106bbf0 as the one who does it) [read in the code].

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

**KovaaKs [read in the files, played in a simulation; the rules read in 3.9.16].** The player of Revolving Tracking and of its slow version has no
acceleration, no friction and no jump. It falls down a slope into two rings that are open to each other, and glides in
a figure eight around the two bots. The wall between the rings only stops shots. Each bend of a wall takes away the
part of the speed that leads into the wall. The bots shoot projectiles at the place where the player is, which mostly
explode at the wall behind it, so each one pushes the player forward. A simulation of the circuit gave a mean of 985
cm/s, whatever the first speed was.

The game slides a body along a wall with the part of its way that does not lead into it, up to two times in a step (0x142b48b70, 0x142b79190). At the end of the step, the speed is the way divided by the time (0x142b3f7f0). That is where the speed gets lost.
The arena moves everybody like that (`core/physics/src/ground.rs`).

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
The push of an explosion was read in the code (`FUN_14122b330`, `FUN_1412038d0`, in 3.9.16 0x14108aca0 and 0x141063300): 45 cm/s away from it at any distance
up to its radius. The damage of the explosion pushes too, away from a point 100 cm below it (0x141063480, C-109). **[run]** Its level part always has that whole length, straight away from the explosion as seen from above, also if that is higher or
lower: 5,000 random pushes by the game's function in 3.9.10 and as many in 3.9.16. Until 2026-12-27, such a push was too weak.

**Limits.** The speed changes less than in KovaaKs. The
user also fell off the map a few times before this change, probably at the slope at the start [inferred].

**Lines through blocks.** Since 2026-12-28, they follow the library of shapes of KovaaKs (`Ray`). Here, that is the depth below a player, the way downhill that comes from it, and how far an explosion gets before a wall. So converted glides can change in their last digits, and at the edges of blocks. No conversion was compared yet.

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
kills it comes to nothing before that (`14106.c` 8035). In the frame in which it loses its target, a bot neither chooses new keys nor aims, but it
keeps those of the frame before (0x14106db20 and 0x14106dc80), and so does the simulation. A bot that follows a path takes nobody. 63 installed scenarios have such bots with a distance and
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
the start, which the report says. The distance to others of its team is a value of its own (`Pattern::mate_distance`), and the rules
of the arena play it (`constants/kovaaks/targets.json`). A bot of Aimbeast only knows the player, so a conversion leaves it out and says so.

**Always back [since 2026-12-30]** (`core/trainers/aimbeast/src/distance/mates.rs`). If the shortest distance is longer than the whole map, a bot goes back wherever the others are. Then the same distance to the player does the same, because the player is never that far away either. "Back" is the way against the view of its spawn point for both. 14 installed scenarios have such bots,
such as VT Pasu Viscose Advanced S5, the four "1w4t Pasu Raspberry", the "Pasu Perfected Goated" ones and both "eth Pasu Micro". They fly back and to the side at the same time, until they reach the wall behind them, and then along that. Until then, the conversion only let them move to the sides.

**Why it matters.** 279 KovaaKs scenarios have bots with `NoAiming` that move. Until now, all of them went around the
player. In "KovaaKs Sandbox Intro Scenario", the bot came down the front of the stairs on the right that way, which the
user saw on 2026-12-21, and in KovaaKs it never leaves its line.
A simulation of its strafes over the stairs came down the front in 8 of 32 runs before, and in none now.

**Limits.** Searches for the distance that a bot keeps (C-038) still take the way ahead for the way to the player. A bot that does aim also takes one of
its team until its eyes find an enemy. They look every 0.5 s (C-108). Whether the player counts for bots of the player's own
team was not read for these searches, so AimPort only takes other bots there. A bot whose slots have different teams keeps
to nobody.

## C-072: Check of how bots move

**What it does [simulated].** `cargo test --release -p aimport-tests --test movement -- --ignored bots_move_the_same --nocapture` plays the bots of all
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
part up and down, with the speed and the acceleration of each. A bot with `FlightObeysPitch` needs no `AirControl` for either, and its keys also add `MaxSpeed` in each second (C-100). `Movement::divide` in `core/contracts` makes a plain flight of such a one with all that belongs
to it, for slanted lines, for paths (C-051) and for the writer of Aimbeast. 301 installed scenarios have such bots, 112 of them with another `AirControl` than 1. Aimbeast
gets a control of 1 for all of them. If the bot is faster to one side (`BackSpeedMult`,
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

**One part leads the other** (`aimbeast/src/wall/slopes.rs`, since 2026-12-30). A bot of Aimbeast turns each part of its movement around by itself: at another moment, and at
other walls. So only one part does that, and an event hands each of its turns on to the other one, whose own ways have no end and which looks for nothing.
- **The level part leads** with `ON DIRECTION CHANGED (L/R)` or `(F/B)` and `FLY UP/DOWN` with a power of 0 [read in the code]. The event fires in the frame in which the new side really counts (`Check Next Movement Changed`, called at 66013), so the
  time from there to the movement is always the same. With a power of 0 and a `MinimumDistanceThreshold` of 0, the bot is sent nowhere (`Force Fly Up/Down V2` 103405, 103485 and 103168). That is over after one frame, and then the game chooses the direction that it did not have (78417 to 78554, 23998 and
  `FlyAvoidRepeatingDodgeDirections`). Any other power is one up or one down, so one of the two turns would take a frame longer and the line would drift. The first side of each life does not count as a change (`Reset Bot Variables` 501).
- **The flight leads** with `ON DIRECTION CHANGED (U/D)` and `SWITCH DIRECTION (L/R)` or `(F/B)`. The side then only counts at the next ring of its timer, which is 1 to 4 frames later (C-051), so that is less exact.
- **Which one.** Where nothing is in its way, the level part. At walls, the one whose look meets them more directly: a level look never sees a floor, and one up or down never sees an upright wall. A bot that waits for its first hit is led by its flight if that sees
  its walls, because a flight that is sent nowhere while the bot rests never ends (78202).
- **How far it looks.** As far as to the wall from where the bot still has the way that it needs to slow down. The share of the ranges is 1, because any other one delays a turn by 0.05 s (L2850). The bot has the version 1.9, because the looks of older
  ones have a fixed end (L8508). If that look misses the wall, the part cannot lead.

Before, each part looked for walls by itself, and only walls straight across a slope worked. So the bots of 12 installed files left their lines by about 6 to 37 m within a minute, such as those of "tamAngleSmoothness", "Multi Angle Smoothness" and "REVENGE - LinearClick".

**Played** by the simulation, for a minute each: 8 of the 12 files above now stay within 7 to 58 cm of their lines, such as "tamAngleSmoothness" with 19 cm. With nothing in the way, a bot is at most as far beside as it gets in the 3 frames that its sides need, which are 6 cm at 240
frames per second (`bots_that_die_turn_around_at_once`). None of this was seen in the game.

**Still open.** One slope of "tamAngleSmoothness Extra Small & Slow Horizontal" goes through its wall in the simulation and leaves its line by 7 m, and one of "Multi Angle Smoothness" by 2 m. "Frog House Smooth" and "Fireworks Reverse" still leave theirs.

**Limits, and in the report.** If a slope ends at an upright wall on one side and at a level floor on the other one, no single look sees both, so each part turns around by itself and the bot leaves its slope. That is also so if nothing says how the bot begins, because
it may then begin along the opposite slope, unless it is divided as below.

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
character with the switch passes through all others, and capsules pass through its capsule.

**The parts of a body stop others too [read in the code of 3.9.16 and in `DefaultEngine.ini`].** The shapes of `MainBB` have the profile `Pawn` (0x14105d270), which blocks the kind of a capsule, and nothing changes that for a character with the switch. A capsule without the switch blocks their kind too (0x1410717e0). So a character without it is stopped
by both the capsule and the shapes of others (one that never got a profile only by the capsules, see "The body before the first crouch"): a head above the capsule, the corners of a box, and also the shapes of somebody who has the switch. Nobody can stand on them or step up there, as on a capsule (0x142b58fe0, 0x142e76900). Nothing else of a character answers to a capsule:

| Part | Its answers | The capsule of another one | A projectile |
|---|---|---|---|
| capsule | `Destructible`. It ignores projectiles, and with the switch also `Pawn` and its own kind (`FPSCharacter`, 0x1410717e0) | stops it, if neither has the switch | - |
| shapes of `MainBB` | profile `Pawn` | stop it, unless that one has the switch | stop it |
| model, with `MeshHitDetection` or on a character that never got a profile | profile `Pawn` (`CharacterMesh0`) | stops it, unless that one has the switch | stops it |
| shapes of `ProjBB` | profile `ProjHitBox`, which ignores all but projectiles | - | stop it |
| balls of a melee attack and of a dash | the kind of projectiles, and only touch `Pawn` and `Player` (0x14103c480, 0x14103d510) | -, a capsule ignores that kind | -, a projectile ignores that kind |

A sight has no body in the level. The arena plays that: round parts as capsules (`Seen::lumps`, `Arena::pads`), and boxes, pillars and the meshes of a model with their flat sides (`Part::trunk`, `Trunk`). 

**Who asks which parts when looking for room [read].**

- A teleporter puts the capsule itself somewhere else for a moment and asks what stops it there (0x142a0c050, 0x142d45350, 0x142d431e0, 0x142d40e60). So all parts of others count that stop it on a way too. AimPort does the same (`Figure::free_step`).
- A new life only looks for objects of the kind `Pawn` with a ball (0x14106e520, 0x142d36520), so it asks the shapes of `MainBB` and the model, but neither capsules nor the shapes of `ProjBB` (`Arena::is_clear`). It then puts the character there without looking for another place.
- Standing up asks with a line for the channel `Visibility` (0x1410747b0), which all parts of characters ignore. So only the map counts.

**Aimbeast [confirmed]** (`AB_M_BOT.txt` L6757). With `EnableBotCollisions?`, the capsule of a bot blocks others of the kind
"Pawn". 1 of 78 installed bots has it. **[read]** The game asks the switch before it reads it from a new file (L5477, L5485, L5852), so it only counts
once the same bot comes back with another file, and never with a single kind of bot (docs/app.md).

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

**The key down [read in the Blueprint `FPSCharacter`, 5863 to 5893].** A character of KovaaKs only holds its crouch key if its profile has `CanCrouch` (`CanCrouchByProfile`, 0x141402c30). Without
that, a flying bot goes up with its jump key and never down, so it ends at the ceiling. Every flying bot of a conversion gets `CanCrouch`. It does not crouch by that: its body only gets lower
on the ground or with `CanCrouchInAir` (0x1410421c0), which stays off. So its size, its speed and its camera stay the same, and `CrouchOnGroundFrequency` and `CrouchInAirFrequency` stay 0. Until 2026-12-29, it was off, so in 51 of 97
installed scenarios the bots flew up and down with less than a third of their speed, because most of them were under the ceiling. With it, 153 conversions with flying bots are 85.8% like the original in the measured numbers, and 79.7% without it (2 runs of 40 s each).

**Conversion.** Every bot that flies up and down gets the switch, so the weights only count for the first direction, as
those of the sides do (C-040).
A bot of KovaaKs only begins upwards in its first life. A later one goes on with the other key than the last one (C-023). So one that lives more than once gets both weights and begins at random, and the others the weights 1 and 0. Until
2026-12-31, the report said so, but the file always had 1 and 0, and such bots were mostly above the player: those of "VT Aether Novice S5 Bot 2" 466 cm after one second on average instead of 71 cm.

**Ways by events [read in the code]** (`FlyUp/Down` in `AB_M_BOT`, 74059 to 74329). A `TIMER` with `FLY UP/DOWN` gives the target a way as long as its power, but at least `MinimumDistanceThreshold`, up if
the power is above 0 and else down. So with powers from -500 to 500 and a threshold of 200, 40% of all ways have 200 cm, and the mean is 290 cm. The conversion flies up and down for times with this mean, from the shortest
way on. Until 2026-12-29, it took a power below the threshold as it was, and 350 cm in the example. In PRECISE SPHERE HARD (100 and 450), each way was over after 0.67 s instead of 3 s. All 50 installed bots with such
an event end each way before the next one (`ForceFullMovement?`).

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
- A bot that has no acceleration in one direction keeps `BrakingDeceleration`, because it could not turn around with
  the other values.

**Ways down without a speed.** With a `FlightVelocityDown` of 0, the key for down does nothing in KovaaKs, but the gravity of the bot still pulls it down: it stops nothing at once then (C-100). So its way down is a fall. Until 2026-12-29, AimPort wrote 0 as its speed
down, and all four "VT Smoothbot" scenarios flew up to the ceiling and stayed there for the whole run. Now `FlyDownAcceleration` is its gravity, and `FlyDownSpeed` the speed that it reaches with that on its longest way down. They are 85 to 89% like the original
then, instead of 63 to 65% **[played in the simulation]**. They fall a bit faster: gravity also counts here while KovaaKs keeps the speed of a bot that holds a key. In the pauses between, it still does not sink, and the report says so.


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
reader took several lists for a random choice. Now they become one list again: the first bot of
each, then the second of each, and so on, each with its place. Lists that choose at random still count as a random choice.

**Places with lists of their own: what KovaaKs does [read in the code]** (0x14102ad60). Each slot has its own rotation, with its own counter. When a bot dies, only its slot goes on: it takes
the next entry of its own list, and begins that anew as soon as it is over, whatever the other slots do. In "cA x-axis flick", the left targets have a list of 56 entries and the right ones one
of 41, and both lead from the middle to the sides and back. So a hit on the left brings the next left target, and nothing changes on the right.

**What Aimbeast does [read in the code]** (`AI_Spawner_Manager`). It has one list for all bots and one counter (`CurrentRndN`, 1634 to 1782 and 3156 to 3252). Whenever a bot is missing, the next entry of the
list appears. Nothing in the spawner knows which bot has died: `OnBotDisabled` only puts it back into the pool (10413 to 10541). Each entry has a group of spawn points, and chance draws one of the
open points of that group (`GetNextSpawnPoint` 164).

**Why one woven list fails.** The first way was to weave the lists together: the first entry of each slot, then the second of each, and so on, each with the points of its slot. That is only right as
long as the player hits left, right, left, right. If the right target is hit first, the next entry is one for the left, so two targets are on the left and none is on the right. That is a step off, and
it stays so until a second hit out of turn makes up for it. With a player in the simulation who does not always take turns, both targets were on the same side in 39% of the moments, 50% with the random
choice before that, and never in KovaaKs **[played in the simulation]**.

**The way: a hidden teleporter for each place** (`core/trainers/aimbeast/src/spawn/sides.rs`). Something in Aimbeast has to count for each place alone, and only teleporters do: each remembers which of its ways out comes next
(`Current Teleport Index`, `Teleporter` 1761 to 2227). So the lists are not in the spawner any more, but in the map. High above everything else, there is a row of teleporters that nobody sees
(`ShowInGame` off, `Main_GI` 63277 to 63315), 10 m apart. Each new target goes through two of them.

1. **Which side.** Each place has one spawn point, in a teleporter of its own, and all of these points are in the same group. `SpawnOverlapProtectionDurationType` is `BOT LIFETIME`, so the point of a place is
   closed as long as its bot lives (`Spawn AI` 4646, `InitDisableSpawnBotLifetime`). With one bot for each place, only the point of the bot that has just died is open. So the next bot always appears there.
2. **Which entry of the list.** This teleporter has the whole list of its place in `OutIDs`, with 56 numbers on the left and 41 on the right, in the order of the source. A number may be there several times. It
   takes the next one each time that somebody gets in, and begins anew after the last one. Only bots of its own place ever get in, so a hit at one place never moves the list of another one.
3. **Which point.** Each number leads to a second teleporter, one for all entries that have the same points. It draws one of its ways out by chance (`RandomizeOutIDs`, 690 to 722). These are up to 48 points
   in the area in which the target of the source appears.
4. **When.** Both jumps happen in the call that puts the bot at its spawn point, before the game shows it (`Respawn Bot At Location & Initiate` in `AB_M_BOT`: first 922, then 1400). So nobody ever sees it up there, and it
   makes no sound there: the sound of a spawn comes after that, from where the bot is then (1128 to 1202 there), and teleporters have neither sounds nor effects. The bot is in its place in the moment in which its life begins, so its time to
   kill, its score and its events are the same as without teleporters.

This is what both counters do for a left list A1, A2, A3 and a right list B1, B2, next to a woven list (A1, B1, A2, B2, A3, B1, ...):

| Hit | Left | Right | Next on the left | Next on the right | With a woven list |
|---|---|---|---|---|---|
| Start | A1 | B1 | A2 | B2 | A1 and B1 |
| Right | A1 | **B2** | A2 | B1 | A1 and A2, so both are on the left |
| Left | **A2** | B2 | A3 | B1 | A2 and B2 |
| Right | A2 | **B1** | A3 | B2 | A2 and A3, so both are on the left |
| Right again | A2 | **B2** | A3 | B1 | not possible, nothing is on the right |

**Targets of other sizes.** The size of a target belongs to the bot, and the one list of the spawner chooses that, so it cannot follow two lists. So there is only one kind of bot, as large as the smallest one of the
source. A larger target is closer to the eyes of the player instead, in the same direction: at the share of its distance that the small one has of its size. A ball with 90 cm of radius at 100 m and
one with 60 cm at 66.7 m look exactly alike from the same point, and a shot hits both in the same way. This only works for a player who cannot move.

**When it is used.** The bots of all places have to be round, without a head, stand still without gravity, and be the same but for their sizes, their points and what all bots of a scenario share in Aimbeast anyway. Each place needs points of its own, all bots
need room there (`FindTeleportSpot`, 0x142d53320), and no launch pad, teleporter or deadly zone may be near them. Sizes may only differ if the player stands still. Nothing else may decide where bots appear, such as where the player looks. All others keep the woven list:

- **The woven list.** If the lists have different lengths, it has as many turns as it takes until all lists end together. If a run is over before that, it only has as many as a run can have: after each
  death, a slot waits for its bot at least `MinRespawnDelay`, so the sum of these waits is the shortest time for some turns. With a time limit that kills make longer, only `most_turns` in
  `constants/kovaaks.json` ends the list. The report says that one order stands for all.

**Limits, and in the report.**

- **A run that is only restarted goes on in the lists** where the last one has ended, because nothing puts a teleporter back: `RestartSession` (`T_HUD` 7080 to 8309) begins the spawner anew, and that resets its own counters and the
  spawn points (5971 to 6663), but no teleporter. So the first targets of such a run are not those of the first entries. In "cA x-axis flick", they may be at the outer level instead of the middle. Each side still
  goes through its own list. Going to the main menu and starting the scenario from there builds the map anew, and then both begin with their first entries. No event of a scenario can do that either.
- **One wait for all.** Each place waits for its next bot by itself: with `BOT LIFETIME`, its point opens again `SpawnOverlapProtectionTime` seconds after its bot has died (`Disable Spawn` in `AB_M_BOT`, 7739 to 7745), whatever
  happens at the other places. But there is only one such time, and KovaaKs has a delay for each bot. So all places wait for the mean of the delays in the lists, where each place counts as much as the others. A run then has as
  many pauses in all as in the source, but the short ones are longer and the long ones shorter.
- **At least 0.12 s between two bots.** A teleporter only opens again 0.1 s after somebody has left it (`Teleporter` 2076 and 3858), and a bot that comes earlier would stay up there, so that its place is empty for the rest of the run. In a run,
  the wait of the place is longer than that. But a run may be restarted right after a bot has appeared, and that opens all spawn points at once. So `CustomSpawnDelay` is 0.12 s: the 0.1 s, and the 0.02 s after which the spawner looks for missing
  bots again. The first bots of a run wait for that, one after the other, and so does the second one of two that die within that time.
- The radius that stays free around a bot does not count between two places.
- Whoever converts such a scenario back does not get the lists again.

**How sure this is.** What both games do is read in their code. Both scenarios were played in the simulations of both games, for a run of 60 s twice and for one of 165 s, each with four players: one who begins on the left and takes turns, one who
begins on the right, one who hits a side twice in a fifth of all cases, and one who shoots at random. In the long runs, each side went through its whole list at least three times. All 10,399 new targets in Aimbeast were at the place of the one that was hit, never at a place that was taken, and in the area of exactly that entry of their own list
that KovaaKs has there **[played in the simulation]**. "cA x-axis flick" was also played in Aimbeast itself on 2026-12-28: the targets are on their sides, and after a restart, the lists go on until
somebody goes to the main menu and starts the scenario from there **[confirmed in the game]**. The waits below are newer than that **[not confirmed in the game]**.

How long a place is empty after a hit, by the target that was hit, as the mean of all players:

| | Level 1 | Level 2 | Level 3 | Level 4 | All |
|---|---|---|---|---|---|
| "cA x-axis flick", KovaaKs, left / right | 0.08 s | 0.18 / 0.23 s | 0.33 s | 0.33 s | 0.23 s |
| "cA x-axis flick", Aimbeast | 0.22 s | 0.22 s | 0.22 s | 0.22 s | 0.22 s |
| "cA y-axis flick", KovaaKs | 0.08 s | 0.23 s | 0.33 s | 0.33 s | 0.26 s |
| "cA y-axis flick", Aimbeast | 0.24 s | 0.24 s | 0.24 s | 0.24 s | 0.24 s |

The longest wait of any place is 0.23 s and 0.25 s, next to 0.33 s in KovaaKs, however fast and in whatever order somebody shoots. The first two targets of a run are there after 0.15 s and 0.28 s, and after 0.03 s in KovaaKs.

**One wait for all bots.** Aimbeast has a single time before each spawn, and a single radius around each bot. The converter takes the one that is most common among
the bots, by their weights together. Places with lists of their own take the mean instead, see above. Until 2026-12-28, it took that of the single heaviest bot, so in "cA x-axis flick" the 0.05 s of a quarter of the bots and
not the 0.3 s of nearly half of them.

**Rotations of KovaaKs [confirmed in the code of 3.9.16]** (`FUN_14102ad60`, which runs at each spawn, with the rotation of the slot at
bot+0x488). Each slot has its own state.

| `Randomized` | `AllowRepeatEntries` | Next bot |
|---|---|---|
| false | no effect | the next entry of `ProfileNames`, from the first one on (`FUN_141032a70`). The weights are never read |
| true | true | any entry by its weight (`FUN_1410a63e0`) |
| true | false | an entry by its weight among those that are left in the round. Its weight becomes 0 in a copy of the list (bot+0x4e0), and the copy is filled again once nothing is left |

So without repeats, each entry comes exactly once in a round, also one with a small weight, which only tends to come later. The same
bot can only come twice in a row at the end of a round, or if the list has it twice. Both values are true in a new
rotation (`FUN_140d083e0`), so a file without them gets these. No installed file lacks `Randomized`.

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

**Slots of helpers [chosen, since 2026-12-29].** Each slot goes through its own list, so a slot with an invisible bot that only pushes others says nothing about the order of the targets. Aimbeast has one list for all bots, and helpers are left out of it (C-010). So only the slots of targets decide whether the bots follow each other. Before, one helper made the order a random choice,
as in "REVENGE - ControlTrack", whose slow and fast bot take turns.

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

**An angle of 0 [read in the code of both games, and compared with it]** (2026-12-29). 138 of the bots in the installed files of Aimbeast have an angle of 0, and more than 30 of these have gravity and a speed. Such a bot
only stands on something whose side leads up by at least exactly 1, in numbers of 32 bits (IsWalkable, 0x1429fd320). Otherwise it falls all the time while it rests there, so without `AirControl` its keys do nothing. The rounding of
these steps decides that for each level block:

- **What the capsule meets** (0x142b5e400, 0x142b6cbc0): the direction out of the triangle in the mesh, made 1 long, divided by the scale and made 1 long again unless the scale is the same along all axes, and then turned with
  the block. In whole degrees around the axis up, 60 of 360 turns lead to 0.99999994, such as 35 and 40, and all others to 1 or a little more.
- **What the line below its middle meets**, if the first one does not carry it (0x1429f72b0, and 0x180107e10 in `PhysX3Common_x64.dll`): the direction is only made 1 long at the end. So a line can find a floor where the capsule finds none.

AimPort does the same steps in 32 bits (`Frame::rise` and `Frame::rise_for_line`). Compared with the code of the game and of the library itself, both gave the same in 60,000 random cases each, bit by bit. Until then, it compared
numbers of 64 bits. So in "FMSS RENOVATED", whose block has an error of 5 · 10⁻⁷ in its turn, the bot stood still for the whole run, and in the game it walks. The runs of 11 of 462 installed
scenarios of Aimbeast changed with that. Ten have such a bot: both of FMSS, six of "REVENGE - BOUNCETRACK", "JUMPTRACK V2 INT", and "MINITRACK", whose bot never jumped before. In "ANTI-MIRROR - SHORT STRAFES", it is
the player who has a `MaxWalkableAngle` of 0, so it only changes while somebody plays. **Limit:** nobody knows how the game cuts the sides of the blocks that are no boxes into
triangles, and their size counts too.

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

**Why [simulated].** That simulation is simple, so that it can play many choices, and it was wrong about these rooms:

- A bot began ahead or back at random, also if it always begins ahead (C-040). In half of the runs, the bots of PTXS
  and TSK pressed against the far wall instead of the near one. They are slow there and turn around twice as often, so times
  that are too short seemed right. Now the first direction ahead or back is that of the bot.
- The floor is the one below the start of the bot, for the whole run. The bot of "Skisphere" appears above the rim of a
  bowl and slides down 13 m, to where the walls are others. The floor of "VT PGT Advanced S5" is slanted.
- Several choices were nearly equal there, and very different for the player. With a range of 57.5 cm, the bot of
  "Skisphere" circles in one direction for good, because it reaches each end of the bowl with the same speed along the
  wall. With 60 cm, it does not.

**Conversion** (`core/simulation/src/judge.rs`). The six best choices of the simulation are played again by the code that plays bots in the app (`docs/app.md`), with all floors, ledges,
slopes and first directions of the map. A usual bot has no more than six, so the simulation decides nothing for it. Each choice gets 8 runs of 24 s, with other seeds than those of the app. Three numbers count, all as the player sees them: turns to the side per
second, the spread of the angle to the side, and its mean speed. The gap to the original is the sum of the differences of their logarithms.

**Ties (2026-12-29).** The smallest gap wins, but the runs can only tell so much. If the gaps of some choices differ by no more than the gap between two halves of the runs of the original, nobody can tell which one is better. Then the one that is most like the rules of the
source wins: first with the own times of the bot and its own control in the air, and then with the range that is nearest to a touch. In KovaaKs, a bot turns around because a wall has
stopped it, and half of its radius is where a round body touches a wall that it meets at an angle (C-039). For a bot that walls do not turn around, that is 0. Until then, other times or a stronger control in the air
cost 0.1 each, and another choice had to be better by 0.2 to replace the first one. Both numbers were chosen.

**Bad choices leave early.** Each choice first gets 2 of the 8 runs. After that, only two go on: the best one, and the one that would win a tie with it. If all others are worse than the best one by more than any 2 runs of the original differ from
all 8, nobody has to play more. The same goes for distances (C-038), with 1 of their 4 long runs first. So a conversion takes about as long as with 0.1.0-beta.10: 0.9 times its processor time for 20 scenarios, 16 of which are slow ones. With the longer search for pushed bots (C-010), it is 1.2 times, because one
of them, "VT Raw Control Entry S5", takes 2.3 times as long.

| 313 scenarios whose ranges differ from 0.1.0-beta.10 | Mean likeness | At least 90% alike |
|---|---|---|
| 0.1.0-beta.10 | 89.72% | 56% |
| before the rule for a tie | 88.23% | 51% |
| now | 89.80% | 58% |

Three are farther than with beta 10 by more than 5 points: "Cata Orb Fast Strafes" (92 to 83), "VT PatStrafe Advanced" (94 to 87) and "cloverRawControl" (97 to 91). Four are closer by that much, such as "VT Raw Control Advanced S5" (81 to 86).

**Thorough conversions play both by the rules of their games** (`core/trainers/aimbeast/src/write/trials.rs` and `core/convert/src/observing.rs`). The code of the app plays them in a simpler way here than when it shows them: with 60 frames per second instead of 240, with a turn at once when a wall
is in the range, and with a view that is always turned to the player. In "Centering 90 Easy+ No Strafes", the bot circles around the player and drifts outward by 16.5 cm per second that way, but by 18.3 cm when it is shown.
So it came back to a wall 1,979 cm away from the player, and not 1,988 to 1,992 cm. From about 1,988 cm on, a range of 60 cm sees that wall, and the bot turns around instead of sliding along it, each time. Without the rule for a tie, it got 60 cm and turned around 0.85 times
per second instead of 0.21. With `--thorough`, the files of the new bot are written for each choice, read like the game does, and played in the new map like the app shows them. KovaaKs plays the original alone with one of its patterns, and with those that push it. That needs up to 27 times as long.
How much closer it gets was only measured with the new bot by the rules of its game and the original without: 89.67% for the scenarios of the table. "Cata Orb Fast Strafes" gets back to 92% with that.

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

**Limits.** Only the six best choices are played, so a good one that the simulation puts further back is not found. This only concerns bots that others push, those that walls throw back, and thorough conversions, which have more choices. Each
movement profile is judged alone, with the first direction that the bot has in KovaaKs, also if C-079 turns it around. Bots that others push are judged since 2026-12-23 (C-045). Bots that wait for a hit are judged as if they had been hit. The original is what the
app plays, which was never compared with the running game.

## C-085: One speed for bots that are faster in one direction

An Aimbeast bot has one speed (C-008), so it gets the mean of those in the directions that it takes, by how long it does.
Until 2026-12-23, that counted ahead and back by their mean times alone. But a target that dies soon mostly shows its first
direction. The one of "REVENGE - 2Click Pressure" moves ahead at 500 cm/s for 2.3 s, and then back at 1000 cm/s. One shot kills
it, and it dies by itself after 3 s, because it loses 3.495 of its 10.485 health per second. It had 750 cm/s.

**KovaaKs [measured in the game].** The damage of each kill in the statistics tells how old that bot was. In 10 runs of both versions with
1,663 kills, they lived for 1.2 to 1.6 s on average, and 4 of them for more than 2.3 s. With those that died by themselves, their
mean speed was 501 to 506 cm/s. If nobody shoots, it is 617.

**Conversion** (`Pattern::shares_in_life`). If the first direction ahead or back is known (C-040), the mean only counts the
expected life of the bot, in which it takes both directions in turns with their mean times. A bot that the player cannot
kill lives as long as the run. Any other one lives until the player has aimed at it for 1 real second (`AIMING`), which is longer in a
faster game, and enough shots have hit it, or until it dies by itself.

**Counts.** 168 installed scenarios have bots that can move ahead and back and are faster or slower back. 9 of them get another
speed. Both "REVENGE - 2Click Pressure" now have 500 cm/s, and the others change by at most 0.1%, because their bots live much
longer than they move in one direction.

**A distance to others counts too.** A bot that does not know the player keeps its distances to another one of its team (C-071). With 100000 for both, it holds the key for back all the time while another one lives, so it is never faster by `StrafeSpeedMult`, which only counts without that key (`SetMoveSpeed`, C-009). In the "Pasu Perfected Goated"
scenarios, in "eth PP Micro" and in both "eth Pasu Micro", a wall is right behind the bots, so they only move to the sides, with the 800 cm/s of `MaxSpeed`. Until 2026-12-30, the conversion forgot that key and wrote 8000 cm/s, because `StrafeSpeedMult` is 10 there. With the 1150 cm/s² of these bots, they got up to 4,000 cm/s.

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
only the run decides, so the report says that it is lost. All 8 installed scenarios with one of these start with a factor of 1. A fixed one, without any of these switches, is in C-124.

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
around at walls, unless the choice "Let bots repeat the recording" is on (`--recordings` in the program). The report of a bot that the option brings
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

**Bots that fly up and down.** Going up and down in turns never asks whether a recording plays (`FUN_1411c98e0`), so its times go on.
But a recording with `OverrideMovement` blocks the keys themselves (0x14106e740 in 3.9.16), so these bots do **not** go up and down while it plays
[read in the code]. Until 2026-12-28, this section said that they do, and the conversion still relies on that. Each change to another profile turns them around and starts the time up or down anew (C-023).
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

**How it was measured [simulated].** All installed scenarios with a distance and their conversions, each in 4 runs of 45 s in the simulation of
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
  from both sides (`FUN_1409fee80`, `FUN_140a09e90`), and nothing in the code adds a convex body to it (`FUN_1409fa9e0`). A face with four corners is
  the triangles 0, 1, 2 and 0, 2, 3 (0x141118900). 10 installed
  scenarios have such blocks. Each block misses one or two faces, of which the first has five corners.
- **Surfaces.** The sides of a block that is no box get a surface of the first group by the upward part z of their
  direction: ground above 0.9, ceiling below −0.9, wall from −0.1 to 0.1, and ramp for all others.
- `WorldSpawn` with the sky, `Effect` and `CameraPath` are among the entities without any effect.

**Cut blocks in a map with a scale [read]** (0x1409db4e0, 0x1409d8f60, 0x1409e2c90). The game multiplies the place and the scale of a brush with `MapScale`, and then the corners of its own mesh once more. So the corners in a file have to be divided by it: in all 2,638 cut blocks of the 144 installed scenarios with
such a scale, the longest corner is exactly 100 / `MapScale`. "Update this map" does the same since 2026-12-28; before that, a cut block came out larger by that factor. Shapes always had it (`Pieces::draw`), and conversions write maps with a scale of 1.

**AimPort.** The reader follows the paths of old maps as those of new ones (C-051). 242 spawn points in six installed scenarios
have one: "3D Switching", "e1se Far Angle Smoothness EASY" and four versions of "Fireworks Flick". "Update this map" of the builder writes what the
table says (docs/builder.md, "Old maps"), with the lower place of old objects as their position. In a conversion and in pictures, a block with missing faces
becomes a plate of 1 cm behind each face that it still has. All other installed blocks are closed, so they stay solid bodies. While a scenario is played, all blocks but
those that are boxes along the axes are the triangles of the faces that the game reads, without any thickness (`Brush::triangles`).

**Zones of old maps [read in 3.9.16]** (0x1411187a0, 0x141118900, 0x1411161a0, 0x1411166e0), built since 2026-12-28. The next `brush` behind a `JumpPad` or `Teleporter` says where that is. It becomes `DefaultNoCollision`, so it stops nothing. If another `entity` comes first, the
mover is gone, and the brush is a common one. A block that kills is a zone too, and then the mover before it does nothing. All of this only works with a box: 8 corners, 6 faces with 4 corners each, and edges along each axis that differ by at most 0.001 in their length and in the
cosine of their angle. The order of the corners in the file tells which edges these are, so a box may be turned. Such a box is a full body, and any other block has triangles.
A mover finds the first `Target` with its name, wherever that is in the file, and has no delay. A setting counts only behind the line `type`, and only with its own type in front, such as `String32 name`.

Seven installed scenarios have a lower player, all of them versions of "6 Sphere Hipfire" and "10 Sphere Hipfire". Their
`VerticalSpawnOffset` of 3000 makes up for it: the player is at −338 cm, between the targets at ±1151 cm. Before, AimPort put the player
at 3002 cm, far above them.

**Limits.** The game shows a face only from outside, and AimPort shows the plates of an open block from inside, too. Of `angles`, the first one is the yaw and the third one the pitch (0x141119d10). The second one has no effect.
No installed old map has a jump pad, a teleporter or a block that kills.

## C-094: Possession, a player whom a recording moves

**Aimbeast [read in the code of the game of 6 December 2026]** (`AB_C_Trainer.txt` L1786-2260). With `EnablePossession?`, the player's
character moves like a bot with the recording `PossessionMovProfile` (`.tds`): 6 steps from a random place, then 6 from
another one (C-089). The directions are seen from where the player looks. Meanwhile, the player's own keys for moving, jumping
and crouching do nothing. `DisablePlayerMovement?` only turns off these keys, so a recording also moves a player who has it. That is
so in 4 of the 5 installed scenarios.

If a wall is near, the player moves away from it: to the right if the wall is to the left, else to the
left if it is to the right, else ahead if it is behind the player. The game compares the distance with 300 cm, but its lines end 125 cm from the middle of the player, because `Movement`, to which
their ends belong, has a quarter of the usual size [read in the template of `AB_C_Trainer`]. So only walls within 125 cm count. The pictures do that, while the conversion still counts with 300 cm **[open]**. The game looks in each frame (`EnvironmentCheck` and `AdjustMovementTDS`,
`AB_C_Trainer` 61992 and 59074), also while a step lasts, and the new direction stays until the next step begins [read in the code]. A step
`Idle` does not stop the player: the place to go to becomes the place of the player, which the game takes for a direction (`AB_C_Trainer`
53872), so the player moves away from the middle of the map, and the report says so [read in the code]. In a played scenario, all of that runs by the timers of the game (docs/app.md, "A recording that moves the player"). The player also stands still for a random time (`IdleChance`,
only with `GameVersion` 1.9 or higher), and jumps (`JumpChance`), each asked every 0.2 s. `CrouchChance` is only read from the file, and nothing uses it. The installed
recordings of players have none of the three. 5 of the 323 installed characters have a possession.

**KovaaKs [confirmed for characters, `kovaaks-decompiled.md` §10.2].** `PlaybackOnSpawn` of the player's character plays one recording
from the `.bin` when the player appears, from its first step on, and repeats it with `LoopUponCompletion`. Walls do not turn
it around. "AngelClick Revolving Avasive Easier" and "Smoothsphere Revolving Avasive Easier" use it, with the settings
that a conversion writes: only the movement comes from the recording, and it repeats. The player's keys do nothing
meanwhile, as they go through the same two functions as the directions of a bot, which leave them out then (0x14106db20, 0x14106dc80) [read in the code].

**To Aimbeast.** The directions become a `.tds`, and equal ones in a row become one step. Aimbeast plays its parts in a random
order, so the player no longer moves the same way in each run, and the report says so. What else a recording has is left
out: its view, shots, abilities and places (`AbsolutePosition`). A recording that plays only once repeats.

*Jumps [read in the code, since 2026-12-29].* A possessed player asks every 0.2 s by `JumpChance` of the `.tds` whether to jump, and jumps if they stand (`AB_C_Trainer` 63160 to 63279). So the reader of KovaaKs follows the jump key of the recording: when it makes the player jump by the rules of C-011 (`CanPogoJump`, `AllowBufferedJumps`), with flights as long as those of a mean jump.
That gives the mean time on the ground before each jump, `t`. The first question after a landing comes 0.1 s later on average, and each other one 0.2 s after that, so the chance is `0.2 / (t + 0.1)`, at most 1. `JumpVelocity` is the one with the mean height of all jumps between `JumpVelocityMin` and `JumpVelocityMax`: Aimbeast has a single one.
Until then, the player of "Bouncy Castle [EASY]" stayed on the floor, whose recording holds the key to get up to 9 m high at each landing. **Limits.** The jumps come at other moments than in the recording, and all are equally high.

*Jumps in place [chosen, since 2026-12-29]* (`core/trainers/aimbeast/src/zone/springs.rs`). If the player cannot walk, jumps as soon as they land, and `JumpVelocityMin` is below `JumpVelocityMax`, a launch pad below the feet takes the place of the recording. It draws a speed between both for each throw, as KovaaKs does for each jump. The jumps of "Smooth Your Frog" are 2.3 to 8.8 m high
then, and 2.7 to 8.9 m in KovaaKs. If the player waits longer than 0.05 s before each jump, `JumpChance` is nearer. A player who moves keeps `JumpChance` too, because a launch pad would take their speed along the ground away.

*Walls that throw the player back [chosen, since 2026-12-29]* (`core/trainers/aimbeast/src/zone/walls.rs`). With `BounceOffWalls`, a wall mirrors the speed of a player in the air (C-042), and in Aimbeast it takes that away. The player of "Bouncy Castle [EASY]" stuck to a wall for 45 % of the time because of that. So the converter plays the recording by the rules of KovaaKs for 16 minutes, with
another view in each, because its keys lead where the player looks. Each wall that throws the player back gets launch pads in front of it, one every 180 cm, so that a body always touches just one. Each gives the mean speed away from the wall that the player had at that height, and the parts along the wall and up or down by chance.
Players who move by their own keys get none: a wall that throws them somewhere by chance would be worse than one that stops them.

| Bouncy Castle [EASY], 8 views of 60 s | KovaaKs | Until 0.2.0-beta.1 | Now |
|---|---|---|---|
| Mean speed on the level | 397 cm/s | 171 | 363 |
| Slower than 100 cm/s | 6 % of the time | 45 % | 4 % |
| Mean speed up and down | 451 cm/s | 419 | 404 |

**Limits.** The launch pads throw bots as well. A pad replaces the whole speed, so the direction after a wall is by chance, and the highest jumps are missing.

**To KovaaKs.** Each place of the recording is used once, one after another in one long recording, about 9 minutes for those that
are installed. Of 8 random places, the next one is the one that ends nearest to the start, because nothing turns the player around at
walls. The player moves the same way in each run, and the report says so. This does not need the choice "Let bots repeat the recording", because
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
Aimbeast multiplies `GravityScale` with the `GravityMultiplier` of the scenario, for bots only with `UseCharMovSettings?` (`AB_M_BOT`, 13311 to 14069). The gravity of projectiles works in the same way
**[read in the code]**: that of the world times the scale of the projectile (0x142b8dc30 in KovaaKs, 0x142badc30 in Aimbeast).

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
- Until now, the converter used a `TIMER` 0.02 s before the end of the life. The game lets a delay end before it looks at the timers of
  the same frame **[read in the code]** (0x142d5faf0 calls 0x142d572c0 for the delays, then 0x143078ec0 for the timers). So the points were only lost if a frame ended within these 0.02 s. With a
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

**Two timers that throw a bot up [read]** (2026-12-28). Some bots have a `TIMER` with `JUMP` and another one with `JUMP (IN AIR)`. The first one only
works on the ground, the second one everywhere, and each has its own time. A bot has a single push in the neutral scenario, so that is the one in the air,
whichever comes first in the file, and the jump key stands for the one from the ground, also if its power is always the same. Three installed scenarios
have such a bot: LEAPTRACK HARD, CONTROLSPHERE MODERN - XS - WCL and EXTRA CONTROLSPHERE KVAKA - WCL. Their first timer has 0.01 s, so the bot leaves the ground at once and after each
landing. In the first two, the second timer always comes before a landing, so the bot rises on and on. Without it, the bot of the second one only hopped 40 cm high. Beta 10 already kept both timers.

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
with 0, the jetpack only works until the first jump of a run **[read]**: a respawn fills up the fuel (0x141073910), but nothing except the timer ends the block. These docs said until 2026-12-28 that each life ends it. That is what 2 installed scenarios have (Air Tracking 180, fuglaaXYLongstrafes). A jump blocks it also for a bot without a jetpack, which only counts if the next bot of its rotation has one; the simulation does not play that. Aimbeast has nothing like it, and
the report says so.

**Conversion.** The jetpack of Aimbeast has no fuel. So the fuel of a bot that nothing kills is played for runs with the time limit of the scenario, and the chance of its
jump key becomes the one with which it is as high on average over a run as with its fuel. Each run begins with a full tank, at the place where the bot appears, with the floor below and the ceiling above it, and the fall, the jumps and the jetpack of the bot (`jump/fuel.rs`).
That gives 0.46 to 0.55 instead of 0.65 in the Air Angelic and Air Voltaic scenarios (26 in all, r = 1).
The share of a run in which the jetpack is on would be right for its time, 0.38 to 0.43, but not for the height: with an empty tank, the bot sinks onto the floor and cannot get lower, and what the full tank does at the start lifts it for long. If the place is not known, that share counts. Bots that die keep their chance, because they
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
| any, below 25 cm/s | twice the `AirControl`, up to 1 (0x142b2f820). That limit comes before the length of the keys counts, so keys that are only partly level never get more than their part of the acceleration by it (0x142b37db0) | without that, 0.6% off |
| flies without `FlightObeysPitch`, to the sides | like a character that floats: `AirControl` counts, and `AerialFriction` turns | all of its acceleration, no friction, 7.6% off |
| the same, up and down | see below | 21% off |
| flies with `FlightObeysPitch` | one speed `MaxSpeed` and one acceleration, `Acceleration` + `MaxSpeed` for each second, for ahead, sideways and up together. `FlightVelocityUp`, `FlightAccelUp` and those down do nothing. `AerialFriction` never turns it, and only slows it down by 1000 cm/s² each while no key is used. | 12.8% off |

**Up and down without `FlightObeysPitch`** comes from `HandleJump` (`FUN_1412010e0` and `FUN_1412026b0`; 0x141060b10 and 0x1410620e0):

- Without `UseAerialVerticalFriction`, which is also the default for a file that does not have it (0x1411a9180), each way begins from rest at once, whatever the speed was, and is `acceleration * time` up to its highest speed. So gravity and
  pushes do nothing for longer than a frame as long as a key is held. Without a key, the character only stops at once if its `Gravity` is 0. Otherwise it keeps its speed and gravity pulls it.
- With it, the speed loses `AerialVerticalTurningFriction` of itself in a second while the key leads the other way, and
  `AerialVerticalBreakingFriction` without a key (100,000 and 0 for a file without them). Without a key, gravity adds to that. What is above the highest speed is cut off at once while a key is held.
- `HandleJump` runs after the movement of its frame, so its speed counts in the next one. There, pushes come on top of it (0x1410410f0), and a launch takes its place (0x141042fa0).
- Who presses the key for up on the ground, without `UseAerialVerticalFriction`, is launched with the level speed that it has and 1 cm/s up (0x141060b10). Only the last launch before a movement counts (0x142b3a260). A jump pad throws while a body moves,
  so the key takes the place of its launch, and a dash that comes later takes the place of that of the key (`Figure::use_wings`).
- A new press of the jump key calls `HandleJump` at once too, also for who flies. So the keys then work once more in that frame, for the length of the last one.
- Who leaves the floor with `UseAerialVerticalFriction` is in the air at once. While a key leads up or down with it, gravity does not pull in the next part of a fall, and only in that one (+0xba4, 0x141045c30, 0x141044200).

Gravity comes from the engine (`PhysFalling`, 0x142b3d020), not from `HandleJump`: such a character is never in the flying mode of the engine, but in the
walking one (0x1410715f0), and so it falls in the air **[read]**. A key that is weaker than gravity does not lift it. Until 2026-12-28, AimPort let no gravity pull without a key, and no row of
`c100_movement.tsv` has both. 21 installed scenarios do, such as VT Smoothbot Novice, Intermediate and Advanced, whose targets go on with their speed up in
their pauses of 0.1 to 0.2 s and lose 1960 cm/s of it in a second.

**Up by chance, and down by gravity [chosen, since 2026-12-30]** (`core/trainers/kovaaks/src/movement/keys.rs`, `Pattern::falls`). A flying bot with a `JumpFrequency`, a `CrouchInAirFrequency` of 0 and a `Gravity` never holds the key for down, but it falls whenever it does not hold the one for up. So it moves both ways. In Aimbeast, its ways up last as long as the key is held in
a row, on average and with the same spread, and its ways down as long as it is not. A way down is a fall: it has the acceleration of the gravity, which also brakes the way up before it. The next way up begins with the key, so the friction of the source for turning brakes the fall. A new bot holds the key with its chance, so `FlyUpWeight` and `FlyDownWeight` are the mean times of both ways. Until then, such a bot stayed at its height. 9 installed scenarios have one. Without a `Gravity`, it stays where it is while it does not hold the key, so its ways down have a speed of 0, and it climbs until a ceiling
stops it. 2 have that: "Juno 1v1 OW" and "Valorant Microadjustment (Renon)". One that flies along its view still stays at its height.

**Pauses in Aimbeast [chosen].** If a bot keeps more than half of its speed until the end of a pause, the pause becomes a part of the way before it, and if not, `FlyPauseSwap` makes it rest. What counts is the speed that it reaches on its ways, not the highest one of its file. Until 2026-12-29, it was the latter: in "Aimerz+ PreciseTrack S1 Modified", the target may fly with 3,000 cm/s but only gets to 540 in the 0.4 s of a way,
and then rests for 2 to 3 s. AimPort let it go on with that speed, so it got 1,121 cm away from its middle height instead of 455.

The movement of the engine also has a setting to fly as a cheat, `bCheatFlying` (+0x38c, bit 8), which 0x142b3e4b0, 0x142b4c360 and 0x141045dc0 ask for. No function that was decompiled sets it, and the Blueprint `FPSCharacter` does not name it, so it is always off.

**The keys of a flight [run, 2026-12-27].** Up is the jump key and down the crouch key, and both at once cancel each other out:

- With `AlterateJumpCrouchInput`, the first way is always up. A later life goes on with the other key than the last one (C-023).
- Without it, each key goes by its own chance and times (`JumpFrequency`, `CrouchInAirFrequency`). 25 of 1,928 installed scenarios have bots with both, such as VT
  psalmTS and Star Clicking, and 13 have ones with only the first. These rise for good.
- A bot that can crouch in the air crouches while it flies down, so it has the speed for that then (about 19 scenarios).
- A bot that comes down to a floor lands and walks there with the friction of the ground, also with no key or the one for down. The next key for up lifts it again.

Until then, the simulation began by chance with up or down, let the two keys by chance go in turns, kept a bot with only one of them at its height, crouched at other times than it
flew down, and let nobody land. With all of that, whole flights were compared like in C-039, 800 bots for 20 s: half of all moments of the simulation are within 11 cm of the game at 240 frames per second,
and 18 cm of the game at 60. With a floor and 960 frames per second, 373 of 400 bots are never over 1 m apart in 12 s, and 371 of the game at 480.

**Conversion.** It turns keys by chance into ways in turns, and leaves out the only key of a bot that has one, which the report says. While a bot holds neither key or both, it rests at its height. So the reader draws both keys for 20,000 intervals (`core/trainers/kovaaks/src/movement/keys.rs`) and takes the times of the ways up, of those down and of the rests between them.
Until 2026-12-29, such a bot always flew up or down: "Night Lantern" holds each key for a quarter of the time, so it only does for 38 % of the time in KovaaKs. Aimbeast has no landing of a flying bot. The
first way up counts for bots that never die, because Aimbeast takes it again in each life.

**In AimPort.** The neutral flight has both frictions. A bot with `FlightObeysPitch` that uses two or three of the directions at once gets a share of the speed
and the acceleration in each. It is the one that the game gives these keys when they are held together (0x14106db20, 0x14106dc80 and 0x14106ce50): they count alike, but `ForwardSpeedBias` below 1 makes the key to the
side longer by `1 / ForwardSpeedBias`, and one above 1 makes the key ahead longer. So with 0.37, as in VT Aether, a bot has 94% of its speed to the side and 35% up and down. Until 0.2.0-beta.1, each had `1/√n`, whatever
`ForwardSpeedBias` was (20 scenarios have one).

*Rests, since 2026-12-29.* While such a bot flies neither up nor down, KovaaKs gives it its whole speed on the level. Aimbeast does the same with `FlyNormalizeMovementSpeed`: the speed on the level is `sqrt(MovementSpeed² - v²)` in each frame (C-076). So a bot that rests gets that switch, its whole speed as `MovementSpeed` and `FlyPauseSwap` for its rests. A bot without rests keeps the fixed share, because KovaaKs goes from
up to down without a change on the level, and Aimbeast would make it faster there each time.
A way up does not end with its key. The keys for the level go on to speed the bot up, and the game cuts the whole speed to its highest one, so it takes the share `acceleration · level / speed` of each direction in a second. That only happens at the highest speed, and not while the bot turns to the other side, which takes `2 · speed / acceleration`. The deceleration of Aimbeast takes away half of the speed in the same time.

Played for 2 minutes in 14 scenarios, the speed on the level was 1.9 % off on average, after 12.9 % before, and that up and down 13.7 %, after 59 %. **Limits.** A bot of KovaaKs also climbs or sinks along its view while it flies ahead, and stays at a floor or a ceiling as long as it holds its key, where one of Aimbeast turns around. "VT Aether Advanced S5 bot 3", with rests of 0.4 to 0.8 s, still goes 25 % too slowly up and down.

With one speed for all, a whole flight was 0.6% off, and 5.9% with a share for each. With `FlightObeysPitch`, the engine also takes 15% of the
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
`MinRespawnDelay` of its character, also if `MaxRespawnDelay` is shorter (0x1410655e1 to 0x141065633). Only if its bot profile has `UseMinimumRespawnTime=false`, the game draws a time between `MinRespawnDelay` and
`MaxRespawnDelay`. The setting is on in 3,127 of 3,238 installed bot profiles that have it, and also for those without it.

**The player [read in 3.9.16].** He comes back by himself after `MaxRespawnDelay` (0x141065350). From `MinRespawnDelay` on, the keys for shooting and for jumping bring him back at once (0x141139150, 0x141137230). The timer for that
runs out at the end of a frame, so the earliest key that counts is one of the next frame. While he is dead or on the way of a recall ability, his character is hidden, and pressing or releasing the jump key does nothing else: a key that
he still holds when he is back does not let him jump. The crouch key has no such rule.

**Settings that a bot leaves out [confirmed: the functions of the game were run]** (constructor `0x140eb0870` and reader `0x141345b00` of 3.9.10). The asset
`ProfileDefaults` (C-027) has none for bots, so the constructor decides. `RandomizeDodgeProfiles`, `RepeatDodgeProfileEntries` and `UseMinimumRespawnTime` are on, and
all other switches are off. The rows `Bot Profile` of `reader_defaults.tsv` have them, and a test compares them with those of the reader.

**Hidden at the new place [read in 3.9.16, played]** (0x141064600, and offsets 4781, 1849 to 1972 and 26 of the Blueprint `FPSCharacter`). When the delay is over, a bot gets its place, but nobody can see or hit it yet. That begins 0.01 s and
`RespawnAnimationDuration` later, of which at least 0.001 s count. In its first life, a bot is there at once. Only 113 of 1,190 installed scenarios with bots that die have more than 0.05 s there, from 0.075 to 0.5 s.

**Conversion.** To Aimbeast, the delay is `MinRespawnDelay` twice, unless the setting is off. To KovaaKs, the setting is off if the two delays of Aimbeast differ.

- **One bot at a time.** The time in which it is hidden comes on top of both delays, because Aimbeast shows a bot as soon as it appears. If the bots of a list differ in the sum, the most common one counts, and the report says so.
- **Several bots at a time.** The time is left out, and the report says so if it is more than a frame. Aimbeast waits before each bot, and for one after the other, so a longer delay adds up for all that are missing. In KovaaKs, each bot waits for itself. With the time added, "Wide Wall 6Targets" had 0.2 of its 6 targets on average in a simulation with a fast player, 5.7
  without it, and 4.2 in KovaaKs **[played]**. This concerns 34 of the 113 scenarios.

To KovaaKs, nothing is taken away for that time, although new bots are hidden for 0.011 s there as well. Until 2026-12-28, AimPort left the time out for all bots.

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
jumps that get as high. For a bot that flies up and down while it moves to the sides, both directions are played against each other for a minute, with their accelerations, their highest speeds, their mean times and
the brake above (`physics::drag::shared`). Each gets the highest speed with which it has the same mean speed without the brake. Until 2026-12-30, they got their parts of `TerminalVelocity` by their highest speeds alone, as if the bot reached
both. In "Flow Easy", `FlightVelocityUp` is 100,000 with a `FlightAccelUp` of 1,000, so 7 cm/s were left to the sides instead of about 670. Its falls are limited to `TerminalVelocity`, or to its gravity divided by `DragCoefficient` if that is more. The report says if
the bot is also slower to the sides in KovaaKs while it jumps or falls fast. A bot that is at its limit on the level already jumps much lower in KovaaKs, because its jump
is braked too, before each movement (offsets 4692 to 4722, 2171 and 2190 of the Blueprint `FPSCharacter`: keys, jump, crouch, jetpack, brake). "Smoothbot Click CRIT" was 202 cm above the eyes on average and 522 cm in Aimbeast. There, `Check & Limit Terminal Velocity` only brakes falls and leaves the
speed to the sides as it is. So the strength of its jumps, its gravity and a brake for its falls (`TerminalVelocity` 0 with a `TerminalVelocityDrag`) are found by playing (C-038). To KovaaKs, a limit of falls becomes a `TerminalVelocity` that leaves the bot its level speed and its
jumps, and a `DragCoefficient` from 10 to 30 that holds its gravity if possible.

The search for a jetpack that replaces pushes (C-010) still knows this limit, although the new bot has none. 107 of 1,798 installed scenarios have bots that can jump or use a jetpack so fast that they reach it together
with their level speed. Helpers push the bots of 48 of them.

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
unless there is only one place or all places have such rotations (C-080).

## C-106: The frames in which KovaaKs moves its characters

**Frames of the game [read in 3.9.16].** Most of what KovaaKs does in a frame depends a little on how long that is: a speed holds for a whole frame, a dash sets the speed once in each, and a timer
waits for the end of one. AimPort plays the bots of KovaaKs with 240 frames per second, and all bots of a scenario live through each of them together. That is a choice, because every player has other frames, and it is `play.beat` of
`constants/kovaaks.json`.

**Own frames [read in 3.9.16]** (0x1410715f0, 0x141045b80, 0x141042480). With `MovementPhysicsTickEnabled` and a `MovementPhysicsTickInterval` other than 0, a character only moves in frames of that length, from
0.00278 to 0.03125 s. The game adds up its own frames, and lets the character move once for each whole interval in them, but at most four times in a frame. Everybody sees it between its last two places, by the part of the next
interval that is over. If anything else puts the character more than 0.01 cm away from there, it goes on from the new place.
Its speed goes the same way: Each interval begins with the speed that the last one ended with, and in between it has one between the last two. So whatever changes the speed itself between two intervals is lost, such as
the brake for a character that is too fast and the keys of a flight, but pushes and launches wait for the next one. The jetpack, the brake and the keys of a flight still count in frames of the game.
These frames also go on while a character has no way of moving, such as after its death. So the speed of its last one comes back then, until it is put somewhere else. The part of an interval that is over
stays when a character becomes the next one of a rotation, also if one without own frames is in between, because a profile only changes the length.

AimPort did not read these two settings until 2026-12-28. Now the simulation moves a bot in such frames too.

**Limits.** Aimbeast has nothing like it, and it changes how a bot moves by less than what the frames of players do, so a conversion does not name it.

## C-107: The arena, which plays KovaaKs as the game does

Until 2026-12-28, AimPort played a scenario of KovaaKs from the neutral scenario, which only has what both games can do. So paths were ways at one speed, reactions to damage were never
played, and whatever Aimbeast lacks was simplified. Now the simulation of KovaaKs takes everything from the scenario file itself and follows the code of the game. The neutral scenario
stays for conversions, and Aimbeast has a simulation of its own.

**One kind of character [read in 3.9.16].** The player and all bots are the same class with the same movement, abilities, health and weapons. Only the controller differs: keys and mouse, or the rules of a bot.

**The start of a run [read in 3.9.16]** (0x1411f2d90, 0x1411e9170, 0x1411df3c0, 0x1410374f0). The run begins out of free play. As the countdown begins,
the game takes the bots of free play away, builds the map anew and gives the player his places ("How a run begins" below). When it is over, the run starts, and the game creates all bots in the order of the list, each one with its controller first and its character right
after that. The timers of the controllers run from then on. The bots only appear 0.02 s later, by a timer of their own. A recording that comes with appearing
waits for the start of the run. AimPort begins at the end of the countdown, so what the player does in it is left out, and so is its length, which is a
setting of the player and not of the scenario.

**The time of a run [read]** (0x1411e9170, 0x1411f6ba0). A run lasts `Timelimit` divided by `Timescale`, in seconds of the player. A `Timescale` of 0 does not divide it. With 0 or less, the run ends in its first frame, so there is no run without an end.
`EndChallengeAfterKills` may have a fraction, and then the next whole number of kills ends the run (0x1411f2030). `EndChallengeAfterDamage` has to be exceeded (0x1411f1fb0).

**Who plays [read]** (0x14106f870, 0x14106d980, 0x141073910 and 0x1411df3c0). In a challenge (`IsChallenge`), the player is the character in `PlayerProfile`, with `PlayerTeam` and `PlayerMaxLives`. Otherwise he is the first one of `PlayerCharacters`,
has team 0 and never runs out of lives. A file without `IsChallenge` is no challenge. Nothing reads the other names of that list. The bots of a run are always those of `AddedBots`. `BotCharacters` only counts outside of runs, and there only its first name does.

**Which way of playing that is [read]** (0x143cf65b0, 0x1411de7c0, 0x1411f2e60, 0x1411df0b0, 0x1411defc0). The game knows three: `Challenge` (0), `FreePlay` (1) and `Benchmark` (2). A scenario that somebody chooses is loaded for free play, and starting it as a
challenge changes that. The arena plays the challenge, the only one with a time and a score. `IsChallenge` is a setting of the file and something else: only in free play does it decide about the bots.

**Which files load [read]** (0x14116a9b0, 0x1411cc4d0, 0x14149cbe0). The arena reads the text of a file by these rules since 2026-12-28 (`Document::loaded`). The reader for conversions (`Document::parse`) is stricter, because a file that breaks its rules is mostly damaged:

- A line ends at each kind of line ending, also at a single carriage return, and empty lines do not count.
- A line that begins with `[` must be one of the 11 kinds of sections or `[Map Data]`, in any case. With any other one, the game does not load the scenario. A space before the bracket makes it a common line.
- `Key=<JSON>` in a section takes all lines up to `<JSON/>` as its value, with nothing between them (0x141156550, 0x141156220). Without the end, the line has no effect.
- A file without `[Map Data]`, or with nothing behind it, has an empty map. A map whose first line begins with a brace is JSON, and any other one is read as an old map (0x141111fe0).
- A scenario without `MapName`, without bots or without a player's profile loads too.
- Recordings are in a `.bin` next to the file, and a damaged one keeps the scenario from loading (0x141157790). A wrapped file has them behind its text, and loads whatever is there (0x141156760). A profile finds one by the name in front of it, in any case, and the last one with a name counts (0x140964dc0).

**Names and values [read].** An empty name never finds anything, not even a profile without a name (0x14116c430, 0x141168690, 0x141167c10, 0x1411680d0, 0x141168ef0, 0x141169d50). Only the profile of a character is looked up in another way first, which does find one without a name (0x1411eed50 in 0x14106f7a0). `Category=Burst` of a weapon is `FullyAuto`, unless `BurstFullyAuto` is there and false (0x14119faf0). Then it becomes `SemiAuto`, with bursts unless `IsBurstWeapon` says otherwise (0x1411a1d40).
Without `MapScale`, the scale is 0 (0x140d214d0). For `IsHeightLocked`, names of characters must be the same to the letter, and of names that only differ in case the last one counts (0x140d2aee0, 0x1411a16c0).
Numbers come from `_wtof` and `_wtoi` of the Windows library. What these return for odd texts was tried with the library itself: `0x1.8p3` is 12, `1e` is 1, and a whole number that is too large is the largest one.

**Limit.** The game also takes the words for true and yes in its own language (0x14157e8d0, 0x14157d610). AimPort knows the English ones. An infinite number is the largest one here, and digits of other scripts count as none.

**The objects of a map [read]** (0x1411141c0, 0x1411145a0, 0x1409db4e0, 0x1409dc090). What the game takes from each object is written down once, before anything is built (`map/objects.rs`), for the arena and for conversions:

- It loads maps of the versions 0.0.7 to 1.0.0 (0x1409b7d20). Of any other one, and of one without a version, nothing is there.
- Names of objects, meshes and properties count in any case (0x1415d89b0). `type` does not.
- `location`, `rotation` and `scale` are three numbers. Anything else means the middle of the map, no turn, and a size of 1 that `MapScale` does not change. A `scale` below 0 mirrors the object.
- An object has the properties of its kind and no others (0x1409b6d60, tables `MapCreator/KovaaKMapCreatorGameObjectTable` and `KovaakMapCreatorPropTable`). A value of the wrong type has no effect, and the last one that fits counts. A number that can have a fraction must be written with one: `Weight` takes `2.0`, but not `2`.
- `EnableCollision` of a prop is on if the file does not say it. When all objects are there, the game tells each one all of its properties again (0x1409d2670, 0x1409c6170), so a missing one counts like a written one. Six flags and banners do not have it.
- A corner of a mesh of its own without a usable place is at its origin, and a number behind the last corner means that one (0x1409d8f60, 0x1409ffa60). `materialSets`, `group` and `surface` only change the looks.

The body of a mirrored object is mirrored too: a box stays a box, a convex body becomes its mirrored copy, and triangles take the scale with its sign (0x142e731e0).

**Limit.** The mirroring of bodies was read where the engine changes their size, not where it makes them. A number in a place that is none, such as `a, 1, 2`, makes the game raise an error that nobody has followed. Here the object has its usual place then.

**A name without a profile [read]** (0x14106f7a0, 0x1411eed50, 0x141168690). The game takes the first character profile of the scenario with that name, in capitals or not. Without one, nothing is applied (0x1410717e0 never runs), and the character stays as it was made. The files in `Saved/SaveGames/Characters` and `Bots` only count in the editor for scenarios (0x1411665f0, 0x1411673a0, 0x1411f1740), in which no run can begin (0x1411f2e60). So no file of a player replaces a profile of a scenario.

What the game reads from the profile of a character while it plays then has the values with which that begins (0x140d08460): those of the settings that a profile leaves out, such as 300 health, only that its head has a radius of 44. That includes its highest speed (0x141072160), its control in
the air (0x14106c440), its gravity (0x14106d980) and its size as soon as it crouches (0x141065d70, 0x141073510, 0x141072490). Until then it has the body with which the game made it, which a new life does not change (0x141070a60). The start of a run only sets the size of the player if the scenario has `DisableCharacterSkinOverrides` (0x1411df0b0, 0x1412f09b0): the models that a player chooses in his settings do not count in a challenge then (`AreCharacterSkinOverridesDisabled`, 0x1410637a0), so the game puts on his model anew and sets his sizes with that. With a profile, only the shapes whose model has another mesh get new bodies by that, because all shapes get the usual meshes first and then those of the model (0x141050fa0, 0x142bc4a10). The collision is not set anew here (0x141071190), so all other shapes and a model with bones keep the bodies that his profile has given them in the open level. What only a profile puts into its movement stays at the numbers of the engine and of the Blueprint
`FPSCharacter` (0x142b2c560, 0x141040e70): 2,048 cm/s² for its keys, 8,000 while crouching, friction 8, 2,048 cm/s² for braking with a friction of 0 of its own, steps of 45 cm, and no speed for its jumps.

**The body before the first crouch [read]** (0x14105d270, 0x141034450 and the Blueprint `FPSCharacter`). Its capsule has a radius and half a height of 1 cm, so it stands that far above the floor, and its eyes are 64.2484130859375 cm above its middle. Its boxes, balls and cylinders are as large as their meshes, and shots
hit all of them at once, as projectiles hit those of `ProjBB`, because only 0x141071190 takes the collision of the other shapes away. As it moves down for the first time, the cylinders get their sizes, and its feet stay where they are (0x141073510). The boxes and balls of `MainBB` stay as they were and still count, and those of `ProjBB` get tiny
(0x14106fba0). All of them keep the meshes of the Blueprint: real balls, a box, and a cylinder with eight sides (`Sphere`, `Cube`, `SM_CylinderTop`, `SM_CylinderBottom`, `SM_CylinderBody`). Only `SetCharMesh` puts on those of a model (0x141402070), and only 0x1410717e0 and the start of a run with `DisableCharacterSkinOverrides` call that. Its capsule ignores the kind `Pawn` for good: the capsules of others stop it, but not their shapes and models (C-074). Only 0x1410717e0 changes that, and `ApplyCollisionChannelMods` (0x141063110), which nothing in the program and no Blueprint that was unpacked calls. Its first jump has 420 cm/s, the number of the engine, and all later ones have none, because each jump only draws the speed of the next one (0x141045c40).

**Its mesh counts too [read].** `CharacterMesh0` begins with `S_Endo`, the profile `Pawn` and `QueryAndPhysics`, and only 0x141071190 takes that collision away. So rays, projectiles, explosions, the search for a free place and the capsules of others meet the capsules on its bones on top of the shapes. The mesh is in the middle of the character,
as big as in the files, in their pose, and turned by 270 degrees. A hit there is always one at the body: its bones only count with `MeshHitDetection` (+0x800 in 0x141088cb0, 0x141075410 and 0x14106e330), and its only tag is `Highlight`. The objects of a map and the balls of abilities do not notice it, because they work by overlaps. The engine
switches these off for this mesh (0x142ae8470), and only 0x141071190 switches them on. `SetCharMesh` only hides it, so the player with `DisableCharacterSkinOverrides` keeps it.

In AimPort, `Gift` says what a character got as the game looked for its profile, and `Being::spare` and `Seen::rest` have the shapes that nobody else has. As long as it has these, its mesh (`Member::shown`) counts too.

**In a rotation [read].** The next bot takes over the character of the last one (0x14102ad60). If the scenario has no profile for it, 0x14106f7a0 only gives that character its name. So its body, its movement, its weapons with their ammunition, its abilities, its health and its model stay as they are, and only its controller changes (0x14102fd40, 0x141032c70). AimPort
reads such a bot once for each character that it can find there (`Slot::heirs`). A bot of this kind that begins a rotation has the body above. But the start of a run sets the collision of its shapes anew (0x141071190 in 0x1410322c0), so shots only hit its cylinder with the head from then on, and nothing meets its mesh any more.

**Limits.** AimPort does not look into the folders of the player, so a profile that is only there counts as missing. A bot that aims at a character that never got a size reads a place that nobody has set (0x141069740, +0xad0 and +0xad8 of the character), so the game uses whatever is in its memory there. AimPort takes the middle of the character.
Which of its shapes counts if several are hit at the same place is up to PhysX.

**Who is gone [read]** (0x141065350, `RanOutOfLives` of the Blueprint `FPSCharacter`). A bot without lives is taken out with its controller, and its places in the queue of the engine become free. What is new in a run takes the place that became free last, and only without a free one the end
(0x14304a670, 0x14304bb50). No bot is new in a run, because all are made at its start and a rotation keeps the character (0x14102ad60). So the order of those who are left never changes.

**Projectiles in the queue [read]** (0x141093290, 0x1429f02f0, 0x142b73050, 0x142b9cb40, 0x142b781d0, 0x142ba08d0, 0x142b7c7d0, 0x141077280). A projectile has two steps, and both take free places like everything else:

- As it is made, its own step takes a place first, and then its movement does. Several of one shot do that one after the other.
- Its own step waits for its movement. So the queue comes to both at the first one of their places, and it flies there, among the controllers and weapons. Its own step, with its fuses, comes later, in the order in which all that others wait for is done. So an explosion by a fuse can come before its victims move.
- Its movement gives its place away as soon as it stops: at a hit that ends it, or at a bounce that leaves it slower than 5 cm/s. One that a fuse has ended keeps this step until it is gone. A projectile that lies still only has its own step, which waits for nothing then.
- It is gone 1 s after its end, or when its time is over, by the shared timers. Then it gives away what it still has, its movement first. So its own place is taken again first. As a run ends, all of them do that at once (0x1411eba20).

So a projectile can fly before the controller of a bot, and that bot does not shoot any more if it kills it. After 1 s, the first one gets the place of the sky, before the player himself. The arena does the same since 2026-12-28 (`Recorders::shoot`, `Arena::follow_queue`). Until then, all of them flew after all controllers.

**Time lines [read]** (0x142b11ee0, 0x143040370, 0x143051a80, 0x143051fe0). The Blueprint `FPSCharacter` has two that count. Each gets a place as it begins to play, and gives it away as it is over. It goes on at that place among the controllers and weapons, and in the frame in which it begins after all that was going on:

- `CameraViewBob` lets the view of a character sway after a landing, for `ViewBobTime` (0x14106fd70, 0x141402140). It also lifts the camera of a bot. A landing while it plays does nothing.
- `UnTag` gives a character its speed back after a hit with `TaggingDuration`. Another hit begins it anew at the same place.

**The body after a death [read]** (0x14106b440). A character whose model has bones leaves a body behind that falls as it dies, right after its recorder has given its place away. That body takes two places, one for its model and one for after the physics, because it falls (0x142b9f280). It is gone after 2 s, or with the next such death of the same character. `Pumpkin` has no physics asset, neither in the file of the model nor in that of its mesh, so nothing moves its body and that takes one place.
A switch of the character decides whether it leaves one (+0xbc0, `Set_AllowGibbing`, 0x141073ec0). While it is off, a death does nothing here, and does not even take the last body away. It is on from the start (0x14105d270), and only a model changes it, each time that the character gets one:

- A model that is made of shapes switches it off before anything else (`DefaultStaticCharacterModelBP`, offset 10): `None`, `Ghost`, `Mummy`, `Witch` and `Stylized Shape`. So most bots leave no body.
- A model with bones sets it to `bAllowGibbing` of its file (`Apply` of `DefaultSkeletalCharacterModelBP`), which is on unless the file says something else (0x1413b7e90). Only that of `Anime Girl` does.
- An empty `CharacterModel` is `None`. `SetCharMesh` makes a name out of the text, an empty text makes the name with the number 0 (0x142d17330, 0x1415d0e00), and the file of `None` leaves out its `Name`, which is 0 then too (0x1413b7e90). This also holds for a player without a profile, if `DisableCharacterSkinOverrides` puts on his model anew (0x141051840).
- A name that the game does not know finds no model, and nothing else happens (0x14104b5b0). So the switch stays as the last model has left it.

A character that never got a model leaves the body of its first mesh (`S_Endo`), which has a physics asset. The setting `HideGibs` of the player takes the body away, and is on at first (`DefaultUserSettings.json`, which the game loads if the player has no settings yet, 0x1413674a0). So nobody leaves a body in the arena, which knows all of this, though (`Being::corpse`, `Arena::leave_corpse`, `Recorders::fall`).

**What takes no place [read]** (0x142e016c0, 0x144da6160, 0x142de66f0). One manager steps all effects of particles. So trails, flashes at the muzzle, impacts, explosions, beams, the lasers of bots and the flames of a projectile have no place of their own. Neither have sounds, the camera after a death and the mark on a target. The counter of strafes takes one as the run begins (0x14107bd70), but by then the bots have taken all free ones, so it stands at the end and stays there. Floating numbers have places too, but the setting for them is off at first. Marks of hits on walls have one each for 6 s, because `DecalTime` is 5 at first and not off as in the code alone. They are left out on purpose, as every player can change that (docs/known-gaps.md) (`FloatingCombatText` and `DecalTime`, 0x1410745b0, 0x141088900, 0x14135a5f0, 0x14135a9c0).

**The order in a frame [read in 3.9.16, in the code of the engine and of the game].** The engine puts the steps of a frame into a queue, in the order in which they were registered, and works through them from the front
(0x14304bf40, 0x14148f970, 0x14148f620). A step that waits for another one goes to the end of the queue when that one is done (0x143043ff0, 0x14148e1a0). The movement of a character waits for its controller (0x142bd2a20), and the own
step of a character waits for its movement (0x142b73050, 0x142b41c20). Abilities and weapons wait for nothing (0x141052b40, 0x14107d7b0, 0x141081ba0). So a frame goes like this:

1. All controllers, weapons, abilities, what holds these, and the zones of the map that hurt, in the order of their places in the queue. For most bots that is: its controller, its eight weapons (0x141097c80), what holds these (0x1410804b0: a change of weapons and the sights), its abilities, each with the weapon that only it shoots right after it, and what holds these (0x141053ef0: the keys). The player has an order of his own, and the first bots of a run can have the opposite one ("The order of a run" below). Projectiles that already fly move here too, each at its place.
   So a new weapon first lives in the frame after the change, and an ability in the frame after its key.
   The controller of a bot (0x141038ae0) does this: the cooldowns of its profiles, what it does when it sees the player, its target, the keys for distances (0x1410391e0) and for its path (0x141039c40), pressing them
   (0x1410392f0), and then its aim. It does nothing while nobody can see the character, but its timers go on.
2. The movements of all characters (0x141045dc0) with their keys and speeds. A recording with `AbsolutePosition` puts a character somewhere instead. The own steps of projectiles come here too, each as soon as its movement is done.
3. The own steps of all characters (0x141075300). The Blueprint `FPSCharacter` comes first: it takes the keys and the speed, jumps, crouches, uses the jetpack (0x14106c440), and brakes a character that is too fast (0x141063610). So a
   jump by a held key moves the body in the next frame. After that come the delays of the Blueprint, and then the own timers of the character in the order of their times. Those of its controller (0x14102e5b0), its weapons (0x14108bdc0), its abilities (0x141054d60), its health and its tries to stand up (0x1410747b0) are among them. The way down or up while crouching comes last (0x143051fe0).
4. In a later group the recordings (0x1410493c0), and then everything that is new in this frame, in the order in which it was made.
5. The delays that no character or thing has run, and then the timers of the world: the respawns (0x14106f300) and the highest speed for the keys (0x141072160).
6. The camera of the player once more (C-112), and then what a timer has made in this frame, such as a projectile or a recording that begins [disassembled] (0x142d51b00). The engine counts its groups up before it takes what is new (0x14304e390, 0x14304bb50), so what the timers make lives in the last group.
7. What the engine lets live after the whole tick of the world [disassembled]: the time of the run (0x1411f6ba0) and the difficulty (0x14136c700). 0x143051b80 only lets those live whose world is the one that it is called with. These two have none (0x1407b6740 returns 0), so the call in the tick of the world (0x142d52576) passes them over, and the one without a world does not (0x142c65bc2). So everything that happens in the last frame still counts, also what a projectile hits that a timer has made in it, and a new size or speed holds from the next frame on.
   Which of these two comes first decides nothing, because the last change of the difficulty comes when the run is over.

**The end of a run [read]** (0x1411ec590). A run can end in the middle of a frame: by a kill (0x1411f2030), by damage to the player (0x1411f1fb0), or as the last bot or the player is gone (0x1411f1e60). The game then takes all projectiles away (0x1411eba20) and takes the score at once (0x140d40350, 0x141293120, 0x141293e20), also if it
is in the middle of a hit. So the damage of a projectile or an explosion that ends the run is not in the score, because the game only counts it after the hit (0x141078a10, 0x14108aca0). From then on, nothing hurts anybody: weapons, projectiles, abilities and zones all ask first whether the run goes on (0x141451620, 0x14106fa10). The arena does the same (`Arena::end_run`, `Arena::hurt`).

So all controllers decide before anybody moves, and a shot hits bodies where they stood after the last frame. The arena has this order since 2026-12-28 (`Arena::frame`) (C-109).

**The whole tick of the world [disassembled]** (0x142d51b00), with the step of `Arena::frame` for each part:

| The game | `Arena::frame` |
|---|---|
| length of the frame; the engine looks for ways (0x1432e29b0) and tells that a tick begins (0x142d3fcd0), which nobody hears | `begin_timers`, `grow_older` |
| group 0: everything that chooses no other group, in the order of the queue (0x14304b890) | `begin_queue`: controllers, weapons, abilities, what holds these, and zones, in the order of their places ("The order of a run" below), and the flight of projectiles; `follow_queue`: what waited for one of these; `travel`; `step_darts`; `animate`; `act` |
| group 1: no class in the code of the game chooses it. The physics of the engine begin | `Figure::settle` |
| group 2: parts of things that choose no group (0x142b0e110), and what is new since the frame began. The engine does not wait for it | `count_strafes`, `replay_all`, `begin_new` |
| group 3: the same. The physics end | - |
| group 4: the arms of cameras (0x142c6f3f0), and what is new since group 2 | `place_camera`, `begin_new` |
| the delays that nothing has run yet (0x142d49590), and then the shared timers (0x143051140). A second set of timers runs in the time of the player, and nothing of the game sets one there | `run_timers` |
| what lives after all timers and belongs to this world (0x143051b80), which is nothing of the game | - |
| the cameras of all players (0x142edf380), with what hangs on them | `focus` |
| parts of the map that load meanwhile (0x142d49e40) | - |
| group 5: only the marks over targets that the player sees (`TargetHud`, 0x14107cac0, 0x14107d0f0), and what is new since group 4. Group 6: what the timers have made, and then again and again what is made by that | `begin_new`, `end_queue` |
| end of the queue, and the end of the tick (0x142d3fcd0), which only effects (0x140cb9fa0) and the search for ways (0x1433005b0) hear | - |
| after the tick of the world: what belongs to no world (0x142c65bc2) | `run_out`, `adapt` |

**The picture** comes after all of it: the engine ticks each world (0x142c656a0, which calls 0x142d51b00), and only draws after that (0x142c65d34, through its table +0x470) [disassembled]. So a model that something kills at the very end of a frame is not drawn in it any more (`Arena::draw`). **Each zone** does what it does to characters in its own step, before the next zone looks (`Arena::begin_step`, `Arena::tick`).

**What is new in a frame [read].** All steps that go on during a frame go into one list, in the order in which they do: projectiles, the abilities of the next bot of a rotation, and recorders (0x1430424c0). The queue takes this list in at the end of each group for which the engine waits, which is every one but group 2 (0x14304e390,
0x14304bb50). It gives them the next group, or their own one if that is later. They never begin in the groups 1 and 3 but wait for 2 and 4 (0x14304bf40). After group 6 it takes in what is new up to 101 times more. What is still new after that lives as usual from the next frame on (0x14304a670). So a recording that begins after the turn of the recorders still gets its first step in the same frame: in group 4 after
group 2, and in group 6 after the shared timers. That happens when a projectile kills a bot of a rotation as it begins or as its time ends. No step has two turns in a frame, so a recorder that had its turn and begins again waits for the next frame. The own step of a projectile waits for its movement (0x142b80440, 0x142b73050), so it comes after all others of its
group. The arena does the same (`Arena::begin_new`, `Arena::end_queue`).

**Why weapons come first [read].** A thing registers its step as its life begins (0x1429f02f0), and the queue follows that order (0x14304b890). The Blueprint `FPSCharacter` makes what holds the weapons (4176 to 4437) before what holds the abilities (3881). Both make what they hold as soon as they get their owner (table +0x448: 0x141080050,
0x141053c10), and their own life only begins after that (0x142a04270, 0x1429f7680). An ability begins its own life before it makes its weapon (0x141040b40).

**Which run the arena plays [read in the code and in the page of the menu, `UIResources/main/build/app.bundle.js`].** There are three ways to a challenge, and what the player has as it begins depends on them:

- **By the sandbox** (`goToSandbox`, the big button of the menu). The level opens without a scenario, so his character has no profile yet (0x14106f870). Then the game loads the scenario that he played last for free play (0x1411f27f0, 0x1411f0d70, 0x1411ed180), and a menu pauses the game (`ShowSandboxPauseMenu` of the Blueprint `BP_GameplayHud`). He starts the challenge there (`PlayCurrentScenario`, 0x1411f2e60). **The arena plays this one**, with a scenario that he played last, because all of it follows from the code.
- **By another scenario in the open level** (`InitializeScenario`). That is most runs. It is like the first way, but what was played before has left places and timers that no file can tell.
- **By a tile on the start page** (`launchSandboxScenario`). The scenario is chosen before the level opens, so his character has its profile from the start, and there are no bots of free play. His weapons and abilities then stand before his controller, so a shot of a held trigger goes by his view after the last frame.

A way of playing that is set while the level still opens (+0x3a0 in 0x1411f2e60) is a fourth one. The page only does that for competitions (`playType` 2).

**The order of a run [read]** (0x1430d4930, 0x1411ed180, 0x1411df0b0). The player's character and what it holds are there before the life of the world begins (0x1430b1eb0, 0x142c973b0, 0x142c83b90). Then the engine lets everything begin in the order of one list, which it collects class by class (0x1407cc020, 0x1417cc840): first the classes right below that of all things, then those below them,
and so on (0x1417c4c50). A place in the queue only goes to what has a step, and a weapon without a profile has none (0x141081ba0, 0x141090980). So the places are these:

1. What holds his abilities (`AbilityHandler`), what holds his weapons (`BP_WeaponHandler`), and his controller, from the level. The state of the game and his character come after them. There are no abilities yet, because a character without a profile has no names for them (0x140d08460, 0x1410531d0).
2. His weapons, and then his abilities, each with the weapon that only it shoots. Both come with his profile, which the game tells first (0x140d41900, 0x14106d8b0, 0x1410717e0). Who has signed up last for that hears it first (0x140838a60). What holds the abilities signs up as it gets its owner (0x141053c10), and what holds the weapons as its own life begins (0x14107e2b0). For the player that is later, because both are there before the life of the level begins. For a bot
   it is earlier, because its holder of weapons begins to live before the other one is made. So its next profile in a rotation makes the abilities first.
3. All bots, which the game already makes for free play (the end of 0x1411ed180, 0x1411df3c0).
4. The parts of the map, zones too (0x1411eb010, 0x140d41020, 0x14109f560).

Then the run begins, and these places change hands. A free one is taken again before the end, the one that became free last first (0x14180bdc0):

5. The bots of free play go, in the order in which they were made (0x1410a7cd0). Each controller gives its place away at once, and all else goes with the next timers (0x141034ee0).
6. The game builds the map once more (0x1411df0b0, 0x140d41700, 0x14109f700, 0x14109fdf0). The old parts only begin to end by that (0x1409d8190, 0x1409ba260, 0x1417726c0, 0x1429f01e0). That does not take their steps away, so they keep their places until the engine collects garbage, more than 60 real seconds after the level has opened (0x14305bfb0). The new ones take the places of the old controllers, from the last to the first, and then the end of the queue.
   Of all parts of a map, only the zones that hurt have a step (`ReceiveTick` of the Blueprint `SpawnableHurtKillVolume`). **So the first of them live in the opposite order of the map**, as many as there are bots, and the others after that in its order.
7. The bots of the run take what is left of these places in the same way, and then the end of the queue. So **the first bot of a run with many bots can have all of its steps in the opposite order**: first what holds its abilities, then these and its weapons, and its controller last.

So in each frame his keys for abilities do something first. Then he changes his weapon and moves his sights. Only then his controller takes the mouse and the keys. His weapons live after that, and then his abilities. **A weapon that goes on shooting while he holds the trigger does so with the view of the same frame.** A kick by such a shot turns his view in the next one, because the mouse has had its turn
already. A press of the trigger is a matter of his controller (0x141139150). What waits for a controller comes in the order of the controllers: the movements, and then the own steps of all characters.

**A step that waits for others brings them along [read]** (0x14304bf40, called by 0x14304b890). As its place has its turn, they are queued first, and what they wait for before them. What is queued already is left out, and a step that is off brings nothing. So a controller lives at the first place of itself and of all that waits for it. That is the movement of its character (0x142bd2a20), and through this the model (0x142aff4a0), the body (0x142b73050) and the recorder while its step is on (0x141047600). Recorders mostly take places that the bots of free play had, often before the new controllers. **So a bot with a recording can decide before other controllers, and move before other bots move.** All controllers still decide before anybody moves.

The arena has this order since 2026-12-28 (`Recorders`, `Arena::begin_queue`, `Arena::open`, `Arena::leave_free_play`).

**Classes at the same height [read, and in part disassembled].** They stand in the order in which they were registered. As the program starts, its start-up functions put each class at the end of a list (0x1417baeb0), and the game goes through it from the front (0x1417b7900). A class first registers the one that it lives in and its parent (0x141666fa0),
and then waits at the end of a second list (0x1417b7b60). Whatever leaves that at the front (0x1417bc430) goes to the end of the list of its parent (0x1417d0450, 0x14109d300). `AbilityHandler` is the 32nd class below that of all things, and `WeaponParentActor` the 63rd. So his keys for abilities come before his weapons.

**Recorders [read].** Each character has one from the start (`CharacterMovementPath`, 0x14105d270). It lives in group 2 like all parts that choose no group (0x141046430, 0x142b0e110), so after all controllers, movements, zones and characters. It also waits for the movement of its character (0x141047600).
Its step is off until a recording begins (0x141048a40, 0x141048b60, 0x141048bf0), and a recorder only gets its place as that goes on (0x142b268b0, 0x14304fe10). So recorders go in the order in which their recordings began, with three things to mind:

- A recording that ends by itself leaves the step on (0x141049590, 0x141049300). The next one of the same character then has the same place.
- One that is stopped by a death, a new life or another habit gives the place away (0x141049250). Before that, the character lets go of all keys: for jumping, crouching, its trigger, its sights and its abilities. So a shot by that release takes its places first, and whoever it kills gives his away first. The start of a recording also lets go of the keys first, and only then gets its place (0x141048a40). The next recorder that begins takes it, and only without a free place the end. In the frame in which a recorder begins, it comes after all that had a step already (0x14304bb50).
- The step goes off as the very last thing, after the bot has gone on to its next habit. A recording that this habit has begun then stands still: its keys and its view stay as they are until the next recording begins or this one is stopped. An empty recording that begins without a step stands still too (0x141048c90).

The recording of a bot's very first habit begins as its controller loads its profile (0x141032c70, 0x141037730, 0x141035600). So its recorder has a place before the next bot is made.

Recorders also take the places that others have given away, and the last one that became free comes first. So the first recorders of a run can go in the opposite order. In the case that the arena shows, these places become free in a run:

- Those of the bots of free play, with the timers of the first frame.
- That of the sky, after 1 s. It looks then whether it has a day of its own, and switches its step off because it has none (offsets 26 to 499 of the Blueprint `BP_GoodSky`). It stands before the player's controller, as its class is right below that of all things. A bot whose recorder takes this place lives before him from then on.
- Those of the abilities of a bot in a rotation, 0.01 s after it became the next one. At the start of a run it gets its profile once more after they are there, so four places become free then as well (0x1410322c0).

The arena does the same (`arena/recorders.rs`).

**Limit.** Everything in the queue shares the free places. The arena only counts what is named here. It does not give the places of the old map away after that minute. A zone of the old map that hurts can still do that to a player who got one of his earlier places in it (`VictimsInOverlap` of its Blueprint), until he moves for the first time. That only happens if all of his places are the same point in it, because each new place ends it. The arena leaves that out.

**The places of a bot [read]** (0x141034ee0, 0x14102cdd0, 0x141065830, 0x141053050, 0x14107f120, 0x141040bd0, 0x142d429e0). Each bot takes these as it is made: its controller, its two parts for ways and actions, its body with six parts that have a step (how it moves, its model, its two bars, the arm of a camera and the mark on a target), its weapons, what holds these, its abilities, each with the weapon that only it shoots, and what holds the abilities. It gives them away again:

- The part for actions ends its own step in its first frame, because no bot has actions (0x1433630c0). So one place for each bot is free from then on, and the first recordings that begin after that take these, beginning with that of the last bot.
- As it dies for good, its controller gives its place away at once.
- With the next timers, the rest follows from the inside out: its abilities, each after its weapon, what holds them, its weapons, what holds those, the parts of its body, the body and the part for ways.

The arena does the same since 2026-12-28 (`Recorders::make` and `Recorders::leave`). The six parts take and lose their steps in the same order, that of the list of parts of the body (+0x1a0; 0x1429f02f0, 0x142a0c610): how it moves comes first, and then its model (0x142ae8470). The body begins before them and ends after them (0x142a06090). The model has no second step: one for cloth needs a mesh with cloth (0x142b9c3f0, 0x142f8cf00), and none of the ten mesh files looked at names any. One after the physics needs a body that the physics moves (0x142b9f280, 0x142eb7a30), and none does. If the bots of a rotation are drawn, those of free play are others in the game, and the same ones here.

**Weapons of a rotation [read]** (0x14107f9b0). Every character has eight places for weapons. A new profile goes through them in order: a name without a weapon switches the step of its place off, which gives a place in the queue away (0x142a09520), and a name with one switches it on, which takes a place only if it was off (0x141090980). That comes after the new abilities have theirs. A weapon that gets its step in the middle of a frame still lives in it (0x1430424c0). The arena does the same (`Recorders::load`).

**Limits of this order.** The arena lets the run begin as soon as the menu ends the pause. That is so without a score (0x1411f2e60), and with one if there is neither a countdown nor a leaderboard to ask for (0x1411f2d90, 0x1411f5120). If time passes before the bots are made, all of the bots of free play are gone by then, and the new ones have many more free places to take.

No code and no file of a scenario can tell these:

- How long Steam takes to answer for the leaderboard (`GetLeaderboardIdAsync`, 0x1410dfd60). The bots wait for that.
- The countdown (`CountDownBeforeChallengeStart`, 0 by default), which is a setting of the player, and what he does in it. He cannot shoot (0x14107f3d0), but nothing in the code of his abilities asks whether the run goes on (0x141053ef0).
- `InputLagFrameCount`, another setting of his, 0 by default. With more, his controller waits for a part of its own (0x141136c70, 0x141138210), and so it comes after all bots, zones and projectiles.
- What the level has seen before. It stays open for the next scenario and for a new try (0x1411f0d70), and then new bots, zones and abilities take the places of the last ones.

**What only shows or plays something [read].** No such part leaves a free place while the level opens. These have no step at first: the ten numbers that show damage (0x1410562d0), recorders (0x141046430), the part that counts strafes (0x14107a770) and time lines (0x1430417a0).
The bars for health and names would only switch their step off in the mode "Automatic", and theirs is "Enabled" (0x142795f20, 0x142818ee0). The sky does it after 1 s of the game, so not during the menu. When a bot becomes another one, its abilities are made anew (0x1410530d0, 0x141053140, 0x141053330). The old ones
keep their places for 0.01 s (0x141052e30, 0x142a09d50), so the new ones take places that something else has left, or the end. So their order can change, by projectiles and effects that share these places. The arena keeps it.

**Delays and timers [read in the code of the engine].** A delay of a Blueprint (0x142d37680) loses the length of each frame and ends when nothing is left. What follows it counts from the next frame. A timer (0x1430496d0, 0x143051140)
counts from the end of the frame that sets it, and runs only when more than its time is over. A time of 0 or less sets none and ends an old one. A timer that repeats keeps to its beat.

**Which timers run together, and in which order [read in the code of the engine]** (0x143051140, 0x1430496d0, 0x1430495b0, 0x14303e380, 0x143049b40). Each character has a heap of timers of its own, which runs in its own step: those of its controller, its weapons, its abilities, its health,
the end of its protection and of its stun, its tries to stand up, and the teleporter that takes it after a time (0x14106b370). All others share one heap at the end of the frame: coming back, looking for a place, the jump key, the highest speed for the keys,
what abilities that lead back remember, and the end of projectiles. A heap is not sorted for equal times. Which of two such timers runs first depends on the order in which all of them were set:

- Timers that are set before the heap runs in a frame wait in a list. When it has run, they come into the heap in the order of that list. A stopped one leaves a hole there, and the next timer gets the last hole.
- Timers that are set after that come into the heap at once.
- A timer for the next frame (0x143049b40) always comes into the heap at once, with the time at which that has run last. The trigger that a bot only pulls for a frame is one (0x141026600), and nothing can stop that. Looking for a place again when none is free is another one (0x141064600). It takes the place of the timer
  for coming back (+0x560), so it ends as soon as the character comes back anew.
- Of two timers below another one in the heap, the second one moves up if both have the same time.
- A stopped timer in the heap stays there until it is the first one.
- A timer that repeats runs as often as its time fits into the frame, all in a row. The first time, a time that is exactly over does not count yet, but it does for the repeats. It comes back into the heap after that, unless something has stopped or set it meanwhile.

The simulation does the same (`arena/timers.rs`). Everything with timers writes down when it sets and stops them, in one list for each heap (docs/logic.md).

**Limit.** The game also has timers in the shared heap that only change what somebody sees or hears, and its statistics: the looks of weapons (0x14105bc00, 0x14105c6c0), the sum of the damage of the player (0x14107a9f0), and what it records about a run (0x1410a01f0, 0x14109cbe0). The simulation does not have
these. They can change which of two shared timers with the same time runs first.

**Things that are made in a frame [read in the machine code of the engine]** (0x14304e390, 0x14304bb50) already live in it. So a projectile flies in the frame of its shot, for the whole length of that frame, also if a timer shot it. In the same way, the new abilities and their weapons live in the frame
in which a rotation goes on to its next bot (0x141053330).

**One step of a movement [read]** (0x142b3c470). Pushes come first (0x1410410f0), then a launch (0x141042fa0), and then the body moves. Both wait for the next step of the character. The last launch counts, and replaces the speed.
Pushes add up. A character without a way of moving, such as a dead one, loses both.

**What keeps a bot from using its keys [read in 3.9.16].** Two things are separate. A recording with `OverrideMovement`, a stun or an ability that blocks the movement leaves the keys as they are (0x14106db20, 0x14106dc80).
A recording with `OverrideRotation`, a stun or an ability that blocks turning leaves the view as it is (0x141038ae0). `StandStillUntilHurt` and a pause at a waypoint do not even press them. The engine can also ignore all
keys of a controller, but KovaaKs only does that with the one of the player (0x1411368e0).

**Presses of keys [read]** (0x14106de40, 0x1410643f0, 0x141064420). A recording and a controller press the keys for jumping and crouching themselves, so a jump by a new press comes at once and not in the tick of the character. While something blocks
the movement, a press is only wanted. It becomes a held key when the block ends.

**Who is in a run [read]** (0x141032360, 0x1411df3c0, 0x141034ee0). Each entry of `AddedBots` is one place in the run. Its name ends at the first dot, so "Bot.old.bot" is the bot "Bot". The game looks for a bot with that name first, and for a rotation
only if there is none. A bot without any name for its dodge and aim profiles gets the default ones. If it names one that is missing, the game makes it with all of its places in the queue, and removes it at once: the step of its controller ends, and all else goes with the next timers (0x141032c70, 0x1410326b0, 0x141034ee0). So it never appears. The game takes the last part of a path for the name of a waypoint list, without
regard to case (0x1410367b0). In scenarios of old versions, the offset of a spawn point turns with it (0x141186140).

**An entry without a file [read]** (0x1410322c0, 0x141032360, 0x141032a70, 0x141034ee0, 0x141034450, 0x14102f7a0). The game wants to remove such a bot too, but there is no character yet. Then 0x141034ee0 only ends the step of the controller, and neither marks the bot nor removes it. Right after that, the game makes a character for it with the settings that a bot begins with (0x140d08220).
So it gets the character profile with the name `Default`, or a body without a profile if the scenario has none. With its first place, 0.02 s later, its controller gets a step again, as this is the first thing that each new life does (0x14102f7a0, for which 0x1410361e0 has signed it up at +0x578 of its body). From then on it is a bot like every other: it moves by the default dodge profile, looks for targets and aims, but uses no weapon.
Its team, its lives and its death count too. Its controller only has another place in the queue: the free one that was left last, or the end.

- **A rotation with a missing name** is such an entry as well, because the game looks up all of its bots at once and stops at the first one that is not there. It still counts as a rotation. So its first life is that bot, and with the next one it becomes a bot of the list, beginning with the second place if they come in turn.
- The places from the missing name on are memory that the game has not filled. Nothing says what a life with one of these is like. In the arena, the body stays as it was then.
- A rotation without any name ends the game, which divides by the number of its names (0x14102ad60). The arena leaves it out.

What waits for a controller does not wait for one without a step, as also in the frame after a bot has lost its last life. So its movement comes at its own place in the queue then, before the controllers behind it. Its model and the own step of its body come before the movements of all bots whose controllers live later. The arena does all of this since 2026-12-28 (`Slot::has_file`, `Recorders::wake`). None of 2,055 installed files has such an entry.

**How a run begins [read]** (0x1411f2d90, 0x1411df0b0, 0x1411e9170, 0x1411df3c0, 0x1410374f0, 0x1410294b0). The player looks for his places before, out of free play, and the bots of free play are taken away ("The player's character begins far above the map too" below). Then the game makes the bots in the order of the list, each one wholly before the next. So no bot
knows one that comes later. This decides which of two timers with the same time runs first. For each bot, they are set in this order:

1. The pause of its health (0x1410717e0).
2. The one for appearing, 0.02 s later, and then the one for the highest speed of its keys (offsets 1422 and 1664 of the Blueprint `FPSCharacter`, as it begins to play).
3. The pause of its health once more, as its controller takes it (0x142be3c60). The first step of its Blueprint then is to load the profile again (`ReceivePossessed`, offset 6819, 0x14106f850).
4. Those of its weapons and then of its abilities, among them where abilities that lead back remember places (offsets 4176 and 3881, and 0x14103f8b0).
5. Those of its controller (0x141032c70): its habit, the keys for crouching and jumping, the first and the next weapon, the search for targets, and whether it wants to use abilities. Then come the look for something in its way and `BlockAbilityOnStartDuration` (0x1410294b0).

**Each new bot gets its profile twice [read]** (0x141034450, 0x14106f7a0, 0x142be3990, 0x141070220, 0x142e81e30, 0x1431f1500), in the steps 1 and 3 above, and the first bot of a rotation three times. The arena does the same since 2026-12-28 (`Being::be_led`). What follows from it:

- The pause of its health has a timer for each time, which nothing stops. Each of them lets health begin to come back when it is over, with a first step at once (0x141070d60, 0x1410703a0). So with `HealthRegenDelay` above 0, the first step of `HealthRegenPerSec` comes twice, or three times in a rotation.
- The bodies of its shapes and of its model are made again, in the size of its own model.
- Each time draws the speed of its first jump (0x141045c40). Only the last one counts, so AimPort draws it once.
- Its Blueprint has just taken its weight and its way of moving, and the profile gives both back (0x142b46a60). It still does not fall in the 0.02 s before its first place: it walks, and without any collision a walk goes nowhere (the end of 0x142b3f7f0). Who flies along its view has no weight and no keys yet.
- A bot without a profile gets nothing by that.

**The player gets his profile once before a run [read]** (0x14106d8b0, 0x141070d60): as the game loads the scenario into the open level. As his controller takes him, there is no scenario yet (0x14106f870). By the time it comes, his Blueprint has already hidden him (offset 1333), so the first frame of his model is that of its mesh (0x142b98e10). So the pause of his health has one timer. With a tile of the start page it is the other way around, and also only one: the scenario is there first, and nothing tells it again (0x1411f27f0).

- It begins with the level and not with the run, and no hit, no new life and no start of a run ends it (0x141070a60, 0x141073910, 0x141072000, 0x14106d980).
- It only goes on while the game does, because his own step runs it (0x141075300). The menu with which the level opens pauses that. So right after this menu, it still has its whole time left.
- The countdown before a run has no fixed length. It is a setting of the player (`CountDownBeforeChallengeStart`, 0 by default), and 0 begins the run at once (0x1411f2d90).
- For each further run in the same level, he keeps his character and gets no new pause. By then the first one is mostly over.

The arena begins it with the run.

**What else he has from before a run [read]**

- **Anew with each run:** his health, his ammunition and the charges of his abilities, because he gets a new life (0x14106bb50, 0x141073910, 0x14107fdc0). As the run then begins, the rest, the reloading, the trigger and the charge of his weapons begin anew too, and what counts for the score is 0 (0x14106d980, 0x141093bc0, 0x141070480).
- **From before:** how long an ability that he has used still takes, and the pause after a hit. Every place that he has got before also protects him for `RespawnInvulnTime`, and the first of these times that is over ends the protection (0x141064560). The steps of 0.1 s in which health comes back go on from the level.
- The speed of his next jump is drawn before the run, with the same chances.
- **In a later run of the same level, or after he has played for free,** he also begins with the weapon that he held last, because only a change writes that (0x141080570, and the constructor 0x14107d7b0). The jumps that he has left in the air and the wait of his jetpack go on. The 0.2 s in which his jump key counts as used only begin anew if the last ones are over (0x141073910). In the arena, the menu has paused the game from the start, so all of this is new.

**A new bot is far above the map until it has a place [read]** (0x141034450, 0x143ddead0, 0x141068ac0). The game makes it at 0, 0, 10,000 cm. The search for a place goes through all characters that there are, also the one that looks for it, and keeps places free of each of them by `BlockedSpawnRadius` or one and a half times the width. So a new bot never blocks a place near the middle of a map for itself or for the others that wait. Until 2026-12-28, AimPort made it in the middle of the map, where it did.
If something solid is there, the game puts it to a free spot near there first, like a teleporter, and if it finds none, it stays (`AdjustIfPossibleButAlwaysSpawn`, 0x142a03020, 0x142d45350). It tries eight places around it for that and not only one, because the life of the bot has not begun yet (+0x5c in 0x142d45350, 0x1429f3920). Bots that wait for their first place do not count for that, because their Blueprint has taken their collision away (offset 1348). The arena does the same (`Arena::bear`).

**The player's character begins far above the map too [read]** (0x142c83b90, 0x142c918a0, 0x142c91990, 0x14106ce30, 0x1411df0b0, 0x14106bb50). The level `KovaaKSandbox` has one `PlayerStart`, at 326.24, 3.56, 10,000 cm, and his character is made there. He looks for a place four times before a run by the sandbox, and each time he counts himself where he is by then. So with `BlockedSpawnRadius` he prefers
another place each time, if there is one:

1. As the map is built for free play, from the `PlayerStart` (0x14106ce30).
2. As the run changes the way of playing from free play to the challenge (0x141070a60 in 0x1411df0b0).
3. As the game then builds the map once more (0x14109f700, 0x14109fdf0, 0x14109fc50, 0x14106ce30). With a score it always does that, and for free play only if the map or its scale is another one (0x14109f840).
4. As the run begins (0x140d40380, 0x14106bb50). Here he is there at once.

His character hears that a scenario is loaded (0x14106d960) before the state of the game builds the map, because that has signed up earlier: its class comes first in the list by which the life of the level begins. So that adds no place.

**Only the first run after loading has a second life beside the last one [read]** (0x14106ce30, 0x141064600, offsets 4781, 1849, 26 and 5636 of the Blueprint `FPSCharacter`). A place comes with a delay only if its caller wants that and the character has lived before. The third of these places does, and the last one does not. So after
0.01 s he loses his speed, and after `RespawnAnimationDuration` more he appears again, which fills his health, gives him his gravity again and begins his recording anew. All four places come in one frame, because the event for the last one follows the change of the map at once (0x1411f2d90, 0x140d40380). Only after that, the game waits for the
countdown and asks Steam for the leaderboard, and the run begins once it has answered (0x1411f3130, 0x1411f5120, 0x1411e9170). By then this delay is over, so it takes no speed away that he has in the run.

**A new try has no such delay [read]** (0x1411df0b0, 0x14106bb50, 0x1411f5120). The way of playing stays, so he gets only the last place, at once. The leaderboard is known by then, so the run begins without waiting. The arena plays this one (`Arena::leave_free_play`). From 2026-12-28 to 2026-12-29, it let the run begin without waiting, and still ended the
delay of the first run in it, which the game never does with a score. In the "Anti-Centering" scenarios, a jump pad throws the player as the run begins, and he stood still again after 0.01 s.

- **Open:** what happens to him in the first run while the game waits, such as a throw by a jump pad, because no file tells how long Steam takes.

The arena does not play what the earlier places do to him, such as a zone there. Each further run begins from where the last one has left him (0x1411ec590), or from the place that he gets when he cancels one (0x1411eb6a0). A new try of the same scenario keeps the way of playing, so 0x1411df0b0 does nothing then: he gets one place, the map stays, and there is no second life beside that one. Only the first run fills his health again after `RespawnAnimationDuration` and 0.01 s.

**A scenario without `IsChallenge` [read]** (+0xd0 of the scenario in 0x14109f560 and 0x1411df3c0). For free play, the game does not build its map, and only makes one bot, the first one of `BotCharacters`. The change to a challenge looks for a place without a map, and finds none. Then the game builds the map for the first time (0x14109f700), and he gets his first place, at once because he has never been anywhere (+0x554). The beginning of the run gives him the second one. So he looks two times and not four, no second life goes on beside the last one, and there is no old map in the queue. The arena does the same (`Prelude`).

**Bots of free play count in his search [read]** (0x141068ac0). They wait at 0, 0, 10,000 cm for their first place, also after the run has taken them away, because they only go with the next timers. So no place near there counts as free for him.

**Who never gets a place [read]** (0x14111ab10, 0x14111aa10, 0x141110c60, 0x141068ac0, 0x141064600). A place counts for a character if both of these are so:

- The lowest byte of its team is 0, or has a bit in common with `TeamMask`. So a place with `TeamMask` 0 is only for team 0. Nothing gives a place another mask than its file: a new one has 0 (0x14111a660), and only this test reads it.
- `PermittedCharacterProfiles` is empty, or has its name between commas, in big or small letters.

The game has nothing to fall back on. It searches again with each run of the timers, and until then the character stays as it was before:

- **A bot** is hidden, touches nothing and has no way of moving since it was made (offsets 1333 to 1359 of the Blueprint `FPSCharacter`). Its controller does nothing while it is hidden (0x141038ae0). So it stays far above the map, does not think or shoot, and nobody can hit it.
- **The player in the first scenario of a level** has a new character, for which the same is so. Hidden, he cannot turn his view, walk, shoot or use abilities (0x1411375f0, 0x141137c60, 0x141137cd0, 0x14107bb80, 0x141053ef0). Only his key for `NoClip` shows him, and not in a run (0x141138020).
- **The player who comes from another scenario** still has his old character, because the level stays open (0x1411f0d70, 0x1411eb010). A death hides that (0x141065350), but a new life does not (0x141070a60). So he stands in the new map where the last scenario has left him, can look and shoot, and others can hit him. His health and his weapons are full. He has no speed and no weight, because only a place gives his gravity back.

The arena plays the first scenario of the level, so that he is hidden. The place in the last case is in no file of the scenario. Of 1,231 installed scenarios with a JSON map, one has places only with `TeamMask` 0 and a player of team 1 (`1w2ts reload`).

**A bot of a rotation gets its first profile a third time [read]** (0x1410322c0, 0x141032360, 0x141032a70, 0x14102ad60, 0x141034450, 0x14106f7a0). Its controller looks up the rotation, which takes its first bot at once. As there is no character yet, that makes one with its profile. Then the controller goes on as it does with every
bot: if there is no character, it makes one, and if there is one, it gives it the profile. So here it does that once more, between the steps 4 and 5 above. The controller itself loads its settings only once (0x141032c70). What follows from it, and what the arena does since 2026-12-28 (`Being::load_again`):

- The pause of its health has a third timer.
- Its first abilities are still there for 0.01 s, as those of the last bot are later (0x141052e30), and it has new ones. Abilities that lead back begin to remember twice.
- All of these are more timers, which can change which of two with the same time runs first.

The next bot of a rotation gets its abilities and weapons before the pause of its health, because both listen to the change of the profile. The time between two tries of its abilities comes before all of that (0x14102ad60). At the start of a run, that time only begins as the bot
appears, because its controller has no character yet when it asks for the timer (0x14102fd40, 0x14102e5b0).

**The box below the map [read]** (the Blueprint `TriggerRespawner`, 0x142b578e0, 0x142a005a0). It only notices when a character comes to it, not each of its parts. So a bot that falls in its last life gives each of those who hurt it one kill. A volume that kills notices each part of the body.

**Where characters appear [read]** (0x141068ac0). All places for the team and the name are checked, and the game draws one by their weights. The teams of a place are bits, and the game only keeps the lowest byte of them (0x14111ab10). Spawn volumes are cut into
smaller and smaller parts. Those too near to somebody or in the view of the player are left out (that of the camera in his eyes, which is level while another one is behind him), and the game draws a point in what is left (0x14111be00). Nobody appears where the body of another one is within 1.5 of its radii (0x14106e520). If no place is free, it looks
again with the next timers, for a new place (0x141064600). If somebody stands there when it should be there, it comes back anew after 0.02 s (0x14106f300).
Its body counts as it is while it crouches, also if it is too wide for that. A point in a volume is drawn up first, then to the right and then ahead (0x14111bc80). If rounding leaves a part of the weights after the last place, the next worse class of places counts: first those out of view, then those away from others, then all.
A place that names no waypoints does not take the path away that the character has got since its last death (0x1410367b0). So who comes back anew because its place with a path was not free keeps that path.
One that only names waypoints that are not there takes the path and the waypoint away.

**A turned or mirrored spawn volume [read]** (0x14111be00, 0x14111cc90, 0x14111b240, 0x142be1950, 0x14111d0a0, 0x14111bc80). The game counts the parts of a volume along its own axes, from the corner that is its place. It turns the balls around characters to these axes, but not the player whose view bots avoid: he counts as standing
at his place minus that of the corner. So in a turned volume, other parts are left out than those that he sees. Along an axis with a scale below 0, half of the size of each part is below 0 too. Such an axis is never split, because only half a size above 25 cm is. The tests with the balls and with `BlockSpawnDistance` take the
two ends as they are then, the wrong way round, so somebody in the middle of a part counts as if he was outside of it. The test with the view takes the size without its sign. What is drawn in a part has the same chance everywhere. Of the parts of a split one, the first that was kept is the first in the list, and `rand` picks a place in that list. The arena does the same
since 2026-12-28 (`Cells`).

**The timers of a new place [read]** (0x1410367b0, 0x141064600, 0x14102f7a0). In this order, which decides which of two with the same time runs first:

1. The look for waypoints, each 0.1 s, if the place names any. It begins before the bot is put there.
2. The end of its protection.
3. The next turn to the other side (0x1410359f0), and then the time until it tries its abilities (0x14102fd40).
4. The look for waypoints anew, or its end if none of them are there. The first one stays in the heap as a stopped timer.
5. Those of its habit, if `RestartDodgeProfileTimerOnRespawn` begins that anew.

**Appearing [read in the code and in the Blueprint].** Until `RespawnAnimationDuration` is over, the body is hidden, touches nothing and stays in its place. Then it is shown, and its health is full. 0.01 s later it gets its gravity, and 0.1 s after that it
may jump. A bot that comes back without any delay loses its way of moving to its own death (0x14102a1f0). In the first frame of its controller, if its keys count in that, each bot walks that does not fly along its view (0x1410392f0). That is so
whatever it did before, so one that falls by then, such as after a teleporter, loses its speed down and looks for a floor.
The recording that comes with appearing begins in the frame after that, because the game first asks in the next frame whether the run has started (0x1411f7620, 0x1411f7590).

**Walking without a floor [read]** (0x1410458c0, 0x141070d10, 0x142b46160, 0x142b3f7f0, 0x142b4b030). A new life begins by walking, also in the air. After a death, the game looks for a floor right then, but finds none because nothing can touch the body yet. Who lives and walks as a new try begins is not even looked at (0x142b46160 and 0x142b46a60 do nothing for who walks already). So a character that comes back stays in its place until
it is there. It has no weight in that time: the renewal gives it its gravity back (0x141070d10) and takes it away again a few lines later (0x141070a60), and only the place where it appears brings it back (0x141064600). The Blueprint `FPSCharacter` only sets it to 0 once, as the character is made (offset 1288). Its first step then looks as far down as it can step, and puts it on what it finds. Without a floor there, it begins to fall, and has no time left for that in this frame. If something puts it somewhere else before that step, it falls at once (0x142b3be40).

**Keys of a hidden bot [read]** (0x141030280, 0x14106de40, 0x14106c810, 0x14106e740, and offsets 6161 to 6207 of the Blueprint). The timers for its jump key go on while a bot is dead and until it is there again, and nothing asks then whether somebody can see
it. Only the frames of its character skip its keys. So each new press of the key does something at once:

- Who walks can do nothing from its new life on until it may jump. While it is dead, it has no way of moving, so it counts as in the air: The key uses up one of its jumps in the air, blocks its jetpack for `JetpackActivationDelay`, and lifts it nowhere.
- Who flies by its keys gets the speed for one frame of the game, and the time counts for which the key leads it up. Without `UseAerialVerticalFriction`, it is launched if it walks, which it does from its new life on. With it, it falls from then on, even
  if it was dead (0x1410620e0). Nothing is solid for it until it is there, so it falls through everything (0x141044200), without gravity until it has a place. Two times, it loses its speed: 0.01 s after it has got its place, and as it is shown.
- Who flies along its view does nothing, because only its frames lead it up and down (0x14106ce50).

The key of the player does nothing while nobody can see his character (0x141137230).

**What a dead character loses [read]** (0x14102a1f0, 0x142a08820, 0x142b7b730). Its controller takes its way of moving, its speed and its gravity. As nothing can touch it any more, all objects of the map that it was in notice that it leaves, and what it touches when it is there again begins anew. An ability that hides a character does the same.

**What a new life does not change [read]** (0x141073910, 0x143051fe0, 0x141075300). A character goes on crouching or standing up while it is dead and hidden. Who crouched tries to stand up as soon as it comes back, still where it died, and every 0.2 s if there is no room (0x1410747b0). The line for that begins at the camera in its eyes, also while that is lifted or lowered after a landing.
The 0.2 s in which its jump key counts as used begin anew only if those of its last respawn are over, and that is a timer of its own that runs after its keys, so it only counts in the frame after it. The speed of its next jump stays the one that is drawn already, as it jumped last or became this
character (0x141045c40). Its jumps in the air do not come back by
appearing, but in the first frame that it ends on the ground (offset 2334 of the Blueprint `FPSCharacter`). The pause of an empty jetpack goes on, although it has all of its fuel again. Gravity comes back 0.01 s after it is there, which ends a dash without weight that has begun by then.
Abilities that lead back forget their places as it gets its place (0x141064600), and remember new ones from then on, also while it is hidden.

**Lives, health and the end of a run [read].**

- A bot without lives left is removed for good. It does not wait, and its group does not wait for it.
- The run ends when the player has no life left, or when no bot is left (0x1411f1e60). It also ends when the player has `EndChallengeAfterKills` kills (0x1411f2030, bots with `DisableScoring` do not count), or when somebody has taken more than `EndChallengeAfterDamage` damage (0x1411f1fb0). Both count for bots too.
- Health that comes back or goes away by itself changes in steps of 0.1 s (0x1410703a0), the first one as soon as its pause is over (0x141070d60). The pause after a hit begins anew with each hit. The one that a character begins with at the start, and as the next bot of a rotation, has a timer that no hit stops
  (0x1410717e0): When it is over, health comes back at once, also right after a hit. Without a pause, the first step comes as the character becomes the next bot, before anything else happens.
- `HealthRegainedOnKill` is a hit by the character itself with as much damage below 0 (0x141070410). So with 0 it is one without damage, which begins its pause anew and counts for the difficulty, and with less than 0 it hurts or kills.
- A bot without lives stays as it is until the next timers (0x141034ee0). Until then, everybody sees and touches it, it still moves and shoots, and others keep away from its place. Only its controller does nothing any more.
- The protection after a respawn ends with its time or with the first shot.
- Damage below 0 heals. Damage of 0 by a zone still wakes a bot and makes it react.

**Time [read]** (0x1411e9170, 0x1411f6ba0, 0x1411ea850). `Timelimit` is in seconds of the game, so the player has `Timelimit` / `Timescale` seconds. Each kill of him adds `TimeRefilledByKill` of his seconds
(`GotKillCredit` of the Blueprint `FPSCharacter`). The run ends in the first frame in which none are left, so at once if there were none.
The speed is at least 0.0001 and at most 20, also if the difficulty changes it (0x1430d6520, `BaseGame.ini`).

**Times of 0 or less [read]** (0x1430496d0). The game hands most times of a bot to its timers as they are, and a timer with 0 or less never runs. So these things never happen, or never again, and AimPort does the same:

- the use of an ability after damage, if the time drawn between `AIDamageReactionMinDelay` and `AIDamageReactionMaxDelay` is 0 or less (0x141054270)
- a second try of an ability with an `AIReuseTimer` of 0 or less (0x141039790)
- a second reaction to damage with a `DamageReactionCooldown` of 0 or less (0x14102cc10, 0x141030c40)
- the next turn of a strafe, jump or crouch, if the drawn time is 0 or less (0x1410359f0, 0x14102c920, 0x141030280)
- the jump of a teleporter with a `TeleportDelay` below 0, while one of exactly 0 moves the character at once (0x141074f00)

Some functions look at the time first, and then it is as if it were over at once: `DelayAfterUse` (0x141054810), the damage that `DamageReactionResetTimer` forgets (0x141030a60), a respawn (0x141073330), `HealthRegenDelay` (0x14106bbf0),
and the pause between jumping and crouching (0x141029290). Reactions of a dodge profile to damage and to walls wait for at least 0.001 s (0x14102cc10, 0x1410333f0, 0x1410390f0).

**Triggers [read]** (0x141038ae0, 0x141071030). A bot lets go of its trigger in the frame in which it sees that its target is dead. A sprint with `BlockAttackWhileSprinting` does not touch the trigger when it begins. When it ends,
the trigger is pulled or let go as the controller wants it by then.

**Numbers below 0 [read]** (0x141041340, 0x141060b10, 0x1410620e0, 0x14106c440). The game does not limit the numbers of a character when it reads them, and the arena takes them as they are. Friction, `BrakingDeceleration` and both
`Continuous` frictions below 0 count as 0, and so do `FlightAccelUp` and `FlightAccelDown` without `UseAerialVerticalFriction`. With a `CrouchAnimationSpeed` below 0, a body goes down when it stops crouching, and up when it crouches
(0x143051fe0). With a `StepUpHeight` of 0 or less it climbs no steps (0x142b4b790). It also looks less deep for its floor, but at least 2.4 cm (0x142b36920). The arena does both (`core/physics/src/ground.rs`).

**Numbers below 0 in conversions [read]** (0x1411a03e0). The game takes each number of a file as it is written, and AimPort does the same since 2026-12-28. Before, a conversion took the usual value instead of any number below 0, but for 14 settings. 503 of 2,055 installed files have
such a number, but most of these numbers belong to bots that never shoot, or are for looks, for projectiles at the head and for the camera in the sights, which no conversion uses. 16 conversions changed: 11 through a `HealthRestore` below 0, such as Skeet Tracking and Reactive Flick, and 5 through a
`VerticalAimOffset` below 0, with which a bot aims beside the player, such as Leapstrafes Control Medium. Where the game limits a number later, the conversion does that at the same place:

- A timer with 0 or less never runs (0x1430496d0), so all such times count as 0. If only some of the times that a bot can draw are 0 or less, it stops for good at the first of them, and the report says that this is lost.
- Hits do not start an ability if the time drawn is 0 or less (0x141054270). So the chance of each hit gets smaller by the share of such times.
- An ability with a `ChargeTimer` below 0 loses its charges with the time instead of getting new ones, and a bot with an `AbilityUseTimer` of 0 or less never tries one (docs/logic.md, `abilities` and `wishes`).
- A dash with an `AbilityDuration` below 0 ends one frame after it began (0x143051fe0).
- A weapon shoots at most every 0.01 s, because the game never reads less for `TimeBetweenShots` (0x1411bb960). So a faster one of Aimbeast loses shots, and the report says so. That is `LG 10000rpm` with 167 per second in BALLSHEET and BALLSHEET - WCL, whose targets die by the first hit. With a `MagazineMax` below 0 it never has a shot, with a `ReloadTimeFromEmpty` below 0 its reload never ends, and with a `DelayBeforeShot` below 0 it never shoots (0x141089360). An `AmmoReloadedOnKill` below 0 does nothing (0x1410937a0).
- A list with weights goes through its entries and takes their weights from a random part of the sum, until 0 or less is left (0x1410a63e0). So one with a weight below 0 never comes, unless it is the first one and the sum is below 0, and the ones behind it come less often.
- `Timelimit` of 0 or less ends the run at once, a `Timescale` of 0 does not divide it, and the speed is at least 0.0001 (0x1411e9170, 0x1430d6520).
- A capsule has a radius of at least 0, and half its height is at least its radius (0x142b26770).
- A ray with a `MaxHitscanRange` below 0 ends behind the shooter (0x14108cee0), so it hits nobody in front.
- `MapScale` below 0 mirrors the map, and 0 puts everything into one point (0x141183980).

**Not looked up yet:** what the shape of a body or a head that shots hit does with a size below 0, and a hurtbox or a projectile, which take such a radius as it is (0x142bc4230). No installed scenario has any of them.

**The scale of a map [read]** (0x141183980, 0x14109fdf0, 0x141111fe0, 0x1409db4e0, 0x1409d8f60 and 0x1409e2c90). The game multiplies the place and the size of each object with `MapScale`, and each corner of a cut block, and it neither limits nor checks that number.
With 0, everything is in one point and has no size, and with less, it is on the other side of the middle and its size is below 0. A file without `MapScale` counts as one with 0.

**An axis without a scale [read]** (0x142e731e0). If a block has a scale of at most 10⁻⁸ on one axis, its body gets 0.0001 there, so a `Cube` is 0.01 cm thick. A thicker one stays as thick as it is, also below 1 cm, but half of a box is never less than 0.0001 cm. AimPort plays cubes and brushes
with flat sides like that. In conversions, a block is at least 1 cm thick.

**The scale of a cut block [read]** (0x1409d8f60, 0x142b6fcc0, 0x142ea2320, 0x142e9a000). This block gets its place and its scale first (0x1409db4e0), then a part with its own mesh takes them over (0x1409d2880), and only then the game makes its triangles and its body (0x1409ffa60, 0x140a09e90). So nothing changes that body later, and other
rules count. If no axis has a scale of more than 0.0001, each gets that. Else, one above 0 gets at least that, and one of 0 or less at most -0.0001, so a scale of 0 mirrors the block. With more than 10⁶ on an axis, there is no body. A scale that is nearly 1 stays as it is. Blocks of old maps that are no boxes go the same way (0x141118900).
Aimbeast has the same rule (0x142b90780, 0x142eb4d50), and it counts for all blocks of its maps, because each gets its whole place as it is made (`Main_GI` 57960 and 58083). So a cube with a scale of 0 on two axes is a needle that still pushes others aside.
AimPort does the same (`made_scale`). If such a block of an old map has no length along an axis, the game divides by 0, so its corners are no numbers there (see below).

**A very small or large scale of other blocks and of props [read]** (0x142e731e0, 0x143d69634, 0x143c28a14). Convex bodies and triangles only take over a scale of 10⁻⁶ to 10⁶ on each axis. With another one on any axis, they stay as they were made, with a scale of 1 on all axes, while the boxes of the same mesh take it over. So a `Ramp` with a scale of 10⁻⁷ on one
axis is as large as one without a scale. AimPort plays them like that (`taken_scale`). Conversions still stretch them.

**Limit.** Props and convex bodies that are no cubes, such as `Ramp` and `CornerA`, are at least 1 cm thick while a scenario is played too, because AimPort finds their sides from their corners and joins those that are nearer. With the installed game, they are as thin as there (C-113).

**The scale of the body of a brush with a mesh of the game, or of a prop [read]** (0x1409c0820, 0x1409c11f0, 0x1409d1d60). The game first makes a brush or a prop, which gets its body with its mesh (0x142bc4a10, 0x142b23f20), and only then sets its place and its scale (0x1409e0210, 0x142b9bc40, 0x142b707a0). So its body begins with a scale of 1, and only takes another one
that differs from it by more than 0.0001 on any axis (0x142e8a520). An axis with a scale of at most 10⁻⁸ gets 0.0001 then (0x142e731e0). The rule by which a new body without a size has boxes with a tenth of their lengths (0x142e93180) never counts here.

**A map without a size.** So with `MapScale` 0, each block and each zone is in the middle of the map, turned as before, and a cube has sides of 0.01 cm. Spawn points,
waypoints and spawn areas are in the middle too, and a spawn area has no size.

**Boxes of old maps without a size [read]** (0x141118900, 0x1411161a0, 0x1411166e0, 0x14094ba30, 0x14111a470). Here the game divides by the lengths of the edges, which are 0. The directions of a block with 8 corners and 6 faces of 4 are no numbers then, but no comparison with them fails, so it still is a box. A turn cannot be made out of such directions,
and the game takes none instead. So it is a cube with sides of 0.01 cm in the middle of the map that is not turned, unlike a brush in a map of the newer kind. The same goes for zones that kill, jump pads and teleporters there. AimPort does the same (`Frame::least`, `bodily`). The same goes for a box of which only one edge has no length: it is a box, and has no turn (`Brush::frame`).

**Zones without a size on an axis [read]** (`SpawnableJumpPad`, `SpawnableTeleporter`, `SpawnableHurtKillVolume`, 0x142e731e0). They are 0.01 cm thick there, in maps of both kinds. The box of a jump pad and of a teleporter is a part of its own, whose middle is 50 cm from the place of the object on each axis
before the scale. So without a scale, its middle is at that place. A zone that hurts or kills has the mesh of a `Cube` instead, which begins at that place. With `MapScale` 0, the middle of a jump pad is at 0, and that of a zone that kills at 0.005 cm. A scale that is nearly 1 counts as 1, and half of a box is at least 0.0001 cm, as for blocks. The mesh goes the other way from its corner on an axis with a scale below 0, and its triangles do not take over a scale below 10⁻⁶ or above 10⁶. AimPort does the same (`bodily`, `meshed`).

**Cut blocks without a size [read].** With `MapScale` 0, all corners of a cut block are in one point (0x1409d8f60). The library keeps its triangles, because it does not clean up the mesh (0x1429e7fd0, 0x18000df60 in `PhysX3Cooking_x64.dll`). A triangle without an area does this, also in any other mesh that a map brings along:

- A line never meets it (0x180109820 and 0x1800ef630 ask for at least 1.4·10⁻¹⁴).
- Something round on its way does not meet it either (0x18015ac80, 0x180156000). It is only stopped at once if it touches the triangle as its way begins (0x180112500, 0x1800c1d40).
- It pushes a ball away from its nearest place, but not a capsule (0x1800936c0, 0x18012c4a0, 0x180080150). Then the direction out of it has no length (0x142b086b0), so such a capsule cannot move away.

AimPort keeps these triangles (`Layout::flats`). No scenario that the game writes lacks `MapScale`.

**Cut blocks of old maps without a size [read].** Of these, the game multiplies each corner by 1 / 0 (0x141118900), so no corner is a number, and neither is the box around the block (0x1800167d0 in `PhysX3Common_x64.dll`). The tree only goes on into a box if all comparisons with it hold, and none does with one that is no number (0x1800d2380 and 0x1800d2060 in
`PhysX3_x64.dll`). A line would not meet such a triangle either (0x180109820). So no way, no line and no ball or capsule that stays where it is ever meets these blocks (0x1800d2380, 0x1800d2a70, 0x1800d2060 and 0x1800d1cb0). But they hide others [read]:

- A group of the tree gets the box around its bodies one after the other, with `minps` and `maxps`, which take the second of two numbers if one of them is none (0x1800e3aa0). So such a block makes the group forget how far all bodies before it reach, along the axes without numbers. A group in which it is the last one has no numbers there at all, and nothing of the above gets into that.
- Zones can be hidden too, and so can the box that kills below the map, which is always the first one in the tree. Who falls into a hidden one does not notice it.
- Only boxes that are turned and other bodies with flat sides search in another way while they stay where they are (0x1800d30e0): they leave out a group only if an axis keeps both apart, which an axis without numbers never does. These are the parts of characters that look for zones which hurt, such as the box and the pillar of `MainBB`.

A mesh has a tree of its own, in which an axis without numbers keeps nothing apart either (0x18010d830). But only something that has got into the box of the block comes to that, and nothing that looks for blocks does. So its boxes never count.

AimPort translates these searches (`Probe`), and only asks for them if a map has such a block. A block of an old map has it at any `MapScale` if it has no length along an axis and is no box.

**Size and speed of the bots [read]** (0x14136b0b0, 0x14136a060, 0x14136b350, 0x14136bd00, 0x14136ca30). `TargetSizeBaseMultiplier` is the scale of every bot, and `TimeDilationBaseMultiplier` the speed of its time with that of its controller,
its abilities (their charges, their dashes and their ways back) and its weapons, also if nothing changes them later. If `IsHeightLocked` is on, the height has the scale 1. With `TimeDilationType` WorldDilation, everything goes at `Timescale` times that number instead.
With `IsTargetSizeActive` or `IsTimeDilationActive`, both go in a straight line from one value to the next one during each `AdjustmentInterval`, which is in seconds of the player and not of the game (0x14136c700, 0x142c7ec20 and 0x142d51e5b). At its end the game looks whether the player was better or worse than `PerformanceTarget` by at least
`PerformanceThreshold`, with his hits per shot, his damage per possible damage or his kills per second. If so, the next size is smaller or bigger by `AdjustmentRate` times the interval, and the next speed higher or lower by that / (speed + 1).
Without a shot nothing changes. Only characters that are not in the team of the player change, and with him all without a team. The arena does this.
The scale (0x14136c7a0, 0x142b9bb20, 0x142b9a570) belongs to the capsule of a character, on which its body, its head, its eyes, the shapes for projectiles and the balls of its abilities hang. All of them grow around its middle, which stays where it is, so that its feet
can be in the floor until it moves again. The capsule keeps the scale when the character crouches, appears again or becomes another bot. It looks for floors and for room with its scaled sizes (0x142b1b630), while its body, which moves and which others meet, has a radius of
at least 0.1 and is never wider than high (0x142e731e0). Balls get the smaller one of both scales. The height of steps, how far it moves when it crouches, the room to appear, and the height that aiming counts with stay as they are written.

**Bodies follow a size in steps [read]** (0x142b9a570, 0x142b707a0, 0x142e8a520). A size changes a little in each frame, but a body in the physics keeps its last scale until the new one differs from that by more than 0.0001 along an axis, in numbers of 32 bits. Its place follows at once.
Each body counts for itself: the capsule and the balls of abilities with the scale of the character, the shapes of the body, of the head and for projectiles with the scale of their meshes of 100 cm times that, also while the character crouches (0x141060dd0, 0x141061940, 0x141060350), and the capsules of a model with the scale of their
bones (0x142e9ea40). The capsule always gets the present scale when the game sets its height, which is in each frame of moving down or up and when the character becomes another bot (0x142b26770 in 0x141073510). A new life sets nothing: 0x141070a60 does that only outside of `KovaaKSandbox` (0x1410a75f0). The ball of a new ability has a scale of 1 first (0x142bc4230), and the usual rule decides as the game hangs it on its character after that (0x14103c790, 0x14103db50, 0x1429f01b0). What only reckons with the sizes, such as looking for floors and for room, has no such steps.
A ball keeps the smallest part of its scale for all axes, and a capsule the larger one of its two widths for both (0x142e731e0). That counts as the last scale. So while a character is wider than high, or the other way around, by more than 0.0001, its balls follow each change. Bodies follow also while nobody can touch the character, because neither 0x142b707a0
nor 0x142eb99f0 asks for that. AimPort does the same (`growth`).
A change of the profile makes new bodies: it sets the collision of the shapes and of the model that shots hit (0x141071190, 0x142f0c0a0), and a part gets another body by that (0x142b60b40, 0x142e85810, 0x142b23f20), also while nobody can touch the character. The old body forgets its owner first (0x142e89a80), so nothing asks the character any more whether the new one may be there (0x142b78b60, 0x142e7ae30).
Another mesh does the same (0x142b9a920). A new body has the scale that the part has at that moment (0x142b6fcc0, 0x142f8cf50), and the model only gets the one of its new profile after that (`Apply` of `DefaultSkeletalCharacterModelBP`, offset 680). At first that is the scale 1 of `CharacterMesh0`. But the player and each new bot get their first profile twice (0x14106d8b0, 0x142be3c60), so their bodies have the scale of that profile. So if both are within 0.0001 of each other, the capsules keep the scale of the last profile. The runs of Aimbeast have no such steps, because nobody has read that there.

**What counts as a shot and a hit of the player there [read]** (0x14136b520, 0x14136a130, 0x14136a6c0, 0x14136a680). Only the player counts, not a bot (0x142e7f4b0). Each projectile is a shot (0x141093290), but all rays that a weapon shoots at once are one (0x14108ef50).
The possible damage of a shot is `DamagePerShot`, times the factor for the head if there is one, or the damage in the middle of its explosion if that is more. Rays add theirs up. Distance and charge change nothing about it. A weapon that shoots others with it counts each of them as well.
A hit is each character that a shot of rays, a projectile or an explosion hurts, also the player himself without a team, but nobody in his team (0x14106e310). Its damage is that before anything protects from it. Punches and dashes count as neither.
A kill counts once for each character that has taken some health of the one who dies (0x14106bbf0).

**The score of a run [read in 3.9.16]** (0x141297d80, 0x14106b300, `Arena::points`). The formula is the one in `kovaaks-decompiled.md` §8.3. The arena counts what goes into it, and shows it to who plays:

- **Shots and hits** (0x14108ef50, 0x141093290, 0x141088cb0, 0x14108aca0, 0x141078350) are those of the weapons that the player can have in his hands, and not of those that only his abilities shoot. The accuracy is hits / shots. Without a shot it is 0, and so is the score with `ScoreMultAccuracy`.
- **Damage** (0x141084a50) counts for all that he does to bots of other teams without `DisableScoring`, also with his abilities. Without `EnableOverDamage`, a hit counts for at most the health that the bot has then (C-069). The possible damage is the same as for the difficulty.
- **Projectiles** (0x141077e00). `ScorePerAnyDirect` counts those that hit somebody of another team themselves, and `ScorePerMidairDirect` those of them that hit somebody who does not walk on the ground. `ScoreLossPerAnyDirected` counts those that hit the player. `ScoreLossPerMidairDirected` takes the same
  number as `ScorePerMidairDirect`, so the hits of the player and not those on him.
- **Reloads** count when they begin (0x141085c50, 0x14106db10). **Kills** and **deaths** make the part of the kills: kills / (kills + deaths).
- **Time left** (0x1411ef8b0) counts in seconds of the game. A `Timescale` of 0 does not multiply it.
- **Distance** (0x141137770, 0x141134090, 0x141131fd0). A timer looks every 0.05 s where the player is, and adds the straight way on the level since the last time. A new life begins at its place, so the way to that does not count (0x141136990). `DistanceScoreCondition` compares his keys with those of the last character that he
  has hit and that has not died since (0x14106bbf0, 0x141134070). `LooseAntiMirror` wants the same key to a side and `LooseMirror` the other one. `StrictAntiMirror` wants the other key to a side and the other one ahead or back, and `StrictMirror` the same key to a side and the other one ahead or back. For `DistScoreCondAcceptTime`
  seconds after the target has changed its keys, the opposite counts as well (0x1411376c0, 0x141139380). What does not fit is left out. Without a target nothing is looked at, so the next step counts from the last place that was.
  A bot that has lost its last life stays the target with the keys that it held then, because its controller goes before it could tell that (0x141065350, `RanOutOfLives` of the Blueprint `FPSCharacter`).
- **Strafes** (`MBS...`, 0x14107c2c0, 0x14107bb80, 0x14107a9f0, 0x14107ae60, 0x14107b100) as in C-050. The first one begins with a key above 0.75. If no bot is there any more that somebody can see, with `MBSRequireEnemyAlive`, a strafe ends and gives its time by the highest of the three factors. After that, only the other key begins the next one.
  A strafe that still goes on gives nothing yet, also at the end of the run (0x14107c270). Its time is that of the player, which goes as fast as that of the bots if the scenario changes that and he has no team (0x14136c840, 0x142b19340).
- **Difficulty** (0x14136c260, 0x14136c330, 0x14136bd00). The score is divided by the mean size of the bots and multiplied by the mean speed of the time, if the scenario changes these. The means are those of all changes so far and of the start, each with the number that the last change led to.

- **Rounding.** All keys count as whole numbers for the distance and the strafes. In the time after a change, `LooseMirror` compares the key of the target as it is, and `LooseAntiMirror` rounds it before it takes the opposite. That only differs for keys that are held in part.

**Limits.** What the player did in the countdown does not count here, as everything else before the start.
The target without a life is a property of the engine (`LastEnemyAttacked`, +0x6c0), so it is gone as soon as the engine collects what nobody needs any more. It does that when more than 60 real seconds have passed since the last time (0x14305bfb0, 0x143064f20), and that one was when the player has started the session anew or changed the map (0x1411f4a60, 0x143063be0).
How long before the run that was depends on the countdown, which is a setting of the user, and on him. So the arena keeps the target until he hits somebody else.

**The tab "Score" of the app** (`core/simulation/src/score`) works out the same from the neutral scenario, which conversions use. Kills, damage up to the health that is left, reloads, the time left, the accuracy and the damage as factors come to the same there. It differs in these:

- A weapon with several bullets has one shot and one hit there each time that it shoots. In the game, each bullet is a shot and a hit, so `ScorePerHit` and `ScoreLossPerMiss` count for each.
- The possible damage is what a hit of the body does if somebody aims at the body. In the game, it is always that of the head, if the weapon knows heads, or that of the explosion if that is more.
- `EndChallengeAfterDamage` ends the run there when all bots together have taken so much. In the game, one character has to take more than that, over all of its lives.
- With a `Timescale` of 0, the time left gives nothing there.
- Nothing says that the difficulty changes the score. Points for moving, for direct hits, for the player's own damage and deaths and for the part of the kills are left out too, but the page says that.

**Shots right after a kill [read in 3.9.16]** (0x141090ec0). After a kill with a `FullyAuto` weapon, its shots do not count for `OvershotProtectionTimer` seconds. That ends early when it hits somebody (0x141088cb0, 0x141077e00), when it is ready to shoot and nobody holds its trigger (0x141085900), and when
it is reloaded (0x141085c50). The timer goes on then, and another kill sets it anew. The bullet of a ray that hits somebody counts already.

**Old files [read]** (0x1411cc4d0). `GameVersion` decides what counts as old, and a file without it has the version 0.0.0. `ScenarioVersion` decides nothing.

**A factor for the speed that nothing sets [read]** (+0xdd4 of a character). It starts at 1, and 0x141072160 multiplies the highest speed with it. Only 0x141073840 writes it, and that is only called by 0x141022b30, a kind of step for behaviour trees (`SetSpeedWalkRun`, 0x14122f320). No file of the game has
such a step in its name, and there are no behaviour trees in it [read in the list of its files; what is inside of each file was not searched]. So the arena does not have this factor.

**Settings that the arena does not read [read]**. These are all names that the readers of the game know (0x1411a9180 and 0x14118dcf0 for characters, 0x1411bb960 for weapons, 0x1411873f0 and 0x1411a51a0 for abilities, 0x14118b960 and 0x1411a7500 for bots, 0x14117ba70, 0x14117f210 and 0x141183980 for
scenarios) and the arena does not.

| Settings | What the game does with them |
|---|---|
| `MeshHitDetection` of a character | **changes hits.** The shapes of the visible model count as well, and its bone `Rig_Neck` is the head (0x141071190, 0x141088cb0, 0x14106e330). Needs the model of the game, so the arena leaves it out |
| `ScoreToWin` | only shown (0x1412efbe0) |
| `BrakingFrictionFactor` | nothing. The movement only takes it with a mark (+0x1f0) that a profile clears (0x142b2fad0, 0x1410715f0, 0x1410717e0), and takes the friction itself otherwise |
| `AIDamageReactionCooldown` | sets a mark that nothing asks for |
| `CrouchInAirRaisesFeet`, `LeanAngle`, `LeanDisplacement` | nothing: only a function for scripts reads the first one (0x141407140), and no Blueprint calls that or listens to the keys for leaning (0x1414125d0 to 0x141412660) |
| `PlaybackOptions.OverrideDodgeTime` | no reader was found |
| `CooldownType`, `CooldownTimer` and `MaxCharges` of a weapon | nothing: they are only read from the file (0x1411bb960) and written back (0x1411d19d0). `MaxCharges` of an ability counts |
| `ExplodesOnContactWithWorld` | nothing: at a wall, only `Explosive` and `DelayAfterWorldContact` count (0x141078440) |
| `BounceOffWorld`, `ProjectileWorldHitRadius` | nothing, never read again |
| `ProjectileEnemyHitRadius`, `ProjectileGraphic`, `VisualLifetime`, `BeamTracksCrosshair`, `HitscanVisual...`, `...OriginAtWeapon`, `ProjectileVisualOffset`, `Decal...`, `Particle...`, `...ParticleEffect`, `Weapon...`, `3rdPerson...`, `...SoundCooldown`, `ShootSound` | only looks and sound |
| `WeaponsProfileNames`, `ShowLaser`, `LaserRgb`, `LaserAlpha` of a bot | the first one is only copied, the others are looks (0x14103ab60, 0x14103b270) |
| `HideWeapon`, `CharacterModel`, `CharacterSkin`, `MainBBHide`, `ProjBBHide`, colours and glow | only looks (0x1410717e0, 0x14106f5f0, 0x141074120). 0x141073c70 also sets how a character moves, but nothing calls it while a run is played (0x141138020, 0x141137d40) |
| `BlockHealthbars`, `BlockHitMarkers`, `BlockHitSounds`, `BlockMissSounds`, `BlockFCT`, `ForceParticleEffectsOn`, `LockFOVRange`, `LockedFOV...` | only looks and sound (0x141074380, 0x141074310, 0x141301610, 0x14108ecc0, 0x141089aa0, 0x1410745b0, 0x1411de8d0) |
| `BotCharacters` | only counts outside of runs |
| `ScenarioVersion`, `AimType...`, `...Tag`, `SearchTags`, `Description`, `DisableCharacterSkinOverrides` | only menus and looks |

**Things of the map [read].** Zones that hurt only notice the parts of a body that shots hit. Teleporters, jump pads and the plane below the map also notice the capsule around the body. A zone whose damage is 0 still touches bots. A teleporter looks for a free
spot next to its waypoint if there is no room (0x142d45350). Shots and projectiles stop at everything that stops shots, also at glass and at walls that only stop shots. The line of an explosion with `BlockedByWorld` only stops at what characters and shots both
cannot pass (`DefaultEngine.ini`).
A teleporter with a delay counts until it has moved the character, so the teleporter in which that arrives does nothing (0x141074f00). It gives the view of its target with its tilt (0x1410752b0). A launch with a speed of exactly 0 does nothing (0x141042fa0). A zone goes through those that it hurts in the
order of its list (`VictimsInCooldown` of `SpawnableHurtKillVolume`): the places of those that have left it go to the next ones, the last free place first. The plane that kills is below the lowest corner of the boxes around all brushes, and these boxes are turned like their brushes (0x141110030, 0x1409cc7b0).
While an ability takes a character back, nobody sees or touches it, so the whole step of its Blueprint is left out: no keys, no jump, no crouching, no jetpack and no highest speed (offsets 5156 to 5281 of `FPSCharacter`). It still moves on.

**After a teleporter [read]** (0x142a0c050, 0x142e89a50, 0x142b3be40, 0x142b4e570). A character that stood on something goes on standing if there is a floor at the new place that carries it, at most 2.4 cm below, and its speed does not lead up. Otherwise it falls. Who falls or flies
goes on with that. Only after that, the speed is 0, and a throw that waits for the next frame stays. The game also notes that the body was put somewhere, so that its next step does not take its way as its speed. Nothing comes of that: each step forgets it at its start (0x142b3f7f0,
0x141044200, 0x142b3e4b0), and what a body touches on its way only acts after the whole step (0x142b3c470, 0x142b7fe90, 0x142b81740; the constructor 0x142b2c560 switches that on). Only teleporters do this. Coming back to life (0x141064600), an ability that leads back (0x14103fb80) and recordings
put a body somewhere without telling its movement, so it stays with the way of moving and the floor that it had.

**Falling, landing and stepping up in full [read].** Whoever lands always walks from then on, also with `FlightObeysPitch`: the constructor sets +0x388 to 1, and 0x141045940 only asks for the mode of its profile when that is 0. A character that flies along its view and is thrown therefore falls, and walks
after it has landed, until it appears again. Two sides that a fall hits one after the other never lead it farther up than it wanted to go, neither one by one nor along the line between them (0x142b7a850 calls 0x142b34a30, which adds 0x142b393c0). The limit of a fall, 4,000 cm/s, only counts while something pulls,
and only along that direction (0x142b3b650). The highest point of a jump divides a fall at most as often as the engine wants in a whole frame, not in each fall of it (+0x298, which only 0x142b3c470 sets back). A step up is refused for something that the body is already in (0x142b31240), and who flies steps up without
looking for a floor (0x142b3e4b0, 0x142b4b790). A line that finds something makes the floor count as there, also if the capsule is already in something (0x142b33de0). A way that is too short to be moved counts as moved (0x142b6e5d0).

**A fall without keys [read]** (0x141044200, 0x141041340, 0x141045dc0). When a fall hits something, the game works out the speed again without the acceleration of the keys. It only leaves out that: the direction of the keys (+0xb98) is set once in a frame and stays, so friction still turns the speed to it, and what the air
adds up to the highest speed still counts. The same direction tells whether any key is held, not the acceleration: Whoever has none does not brake as long as a key is down (0x141041340). In Aimbeast, the acceleration itself decides that (0x1429f3161).

**Out of a solid [read]** (0x141045870). It tells whether it has got a character out of something now, or already did so before in the same part of the frame, because it returns the note itself (bit 0x20). So whoever got out once in a part tries each further way again. The one of Aimbeast does the same (0x142a05dd0).

**On top of others [read]** (0x142b031b0, 0x142aedc30, 0x142b39f20). Nobody can stand on another character, because its capsule forbids it (0x142ae8470, 0x142e76900). Whoever gets one as its floor jumps off at once: 0.85 of its highest speed is added in a random direction that also leads
a bit up (0x142b37a70, 0x142b387f0), it gets no faster than that share if its level part would be, and it goes up with half the speed of its jumps. The speed that the other one has at that moment comes on top (0x141043d50, 0x142b37fb0, 0x142b7af10). Who walked there loses the rest of its frame: the jump takes its floor away (0x141043d50), 0x142b31800 tells that it may leave a floor, as everybody may (0x142b312e0), and that ends the walk (0x142b400cc in 0x142b3f7f0). A part of a walk is as long as the frame up to 0.05 s, so this only matters in longer ones. Who landed there falls for the rest of its frame (0x141043d50).
Nobody can step up on others either (0x142b31240). Aimbeast has the same rule with the same numbers (0x142b2c3e5, 0x142e90c71, 0x1429fd420, 0x1429faff0), and the Blueprint of its bots does not change it [read in the files].

**The turn of the other one [read].** The speed by which the other one turns under the place counts too (0x142af9c30, bit 0x10 at +0x38b, which 0x142b2c560 sets). A character moves its body by telling PhysX where that is after the frame (0x142e748f0, 0x142ed8de0). At its next step, PhysX takes the way and the angle to
there, divided by the time of the step, as the speeds of the body, and none if nobody told it anything (0x18011a880 of `PhysX3_x64.dll`, asked by 0x18003c590). So somebody who jumps off gets the turn that the other one made in the frame before, times the way from the place of what it stood on to its own feet, which are its middle less half of its height in its present size (0x142b37fb0). All three axes count,
because the capsule of a character that gets upright again turns around level ones too. A turn counts if it is faster than 0.0001 radians a second around one of them.

**Its speed [read]** (0x142af9ee0). The first of three speeds counts that is not nothing: the one that the capsule of the other one has been told (+0x140), that of its movement (0x142e7d0b0), and that of its body in the physics (0x142e7cfc0). A movement tells its capsule the speed with which it ends, and a stop tells it that there is none
(0x142b7af10, asked by 0x142b3c470 and 0x140f0f8b0). What changes the speed later in the frame, such as the limits of the Blueprint `FPSCharacter`, a bounce off somebody else or a recording, does not tell it. So somebody who stands still by now, but moved in the frame before, still passes on the speed of that.
The physics steps after all characters have moved and before the recordings go on (group 1 of the frame, 0x142d51b00). A step is never longer than 0.033333 s (`MaxPhysicsDeltaTime` in `DefaultEngine.ini`, 0x142eda420, 0x142ede310), so in longer frames the speeds are higher than they were. A new life and a teleporter put the body
to its place at once, which is no way and no turn for the physics (0x142e748f0, with 1 from 0x141064600 and 0x142a0c050). A recording and the way back of an ability count as ways.
What puts a body gives the physics its place and its turn at that moment, so everything since the last step is over for it. Two more things do so: a bot that turns to aim (0x14103a9a5 in 0x14103a900 and 0x141026eb6 in 0x141026d40), unless it already was turned like that (0x142b6e5d0), and getting out of something (0x141043190, 0x142b73e10).
The latter counts for the whole of its own frame in which that happens, because all ways of it reach the physics together (0x142b96690, 0x142b94650, 0x142b8c3c0), but not if a step up is taken back. A bot that turns to a waypoint (0x141028d70) or with a recording (0x141047da0, 0x141048c90) and a player who turns count as turning.
Only the end of a movement and a stop tell the capsule a speed. The Blueprint `FPSCharacter` (offsets 1849 and 5329) and a new life (0x141070a60) only take the speed of the movement away, so others still find the last one that was told. A death takes the way of moving away, which is a stop (0x141043d50), and so is a teleporter (0x1410752b0).

**The part on which somebody stood [read].** What counts is the very part that carried him, because a floor becomes the base with its part and its bone (0x142b460f0, 0x142b031b0). The rules above are those of the capsule. The others differ:

- **A shape of the body** is never told a speed, because a movement only tells the capsule (0x142b7af10). So the speed counts that its character has at that moment, and if that is nothing, the one of its own body in the physics.
- **A body on a bone of a model** only passes on what the physics has found out about it, because a hit on it knows its bone (0x142b03580 writes it down, and 0x142af9ee0 asks for it). It turns around the place of its bone (0x142af9da0, 0x142b8f190).
- **Each of them has a way of its own in the physics**, for example while its character crouches or a bone moves. What puts the capsule somewhere also puts all that hangs on it (0x142b9e7b0).

**All capsules on a bone are one body**, and the speed that the physics finds is that of its middle. The engine works that out as it makes the body, also for one that something else moves: each capsule counts by its volume, because all have the same density (0x142e7d7c0, 0x142e72380, 0x142ea3e40, 0x1434d6d70, 0x1434d9e30, 0x142e8be00). It keeps the
middle that it had then when the scale of the body changes later (bit 0x40 at +0x10, which 0x14231d680 clears and 0x142e8a520 asks for).

The files of a model could move that middle (`COMNudge`, +0xcc), let it follow another scale (`bUpdateMassWhenScaleChanges`, that bit) or leave a capsule out (`bContributeToMass`). None does [read in the files of 3.9.16]: of the 11 models with bones, `Pumpkin` has no bodies, and the bodies of the others set neither of the first two, while all of their capsules count.
AimPort looks for all three as it reads a model, and does not take one that says anything else.

**A shape of `MainBB` moves by the middle of its mesh too.** The library works that out as it prepares a convex mesh, and writes it down with it (0x18009d810, 0x18009dc20, 0x1434d9e30). It counts in the scale that the mesh had as the body was made, and stays there: a profile first gives each shape a new body in its last size, and one whose mesh is not the usual one gets another body as large as
the mesh is (0x141071190, 0x141050fa0, 0x142bc4a10, 0x142b97cc0). The size of the profile only comes after that. So the middle of the body can be somewhere else than that of the shape, but that only matters for somebody who turns without any speed. Balls and boxes have it at their place.

The arena does the same (`Lump`, `Sway`, `skins::core`, `Shells::cores`). **Limit:** a model that was hidden begins without a way. Without the files of the game, all shapes have their middle at their place. For a pillar, that is 0.02 cm too low if its mesh is as large as it was made.

A body can be left out of the steps of the physics (flag 8), and then gets no speeds (0x142ea4340, 0x142ed8de0). That only happens to bodies that answer to queries alone, and only with the console variable `p.DisableQueryOnlyActors` (0x142ea5860, 0x142e776a0, and 0x142e7d480, which reads it). It is 0 (0x140754710), and `DefaultEngine.ini`
does not set it. So no body here is like that.

**Limit.** With `JumpVelocityMin` below `JumpVelocityMax`, the game takes the speed that it has already drawn for the next jump:
it draws one when it gets its profile and after each jump from the ground (0x141045c40, 0x141042450, 0x14106e900), and so does the arena. Who appears on top of another one jumps off as it begins its first movement (0x141043d50).

**What the ground can do [read].** Nothing else that carries a character moves in KovaaKs: the Blueprints of the objects of a map move nothing, and 0x142b3a720 and 0x142b4d280 only take a character along with something that does. The second, narrower look for a floor near an edge
(0x142b34940, 0x142b47720) needs a width (+0x1dc, `PerchRadiusThreshold`) that the constructor sets to 0 (0x142b2c560). The Blueprint `FPSCharacter` does not name it for its movement, and nothing else sets it. So 0x142b38c00 always returns 0, and what 0x141044200 does with a width never happens. The engine lets each part of a map change the steepest slope that carries somebody (0x142b39e20, 0x142f02320), but no Blueprint of an object does. The files of
the meshes were not all checked for that.

**What else the movement of the engine has [read].** A character can also be moved by its animations or by a list of sources for that (0x142b3c470, +0x131 and +0x152 in steps of 8). Nothing that fills this list was found in the code of the game, and no Blueprint names it. An animation of the visible
body moves somebody only if it is a montage with a sequence that has this switched on (0x142b92000, 0x142b91fc0, 0x142a3f2b0, 0x142a55490, 0x142a24ac0, 0x142a72260). The switch is off when a sequence is made (0x142a67d40), what decides which animations count is at "montages only" when an animation graph is made
(0x142a2bff0), and no file of the game stores another value for one of them. That holds for the double jump of `ow-throwingstars` too (0x141065900, 0x14106c810), the only montage that the code plays on the visible body. So no animation ever moves anybody, and there is nothing to build.

**What a body touches, in order [read]** (0x142b7b730). After a step, a body first comes to what it touched on its way, in that order. Then it leaves all that it does not touch any more, and then it comes to what is new where it is. The arena has the same order. In which order the engine finds several
new things at one place was not read, so the arena takes them as they are in the map.

**Limit.** The second, narrower look for a floor is left out in the game if the narrower body has a radius of at most 0.0001 (0x142b3415e to 0x142b34198), so for a capsule with a radius of up to about 0.15 cm. The arena still does it then.

**Bodies [read in the code and the meshes].** The game moves a capsule with the radius `MainBBRadius`, which holds the head too. Shots hit other shapes: a box, a ball, or for a cylinder a pillar with eight flat sides and a ball at each end. The head is a ball, or on a box a box with three equal sides (C-114).

**The height of the capsule [read]** (0x141073510, 0x141065d70, 0x142b26770). While a character stands, half of the capsule is `(MainBBHeight + MainBBHeadOffset + 2 * MainBBHeadRadius) / 2`, or `MainBBHeight / 2` with `MainBBHasHead=false`. A profile without `MainBBHasHead` has a head. Crouching only makes `MainBBHeight` lower and not the head.

- The place of a character is the middle of the capsule. The middle of the body without its head is `MainBBHeadRadius + MainBBHeadOffset / 2` below that, so its lower end is that of the capsule.
- If `MainBBHeight`, as low as it is now, is less than twice `MainBBRadius`, nothing gets a size. The head does not count for that, and both sides are numbers of 32 bits: 150 cm times 0.4 is lower than 60 cm. The capsule then keeps the last size that did fit. If none ever did, it keeps the one of a new character, which is 1 cm in radius and in half of its height.
- After that, the engine makes no size lower than 0 and the capsule not lower than wide. A head far inside of the body (`MainBBHeadOffset` below 0) can lead to that. The game does not notice it and moves the character by the difference to the height that it wanted, so its feet do not stay where they are then, at each step of crouching.
- A character appears with its middle as far above the place as `MainBBHeight`, without the head (0x141064600), and teleporters do the same (`GetBoundingBodyHeight`, 0x1414034a0).

Until 31 December 2026, the arena left the head out of the capsule. So the body of everybody with a head stood in the floor by half of the height of that head, and the eyes, the shots and the touches were that much too low. The neutral scenario of the conversion never had this mistake: its places are those of the body without its head, whose feet are the same.

If `MainBBHeight` is less than twice `MainBBRadius` while crouching, the shapes keep the last size that fits, as the capsule does. The camera sits in the middle of the head, or of a body without one, and up by `CameraOffset`. It comes down with the body while that crouches.

**Hearing.** Bots of KovaaKs never hear anything with their senses.

**Reaction to shots [read in 3.9.16]** (0x141091260, 0x141038470, 0x141037de0). At the end of each shot, also of a weapon of an ability, a character tells who listens to it how long the weapon takes until its next shot. It only does that from
0.4 s on (0x143c289cc). A profile with `TargetStrafeOverride=TargetShootingSoon` then draws `IgnoreShotChance`, and if it reacts and does not wait for another shot yet, it turns after that time without a random one between `MinTimeBeforeShot` and `MaxTimeBeforeShot`. With 0 or
less left, it never turns, as with all timers. The bot counts that by its own time, not by that of who shoots.

A bot listens to its target (0x14102ed00). A new target or a new life ends that (0x14102b3b0), but the death of the target does not: its controller then has no target any more (0x141038ae0) and forgets to stop listening. So it hears the shots of that one for good,
also those of its next life and while it has another target, until it takes it as its target and loses it alive.

**What the arena leaves out.** The tether of a character (0x1410393e0): only a script could set it, and no script of the game does, as far as we found.

**Controllers outlive their bots [read in 3.9.16]** (0x14102a1f0, 0x14102f7a0, 0x14102ad60). Each entry of `AddedBots` has one, with an own place in its rotation. At a death, it takes the next bot of the rotation at once and begins the times
of the keys for jumping and crouching, also while nobody is there. At a respawn, its path and the times to the sides begin anew. If its dodge profile names a recording, it takes the next profile then (0x14106d320). The directions,
the time of the profile and what it knows about its abilities go on.

**A pause at a waypoint** (0x1410316f0, 0x14102e090, 0x14102af60) goes on over a death too, and remembers the waypoint after it. A bot that is back before its pause is over goes to the first waypoint of its new path, and at the end of the pause to that old one **[read]**.
How far it has got on its path does not change by that.

**The aim of a dead bot** (0x14102b8b0, 0x141027920). A bot with `Mimic` or `Oppose` also answers walls and hits after its death, and then begins the time until it corrects its aim. If that ends in its next life, it corrects its aim then **[read]**.

**Mimicking the keys of the target over a respawn [read in 3.9.16]** (0x14102f7a0, 0x1410270a0, 0x141035f80, 0x141036470). A respawn forgets the time after which a bot with `Mimic` or `Oppose` answers a key, but does not stop it. So the old time still
ends, and the bot then answers the key that is held at that moment and drops the time that it has begun since. That is so for the times of all earlier lives.

**Random numbers and chances [read in 3.9.16]** (0x143bd0210). A random number is one of 32,768 from 0 to 1, and can be both. These are all comparisons with a chance in the play:

| What | It happens if the random number is | At a chance of 0 | At a chance of 1 |
|---|---|---|---|
| pressing the jump key (0x141030280) and the crouch key (0x14102c920), and wanting to use abilities (0x14103a640) | below the chance | never | but for one number of 32,768 |
| ignoring a hit with an ability (0x141054270) | below the chance | never | but for one number of 32,768 |
| ignoring a hit with the keys (0x14102cc10) and a shot (0x141038470) | the chance or less | for one number of 32,768 | always |
| ignoring the sight of the player (0x141038ae0) | below the chance, or anything if the chance is exactly 1 | never | always |
| the first direction by chance (0x14102fc20, 0x14102fcb0): to the left or back | below a half | | |

Lists with weights (0x1410a63e0, 0x141068ac0) take the first entry at which the share of the sum is used up, reckoned in numbers of 32 bits. So a random number of 0 takes the first one, also with a weight of 0. If rounding leaves a rest after the last one at a random
number of 1, a list of profiles gives none, and spawn points go on with the next class. Lists without weights take the last entry at 1 (0x141038ae0, 0x14103b710, 0x14111b910). The first look around of a bot (0x140d3fd20, 0x1414ad820) and the direction in which somebody
jumps off another one (0x142b387f0) come from numbers of the engine that are never 1.

**Unknown words [read in 3.9.16]** (0x14119d580, 0x14119f640). A `TargetStrafeOverride` or `WaypointLogic` that the game does not know counts as `Ignore`, so these have no other values than the four of the menu.

**After a recording [read in 3.9.16]** (0x141044070, 0x141049250, 0x141049590, 0x142b46a60). Each time that a recording ends or is stopped, the game looks for a floor where the character is, unless it is hidden. With one, it walks, else it falls. That is so for all
recordings, also without places, and also for characters that flew along their view, which get that back when they land. If the character already moved that way, nothing changes, and it goes on with the floor that it knew before the recording. With a change, it
loses its speed up or down when it walks, unless `EnableQuakeJump` keeps that. Its jumps in the air only come back with its first own step on the ground (offset 2334 of the Blueprint `FPSCharacter`), because the engine only clears counters of its own then (0x142afe2c0, 0x142b01d60). Its next dodge profile then draws the crouching for the ground or the air by this. The keys for jumping, crouching, weapons and abilities go back to
how the character wants to hold them (0x1410643f0, 0x141064420, 0x14107e8d0, 0x14107e9e0, 0x141052d50).

**In which order that goes [read in 3.9.16]** (0x141049250, 0x141049300, 0x141035600). After the recording with which a bot appeared, its next dodge profile comes first and presses its keys anew, and only then the keys count as the bot wants them. If another profile ends a recording
and begins one of its own, the keys count in between, so a jump key that the bot wanted makes it jump there. Who dies by damage has no health any more when that ends its recording, so with `RestartDodgeProfileTimerOnRespawn` it does not go on to its next profile (0x14106bbf0, 0x141065350, 0x141037730).

**Pushes during a recording with places [read in 3.9.16]** (0x141045bf0, 0x141049980, 0x141047860). With `OverrideMovement`, the movement of the character does nothing. Pushes and launches wait until the recording is over, and then all count at once. A recording that
gives up at a push does that at its next moment, but not before its first one, and not for a launch without any speed. Without `OverrideMovement` (0x141045dc0, 0x141043100), the character has no way of moving during each frame. Pushes add to its speed, but it stays in
its place. Only a launch, or a push off the floor, lets it fall for the rest of that frame. Whether it counts as on the ground then depends on the last way of moving that any recording has set, and none has at first (0x141046430).

The floor under a character can be the body of another one, as that is at the moment when the recording ends. Falling adds the speed of what carried the character before (0x141043d50, 0x142b37fb0), but that is always 0: Only parts of the map can carry somebody, and
these do not move. Who gets another character as its floor jumps off it at once (0x142b031b0, 0x142aedc30).

**Limit.** If a character falls when its recording begins and walks when it ends, the game takes the first step without a floor, while the arena looks for one first.

**Turning to a waypoint [read in 3.9.16]** (0x141028d70). The view of a bot is between -180 and 180 degrees at the start of each frame. The bot turns the short way to its waypoint from there, and its view has no tilt after that.

**Dead bots [read in 3.9.16]** (0x142b39c90). A character without a way of moving is not on the ground, so a bot that dies draws its next crouching with the chance for the air. The next bot of a rotation is on the ground when it loads its profile (0x1410717e0), and
so is each bot before it appears for the first time (0x14106f7a0), unless it flies along its view.

**Dodge profiles as they are in the game, also where that looks like a mistake [read in 3.9.16]** (0x141037730, 0x1410a63e0):

- In order, the weights and cooldowns do nothing. A name that is twice in the list jumps back to its first place.
- By chance with repeats, the profiles that rest are left out of the draw, but its number then counts in the whole list. So another profile can come than the one that was drawn.
- By chance without repeats, each comes once, and then all come again. A bot of a rotation has nothing to begin again with, so it keeps the last profile until it dies.
- Without any weight above 0, no profile ever starts.

The rules are in `constants/kovaaks/pilot.json`.

**What abilities do to others and to their character [read in 3.9.16]:**

- A melee ability (0x14103cfc0, 0x14103cac0) has a ball ahead of the eyes while it goes on. It hits whoever begins to touch the ball with a part of his body, once per use. Whoever is behind a wall is not hit, but can be when he
  touches it anew. The line for that goes from the eyes of the other one to its own. While a player sways after a landing, the ball and the end of that line move with his eyes, because all of this hangs on them (0x14105d270). What moves them hangs on his capsule, so the size of his body stretches that way too. It lowers the sights and ends reloading, but the trigger stays held. `BlockAttackTimer` only makes the pause until the next shot longer.
- The ball of a dash with `Hurtbox` (0x14103db50, 0x14103e640) is around the middle of its capsule and also hits its own team and through walls. It has no flat pushes.
- A weapon ability (0x141040d20) shoots a weapon of its own, which has its own ammunition. A character that is stunned or cannot attack does not use it, also not after a hit. As its key is let go of, that weapon lets go of its
  trigger (0x141040af0). If it is one that charges by its trigger, it then waits for exactly `BlockAttackTimer`, if that is above 0.
- A recall ability (0x14103f8b0, 0x1410402a0, 0x14103fb80, 0x14103f5a0) notes four times a second where its character is, where it looks and its health, up to `RecallTimer` seconds back. Then it leads it back on a curve through these places in
  `AbilityDuration` seconds, however far that is. Meanwhile nobody sees, touches or hurts it, and at the end it has its old health. While it is hidden, its bot tries no ability (0x141039790), and no key for one works (0x141053ef0).
- The time in which no key for an ability works is never longer than 5 s, and never below 0 (0x141053ef0).
- `ChargesRefundedOnKill` counts for everybody who has hurt the victim (0x1410532f0), before the health for the kill.
- A key that uses an ability is used up by that, unless the ability has `FullyAuto` (0x141054810, 0x141053b70). While a recording has the keys (`OverrideAbilities`), its own key stays held. With an `AbilityGlobalCooldown` of 0, such a key uses the ability again in each frame as long as it has charges and
  no `DelayAfterUse`. With a longer one, the next frame lets go of the key.
- A dash with `MainVelocitySetToMovementKeys` only follows keys that are held as a whole. With any other value, as recordings can have them, it leads where the character looks (0x14103e3d0).
- What ends a dash with `CancelDashOnGreaterThan45Collisions` (0x14103deb0) is what the character meets by itself. Who runs into it does not end it, because the direction of that hit is turned around (0x1429f3ac0), so its angle is always above 90 degrees.
- The player has the abilities of his character as well, and uses them by his keys (0x141053c10, 0x141053330, 0x141053ef0). The settings for bots do nothing for him, also not those for hits, because only the controller of a bot asks for them (0x14102cc10, 0x141039790).

**What a controller remembers about the abilities [read in the code].** It has exactly four marks for the places of the list, which say whether it can try the ability there again (+0xc70, 0x141023ce0). A try takes one away for `AIReuseTimer` (0x141039790, 0x14102dfb0). Nothing else changes them, neither
a death nor another bot of the rotation (0x14102a1f0, 0x14102ad60, 0x14106f7a0, 0x141032c70). A bot with fewer abilities loses none, because the game fills its list up to four (0x141053330), and each mark goes on with whatever is in its place. The marks for the keys that a player holds (+0x270)
stay in the same way, but only the keys of a player set them (0x141053b10, 0x141053ff0). With more than four abilities, the game reads and writes behind its four marks, where nobody knows what is there. No scenario on this computer has that, and AimPort then begins with a mark for each.

**The last bot of a rotation [read in the code].** When a rotation goes on to its next bot, the abilities of the last one are still there for 0.01 s of the game, each with a timer of its own among those that all share (0x141052e30, 0x142a09d50).
As every timer that is set before the timers of a frame run, it counts from the end of that frame. Until it runs, only their character has forgotten them. Keys, tries, hits, kills, respawns, the trigger and another pace of the time
do not reach them any more (0x141053b70, 0x14136c840). What they began goes on: a ball still hits who comes into it, with the offset of the old body (0x14103c790), a hit from right before the death can still begin one, and their charges, places
and own weapons live on. What such an ability does then, it does to the new bot. When the timer runs, it is removed without an end of what it did (0x1429eea14, 0x142a01280, 0x1429f2780, 0x142d429e0, 0x1429f3050): its ball touches nobody any more (0x142a01bd0, 0x142b59570), its other timers do
nothing any more, since they look first whether it is still there (0x1417d1eb0), and its weapon goes with it (0x141040bd0), which the projectiles of that notice.
Only then their places in the queue of the engine are free (0x142a06090, 0x142a05fe0, 0x1430529e0, 0x14304cc40). So the new abilities cannot take the places of those before them, but those that something else has left. The arena does not guess these (C-109), and
lets the old ones live before the new ones, all in the order in which they were made.

An ability can take the last health of its own bot (C-048). If that happens while the bot tries its abilities (0x141039790) or uses its keys (0x141053ef0), the game goes on at the next place of the list, where the abilities of the next bot are by then. So the later ones of the new bot are tried at once, although it is still dead.
Its keys are not held (0x141052e30).

**Limits.** What the movement does on the way of a recall ability was not read. Without any noted view, AimPort leaves the view as it is, where the game reads memory that it does not own.

**Chances.** The game asks the random numbers of Windows. AimPort takes numbers that are the same each time for a seed, so a run can be repeated.

**Limits.** With one profile whose reaction wants yet another one at once, the game can call itself without an end and crash. AimPort stops after 16 rounds (`zones_pilot.most` of `constants/simulation.json`), which is a choice of ours.
The random numbers are not those of the game, and neither is the length of a frame (C-106).

## C-108: Whom bots of KovaaKs look at, and how they aim

All of this is **[read in 3.9.16]** and built in the arena (C-107), unless it says otherwise. The rules are in `constants/kovaaks/targets.json` and `aim.json`. Nothing of it was compared with the running game yet.

**Senses.** A bot looks around when it appears, then after a random time up to 0.5 s, and then every 0.5 s (0x140d3fd20, 0x1433c31f0). It sees somebody if neither of both is hidden, if the way between them is no longer than 500 m, and if nothing
is in the way (0x1433ca4f0). It looks from 64 cm above its middle to the middle of the other one, and also to the top of the capsule if that is less than 80 m away (0x143357940). From 200 m on, it overlooks somebody by chance, more often the
farther away that one is (0x1433bf5c0). Where the bot looks does not matter, and it never hears anything. The engine would only look for players (0x1433bda10), but
the Blueprint `FPSCharacter` switches that off for its `PawnSensing`: `bOnlySensePlayers` and `bHearNoises` are false there, `SightRadius` is 50,000 and `PeripheralVisionAngle` 180. So 0x1433ca4f0 goes through all characters. After that, the code of the game only starts these senses, and switches them on and off (0x14102f7a0, 0x141032c70).

**The order in which it looks at them** is that of the list that the engine has for their class (0x1417cc840). A new character goes to the end of it, unless places there are free, and then it gets the one that was freed last (0x1417d0450, 0x1409fab40). So in the first run after
the start of the game, it is the order in which they were made, which the simulation takes. In a later run, it depends on when the engine cleaned up those of the run before, which no file tells **[read]**.
The list that the run itself keeps has the order in which they were made in every run: each character goes to its end when it begins to play (0x14109eea0, offset 1533 of the Blueprint `FPSCharacter`), and only leaves it when it is removed (0x141065830, 0x14109f9a0) **[read]**.

**Taking a target** (0x14102f050). Whoever it sees or is hit by can become its target. That one must be able to be a target (`Untargetable` is off), and must not be in its team. Two characters without a team are never mates. If the bot has a target of another team already and the way to it is free, it
keeps that. Otherwise it takes the new one. The player is like anybody else here.

**`SeeThroughWalls`** (0x14103b710). Every 0.5 s, a bot without a target of another team takes a random one of all that could be one, also behind walls. It does not shoot or aim through walls because of that.

**Its team** (0x141038ae0). A bot of a team that has no target, and no waypoint either unless its `WaypointLogic` is `Ignore`, takes a random living character of its team that is not hidden and can be a target, which can also be the player. `Untargetable` only holds for bots (0x14106e7d0). It keeps the same distance to that one as to an enemy (0x1410391e0). When its target dies, it has none for one frame. A bot that appears has none either (0x14102b3b0).

**`NoAiming`** turns off the senses, `SeeThroughWalls` and the aim, so such a bot never shoots. A hit still gives it a target.

### The style `Original`

A bot does not look at its target, but where it expects it.

- **What it expects** (0x14103b270). It takes the places and speeds of both, and expects them to go on like that in a straight line. It does this again after a random time between `MinReactionTime` and `MaxReactionTime`, and at once when it is hit. If it changes its own direction, it corrects that
  after `MinSelfMovementCorrectionTime` to `MaxSelfMovementCorrectionTime` of its profile at that time (0x141035ca0, 0x14102b7d0). It waits for that only once, from the change of its direction on. Then its own way is new, and its target goes on from where it was expected, with the old speed.
- **A new target** stops its hand for half of such a reaction time (0x141033fe0).
- **A move of the hand** (0x141028860, 0x141028aa0). If its view is off by more than `FlickFov`, the move has `FlickSpeed` and `FlickError`, and otherwise `TrackSpeed` and `TrackError`. It leads to where both are expected at its end. Each move misses by a random angle to the left or right, up to the error.
  The error is larger if the hand is farther from the middle of its pad than `OptimalAimFov` (`OuterAimPenalty`), and never larger than the way of the move or `MaxError`.
- **After a move** comes the next one. If it is shorter than the last one, the hand goes straight on. Otherwise it goes a little too far first and stops for 0.075 s (0x141027390, 0x1410276f0).
- **The pad** (0x141027450, 0x141034670). If the view is farther than `MaxTurnAngleFromPadCenter` from the middle of the pad, the hand is lifted for `MinReCenterTime` to `MaxReCenterTime`, and the middle is there then. So this is no limit for how far a bot turns.
- **Up and down** (0x14103a900) has no such errors. The view goes 5 to 20% of the way that is left with each step of a move. `VerticalAimOffset` is added to the height of the target. The heights of both count how they crouch, also of somebody who is too wide to get lower (0x141069620).

**When it shoots** (0x141037270). All of this has to be true, in each frame:

- `UseWeapons` is on, no recording uses the weapons, and the weapon could shoot now.
- A move of the hand goes on.
- It has chosen a weapon, and its target is not in its team.
- The angle to the side between its view and the place where it expects its target is below `ShootFov`.
- It has seen its target for a reaction time. This begins when the line from camera to camera is free, and ends as soon as it is blocked (0x14102aa00).
- The spread of the weapon is not above a limit that is drawn anew each time that it expects something (0x14102f2a0). This is a random value between `MaxTolerableSpread` and `MinTolerableSpread`, times `TolerableSpreadDist` divided by the distance, with
  `MaxSpreadDistFactor` as the highest factor.

Otherwise it lets go of the trigger.

### The style `Simple`

It looks exactly at the middle of the body of its target in each frame, or at the head if the weapon of the player has `HeadLock` (0x141069740). It holds the trigger as long as it has a target of another team, also if a wall is between them.

The game also gives this style to bots that cannot do anything (0x1411672d0): those without a weapon that they may use, without an ability, and without a speed or an acceleration. It looks at the weapons the wrong way around: a bot counts as one
with weapons if `UseWeapons` is on and one of its at least 8 places for a weapon is **empty**, so only one with 8 weapons or more counts as one without. In the game, that changes the shared aim profile, so
whoever loads the same profile later is `Simple` too, but not who has loaded it before (0x141031fb0). A bot loads its profiles before the run and at each turn of its rotation. While the player has no weapon, the game reads a value that nobody has set, so it is open where such a bot looks. AimPort takes the body.

### The style `Sniper`

It turns towards its target in each frame by the share `AimingSpeed` times the length of the frame (0x141039f50). While it does not see it, it swings around the way there, up to `MaxSeekPitch` and `MaxSeekYaw`. When it sees it, the angle is below `ShootFov` and the spread is
small enough, it waits for `MinShootDelay` to `MaxShootDelay` (0x1410317d0). Then it shoots once if it still sees its target (0x141026600). No other style uses this delay.

It swings by the time of the game, also if its character has a time of its own.

An unknown or missing style is `Original`.

### When a bot aims by which profile

- **Before the first one**, it aims by the usual values of a profile (0x141023ce0, 0x141024c90).
- **0.2 s after its profiles are loaded**, it takes one (0x141032c70, 0x141038090): that of the weapon that it draws, the usual values if it draws none, or its first profile if it uses no weapons. A turn of the rotation only loads the profiles of the next
  bot, so that one aims by the last profile until then. A bot with `NoAiming` never takes one.
- **What ends then.** A profile of the style `Simple` ends all moves and all that the bot expects (0x141036d80, 0x1410376b0). One of the style `Sniper` does the same, and also ends the correction that comes later, but only if it came with a weapon.

### Moves and their time

A move sets its beginning before it runs (0x14304b1a0). So if that is already where it has to stop, because the hand is at the edge of its pad, the move still goes on in the next frame. A move with a speed below 0 goes back to its beginning in the next
frame and ends there (0x143051fe0).

**Limits.** Characters come in the order in which they were made at the start of the run, which never changes **[read]** (0x14304a670, 0x14304bb50). How they shoot is in C-109.

## C-109: Weapons of KovaaKs: shots, projectiles, explosions and effects

**[Read in 3.9.16]**, all of it. The player and bots have the same weapons with the same rules.

**What AimPort does.** The arena follows all of this. The rules of a weapon are in `constants/kovaaks/arms.json` and `change.json` (`core/simulation/src/arena/arms.rs`), its shots in `shots.rs` and its projectiles in `darts.rs` beside that. What is missing is under "Open". What only a player has, such as sights and recoil, is in C-112.

### The weapon

- **Trigger** (0x1410952d0, 0x1410954d0, 0x141085900). An automatic weapon shoots as often as its time allows, also several times in a frame. A semi-automatic one needs a new press for each shot, but bots press anew in each frame. `TimeBetweenShots` is at least 0.01 s (0x1411bb960).
- **Charges** (0x141087370). The charge grows from 0 to 1 until `ChargeTimeToCap`. Letting go shoots, and so does `ChargeTimeToAutoRelease`. Both count in the time of the game, also if the difficulty lets the time of the character pass in another way (+0x5a0 of the world). The character moves with `ChargeMoveSpeedModifier` meanwhile. That factor belongs to
  the character and not to the weapon (+0xdc4). So if a stun or `ADSResetsCharge` takes a charge away without a shot, the character stays slow until something charges and shoots again, also with another weapon. With `PassiveCharging`, the weapon charges by itself.
- **Delay** (0x141089360). With `DelayBeforeShot`, the shot comes later. It does not come if the character is dead, stunned or may not shoot then. The game only asks whether the size of the delay is above 10⁻⁸ (0x143bb29a8). So a weapon with a delay below 0 never shoots, because no timer runs for such a time (0x1430496d0).
- **What a weapon has loaded** (0x141089360, 0x141091260, 0x141094140, 0x141094550). Each weapon has two profiles in use. One is that of now, which changes as soon as its character looks through its sights or stops that. The other one is loaded: it is copied from the first when the trigger lets the weapon shoot, before `DelayBeforeShot`,
  so a change of the sights during the delay does not count for the shot. If the sights or a change of weapons let go of a charge, the weapon shoots before its profile changes. Then each weapon in the `AlsoShoot` of the profile of now is loaded after the other and shoots, and the last one stays loaded. The later shots of a burst load nothing at their beginning, so they begin with that last one, and projectiles that hit somebody later take
  their damage and effects from it. One with the `Type` `Ability` is loaded like the others, but nothing leaves the weapon.
- **Without a weapon for the sights** (0x141090980). If the scenario does not have what `ADSShoot` names, the sights shoot with the weapon itself, without its `AlsoShoot`. But the list of what shoots with the sights only changes if there is such a weapon. So what shot with the sights of the last bot of a rotation in the same place goes on to do that.
- **Ammunition.** A shot takes `AmmoPerShot` once, however many bullets it has. A `MagazineMax` of 0 is without end. A kill gives back `AmmoReloadedOnKill` and the setting `AmmoRegainedOnKill` of the victim (0x1410937a0).
- **Reloading** (0x141085c50) begins by itself when the magazine is empty. It takes `ReloadTimeFromEmpty` or `ReloadTimePartial`, or goes step by step with `UseIncReload`. A stun and a change of the weapon end it.
- **Weapons of a bot.** 0.1 s after a profile is loaded, it takes the first weapon with a weight above 0 (0x14102ab90). 0.2 s after that load, and then after each `WeaponSwitchTime`, it draws one by the weights, with the aim profile at the same place in its list (0x141038090). It does not change while it reloads.
- **All weapons go on**, also those that are not in the hands.
- **Next bot of a rotation** (0x1410717e0, 0x14107f220, 0x14107fef0, 0x14107f9b0, 0x141090980). The eight places for weapons stay the same when a bot becomes the next one at its death, and only their profiles change. The one in the hands is let go of and stops reloading, and all magazines are full. But each weapon still has to rest from its last shot,
  and it has the same shot loaded until it shoots again, so projectiles that still fly do the damage of that one. Its `ExplodesOnNextAttack` lets those of the last bot explode too. Then the bot wants the first place that is not empty, and changes to it as soon as `WeaponSwapSpeed` allows that. An empty place stands still (0x142a09520), so its rest does not pass.
  Coming back without a new profile only fills the weapons (0x141073910, 0x14107f950, 0x14107f2b0).
- **Who may shoot** (0x14107f3d0, 0x14107e6f0, 0x14106dfc0, 0x1411f1750). The controller always remembers its key. The trigger follows it only while the run goes on, the character lives, no recording has its weapons and no ability blocks them. When such an ability ends, the trigger becomes what the key says (0x141071030).
  Who dies lets go of its trigger before it loses its health (0x141065350). So if something else than damage kills it, a charged weapon still shoots.
- **Who hears it** (the end of 0x141091260, 0x14102ed00). Bots that listen to the character hear each shot of a weapon with at least 0.4 s between two of them, also one that only lets projectiles explode.
- **Speed.** The weapon in the hands changes the highest speed (`MaxSpeedModifier`, 0x141072160) and the acceleration (`AccelSpeedModifier`, 0x141042dc0) of its character.

### Directions

- **Spread** (0x14108eb30, 0x141097340). There are four numbers: how much a shot adds, how much goes away in a second, the least and the most. The letters of `Spread...` say when they count: `S` standing or `M` moving, `S` upright or `C` crouching, `A` with the sights or `H` without. Between
  standing and moving, the numbers go over into each other by the speed. If the most is below 0 in all eight settings of the weapon itself, nothing of this happens, and its shots never spread (0x140d0d740, 0x141090980).
- **Cone** (0x14108e280). The spread is drawn for each angle by itself, so the shots fill a square and not a circle. With `CircularSpread`, an angle and a distance from the middle are drawn, so more shots are near the middle (0x14108cb60). Recoil and moved aim are 0 for bots.
- **Start** (0x14108dc20). A shot starts at the first person camera, moved by `OriginOffset`. Its line ends at the point that is `MaxHitscanRange` ahead of the camera (0x14108cee0). With a camera behind the character, both change (C-112).
- **`AlsoShoot`** (0x141091260). Each further weapon in this list shoots its own bullets at the same moment. The round spread and the pattern of the bullets are always those of the main weapon, as it is at that moment (0x14108cb60, 0x14108cee0).
- **Pattern** (0x14108cee0, 0x14108d330, 0x1411a08d0). With `UsePerBulletSpread`, each bullet has its own entry `PBS0`, `PBS1` and so on. If there are fewer entries than bullets, the game reads on behind the end of the list, in memory that it never wrote for that. What is there depends on what the game had there before, so nobody can tell it.
  AimPort does not turn such bullets.
- **Recoil** (0x141097810) is drawn once for each shot, first up and then to the side, before its bullets are drawn. That goes for bots too, although it does not turn them, and for weapons without any recoil.

### Shots that hit at once (0x14108ef50, 0x141095ad0)

- Each bullet is a ball with `HitscanRadius`. It stops at the first thing: a wall or anybody, also somebody of its own team. With `Pierces`, only walls stop it, and it hits everybody on its way once.
- The damages of all bullets of a shot are added up for each victim. If the sum of all is 0, nothing happens at all, not even a push. Otherwise each victim gets the effects, the damage, and then the flat push. A hit of the head only counts as one for the effects if it did some damage (0x141084b80).
- With a `HitscanRadius` of at most 10⁻⁴ cm, a bullet is a line (0x142b28520, 0x142b28ba0). With a `MaxHitscanRange` of 0 and no `OriginOffset`, such a line meets nothing, not even somebody in whom it begins. A ball still meets those (0x142b0afd0, 0x142b0c240).
- **Damage** (0x14108cc30) falls between two distances, from the middle of the shooter to the point that was hit. If both distances are the same, it does not fall. A charge scales it from `ChargeStartDamage` on, and a head multiplies it by `HeadshotMultiplier`.
- `HeadshotOnly` characters only take damage at the head.

### Projectiles (0x141093290, 0x14107a500, 0x141077e00)

- A projectile is always a ball of 1 cm. `ProjectileEnemyHitRadius` only changes how large it looks, and `ProjectileWorldHitRadius` does nothing. It scales the ball that everybody sees (0x141079000, +0x698), whose radius is 16 cm at a scale of 1 [measured in a screenshot of "Worm The Eater": 36 cm with 2.25]. The playback shows them like that since 2026-12-29. Before, all looked like 1 cm.
- Its speed is drawn between `MuzzleVelocityMin` and `MuzzleVelocityMax` for each axis. `InheritOwnerVelocity` adds a part of the speed of the shooter, as seen by the camera in use (0x14108d9e0, C-112). It lives for `MaxTravelTime`.
- It moves by the rules of the engine, in at most 4 steps for each frame, or a few more at bounces (0x142b9cf00).
- It hits the same shapes as other shots, and also the separate ones of `ProjBBType` and the settings beside it.
- **Shapes that never got a size** (0x14105d270, 0x141072490, 0x141073510). If a body is lower than it is wide, it keeps the shapes that it had before, both those of `MainBB` and those of `ProjBB`. A ball of `MainBB` never is, because the game sets its height when it reads the file (0x141186140), but one of `ProjBB` can be. Without `ProjBBHasHead`,
  the head for projectiles stays as it was too, and it can still be hit if the body has one. A new character has these shapes: each piece is 100 cm wide and high and in its middle, but the balls of a cylinder are 50 cm above and below it, its head is 80 cm wide and 140 cm above it, and the head of a ball of `MainBB` 450 cm. A bot that becomes the
  next one of a rotation keeps those of the one before. The game compares numbers of 32 bits, so 64.800003 is not too low for two times 32.400002.
- **At somebody:** damage and pushes, then the effects. Without `ExplodesOnContactWithEnemy` it is gone without an explosion. With it, it explodes at once or after `DelayAfterEnemyContact`.
  The damage is that of what its weapon has loaded then, with the factor for the head from there. Whether its head counts, the pushes and the explosion are those of the projectile itself (0x141078a10, 0x1410786b0, 0x14108cc30). Once it has hit a head, all its later hits have the effects of one (`+0x30c`).
- **Where it hits:** it notes the place of its middle, moved by 1 cm out of the side that stops it (0x141077e00). From there to where it started, its damage falls. A bullet that hits at once explodes 1 cm away from what it met too, but in the direction out of the body, not of the side (0x141095ad0). Both only differ at edges.
- **At a wall:** as long as it has bounces left (`BounceCount`), it goes on. After that, it explodes at once or after `DelayAfterWorldContact`. `BounceOffWorld` is read from the file, but nothing uses it. `BounceCount` alone decides that.
- **Following somebody** never happens. With `HomingProjectileAcceleration` above 0, a projectile looks for somebody when it is shot, and again each 0.25 s (0x141077570). But it asks for a ball with the radius 0 on a way from its place to the same place. That is a line, and one of at most 10⁻⁸ cm meets nothing (0x142d36520, 0x142b28ba0,
  0x142b0afd0). Nothing else gives it a target, so the setting changes nothing (0x142b9c5c0, 0x142b88ce0). The conversion leaves it out as well.
- `ProjectileAcceleration` never does anything, because the game skips it for any other number than 0. `ProjectileGraphic` 5 (0x14107a4a0) only turns the look of a projectile.
- `DelayAfterSpawn` lets it explode after a time, and `ExplodesOnNextAttack` at the next shot, which then shoots nothing else. That is asked of what the weapon has loaded. A projectile whose `MaxTravelTime` is over is no longer there, but the weapon still has it in its list (`+0x370`). So the next shot explodes at its last place, and shoots nothing either
  (0x141091260, 0x141077410, 0x141093940). The list only forgets it when the engine clears its memory, 61.1 s after it did so last (`gc.TimeBetweenPurgingPendingKillObjects`). When that was depends on what the game did before the run, so AimPort never lets the list forget.
- If a projectile is in something and does not know how deep, it counts as 0.125 cm (0x142b664b0).
- **End of the world** (0x142b88610). The engine can take away what gets below a height or farther than 1,048,576 cm. The map `KovaaKSandbox`, in which all scenarios are built, turns that off (`bEnableWorldBoundsChecks`), so projectiles fly on until their time is over.

### Explosions (0x14108aca0)

- They reach everybody whose hit shapes touch the ball with `Radius`. With `BlockedByWorld`, a wall between the middle of the explosion and the middle of the body protects. Without it, nothing does.
- The one that the projectile has hit directly is left out. A shot that hits at once also leaves out the one it hit, but with `Pierces` it leaves out nobody.
- The damage goes evenly from `DamageAtCenter` to `DamageAtEdge`. The shooter takes it times `SelfDamageMultiplier`, without the effects.
- `HeadshotOnly` characters take nothing.

### Pushes and effects

- **Push by damage** (0x141063480): damage times factor times `DamageKnockbackFactor` of the victim, in cm/s. The game makes a force of 100 times that and divides it by the mass, which is 100 for everybody (0x142b2d290, C-009). A hit that gives health pushes away as well (0x14106bbf0, 0x14106c3d0). Both go to the geometric middle of the body as it is now, also while it crouches. This one goes away from the middle of the shooter for a shot that hits at once, from 50 cm below a projectile, and from 100 cm below an explosion.
- **Flat push** (0x141063300): `FlatKnockbackVertical` up and `FlatKnockbackHorizontal` to the side, in cm/s, also after the same factor and mass. Both are drawn between the setting with `Min` and the one without.
- **Effects** (0x141085500) only come to living characters of other teams. `StunDuration` keeps the victim from moving, turning, shooting, reloading and using abilities, and a new stun replaces the time of the old one (0x141074b30). All its weapons end reloading then, and one that charges with the key loses its charge without a shot, so the key has to go down again (0x14108aad0). The weapon of who did it ends reloading too. `TaggingDuration` slows it down to `TaggingMaxFactor` at most, and it gets back
  to its speed evenly. Moved aim (`AimPunch...`) only turns the view of the player.

**Abilities that hit** (`strikes.rs`). Like shots, they do nothing at all to who is protected after a respawn or on the way back of `Recall`, not even a push (0x141451620, 0x14106fa10). A melee ability hits everybody that touches its ball once for each use, only other teams or characters without one, and only with a free line from camera to camera (0x14103cac0). It has a damage with its own push, and then the flat push.
A dash with a ball hits everybody once, without asking for a team or a line (0x14103e640). An ability that shoots has a weapon of its own (0x141040d20). `Recall` leads the character back along its last places, and nothing can hit it meanwhile (0x1410402a0).

**Lines and balls that begin inside of something [read in the code]** (0x142b0afd0 for lines, 0x142b0c240 for balls, 0x142af0d30, and the functions of `PhysX3Common_x64.dll` in brackets). A line that is at most
10⁻⁸ cm long meets nothing. What such a line or ball does depends on what the block is made of, which the files of its mesh say:

| Block | What it is |
|---|---|
| `Cube`, `CornerA`, `CornerB`, blocks of old maps that are boxes along the axes, and 170 props | full bodies |
| all 38 other meshes of brushes, and 20 props, such as `Column`, `Fence`, the landscapes and the rocks | triangles that only stop what comes from outside |
| brushes with a mesh of their own (`procedural`), and all other blocks of old maps (0x1409fee80) | triangles that stop things from both sides |

- A mesh has two kinds of shapes: simple ones, and all of its triangles (0x142ea2320, 0x142e75c20). A line or a ball asks for one kind (0x142ae8e30, 0x142ec7d00, 0x142e95d70). Shots (0x141095ad0), explosions, `CheckLOS` for Blueprints (0x141087e80), the look at what is under the crosshair, the mark where a
  weapon points (0x14108b880) and the line for standing up (0x1410747b0) ask for simple ones, and get what the table says. The sight of bots (0x143357940), the line from camera to camera (0x1410a4b10) and the lines of aim assist (0x141132d50) ask for triangles. All meshes have some in their files, and they
  only stop what comes from outside, because no file sets `bDoubleSidedGeometry` (0x142e8e1f0). So bots in a `Cube` see out of it, but their shots do not leave it.
- Looking for several objects along a way never ends at one of them, because each is only touched (0x142e95d70, with the bits that 0x142b08df0, 0x142b09270, 0x142b0a7e0, 0x142b0b9c0 and 0x142b0b4b0 set). Looking for one object ends at it (0x142b09030, 0x142b0beb0 and 0x142b0c240).
  A line that asks for one object, or only whether there is one, ends at it too (0x142b0afd0, 0x142b0ac70) [disassembled].
- A line that begins in a full body is stopped at once, and the direction out of it leads back along the line (0x180030290). Triangles let it out, or stop it at the far side if they work
  from both sides (0x180030350). For a line, a triangle is a little larger: beyond each edge by the height above it times 2⁻²² of the largest number among the corners of its mesh, in cm (0x180109820, and 0x1800ef630 for the other kind of mesh). For a brush of 100 cm, that is 0.0024 cm. The library computes that as it
  prepares a mesh (0x18000dea0 in `PhysX3Cooking_x64.dll`). AimPort does the same (C-113). A block of an old map has the mesh `Cube` at first (0x141118900 with the name that 0x140627780 sets [disassembled]), and its corners are divided by the lengths of that. So they go from 0 to 100, and the block is stretched to its size. The files say the same: the mesh `Cube` begins at its corner, with a box around 50, 50, 50 that is 100 long, and triangles from 0 to 100.
- The search for the way out of a full body or of another capsule also finds one at exactly the same distance, with a depth of 0 and a direction. The engines of both games take that as a way out (0x142b17630 and 0x142eb3d40, 0x142b5b070 and 0x142ee8060 in Aimbeast) (0x180024070, 0x180026960, 0x180027060, 0x18001f490, 0x180024300 and 0x180026f10).
- A ball that reaches into a full body is stopped at once, and the direction leads the shortest way out of it. Triangles only stop a ball at once that touches one of them, and a ball that is all inside does not notice them
  before it gets to one that works from both sides (0x180101720, 0x1800f8a80). Triangles that only work from outside do not count for a ball that moves away from the outside of them, even if it touches them.
- The direction out of triangles is the one out of the triangle in which the ball is the deepest, up to four times, and only triangles in front of which its middle is push it, if they do not work from both sides. If none does, the
  direction leads back along the way (0x180033880, 0x18012d750, 0x18012c4a0).
- If an edge or a corner of a triangle is the nearest place, the direction leads straight away from that, but only if one of the edges there sticks out. Otherwise it is the direction out of the triangle, so that nobody gets caught on the lines between two triangles of a wall. An edge sticks out if it does not
  belong to exactly two triangles, or if these lean back from each other by more than 0.1 radians, which is 5.7 degrees (0x180004cd0 in `PhysX3Cooking_x64.dll`). The files of all meshes of brushes say the same for each of their edges.
- Brushes with a mesh of their own and blocks of old maps are prepared while the game runs, and the library is told not to join corners at the same place (0x1429e7fd0, 0x1429e8240, 0x18000df60). It knows edges by the numbers of their corners (0x180004430), and each face of an old block has its own.
  So every edge between two faces sticks out there, and so does every one of a `procedural` mesh whose triangles do not share the numbers of both corners. A triangle without an area stays in the mesh and counts for its edges.
- The corners of these triangles go into the library in the order of the file, with two of them swapped (0x1409d8f60, 0x1409ffa60, 0x140a03030, 0x142e92a90, 0x142ec7990, 0x18000df60). So they turn to the left when one looks at the front. That decides on which side somebody gets out who touches one.
- The place at which a capsule meets a triangle is the one of the triangle that is the nearest to the whole capsule at the end of its way (0x180156000), and for a ball the nearest to its middle (0x18015b4c0). The engine only lets somebody land
  whose place of that kind is below the lower end of the straight part of the capsule (0x142b39cd0). Until 2026-12-28, AimPort took the rule of the ball for all of them, so that tall bots of Aimbeast never landed after a fall, slid on, and could not jump.
- Of several triangles on a way, the first one counts. Two are equally far if there is less than a thousandth of the distance between them, or 0.001 cm if it is shorter than 1 cm. Then the one counts that is more straight against the way (0x18010ebd0). The direction out leads from the nearest place of the triangle to
  the middle of the ball, or to the line within the capsule (0x18015b4c0).
- At the edge of a full body, the side that is most against the way counts as the one that stopped a ball or a capsule. A box only asks its sides that lead away with the direction out of it, by more than 10⁻⁴ (0x142b198e0). Any other full body asks those
  for which a point 0.01 cm before the place of the hit is in front of them or at most 1 cm behind, and else the one of which it is the least behind (0x1423200c0, 0x142b19d80). A `Cube` of the map and the body of a character with the shape of a box are such boxes, the pillar of a cylinder is not.
- Whether a projectile can leave a place asks for all triangles that it touches there, from both sides.
- `EnableCollision` of a prop decides whether its mesh stops everything or nothing (0x1409d4820), but it makes no body. 17 props have no simple one in their files (`Banner`, `BannerB`, `TimmyBanner`, `N0tedBanner`, `OutlawsBanner`,
  `IronBanner`, `Sandstorm`, `CookieStocking`, the three cobwebs, the three kinds of grass and `AnimeBambooA` to `C`). So nobody stands on them and shots pass them, but bots cannot see through them.

**Sides of the blocks [measured in the game's files].** The simulation of KovaaKs takes the same sides as the game: those that the meshes `SM_…` in its archive have for the physics, which `constants/kovaaks/shells.json` describes. Their area and volume and the places of all corners were compared with the meshes. `Cylinder`, `Tube` and
`Sphere` have 32 sides around, `Cone` 24, `Torus` 48, `Pipe` 16 and the pillar of `StairsSpiral` 12. `Dome`, `Hemisphere`, `QuarterDome` and `QuarterHemisphere` have fewer triangles there than the player sees (512, 512, 272 and 136), in no order and by no formula. What the player sees is up to 6 cm beside them. AimPort does not contain them: a scenario is played with those in the files of the installed game (C-113). Where nobody can read these, it takes regular ones with 32 by 8 sides around a ball, and says that they are only close. The corners of the game are in the middle 0.5 to 0.75% of the radius beside these, and 2% at most **[measured]**. With 64 by 16 sides, that is 0.2 to 0.6% and 1.6%, but a run takes 3.5 times as long. 111 of 2,046 installed scenarios have such a brush. Conversions build their own solids (`core/geometry/src/solid.rs`). Since 2026-12-30, these have the sides of the game too: 32 around a `Cylinder`, a `Tube`, a `Sphere` and a `Dome`, 8 rings from the flat side of a half ball to its top, as `Sphere` has 16 from pole to pole, and 24 sides around a `Cone`. The `Dome` of the game itself has no rings: its 258 corners are in no order. `WideCapsule` is 0.5029 wide from its middle and goes from -0.4996 to 0.5004, and `TriPyramid` has its corners where those of the game are; until 30 December 2026, both were rounded to 0.5 and to thousandths. Until then, all of them had 16 sides and 6 rings. That decides what an invisible wall and a hollow dome become in Aimbeast, because AimPort builds one plate for each flat side: 49 of the installed scenarios have an invisible cylinder, 45 a dome, 33 a ball, 23 a cone and 92 a tube. What everybody sees becomes a round block of Aimbeast, with 64 sides **[measured in the game's files]**. A `Pipe` keeps the 16 sides that it had, because the one of the game has 16 too (`pillar` in `constants/kovaaks/meshes.json`). A ball is one body, so there is no seam on which somebody who slides over it could get stuck. A cylinder, a ball, a cone and the uppermost ring of a dome know their sides from their shape, and AimPort does not look for these by the corners any more: near the top of a ball, a corner misses the side beside it by less than what counts as rounding there. A cone or a dome that is mirrored in its height is the same shape on its head. A test compares all shapes with the sides of the game, and has a list of those that still differ (`walls_are_where_the_game_has_them`). `Dome` is in it because of one ring: the uppermost one is a single body, which has no seams but has to be flat inside. It is at 90% of the height there, and the game has 88.3 to 90%, up to 18% of the radius from the middle. Aimbeast gets plates for this ring too, so that only matters where AimPort counts something with the solids of a map itself. Steps have no sides between each other, and those of `StairsB` are six wedges that only touch at lines, as in its mesh. Bodies, floors, room, lines and projectiles all meet these. The conversion still builds the same meshes of a few convex parts, because
Aimbeast has its own blocks (`SM_Cylinder_2x2`, `SM_Tube_2x2` and `SM_Sphere_2x2` have 64 sides around), and full bodies stay as they are.

**Way out of a full body [read in the code]** (0x18004beb0, 0x1800a7080 and 0x180015860 in `PhysX3Common_x64.dll`, which is the same in both games). There are two rules, one for a way that begins in the body, and one for a body that only stands in it, such as when somebody appears:

- As long as the line between the middles of the round ends of a capsule is outside, the direction leads straight away from the nearest place. For a way, the edges of a box are round for that, by 0.15 of its shortest half side (0x18004e910). So the direction turns earlier there, and somebody at an edge is less deep. If that leaves no depth at all, the larger capsules below
  tell the way.
- If even this line is inside, the shortest way counts: out of a side, or across an edge of the body and the line at once (0x1800228b0).

Both are the rules of a box. A full body that is no box (`CornerA`, `CornerB`, and most full props) has some of its own:

- For a way, its edges are round by a tenth of a box inside of it (0x18003ffc0). That box is around the middle of the mass of the body and begins as a cube that reaches to the nearest side. Then it grows along each axis as far as the sides let it, and the shortest of its half sides counts (0x18001af30, 0x18001b360 and 0x18001b3e0 in
  `PhysX3Cooking_x64.dll`). The files of the game keep that length. AimPort computes it from the corners, which gives the same number for 1,388 of 1,450 bodies in the files of brushes and props **[measured]**. The others are larger files that the comparison could not read, and near-boxes, where the last digit of a corner decides.
- For a capsule that only stands in it, the direction is always the one in which both are the least far in each other, also if the line is outside: out of a side, or across an edge of the body and the line (0x180024560, 0x180140250). Corners do not count, so somebody who is only near a corner is moved a little too.
- For a ball, it is the nearest side, if the middle is inside (0x180027060). That is also the rule of a box (0x180026960), where of equal ones up and down come first, then ahead and back, and of two opposite ones the second.

If two bodies have the same middle, or nearly (10⁻⁶ cm² apart), one is moved ahead along the x axis (0x18001f490, 0x180024300, 0x180026f10). For a way of a character that begins like this against another one, the direction leads up (0x180038f60).

Two things depend on the order in which the files of the game list the sides of such a body: where a round corner is if more than three sides meet there, and which of several equal ways out counts. AimPort takes its own order.

**Way out of triangles for a body that stands in them [read in the code]** (0x18007e620, 0x180080e80 and 0x180027b90 there). It has nothing to do with the four pushes above. Each triangle in front of which the middle of the capsule is pushes it at each place where they touch: at the round ends, and where the line in the capsule crosses an edge. The direction is that of the triangle, or
straight from an edge that sticks out. If the line itself goes through the triangle, it is the shortest way out of that (0x18007f460), and each triangle of a flat side has its own. A triangle is a little larger there, by a thousandth of its height beyond each edge (0x180080150). For the four pushes, it is only 10⁻⁷ of that (0x18012c4a0). Of all pushes, the longest one to each side of each axis of the room counts, and the middle between both if there are two. So somebody who stands in the middle of a narrow gap is not moved.

A ball has its own rule there (0x1800275b0, 0x1800936c0 and 0x180092cb0). Each triangle in front of which its middle is pushes it straight away from the nearest place, or out of the triangle if the middle is in it. Triangles whose nearest place is inside of them come first, and then the others with the nearest one first. One of these
does not push if the edge or corner that is its nearest place also belongs to a triangle that came before. All pushes together count as for a capsule.

**Rounding decides that at seams [read in the code, and compared with the library]** (`obstacles/pushes.rs`). The library reckons with numbers of 32 bits. If the line in a capsule goes through a triangle, the square of the distance between both should be 0, but is up to 0.001 after rounding, and only up to 0.000001 counts as through (0x180161b30).
Above that, the library takes the direction of the triangle, so a capsule that stands in a platform is often led up and not to the nearer side. So AimPort does the same steps with the same numbers of 32 bits, for capsules, for balls, and for the question whether one of them touches triangles at all (0x18010a5a0, 0x18010a530). What else the last bits depend on:
- **The turn of a mesh** is normalised twice: by the engine, which keeps the quaternion that it gets (0x142bb9d40 in Aimbeast, 0x142b99990 in KovaaKs), and then by the library for each body (0x180037020, 0x18003f070). It never goes through three angles on this way.
  In KovaaKs, a turn has a longer way before that: the game makes a quaternion of the three numbers in the file, then angles of that again, and at last the quaternion that the block gets, with its own sine, arc sine and arc tangent (0x1409db4e0, 0x1409e0210). AimPort does the same steps (`geometry::turns`, `map/turns.rs`), but only for the way out of triangles.
  A container of Aimbeast gets its whole place with the quaternion each time (`Container` 93, 106 and 308), so it is normalised twice like a block.
- **The turn of the body** that has the capsule. It says to which side that looks, which changes the last bits of an upright line (0x1422cb720 in Aimbeast, 0x14231e890 in KovaaKs).
  A body that moves has the turn that the engine keeps for it, also where it only touches something (0x142b10840, 0x142b99990). The search for a free place at a teleporter takes the new turn after the one from before and the opposite of that. Rounding leaves a little of these two, and nothing is normalised after it
  unless a scale is negative (0x142d431e0 in KovaaKs, 0x142d51200 in Aimbeast).
- **The sum.** The ways out of several bodies are added with 32 bits (0x142d40e60).
- **The corner at which each triangle begins**, and how the sides are cut. For the plain boxes of Aimbeast, that is in `constants/aimbeast/cuts.json`.
- **The corners.** The five boxes among the meshes of Aimbeast are exact ones that are turned by a quarter around the axis forward, in the number of 32 bits after the one that is the nearest to a quarter. So a corner is at 99.99993 cm and not at 100. AimPort reckons that itself. Both were checked at all five meshes. Where that comes from is not known,
  but such a turn is typical for models from Blender [inferred].
- **Mirrored meshes.** Two corners of each triangle change places, but not the marks of its edges (0x180080c60), and for a ball not the numbers of the corners either (0x180093460). So there, the library takes the wrong edge or corner for one that sticks out or is known.

**The ground below a spawn point [read in the code]** (Aimbeast, `AI_Spawn` 12 to 20, 0x142b0afd0, 0x180100db0). The game keeps the place that the library reports for a line of 100 m straight down. The library brings the line into the mesh before anything stretches that, and the place back from the triangle, so it is up to 0.00005 cm beside the point, and its height is rounded too
(`Obstacles::place_below`). A triangle counts a little beyond its edges, but the library first asks for boxes that are only 0.0005 larger than what is in them. In KovaaKs, no place that is looked for this way comes from a line: teleporters and spawn points have theirs from the file.

**Compared with the library** that comes with the games, in a program of its own and without a game:

| What | Cases | Differ |
|---|---|---|
| each step on its own, bit by bit (0x1800a3ee0, 0x1800a36c0, 0x1800a12d0, 0x1800c2900, 0x18007f460, 0x180080e80, 0x1800c1d40) | 40,000 each | 0 |
| the whole search for a free place, for capsules at turned, stretched and mirrored platforms | 64,000 | 0 |
| the same at seams of two to four platforms | 20,000 | 0 |
| both again, with the platforms as a played scenario has them | 38,000 | 0 |
| the same for balls | 64,000 | 0 |
| the same for containers, where the file has them and after they have moved | 30,400 | 0 |
| the way from the three numbers of a file to the turn of a block, bit by bit, against the code of KovaaKs itself (0x1415501f0, 0x141554360, 0x141553770, 0x1414ad670) | 60,000 each | 0 |
| a line against the triangles, three quarters of them close to an edge or a corner | 60,000 | 71 |

Of these 71 lines, 52 meet the edge between two triangles exactly. Both are equally far then, and the library reports the one that its tree has last, but AimPort the first one. For a line straight down to a level platform, both are in the same plane. The other 19 pass an edge of a stretched mesh within 0.0005 of it, where it depends on which triangles
share a box of the tree. AimPort asks for a box around each triangle.

**Not the same.** While a container of Aimbeast is on its way to its next place, that place comes from our numbers of 64 bits. The blocks of Aimbeast that are no boxes know their places and turns, but not the triangles of the game. The four pushes of something that moves (0x180033880) stay in 64 bits: the library takes the direction of the triangle there whenever the nearest place is inside of it, so no rounding decides the way. Only for the line of a capsule that goes exactly through an edge that sticks out, it was not followed to the end whether rounding does. The direction in which a body looks also has 64 bits here until it becomes a turn, so the last bit of that turn can differ.

**Where something touches [read in the code]** (0x142af0d30). The engine takes the place that the library reports, and without one the middle of the body as its way begins.

- **Triangles on a way.** The place is the one of the triangle that is the nearest to the whole line in the capsule at the end of its way (the end of 0x180156000, 0x1800a5550), so it can be below the feet although the capsule touches a wall above them. If both ends of that line are in front of the triangle, the nearer one counts, and the second one if both are
  equally far. A capsule that stands along an upright wall is as far from it everywhere, but its turn is rounded, so one end is some millionths of a centimetre nearer. AimPort does the same steps with 32 bits (`places.rs`).
- **Triangles from the beginning.** The place is that of the last push (0x180033880). If nothing pushes, there is none (0x18010f090).
- **Full bodies on a way.** If a capsule lies flat along a side of a box, the library compares both as a whole (0x18003b350): with half of the height H of the box and h of the line, the place is H / (H + h) of the way from the middle of the box to that of the capsule. A height of 80 becomes 57.1 with 100 and 40.
- **Full bodies from the beginning.** The body is a little smaller for that and its edges are round (0x18004beb0). The place is the nearest one of what is left, moved out by what is missing.

Compared with the library that comes with the games, in a program of its own and without a game: the nearest place of a triangle is the same in 60,000 of 60,000 cases bit by bit. For whole ways, it is the same in all cases for balls and wherever a capsule touches with one of its ends, for boxes and convex
bodies as well as for triangles that both take. Only where a capsule lies flat along something, it can be another one of those that are equally near: in 0.3 to 3% of all ways against full bodies, and in 1 to 6% against triangles, because nobody knows how their sides are cut. No movement asks for
the height there except whether a step is not above the upper end of the capsule, which holds for both.

**Way out of what somebody only touches [read in the code]** (0x142b17780). It is the same for a ball, such as a projectile or a wide shot: the direction leads back along the way only as long as the library decides which body counts, and then the rule here tells it. If triangles do not push a body out, the game tries it with a capsule that is 0.25 cm larger, and then 1.75 cm (0x142b172b0). Only its radius grows, and the straight part between its round ends stays as it was. It takes their direction and what is left of their depth, and at least 10⁻⁴ cm. If they do not help either, the direction is that of the
triangle in front of which its middle is the farthest, among those that it touches (0x142b1a550, 0x142b086b0), and it is not moved. Otherwise the direction leads away from the nearest place of the block, or from the middle of the box around it.

**In which order the engine hands on what it finds [read in the code]** (0x142b17120, 0x142b10840, 0x142b0b4b0, 0x142ae6550, 0x142ae72c0). A body that moves asks once for each of its shapes, but leaves out triangles, and puts the answers one after the other. A projectile has one shape, its ball. Hits of a way are sorted by how far they are, and of two that are equally far, the one that blocks nothing comes first. A body that moves hears about all that it is in and at most one more, so the order of the library stays for these.

**Which of several bodies counts [read in the code]** (0x180052110, 0x1800519b0, 0x1800e3aa0, 0x1800e44a0 and 0x1800d2380 in `PhysX3_x64.dll`, which is the same in both games). The library keeps all bodies in a tree. It divides them in two at the middle of the box around all of them, along the axis on which their middles are
spread the most, and goes on with both halves until four or fewer are left. If all are on one side, it halves them by their number. The box of each body is 1% larger than the body, and that of a slanted block is the one around its turned mesh.

- A way first asks the half that is behind in its direction. Within a group of four, the order is that in which the game added the bodies. That is the order of `objects` in a JSON map: the game goes through that list, and makes each brush or prop with all of its settings before it reads the next one (0x1411145a0, 0x1409c0820, 0x1409c0b10, 0x1409d8f60). A cut block gets its body at once too, because nothing turns on that it is prepared later (0x140a09e90, +0x479). The reader of old maps goes through the lines of the file one after the other, and makes a brush as soon as its block of lines ends (0x141116c40, 0x141118160, 0x1411187a0, 0x141118900).
- The tree also has the zones of the map, where the list of objects has them, and before all of these what kills below the map, which belongs to the empty level. A zone that hurts or kills has two places there, one after the other, because its mesh is that of a `Cube` and also has triangles. A block or prop with full bodies has a place in the tree for each of these, and then one for its triangles (0x142ea2320): the engine marks all shapes of an object for queries in the same way (0x142e9dfe0, 0x14231e580), and the library gives each one with that mark a box of its own, in the order of the shapes (0x1800579b0, 0x1800ced50). Blocks that stop only some things are in the same tree as all others. AimPort builds one tree
  of all that (`Ground::new`). What has no body, such as scenery, spawn points, waypoints, text labels and the sky, is not in it.
- If the way begins in several bodies, the first one that it asks counts, whatever the depth. If it only touches them, or meets several at the same place, the last one does.
- A character or a projectile that moves hears about all bodies that it is in, but only about one that it meets later (0x142b0b9c0, 0x142e97340). Of those that it is in, the one counts whose way out leads the most against its way (0x142b6e5d0). If two lead against it equally, the one counts of which the engine hears first. That is the order of the tree, and then that of its sort by the time (0x142ae72c0), which leaves up to 8 hits at the same time as they are and mixes more of them: it divides a list at its middle one, and takes a heap if that goes too deep (0x142ae6db0). AimPort does the same (`Pile::arrange`).
- **What only touches a way** is in that list too, and moves the bodies in it: the sort swaps places. If a zone that is met later stands before two bodies in the list, these two change places, also in a short list. A shape touches a way if the weaker one of two answers is a touch: its own to the kind of what moves, and that of what moves to its kind (0x142e95d70). The library
  first collects all touches up to the nearest body that it knows then. At the end it fills the gap of each one behind the last nearest one with the last one of the list, and puts that nearest body at the end (0x180052110, 0x180050b80). In the sort, what touches comes before what stops the way at the same place, and a zone in which the body stands is at its beginning. AimPort does the same (`Pile::cut`, `Solids::touched`). Which zones it are:

| Zone | Kind and answers (`DefaultEngine.ini`, its Blueprint) | The capsule of a character | A projectile |
|---|---|---|---|
| what kills below a map (`TriggerRespawner`) | `WorldDynamic`, touches everything but looks and projectiles | touches it | -, it ignores projectiles |
| jump pads and teleporters | `Destructible`, with the answers of any box: touches the kinds of the engine (0x142b80c70) | touches them, but with `DisableCharacterCollision` it ignores their kind, which is also its own (0x1410717e0) | -, it ignores that kind |
| zones that hurt or kill (`SpawnableHurtKillVolume`) | `Destructible`, touch only `Pawn`, which is the kind of the parts of a body | - | - |

  The capsules and the shapes of other characters are in the list too, for a capsule as well as for a projectile (C-074). AimPort sorts them together with the map (`Obstacles::halts`, `Solids::hits`). **Limit:** the library puts characters into the tree in an order that nobody can know from a scenario, so AimPort has them behind the map.

Both games choose the same kind of tree for bodies that never move and for those that can (0x142ed0950 in KovaaKs, 0x142ee4eff in Aimbeast). The blocks of a map in KovaaKs belong to the second kind, like the characters: their parts can move as far as the engine knows (0x142b80af0 sets that, and nothing of the map creator changes it).

**What nobody can know from the files.** Characters and projectiles are in the same tree, and everything that moves makes the library build a new one while the game runs. It does that in steps, one part in each frame, and the new tree has all boxes where they were as it began. So these three things decide how it is divided, and none of them is in the files or in the code:

- how many frames the game has drawn since the level was loaded, which says when the last tree began,
- where each character and projectile was in that frame,
- which places in the list of all bodies are free, because somebody vanished before: the last one takes the free place (0x1800cfdd0).

They only matter if two bodies are met at the same place or a way begins in several, and only if a character changes how the blocks around it are divided. AimPort builds the tree from the map alone, and asks the characters after it. The order of characters among each other depends on the same things, so the one in which an explosion hurts them is open for good. Only its owner comes first for sure (0x141081530).

**The outside of meshes.** A mesh of the game has no sides between its parts. The brushes have the sides of the game's own meshes (`constants/kovaaks/shells.json`). Props are built from simpler shapes here, so AimPort takes away what is inside of other parts of the same prop. Lines and balls that meet the triangles of a prop then only meet its
outside, and so do looks at full props, which ask for triangles too. The triangles of props are not where those of the game are. The blocks of Aimbeast follow the same rule for the parts of one shape.

**Very short frames** (0x14108cd40). If the clock of the run goes on by less than 0.5 ms in a frame (`MinUndilatedFrameTime` in `BaseGame.ini`), a weapon only gets that share of the frame: at 0.25 ms, half of it. So weapons shoot and reload more slowly above 2,000 frames per second. AimPort plays 240, and does not have this rule.

**Start and end of a run** (0x1411eb120, 0x1411eb6a0). The start lets the rest, the reloading, the trigger and the charge of all weapons begin anew (0x14106d980, 0x141093bc0). Here they are new then anyway. Only a run that is given up ends the timers of the weapon in the hands (0x140d40320, 0x14107f260, 0x141093a50).

**Open.**

- Who of two others in an explosion comes first. The shooter always does (0x141081530), and the others follow in the order of the library for the physics, which is not read.
- `ExplodesOnNextAttack` with a rotation: AimPort drops a projectile whose time is over if no shot of its weapon can wait for one. If the bot then becomes another one whose shots can, the game would still explode it.
- `SetSkipHandleDamage` (0x141407fb0, `+0xe95`) lets a character take no damage, but no Blueprint that was unpacked calls it. `OverrideInvulnerable` (0x1410700a0) belongs to the free play mode, which AimPort does not play. `bTheMetaInvulnerable` (`+0xe90`) does the same, but the program never writes it, and no Blueprint of the game names it.
- What a projectile does that waits for `DelayAfterEnemyContact` while it touches the body is a rule of the engine that nobody has read.

## C-110: Hits on the model of a character

`MeshHitDetection` of a character profile lets shots hit the model that somebody sees, not the shapes of `MainBB` and `ProjBB`. All of this is from the code of KovaaKs 3.9.16 and its files [read], unless it says otherwise.

**What is there to hit** (0x141071190). As the game loads a profile, it takes the collision of all shapes of the body away, also of those that only projectiles hit. Without `MeshHitDetection`, it gives it back to those that the profile uses.
With it, only the model has some: its object type is `Pawn` like that of the shapes, so rays, projectiles, explosions, the balls of abilities, the objects of a map and the search for a free place meet it like them. The capsule that moves a character stays the same.

**Which model.** That of `CharacterModel`, and no setting of the player replaces it then (0x141068790). `bCanUseSkeletalMeshHitDetection` of a model only decides whether the editor of the game shows the checkbox (`CharacterTabBoundingBoxes`), and nothing
asks for it in play. So a scenario can use all models:

| Model | Capsules | What its head is for rays | For projectiles |
|---|---|---|---|
| `Meso`, `Ecto` | 12 | `Rig_Neck` | `Rig_Neck` |
| `Endo` | 17 | `Rig_Neck` | `Rig_Neck` |
| `Stylized Ecto` | 11 | `Rig_Neck` | `Rig_Neck` |
| `Anime Girl` | 12 | nothing | `neck_01` |
| `Pigeon`, `JackOLantern` | 2 | nothing | nothing |
| `Pill`, `Diver`, `Medusa` | 1 | nothing | nothing |
| `Pumpkin` | 0: nothing can hit it | | |
| those that are made of the shapes (`None`, `Ghost`, `Mummy`, `Witch`, `Stylized Shape`, C-114) | those of the hidden mesh (below) | as for that | as for that |

**The hidden mesh** (`HideSkeletalMesh` and `ApplyTransforms` of `DefaultStaticCharacterModelBP`, 0x1410705b0, 0x141071190, 0x142b9b0d0). A character always has a mesh with bones. A model that is made of shapes only hides it, and that only changes the picture. `MeshHitDetection` gives this mesh its collision (one that never got a profile has it as well, see "Its mesh counts too"), whatever the
model is. So shots hit what nobody sees. It is where the last model with bones has put it in the character, with the size and the pose that it had there. A character that never had such a model has the mesh of `Endo` (`S_Endo`, `CharacterMesh0` of the Blueprint `FPSCharacter`): in its middle, as big as in the files, in their
pose and turned by 270 degrees. Its feet are in the middle of the character then. For projectiles it has no head, because no model has named one.

**A name that the game does not know** (`SetCharMesh`, 0x14104b5b0, 0x14104bd70). The shapes get the meshes of `None`, and the mesh with bones shows itself. Then the game finds no model and does nothing else, so what the last model has left stays:

- The mesh, its place and its size are those of the last model with bones, or those of `S_Endo` if there was none.
- Its animation goes on. If the last model was made of shapes, it still stands still (`bPauseAnims`), but shows itself now. `S_Endo` has none.
- The head for projectiles is the bone that the last model with bones has named (+0xa88, 0x141071ff0). Nothing takes that away, also not a model that is made of shapes. At first there is none (0x14105d270).
- No table is asked for the place of a weapon, so it is where the hand is, as with a model that is made of shapes.

This only matters for scenarios with a wrong name, and no installed one has any. The arena does the same (`Model::is_foreign`).

**Heads** (0x141088cb0, 0x14106e330). A ray hits the head if the bone that it hits is called `Rig_Neck`. A projectile asks for the name that the model gives (`HeadShotBoneName`). So nobody can hit the head of `Anime Girl` with a ray.
`HeadshotOnly` and the weapons that do not know heads work as with shapes.

**How big it is** (`DefaultSkeletalCharacterModelBP`, `AnimeSkeletalCharacterModelBP`, 0x14106f0f0). To the sides, a model is `MainBBRadius` divided by half of its own width. Upwards, it is the height of the profile with its head divided by its own height. A ball counts
as high as its radius there, not as twice that. `Anime Girl` takes the smaller number for all directions. The feet of a model for people are half of the height of the profile below the middle of the character. Others have a fixed place, times their scale. All of them are turned
by -90°. Crouching changes none of this: the animation bends the legs, and the capsules follow the bones.

**A capsule on a scaled bone** (0x142e93a10, 0x142e8a520). The scale of the model counts in the directions of each bone, not in those of the model. The radius gets the bigger one of its first two numbers and the length with both ends the third one,
whichever way the capsule itself is turned. The radius is never bigger than half of that length, and nothing is smaller than 0.1 cm. If the three numbers are the same, that of the bone counts too (0x142e9ea40).

**When the capsules move** (0x142eb99f0, 0x142f8efe0, 0x142b95d60). As soon as the character moves or turns, all capsules go with it, in the pose of before. A new pose comes in the same frame after the character has moved (0x142aff4a0), and the model then looks again for what it touches
(0x142eabd70). That only happens if the game has drawn the model within the last second (0x142bc6630, 0x142bc5bf0). Otherwise the bones keep their last places, and only the clock of the animation goes on (`VisibilityBasedAnimTickOption` is `AlwaysTickPose`, 0x142ae8470). So a bot behind the player keeps its last pose.
Neither of the two questions asks whether the character is hidden (0x142b9c470, 0x142b9c530). So after a death, its bones go on for that second too, and then only the clock.

**What counts as drawn** (+0x284 of the mesh, `LastRenderTime`). It begins at -1000, so a new character keeps its first pose until it was in a picture. The renderer writes the time of the world there (0x141e51590) in two cases:

- **In the picture** (0x141ee6c40). First, the frame of the model has to reach into what the camera sees (0x141ee1450). That has four sides and begins 1 cm ahead of the camera (`NearClipPlane`), without an end (0x142be00b0, 0x142f68ff0, 0x142aeeef0). The frame is a box and a ball, and both have to reach in (0x142be1800, 0x142be1ac0).
  Only the test for what is hidden behind something takes boxes that are 1 cm larger to each side (0x141e304d0). Second, the graphics card has to have found that the model is not hidden behind something, by asking for its box in an earlier picture (0x141ef7760, 0x141ec1bb0; `r.AllowOcclusionQueries` is on).
- **In a shadow map** (0x141f14fa0, 0x141f15640). The light of `KovaaKSandbox` moves and casts shadows in four steps of distance. A model whose shadow could fall into the picture counts too, also if it is behind the player itself.

**The frame of a model** (0x142b86f00, 0x142ba9240). The game measures it when the model gets a new pose (0x142eabd70). It is around the capsules if the model has the same scale in all directions (0x142ea3960), at least 1 cm wide along each axis. Otherwise, or without capsules, it is that of its mesh with that scale, moved
as far as the first bone is from where it is without an animation (0x142b958a0). Until the next pose, that frame only goes along with the model: The box around it grows when it turns, and the ball keeps its radius (0x141546de0).

- **While nobody can see the mesh**, a new pose gets the frame of the mesh too, whatever its scale is (0x142b9c330 in 0x142ba9240): after a death, on the way back of a recall ability, and while the character shows a model that is made of shapes. So a bot comes back with the frame of its mesh, until it is drawn and gets the next pose.
- **A new bot can be seen at its first pose.** It gets its profile while the game still makes it (0x141034450, 0x142a04270), 10,000 cm above the middle of the map, and only its Blueprint hides it after that (offset 1333). The next bot of a rotation gets its model while it is hidden.
- **Where the mesh is at the first pose.** A new class of animations gives it one more pose, after it has got the place and the size of the model (offsets 219, 680 and 779 of `Apply`). If the class stays, as from `Meso` to `Ecto`, the frame is that of the first one, at the place and in the size of the last model (0x142b98e10).
- **A paused animation** still gets the same pose again while the model was drawn within the last second, with a new frame around it (0x142bc6630, 0x142b9c530).

**The player's own model** (`SetCharMesh` of the Blueprint `FPSCharacter`, 0x141071380). Unless `ThirdPersonCamera` is on, its owner does not see it (`SetOwnerNoSee`). The renderer then finds nothing to draw for the camera of its owner (0x142f069c0), and it casts no shadow either (0x142f06800). So it is never drawn, and keeps its first pose.
With that camera, he sees his model, but not while he looks through sights. For that, the game hides the meshes of a list (+0xaa0 of the character, 0x14106fce0), into which a model with bones puts its mesh (`Apply` of `DefaultSkeletalCharacterModelBP`). The shadow would only stay with `bCastHiddenShadow`, which neither the constructors (0x142b54110,
0x142ae8470, 0x14105d270) nor the Blueprint `FPSCharacter` turn on.

AimPort does the first test of the first case for all models that the player can see, at the end of each frame, with the camera, the sights, the field of view and the shape of the picture of the player. The rest depends on the graphics card and on the quality of shadows that the player has chosen. A model that is hidden behind something counts as drawn here, and its shadow does not. The renderer works
on the picture of a frame while the game already plays the next one, so the time can also arrive one frame later than here. A film without a player at the screen has a 16:9 picture with the usual field of view.

**What it touches.** The objects of a map notice the whole model as one part. The ball of an ability notices each capsule on its own (0x142b513b0, 0x142b578e0).

**When the bones move** (0x142aff4a0, 0x142b96a80). A pose waits for the movement of its character. So all movements and all projectiles that already fly come before the first pose, and the recordings and the projectiles that are new in the frame after the last one.

**Models without an animation** (0x142b9c470, 0x142b958a0, `SetAnimationBlueprintClass`). `Pill`, `Pigeon`, `Diver`, `Medusa` and `JackOLantern` name none in their files. They always stay in the pose of these files. That also holds if the character had another model before: the game keeps the class of its animation, but only makes something of it for the skeleton that it was made for (0x142b94170), and the skeletons of these models are others.

**Balls of abilities** (0x142b7b730, 0x142b578e0, 0x142b607a0). When such a ball moves, it finds each capsule of a model on its own. When the character or his bones move, his model finds the ball itself (0x142eabd70), but only once and as a whole. The ball forgets that when it moves the next
time, and finds the capsules anew. Each find is a try to hit, so somebody behind a wall gets more tries than with shapes.

**The pack of `Anime Girl`** (0x14104b5b0, 0x14104bc80). Nothing asks whether the player owns it when a scenario names that model, and its files are in the archive that everybody has. Only materials and props of maps ask for the pack (0x141012a20, called by 0x141120e40 and 0x1411215b0).

**What AimPort plays.** All of this, for all models, as far as the files of the game can be read. The capsules, bones, sizes and animations are content of the game, so they are not in AimPort. The app reads them from the game that is installed on the same computer (below), and moves the bones by C-111. Without
these files, nothing can hit such a character, and `Scene::unplayed` says so, with the reason if they could not be read. Only `Pumpkin`, which has no capsules at all, is played without them. The model does not stand in the pose of its files instead, because no character with an animation does.
That also holds for the shots of somebody who plays in the app.

**What is read from the installed game** (`platform/archive`). AimPort only reads, and keeps nothing after it ends. `constants/archive.json` has the places of the archive, of the lists of models, of the tables of weapons and of their meshes. Everything else follows from what the files name:

| From | What |
|---|---|
| the lists of models (`Default_CharacterModelPack`, `Anime_CharacterModelPack`: `Models`) | which models there are |
| the file of each model (`CharacterModel`) | `Name`, `MeshBodyDiameter`, `MeshFullHeight`, `ModelOffsetType`, `FixupMeshPositionalOffset`, `HeadShotBoneName`, `CharacterModelBlueprintClass`, `AnimationBlueprintClass`, and which mesh and physics asset it uses |
| the mesh (`SkeletalMesh`) | its bones: name, parent, place, turn and scale without an animation, and which skeleton it has |
| the physics asset (`SkeletalBodySetup`) | the capsules of each bone (`SphylElems`) |
| the skeleton (`Skeleton`) | which bones keep the place that they have in the mesh (`TranslationRetargetingMode`), and the bone that carries the weapon (the socket `HoldRight`) |
| the class of animations (`AnimationBlueprintClass`) | which sequences and blend spaces it uses, which hand reaches for which (`TwoBoneIK`), and which bones it moves by itself (`ModifyBone`) |
| the blend spaces (`BlendSpace`) | both axes, the sequences with their paces, and the corners of the grid |
| the sequences (`AnimSequence`) | length, number of frames, pace, whether it only says what changes, and the keys of each bone |
| the tables `DT_WP_Meso` and `DT_WP_Anime`, and the meshes of the weapons | where each weapon is in the hand, and where the other hand is on it (the socket `LeftGrip`) |

The archive has the format 11 of the engine. Its index says at which byte a file begins, how long it is, and whether it is compressed or encrypted. In 3.9.16, the index and all 70,297 files are neither, and no file with signatures is beside it. AimPort can also read files that are compressed with zlib. It never asks for a key: if the
index or a file is encrypted, or compressed in another way, it says so and goes without. The same happens with each value that it does not expect, such as another version of the format, a body with other shapes than capsules, or a sequence that is packed in another way. So an update of the game can
take these hits away, but it cannot stop the app. If only the animations cannot be read, the models without one are still played.

**Checked** with the files of 3.9.16, by a program outside of this repository. The 1,377 numbers of the ten models with capsules and the 2,862 numbers of the blend spaces and weapons are the same that another reader finds (UAssetGUI). The poses of the sequences are compared with the game's own functions (C-111). Reading everything takes
70 ms: 40 ms for the index, and 30 ms for the models with 191 sequences and 24 blend spaces. 600 damaged copies of an archive with these files each gave a sentence and never a crash.

**Open.**

- What only the graphics card and the settings of the player decide about "drawn" (above): what is hidden behind something, whose shadow is in the picture, and whether the picture of a frame counts in the next one already or one later.
- Where the poses come among the own steps of the characters. The game computes them on another thread (`a.ParallelAnimEvaluation`, 0x142b8b8c0), and they count as soon as that is done. So a shot of a timer, such as a later one of a burst,
  can meet the old pose or the new one. AimPort always takes the new one.

## C-111: The poses of the models of characters

The capsules of C-110 follow the bones, so they need the pose that the game shows. This section says how the game makes it out of the sequences in its files. All of it is read in KovaaKs 3.9.16. The general parts are in
`core/simulation/src/poses`, and when the arena uses them in `core/simulation/src/arena/dance.rs`. What the two classes of animations of the characters do with them is in `core/trainers/kovaaks/src/play/poses`, with their rules in
`constants/kovaaks/poses.json`. The sequences, the blend spaces, and where weapons are come from the installed game (C-110).

**What the pose is made of.** `S_MesoFPSChar_ABP` (`Meso`, `Ecto`, `Stylized Ecto`, `Endo`) and `S_AnimeFPSChar_ABP` (`Anime Girl`) have the same graph with their own sequences. Their Blueprints are the same too, apart from how they get at the values, and from the gun list of `Anime Girl` in `Idle`, which begins the sequences of a weapon anew at each change (`bResetChildOnActivation`). That is missing, and nobody can see it, because each of these sequences has a single key:

| State | Upright | Crouched | Added |
|---|---|---|---|
| standing | `Idle` | `Crouch_Idle` | the weapon, and turning on the spot (`TurnRight` or `TurnLeft`) |
| running ahead | blend space `Run_Forward_BS` | `Crouch_Walk_Forward_BS`, 1.3 times as fast | the weapon |
| running back | `Run_Backward_BS` | `Crouch_Run_Backward_BS`, 1.3 times as fast | the weapon |
| in the air | `Jump`, always at the second that `JumpPoseAlpha` says | the same | `Floating`, and the weapon |

- **Upright and crouched** (`TwoWayBlend`, 0x14268da20, 0x14266c3f0) are mixed by how far the character is on its way down (`CrouchAlpha`, the curve that also makes it lower). One with a share of less than 0.00001 stands still and is left out.
- **The weapon** is a blend space over the waist (-60° to 60°) and how far up the character looks (-90° to 90°). There is one for each kind of weapon. A change takes 0.1 s. Each state has its own, and a kind that does not count stands still.
- **Running ahead** goes by the direction and by 400 times the speed divided by the highest speed (0x141042e80), or by 0 if that is 0 (0x143176d00). Running back takes the speed itself. The least speed for running is 1 cm/s.
- **Feet of `Anime Girl`** (`ModifyBone`, 0x14265e710). While she stands upright, both feet get a fixed place, and one is turned in addition. Her pelvis keeps the height of the mesh (above), so when she crouches, her feet go up and not her body down. The game's own function does the same with her data: the pelvis is 93.5 cm high in both `Idle` and `Crouch_Idle`.
- **At the end**, the left hand reaches for the weapon (below). After that, the slot for montages changes nothing in scenarios (below).
- **A state that nothing is left of** begins at the start of its sequences when it comes back (0x142a5a820, 0x14267c1d0).

**The kind of weapon** comes from `3rdPersonWeaponModel` of the weapon in the hands (`GetCurrentWeaponType` of the Blueprint `FPSCharacter`), without regard to capital letters. `AK47`, `Famas`, `M4` and `SCAR` are rifles, the three snipers and the three shotguns are one kind each, and `SMG`,
`Six Shooter`, `Minigun` and `Dual Pistols` have their own. `Pistol`, `None`, no weapon at all and all other names hold a pistol. The aim down the sights changes nothing, because the game asks for the profile from the hip.

**When** (0x142b90af0, 0x141062590). A character that gets a model has its first pose at once, as in a frame without a length. After that, the pose follows in each frame after everybody has moved. It takes speed, direction and falling from that movement. The waist, how far up it looks, the pose in the air and the
way down are those of the last step of the character before it, because that step only comes after the pose.
While nobody can see or touch a character, as after its death or on the way back of a recall ability, its Blueprint leaves its step early (offsets 5156 to 5281 of `FPSCharacter`). So its feet, its waist, how far up it looks and how high it was stay as they were, until it is there again. Its animation goes on with these values.

**The next bot of a rotation with the same model** (`SetCharMesh`, 0x1410705b0, 0x141050cb0, 0x142b9a920, 0x142b98e10). A change of the profile puts the model on again. But the engine does nothing if the mesh is the same one, and nothing if the class of its animations is the same one. So the animation goes on: its states, its sequences and where the
left hand is. It only hears of the new weapon, whose kind changes within 0.1 s, and whose place it measures 0.1 s later unless it already waits for that. Each model has a mesh of its own. With another one, it begins anew as above.

- Models that are made of shapes (`None`, `Ghost`, `Mummy`, `Witch`, `Stylized Shape`) have no bones. They only hide the last mesh and pause its animation (`HideSkeletalMesh`, `bPauseAnims`). While it is paused, nothing in it goes on (0x142b9c470), and a pose that is made again is the same one, because the arm only gets its target when the animation goes on (0x14268d7c0, 0x142658690). If a later bot has the model of before again, its animation goes on from there.
- A paused animation still hears of each weapon, and its 0.1 s pass. The place of the weapon comes from the name of the model that the character has now, not from the mesh (`UpdateThirdPersonWeaponModel`, 0x14104bd70). Models that are made of shapes have no `GetWeaponModelOffset`, so the weapon is where the socket is, without a turn and with the scale 1 (0x1413b8930). The hidden mesh keeps the size of its own bot.
- `MeshHitDetection` has nothing to do with this. If shots hit the shapes of a bot between two others that are hit at their model, the bones of what it shows go on as well (`Member::shown`).

**A timer that only takes a place** (0x141062590, 0x141072110). Each such step of a character that shows a model, other than `None`, also sets a timer of 0.5 s anew, with or without `MeshHitDetection`. When it runs, it notes how high the character was, which nothing reads. But it is among the timers of the character (C-107), where the stopped ones of the steps before stay
until they are the first ones. This changes which of two other timers with the same time runs first, so the arena sets it too (`Clock::Looks`). The first timer of the heap is taken out as soon as its time has come or it was stopped. So there are never more stopped ones than steps in 0.5 s, 120 at 240 frames a second, and the heap needs no more memory after that.

**A sequence at some second** (0x142a6f660, 0x142a6ffa0, 0x142a300d0). Before the game unpacks a sequence, each bone has the place, the turn and the scale of the mesh. In a sequence that only says what changes, it has the place 0, no turn and the scale 0. Then each bone gets what its track says. A track without
places, turns or scales gives the place 0, no turn and the scale 0. But if the whole sequence has no list of scales, the scales stay as they were, except that of the first bone, which is 1 (0x142a2f850). All sequences of the characters that only say what changes have such a list.

- **Whose place.** The skeleton says for each bone where its place comes from. With `Animation`, it is that of the track. With `Skeleton`, it stays that of the mesh. `Meso`'s skeleton has the first for all bones, that of `Anime Girl` has the second for all but one. The game knows three other ways, which no file asks for, and AimPort takes them as an error.
- **Which keys** (0x142a35210). Evenly spread keys go from the start to the end. Others have the number of their frame. Between two keys, places and scales go straight. Turns are added by their weights, on the shorter way, and get their length back.
- **How keys are packed** (0x142a35210, 0x142a3a230, 0x142a37bf0). A head says the format, which of the three parts are there, and the number of keys. The parts have four bytes each, or two bytes each, or four bytes together as a share between two bounds that come first. The last part of a turn is what the others leave over. The files use only these three, and
  a list that is packed as a whole in another way is an error. Which version of these functions runs depends on the processor (0x14041fb70, 0x14041fea0, 0x14041fcf0). AimPort rounds as that for AVX2 does. Older processors differ by up to 0.0003 in the last part of a turn when it is close to 0.
- **Compared** with these functions of the game, which ran in a process of their own (C-027): all 191 sequences at 2,344 moments, 130,354 bones. Places differ by up to 0.00001 cm, scales and turns by up to 0.00001. 41 turns have the opposite sign, which is the same turn.

**Compared: whole poses of sequences** (C-027). The function that adapts a sequence to a skeleton and a mesh (0x142a300d0) ran with the data of `Anime Girl` and `Endo` in a process of its own: 191 sequences at 6 moments each. For all bones that AimPort keeps, places differ by up to 0.000004 cm, and turns and scales by up to 0.0000002.

**Compared: mixing, adding and bending** (C-027). 6,000 made-up cases ran through the functions of the game in a process of their own, and through those here: two poses together (0x1402970a0, 0x140296ff0), a pose that only says what changes (0x142a13ff0), and the arm (0x14263fa90). Places differ by up to
0.0005 cm, turns by up to 0.00007, and scales by up to 0.0000002. The whole pose of a character was not compared with the running game. All five models with an animation were played through nine cases of 5 s: no bone jumps, arms are at most 1.2 cm longer or shorter than in the mesh, and a pose takes about 0.01 ms and no memory. Changes of state and weapon end in the same pose at 30 to 2,000 frames per second.

**Two poses together** (0x142a17270, 0x1402970a0, 0x140296ff0, 0x142a9eb30). Places, turns and scales are added by their weights. A turn that points away from the sum so far counts with the other sign. Only when more than one pose was mixed do the turns
get their length back.

**A pose that only says what changes** (0x142a13f20, 0x142a13ff0, 0x140295340). It is added to each bone as that is seen from the bone that it hangs on. All such sequences of the characters are of this kind (`AAT_LocalSpaceBase`). The other kind, seen from the model, is not built.

**Soft changes** (0x142a149f0, 0x142a29220, 0x142a27b50, 0x142a28f00, 0x142a25160). All shapes are built, except the one that takes a curve out of a file. No node of the two classes of animations names a curve.

**Lists** (`BlendListByEnum`, `BlendListByBool`, 0x14268c960, 0x142668020, 0x142a173e0). One pose comes and the others go. The length is shorter if there is still something of the new pose.

**States** (`StateMachine`, 0x142a65530, 0x142a50b40, 0x142a54b90, 0x142a63b10). Several changes can go on at once. Each new one shrinks the older ones. In a frame, the machine takes ways until none is open or a limit is reached. Both
classes allow 3 in a frame, and the changes of the first frame are over at once (`MaxTransitionsPerFrame`, `bSkipFirstUpdateTransition`).

**Standing, running and jumping.** Both classes of animations have the same four states. The game asks for the ways out in this order, and takes the first one that is open:

| From | To | If |
|---|---|---|
| standing | back | it is faster than the bound, and goes more than 90° to a side |
| | jump | it falls |
| | ahead | it is faster than the bound |
| ahead | back | it is faster than the bound, and goes more than 100° to a side |
| | jump | it falls |
| | standing | it is slower than the bound |
| back | standing | it is slower than the bound |
| | jump | it falls |
| | ahead | it is faster than the bound, and goes less than 90° to a side |
| jump | ahead | it does not fall, and is faster than the bound |
| | back | it does not fall, is faster than the bound, and goes more than 90° to a side |
| | standing | it does not fall |

"Falls" means that its movement falls (0x142b399f0), which nobody without a way of moving does, such as a dead bot (0x14102a1f0), and that it has no platform of its own (`TargetPlatform`, 0x141075e70). Only the brains of training targets make such platforms (`BPBotBrainStandard`, 0x141231b50), and only the manager of the exercises gives a character one (`BPTrainingExerciseManager` with `BPTrainerSessionService`, 0x14125aef0). Seven levels have that manager: `L_Flick_template01` to `06` and `Tracking_P`. The bots of a scenario are only made in the level `KovaaKSandbox` (0x1411df3c0, 0x1410a75f0), which has none and loads no other level. So no challenge has them. Flying is not falling. A character that lands while it runs back takes the way ahead first, and from there the way back in the same frame.

**Where it goes** (`CalculateDirection`, 0x142a2eda0). The angle between the level velocity and where the character looks, negative to the left. It is 0 if no part of the velocity is more than 0.0001, and 90° if it only moves up or down.

**The waist** (`AnimTick`, 0x141062590, called by the Blueprint of the character in each frame). When a character stops, its feet stay where the body looks. The waist follows the camera, which is always 10° to 30° to the right of the feet: at one of these ends, the feet turn with it.
 When the character moves, the waist goes back to 0, by 10 times the length of the frame of what is left. All characters do this, also those with a model without an animation, so it goes on when they become a bot with one. Only `None` as a model has none of this. AimPort leaves it out for characters that never get a model with an animation.

**Turning on the spot.** `TurnAxis` is only written by the mouse of a player and by a function for Blueprints (0x14106dd50, called by 0x14113ab20 and 0x141405a90). The Blueprint of the character never calls that function; those of other classes were not looked at. So it should stay 0 for bots, and they never show this. The parts are built: the pace is between 0.5 and 1.5 times the turn, and the share is the turn, at most 1, minus half of the way down. `TurnAxis` is 0.07 for each step that the mouse goes to the right in a frame (`Sensitivity` of `MouseX` in `DefaultInput.ini`, without smoothing), whatever the player has chosen as his sensitivity: that is only in the scale of the controller, which comes later (0x14113bf90). In the browser, a step is what the page gets as `movementX`. Nothing changes the value while the aim assist blocks the mouse or the player is hidden.

**Blend spaces** (0x142aa8640, 0x142a97350, 0x142a96940, 0x142a9ad20, 0x142a936d0, 0x142a147c0, 0x142a939b0). All of the characters have two axes. The four corners around the value count by how near they are, and the same animation in several corners counts once. All sequences move on by the
same share of their length, and the length is the one that their weights give together. What a file can ask for but none does is left out: smooth inputs, smooth weights, and an axis that changes the pace. No file names a time for these, and a new object of the engine begins with zeros everywhere
(0x1417d7f80), so nothing is smooth.

**Where the hand goes** (`GunBaseOffset`). When the game tells the Blueprint of its animation about the weapon in the hands (0x141080710, `ReInitWeapon`), that takes its kind at once, waits for 0.1 s and then measures once where the left hand belongs on the right one. If it already waits, it does not begin anew. The weapon hangs on the socket `HoldRight` of the skeleton. A table has its place, turn and scale there for each
kind of model (`GetWeaponModelOffset`, 0x14104bd70: `DT_WP_Meso` or `DT_WP_Anime`), and the socket `LeftGrip` of its mesh is the place for the hand. All of that has the scale of the model, and `TransformToBoneSpace` takes it away again (0x142bc6e80), so the place depends a bit on how wide and high the
profile makes the model. Before the 0.1 s are over for the first time, the left hand goes to the right one. `None` has no mesh, so the hand goes to the beginning of the weapon. With `Dual Pistols`, the left hand reaches for nothing.

**When the animation hears of the weapon [read]** (0x141080710). Nothing else changes the kind of the pose, the weapon in the hands or the place of the left hand:

- With each profile, as its weapons and those of its abilities are loaded (0x14107f9b0, 0x141090980, 0x141094550), but for a bot only if the game has made what holds the weapons (+0x5b8).
- At each new place, also with the same weapon (0x141064600, 0x14107f950, 0x14107f2b0).
- When sights are up (0x141094140, 0x141084660), and each time that they are let go of if the weapon has some (0x141094550, 0x141089810), such as at a death of the player (0x141065350).
- When a player changes his weapon. For a bot, 0x141080570 only tells its controller (0x1410300e0). So a bot goes on in the pose of its last weapon until one of the other three comes, while it shoots with the new one already.

**A new bot hears later [read].** Its Blueprint makes what holds the weapons, which loads these at once (offsets 4243 to 4352, 0x141080050), and only then remembers it (4390). So a new bot does not hear of its weapons as they are loaded, but at its first place (0x14107f2b0). That is 0.02 s later, or whenever a place is free. The player hears at once, because
0x14107f9b0 tells him directly (0x14107f820). A bot of a rotation hears at the start of the run too, because it gets its profile once more after that (0x1410322c0).

An ability that shoots with a weapon of its own loads that as its life begins (0x141040b40, 0x141096790). That comes after 4390 (3881), and again with each profile. It does not ask whether the bot has a weapon in its hands. So a bot with such an ability hears at the start and with each profile, and then of the weapon in its hands. If that never had a profile,
its model has an empty name (0x140d26ab0, +0x380), which counts as `Pistol`.

**A bot without a weapon hears of none [read]** (0x14107f2b0, 0x14107f9b0, +0x2a8 of what holds the weapons). At a new place, the game only tells it if one of its weapons is loaded, and with a profile only if one of them or of its abilities is. So for a bot that has neither:

- One that never had a weapon keeps the hand that its animation measured 0.1 s after it was made. Its `Pistol` is the one of the Blueprint: the mesh `Weapons/Pistol/Pistol` with a `LeftGrip` of its own, right at the socket, because only the event `UpdateThirdPersonWeaponModel` asks the table. (The Blueprint turns it by 0.000034°, which numbers of 32 bits do not show.)
- In a rotation, it keeps the pose, the weapon and the hand of the last bot. With another mesh, its new animation asks for the kind by itself (`InvalidateWeaponType`). It gets that of the weapon that the last bot held, because a place without a weapon keeps its last profile (0x14107fef0, 0x141088210). The weapon stays where the last bot had it.
- If the next bot has weapons, but none at the place of the one that the last bot held, the animation hears of the old one with the profile. It measures the hand with that while the bot is dead, and with the new one 0.1 s after its next place.

**The first pose has no weapon [read].** The Blueprint only makes what holds the weapons after the profile (offset 4176 after 6819). So the first pose of a new character is that without a weapon, and the change to its own one takes the usual 0.1 s from when it hears of that. If a new bot waits for more than 0.1 s for its first place, its animation measures the hand with the `Pistol` of the Blueprint first. The arena does all of that since 2026-12-28 (`Being::hears`, `Being::hears_load`, `Being::arm_up`, `Skin::first`).

**The hand at the gun** (`TwoBoneIK`, 0x142658690, 0x1426668f0, 0x142645b10, 0x14263f400, 0x14263fb80, 0x14267eb30). The left arm bends so that its hand reaches a place on the right hand, after everything else. The elbow points to the place of the model, and the hand keeps its
turn. If the place is too far away, the arm is straight. All other bones that hang on the arm keep their places on it. Both classes have the same settings: the arm cannot become longer, it can twist, and its hand does not turn with the other one. What the node could do with other
settings is not built.

**The pose in the air** (`JumpPoseAlpha`, 0x141062590). In each frame, the game draws a line from the place of the model to a point 500 cm from the middle of the character. This point is between the axis up and the way that the character goes, or the way that it comes from if it rises.
The line only looks for the first type of objects (`GetObjTypeForTrace` gives 0). That is `WorldStatic`, because the list of types has all channels in their order except the two for looks (0x142b201b0, 0x142b17ae0). Props that stop something have this type (0x1409d4820), and so do cut blocks (0x142b54110). Whole blocks have `WorldDynamic` (0x142ba2cc0), and clips have types of their own, so the line passes both. How things answer to a channel does not matter for a type. There is 1 of the pose minus the distance to the hit in centimetres divided by 300, and at least a half. If the line meets nothing, the hit has the middle of the world as its place (0x142b0afd0), and the game takes the
distance to that.

**Sequences that keep in step.** No node of the two classes names a group and no sequence has marks, so there is nothing to build.

**The double jump shows nothing in scenarios.** The game would play `S_Meso_GenjiJump_AM` over the pose of `Meso` with the weapon `ow-throwingstars` (0x14106c810, 0x141065900). But both places ask first whether the level is `KovaaKSandbox` (0x1410a75f0), and play it only elsewhere.
The dash with `ow-lawbringer` does the same (0x14103f120, 0x14103e930). Scenarios start in `KovaaKSandbox` (0x1411e96e0, 0x1411ee540, 0x1411f0b40, 0x1411f08d0). The other places that play montages are for the models that the weapons have themselves (0x14105b780, 0x14105b570). So the slot passes its pose on as it
is (0x142a617a0), and AimPort has no montages.

**Open.**

- Which levels use the component that makes platforms.
- Bones with a scale below 0, for which the game has a way of its own. No model of the game has one.

## C-112: The player of KovaaKs: keys, view, camera, sights, recoil and help

**[Read in 3.9.16]**, all of it, unless a sentence says otherwise. What bots have of this too is named. The code is in `core/simulation/src/arena/{shots,help,jolts,tale,show}.rs`, `zones/figure/{hands,rig}.rs`, `arms.json` and `help.json`. The page only sends keys and turns,
and shows what the simulation returns.

### Keys and mouse

- **Order within a frame** (0x14309ead0, 0x14307bf50, 0x1411375f0, 0x14113ab20, 0x142edf750). First come the keys in the order in which they were pressed, then the movement of the mouse, then the view turns. The page sends each press and each release in that order
  (`Turn.strokes`), with the time and the place of the mouse then, and the frame in which they were does them one after the other. Each frame also gets its part of the way of the mouse and of its steps
  (`core/simulation/src/course.rs`), which the way back of the recoil and the poses look at. So a shot goes where the mouse is at the end of the frame of the click, at most 1/240 s later, and not where it is at the next picture of the page. The keys for walking, jumping, crouching,
  the sights and the abilities begin and end in their frame too. If the page only names what is held and where the player looks, all of that counts from the first frame of a turn on. A key for shooting only marks the trigger (0x1410952d0, 0x1410954d0), and the weapon shoots later in the frame.
  So the order matters for few keys that change in the same frame. A press and a release after it give no shot, and a release and a press after it give one. A shot ends reloading step by step, a sprint or a dash only if its key comes after theirs. After the key of
  an ability that keeps from shooting, or of another weapon, the trigger of the weapon in the hand is not pulled any more. Keys that the page only names as held change in an order of AimPort: abilities, weapon, reloading, sights, help, shooting.
- **Shooting** (0x141139150, 0x141139220). The key pulls the trigger, and it brings a dead player back (0x141070a60). Letting go of it always counts, also while a recording or a sprint keeps him from shooting (0x141080310). When that ends, a held key pulls the trigger
  again, and one that is not held any more lets go (0x141071030, 0x14107e8d0, 0x14106dfc0). 0x141139470 is something else: it looks at the key after a menu.
- **Others** (0x14107fe10, 0x14107e880, 0x1410809a0, 0x141080a30, 0x141053b10, 0x141053ff0). Reloading, weapons, sights and abilities only notice that a key is pressed or let go. A recording that shoots keeps weapons and reloading from the player (0x14106e8c0).
- **While nobody can see him**, as after a death, the key for shooting only lets him come back, and letting go of it is not noticed. Neither are weapons, abilities and sights (`Hotbar` of the Blueprint `NewCharacterPlayerController`). Reloading and the help work.
- **The mouse** (0x142e751f0, 0x142e752b0, 0x142ec1960, 0x142ec23c0, 0x142ebd620). Up and down, the view ends at 89.9°. Neither a recording nor an ability nor a stun stops the mouse by itself. Only the target of the aim assist does, with `AABlocksMouse`, a stun or an ability that keeps from turning (0x14106dbd0, 0x14106dd50).
  A recording writes the view anew in each frame.

### The camera

- **When it turns** (0x142edd080, 0x142edf750, 0x141139a20, 0x142edeed0, 0x142af8400, 0x142d51b00). The camera in the eyes takes the view twice in a frame: right after the mouse has turned the view and the body in the frame of the controller, and once more after all timers. So shots, melee and dashes (0x14108e170) have the whole
  turn of the mouse of this frame, to the side and up. What turns the view later only counts for the camera at the end of the frame: the aim assist, which comes after the first time (0x141139bb0), and teleporters (0x1410752b0). Recoil, hits and landings wait until the mouse turns the view again. If the trigger bot shoots a charged
  weapon, the first step of its `PSR...` recoil never turns the view, because the frame of the controller ends by forgetting all that (0x142edd080). The shots go beside the view by it all the same.
- **A new life and a teleporter** (0x141064600, 0x142b9b5b0, 0x1410752b0, 0x142a0c050). Both turn the whole body, up and to its side too, and tell the controller to look there (0x142bf0fc0, 0x142ed8cf0). Nothing turns the cameras, neither these functions nor the Blueprint
  after them (`K2_FinishRespawn`). They hang on the body and keep their turn against it (0x142b9b950, 0x142b9b8d0). So a bot that looked 20° up as it died looks 20° higher than its spawn point until it aims, follows a waypoint or plays a recording. A player only does so until his
  camera takes his view again. A teleporter without room for him only turns his view. The body of a player keeps the lean of the last place, because its controller only turns it to the side (0x142e79440, +0x228).
- **A leaning body** (`core/simulation/src/zones/lean.rs`). A place that looks up or down, or to its side, leans the body of a character like that. A bot stands upright again as soon as it aims (0x141026d40, 0x14103a900), turns to a waypoint (0x141028d70) or plays a recording that turns
  it (0x141047da0, 0x141048c90). A player only does so by such a recording or by another place. Until then:
  - **Moving.** The capsule is swept as it leans, on the ground, up steps, along walls, in a fall and in flight (0x141043640, 0x142b4b790, 0x142b79190, 0x141044200, 0x142b3e4b0). It looks for floors as if it stood upright, with the same height (0x142b372b0 with the turn at 0x144d56240).
    A teleporter looks for room with the turn of its target (0x142a0c050), while a new life looks for it with a ball or a pillar that is upright (0x142d36520).
  - **Keys.** They lead along the axes of the body (0x14106ce50), and what leads up or down gets lost on the ground and in a fall (0x142b34b30). So somebody who leans 60° and goes ahead gets only half of his acceleration and of his highest speed (0x141045dc0, 0x1410423e0, 0x141041340). The highest speed stays whole as long as no more than 0.0001 of the way gets lost, and is 0 if no more than that is left. `ForwardSpeedBias` makes the key ahead longer if it is above 1, and the key to the side if it is
    below 1 (0x14106db20, 0x14106dc80), before anything gets lost, and only what is left then is cut to a length of 1. So with a bias of 0.6, a key to the side alone still gives the whole speed to somebody who leans to that side by up to 53°. A jump in the air turns to
    the same axes (0x14106e900), and so does what a bot notices of walls (0x1410333f0). Who flies along his view follows the axes of his camera, with its tilt.
  - **Shots** begin and lead as the camera in use is turned, with its tilt, and the arm of the camera behind the body only asks where that begins (0x14108dc20, 0x14108d5a0, 0x14108e170, 0x14108cee0, 0x141093290, 0x142c992d0).
  - **What hangs on the body** leans around its middle: the shapes for shots, projectiles and zones, the model, the eyes with their camera and the arm of the camera behind it, the balls of abilities, and what others move against. How high the top of a body is for a bot that looks at it does not change (0x142afa770).
  - **Aiming.** The body of a bot stands upright before it turns its camera, and that hangs on the body. So the first aim begins as far up as the camera is turned against the body (0x14103a900, and +0x128 of the camera in 0x141039f50 and 0x141028aa0), not as far as it looks in the map.
    With a camera behind the body these are two angles: a move of the hand and a sniper begin with the one against the arm that holds the camera (+0x128), but how far the view then goes up is reckoned from where the camera looks in the map after the body has turned (+0x1c0 in 0x14103a900). A turn to a waypoint begins with the latter too (0x141028d70).
    Only the choice between a flick and tracking, the trigger of the style `Original` and the keys to a waypoint go by where the camera looks before that (0x141028860, 0x141037270, 0x141039c40, 0x1410393e0).
  - **Recordings** begin from the turn of the body around the vertical axis alone (0x141048c90, 0x1415566d0). That is where it looks, unless it leans up and to its side at once.
- **Behind the character** (`ThirdPersonCamera`, 0x141071380, 0x142c992d0, 0x142c80ee0, 0x142c6f3f0). An arm with the length `TPSArmLength` and the ends `TPSOffset.Y` and `.Z` holds a second camera. The arm begins at the eyes and turns with the body. A ball of 12 cm moves along it and stops at walls, at `WeaponClip` and
  at the shapes and models of others, also of the own team. It ignores capsules, `Clip`, walls only for the player, the shapes only for projectiles, and everybody who is hidden or dead. `ForceFirstPersonInADS` goes back to the eyes while the sights are up.
- **The arm of a bot is level** and one frame behind its body, because the controller of a bot only looks where its body does (0x1433648e0, 0x143362a40). What turns the bot up only turns the camera at its end (0x14103a900, 0x141026d40, 0x141028d70, recordings).
- **Rays from there** (0x14108dc20, 0x14108cee0). They end `MaxHitscanRange` ahead of the camera in use. They begin at it if nothing is between the eyes and the point 10,000 cm ahead of it, and otherwise at the eyes.
- **Projectiles from there** (0x14108d5a0). They begin at the eyes and fly to what the camera sees within 1,000,000 cm.
- **Lines of sight of bots** (0x14102aa00, 0x141039790) begin at the camera in use and end at the eyes of the other one. The search and the turn of the aim assist and the lead begin at the camera in use as well.

### Sights

- **Moving** (0x141083fe0, 0x14108be50, 0x1410910f0, 0x14108c080, 0x14107eb30, 0x141089810). They begin after `ADSStartDelay`, and take `ADSZoomInDuration` and `ADSZoomOutDuration`. An old file with `ADSZoomDelay` has that for both. The speed of the character goes along up to `ADSMoveFactor`. What is different with sights, such as the spread and the
  weapon of `ADSShoot`, only changes at the end of their way up, and at the start of their way down. All that they do to the view and the speed belongs to the character (+0x980, +0xdb0). So after a change of the weapon, the sights of the last one still go down before the player's eyes. `ShootingBlocksADS`, `ADSBlocksShooting` and `ADSResetsCharge` do what they say. A dead player lowers them.
- **Bots** only look through sights in recordings, and have no arms before their eyes (`PrepWeaponViewModel` of the Blueprint `FPSCharacter`). Without these, sights with an `ADSZoomOutDuration` of 0 do not stop on their way up, but still arrive there, and others go down as fast as they came up (0x141089810).
- **`ZoomBlockedInAir` blocks on the ground** at one of the two places that ask for it (0x14107eb30). AimPort does the same.
- **How large** (0x141094650, 0x14112f050). The field of view goes from the one of the player to `ADSFOVOverride`, or stays as it is if that is 0. With r = tan(sights / 2) / tan(without / 2) and the part s of the way, everything is (r − 1) · s + 1 times as wide. The mouse turns by the same factor. The camera moves by `ADSCameraOffsetX`, `Y`
  and `Z` along the same way.

### Recoil, hits and landings

- **`...RecoilUp` and `...RecoilHoriz`** (0x141097810, 0x141098100). Each shot draws how far the view goes up and to the side, times `FirstShotRecoilMult`, the charge or `BaseChargeRecoilFactor`, `RecoilCrouchScale` and `RecoilADSScale`. It gets there in `TimeToRecoilPeak`. With `RecoilAutoReset`, it goes back in `TimeToRecoilReset`. With `RecoilNegatable`,
  it does not go back down if the player has turned up or down by more than the recoil himself since the last shot (0x141092540). His mouse counts before anything shoots in a frame, so a shot of the trigger bot forgets that of its own frame too. A shot while the sights go down has no `RecoilADSScale` and `PSRADSScale` any more, though it still has the settings of the sights (0x141094550).
- **`PSR...`** (0x141084510, 0x14108a8d0, 0x14108aa20, 0x14108ab80, 0x14108e780, 0x141093e80). The shots follow the list of the weapon, and after its end again from `PSRLoopStartIndex`. The curve for the way to `PSRTimeToPeak` is that of the game. At `PSRCapUp`, `PSRCapRight` or `PSRCapLeft`, the rest of a shot is lost, and the recoil of the next 0.1 s grows from a quarter to all of it. As soon as a shot is
  worked off, the shots go back by `PSRResetDegreesPerSec`, and with `PSRAutoReset` the view goes along. A new burst begins further back in the list, by how much of the recoil is gone. That is compared with the recoil in the frame after the trigger was let go of. A semi-automatic weapon lets go of it by its shots, which does not count for that, so it only notes this once, after its first shot (0x141081ba0, 0x1410954d0). The view only does the part `PSRViewRecoilTracking` of all this, and the shots go beside the view by the rest (0x14108d3c0).
- **Hits** (`AimPunch...`, 0x141070350, 0x14106b720, 0x14108c400). A hit turns the view up and back again. With `AimPunchCosmeticOnly`, the shots still go where the player looked. An `AimPunchCooldown` of 0 or less lets it happen once and never again.
  The view stays where it is while he is stunned or a recording turns him and also sets his places (0x1410741c0, 0x141048070). A recording that only presses his keys does not stop that. Both this and the sway of a landing go by his own time, which a scenario can change with that of its bots (0x142a0c4e0, 0x142b19340).
- **Landings** (`ViewBob...`, 0x14106fd70, 0x14108e530, 0x1430424c0, 0x143051a80). The view and the eyes sway from the frame on in which his body hits something and stands, but did not as its keys last did something, or the other way round. So a landing does it, and also a jump beside a wall that he touches in the first frame. Who died on the ground
  and lands in the first frame of the next life does not sway, because the game does not look at that while nobody can see him. Without `ViewBobAffectsShots`, his shots do not follow.
  Both the hits and the landings only turn the shots of a character that a player leads (0x14108c400 and 0x14108e530 ask for his controller). A bot sways after a landing too, but its shots go where it looks.

### Help

- **When** (0x141139a20, 0x1411dedc0). Also while the player is dead, but not at all with `BlockCheats` in a challenge. That is what a file without this setting has, so most scenarios have no help, whatever their weapons say.
- **Aim assist** (0x141132d50, 0x141139bb0, 0x141135700, 0x141135c20). It takes somebody of another team in `AAFOV` degrees whom somebody can see, the one who is least aside, or the nearest one with `AAPreferClosestPlayer`. With `AANeedsLOS`, nothing may be between them, on a line that begins at the target. It does nothing within `AADeadZone` around the place at which it aims. In each frame, it turns the part `AAAlpha` of the way, up to `AAMaxSpeed`. So it depends on the frame rate. `AAMode` says
  whether it helps always, while the trigger is pulled, or while a key is held. `AAOffTimer` and `AABackOnTimer` give it breaks (0x1411330e0, 0x141134de0, 0x141135100, 0x14107f440, 0x14107f1a0). Two presses within `AABackOnTimer` begin it twice. That timer is among those of the player and goes by his own time, while the others are among those that all share.
  With `DisableLockOnKill`, a kill of the player ends it until it begins anew (the function `GotKillCredit` of the Blueprint `FPSCharacter`, 1303 to 1571).
- **Trigger bot** (0x14113a720, 0x14113a330, 0x1411372d0, 0x141132b00). It pulls the trigger when a ray would hit the target, or for a projectile when the target is in `TriggerBotFOV` and in sight.
- **Lead** (0x141075b90, 0x141069c50, 0x141065a60). For weapons with projectiles, both aim at where the target will be. That is reckoned after everybody has moved, so they use the one of the last frame. It begins next to the camera in the eyes, turned like the view, and of the player's own speed it takes the part that leads ahead of that camera, which is level with a camera behind him. While nobody can see a character, or a recording with `OverrideMovement` puts it to its places, its place stays as it was (0x141045bf0). `BlockProjectilePredictors` turns the lead off.
- **`HeadLock`** follows the plain settings of the weapon in the hands of the player, also for bots with simple aim (0x141069740).

### What the app shows

- **Accuracy** (0x14113ba30). The game shows the hits and shots of the weapon in the hand (+0x288 and +0x290). Each bullet is a shot, unless it is spared after a kill. A ray that hits counts for each victim, and an explosion once, however many it reaches. Only bots of other teams without `DisableScoring` count (0x141088cb0, 0x14108aca0, 0x141078350). Each weapon counts for itself, a death changes nothing, and the counts only begin anew with a run (0x141070480, 0x14107fe70, 0x141093b90). Its other screens add up all weapons, and the app shows what these do.
- **During a run** (the widgets `SessionStatistics`, `ChallengeWidgets`, `ScoreProgressBar` and `MoveScoreDisplayWidget`, 0x140d363c0, 0x140d364d0, 0x140d365b0, 0x1412a10f0) the game reckons the score in each frame, but never shows it as a number. It shows the **score in a minute** ("SPM"), which is the score times 60, divided by the seconds
  since the start, without decimals and with a half to the even number. A bar compares the score with the best one of the player, and only without points for the time left. Points for the distance and for strafes have up to three decimals and stay hidden while they are 0.
  - **Accuracy** is hits/shots and, in brackets, the percentage with one decimal, at most 100. The damage is the same with one decimal at most. Before the first shot, the hit and the damage have "--" and no percentage, and so has everything that needs them.
  - These numbers change every 0.33 s (`UISampleRate`, 0x1414219c0). The clock and the kills change in each frame.
  - **The clock** shows the minutes and seconds that are left, and from 10 s on the seconds with hundredths. All of that is rounded down. At 0 it shows "--:--".
- **At the end** (`ChallengeEndScore`, 0x141293e20) the score has two decimals and commas, with a half to the even number, or "--" without one. Next to it are hits / shots, damage / possible damage with one decimal at most, and the accuracy and the part of the damage in percent with two decimals at most. The time left is only there with more than 0.1 s.
- **What the app shows of this.** During a run the clock, the kills, the accuracy and the score in a minute, and at the end the accuracy, the damage and the score like that. It leaves out the bar, because it does not know the best score, and the damage, the kills in a second and the points for moving during a run. Its time is that of the whole run, and its
  runs also have a result if somebody ends them early, which the game does not show.
- **The end of a run** comes from the simulation (`Moment.ends`). So more time for kills, `EndChallengeAfterDamage` and the last life count on the page as well.
- **Limits of the view** (0x14112f680, 0x1411de8d0). `LockFOVRange` limits how wide the screen shows, only in a challenge and only without sights.

### What is up to the player

The game takes these from his settings and not from the scenario. AimPort plays with what `DefaultUserSettings.json` of the game has.

| Setting | Usual value | What it does |
|---|---|---|
| field of view | 103, on a 16:9 screen from left to right | what the page sends takes its place (0x14134f6c0, 0x14134ace0, 0x14112ee80) |
| `AutoScaleZoomSens` of a weapon | yes, which 0x1411310b0 sets for each weapon without settings of its own | the mouse is slower with sights (0x141094650) |
| settings of his own for a weapon | none | sights with another field of view (0x1411310b0, 0x141136610) |
| `ZoomSensMultiplier` of a weapon (+0x548 of it, 0x141178720) | 0.5 (0x140d2cc90, 0x143baf338) | while he holds the key for sights with a weapon that has none, the mouse turns him by this part, and by all of it again as soon as he lets go (0x14108a440, 0x141089810). For weapons with sights it only counts without `AutoScaleZoomSens` |
| `ToggleADS` | no | sights stay until the next press, or until a jump with `ZoomBlockedInAir` (0x141064000). Without it, a jump does nothing to them |
| "ToggleFire" | no key | shooting stays until the next press (+0x588, 0x141138c40, 0x1411384d0) |
| `DisableManualRecoilNegation` | no | recoil goes back, whatever the player does (+0x6a0) |
| `SubtickMouseInput` | not in that file | shots between two frames (0x1411394e0, 0x14113b4e0) |

**Two marks that no scenario sets.** The aim assist asks for +0x25f of the game (0x1410a74b0). Only 0x1413a1080 writes it: 0x141326610 when the game loads its experiments, and 0x14101db10 and 0x14120e120 for the sandbox. The lead asks for +0x312 of the scenario, which says that the run counts. It is set from the end of the countdown to the end of the run
(0x1411e9170, 0x1411eb6a0, 0x1411ec590), so it is always set in a run.

**Limits.**

- When the sway of a landing runs among the other steps of a frame depends on free places in a list of the engine. AimPort does it last.
- The game has three play types (`EScenarioPlayType`, 0x143cf65b0, at +0x311): a challenge is 0, free play 1 and a benchmark 2. 0x1411dedc0 says yes for all but free play. AimPort always plays as in a challenge.
- `BlockProjectilePredictors` and `BlockCheats` count as in a challenge, also when somebody only tries a scenario in the app.
- The page does not show the body of the player with a camera behind it.
- `LockFOVRange` is exact on a 16:9 screen only.
- Nobody has compared any of this with the running game.

## C-113: The prepared bodies of brushes and props

The engine prepares the bodies of a mesh before the game is published, and the library of shapes only loads the result. Some of that cannot be computed again from the corners: which sides of a body come first, which three count at a corner, and in which order
triangles are asked for. AimPort reads it from the game that is installed on the same computer, as it does with the models of characters (C-110, docs/app.md). Nothing of it is in AimPort. Conversions never use it, so their results do not depend on what is installed: each run that the converter plays has `is_plain` (`core/contracts/src/scene.rs`), and `core/tests/installed.rs` sets a trap for those that do not. Until 30 December 2026, such runs did use it, so "TSK WHAT THE Tracking" lost its path only where the game was installed.

**Where it is [read in 3.9.16].** `constants/archive.json` names three tables, and everything else follows from what the files name:

| From | What |
|---|---|
| `KovaaKMapCreatorBrushMeshTable`, `KovaakMapCreatorPropTable`, `AnimeMapCreatorPropTable` | for the name of each brush or prop, the file of its mesh (`StaticMesh`) |
| the `BodySetup` of the mesh | its boxes (`BoxElems`), how many convex bodies it has (`ConvexElems`), and `CollisionTraceFlag` |
| the pack `PhysXPC` behind its settings (0x142ebe120) | the convex bodies, each one also mirrored, and one list of triangles |

All 41 brushes and 207 props have boxes, convex bodies and triangles, and nothing else. The transform of a convex body is already in its prepared corners.

**What the library loads** (`PhysX3Common_x64.dll`):

- A convex body (0x18009d810, 0x18009ddd0): its corners, its sides with their corners, the three sides that count at each corner, and half of the lengths of the box within it. Those with many corners also have a list for finding the farthest corner faster (0x18009c910), which changes no result.
- Triangles (0x1800192a0): their corners, which of their edges stick out, and how much larger they are for a line. That is 2⁻²² of the largest number among the corners of the mesh (0x18000dea0 in `PhysX3Cooking_x64.dll`), as in all 244 meshes that were compared.
- The tree of the triangles (0x18010ccc0). It has pages of four places, of which each leads to another page or to up to 16 triangles. Along a way, the library takes the last place of a page first (0x18010e760, 0x18010e390). For something that stays where it is, it takes the triangles of a page at once, from the first place on, and then the
  pages behind it, the last one first (0x18010d830, 0x18010da10).

**How the engine places them** (0x142ea2320). It adds boxes first, then convex bodies, and then the triangles. With `CTF_UseComplexAsSimple`, everything meets the triangles and the rest is left out.

- A box keeps its turn, also if the scale mirrors its mesh, and its lengths are multiplied with the scale along its own axes. Only the place of its middle gets the sign of the scale. Half of each length is at least 0.0001 cm (0x142e93180, 0x142e9a1f0, 0x142e731e0).
- If the scale mirrors a mesh, the engine takes the mirrored convex body and turns it by half a turn where that is needed (0x142e9a410). So the order of its sides is another one.
- Triangles are stretched with the signs of the scale, and mirrored ones change two of their corners (0x142e9a000).
- For a ball whose middle is inside of a convex body, the library forgets the scale and compares the sides of the mesh as they were (0x180027060). If the middle is farther beyond one of these than its radius, the ball is 0 cm deep.
- Which edges stick out and how much larger triangles are for a line is known from the mesh before it is stretched.

**AimPort.** `platform/archive/src/meshes.rs` and `shapes.rs` read this, `kovaaks::prepared` hands it over, and `Obstacles::with_meshes` builds the bodies. With it, the simulation follows the game in what depends on these files: the bodies of all props, corners with more than three sides, equally short ways out, how a side with four corners is divided,
the order of the triangles, and the limits of 64 triangles (0x142b1a550) and 64 places (0x18007e620, 0x180092cb0) at once.

**Without it** (in the browser, without an installed game, or if a file has something in it that AimPort does not know), the bodies are those that AimPort builds. `Scene::unplayed` says that what props stop is only close then, and why.

**Checked** with a second reader: 243 of the 248 meshes are equal in all sides, corners, marks and trees. The other 5 were not compared. 6,960 ways of a capsule and as many lines past meshes with triangles, in 3 sizes and turns, end as they do at the bodies that AimPort builds from the same triangles. Only 11 ways differ, at most by 0.5 cm outside of the mesh, where two triangles are nearly equally near.

**Limit.** What the simulation has with the files is not compared with the running game.

## C-114: The bodies of models that are made of the shapes

`None`, `Stylized Shape`, `Ghost`, `Mummy` and `Witch` are no models with bones. They put meshes of their own on the shapes of `MainBB`, and shots hit the bodies of these meshes. `None` is the usual model, which 5,037 of the 5,215 characters in the installed scenarios have **[read in 3.9.16 and its files]**.

A character with bones and without `MeshHitDetection` wears the meshes of `None` on these shapes too, although nobody sees them.

**When a character gets them** (0x1410717e0, 0x141402070, `SetCharMesh` of `FPSCharacter`, `DefaultStaticCharacterModelBP`). Each time that it gets a profile, also if that is the same one again, in this order:

1. The collision of all shapes goes off, and comes back for those that count (0x141071190). Each of these gets a new body in the physics by that, with the size that the shape has then (0x142b23f20, 0x142b6fcc0). With `MeshHitDetection`, none comes back, and shots hit the hidden mesh with bones that the character still has (C-110).
2. `ResetAllBBComponents` gives each shape of `MainBB` the mesh of `None` (`DefaultCharacterModel` at +0xdf0), and puts it into the middle of the character without a turn and with the scale 1 (0x141070510, 0x141050fa0, 0x142b97cc0).
3. Only a model that is made of the shapes goes on with its own ones: `ApplyMeshes` gives each shape its mesh. The body of a box gets `CubeHeadMesh` and its head `CubeBodyMesh`, which looks like a mistake of the game. It only matters for `Stylized Shape`. `ApplyTransforms` then turns each shape as the file of the model says (`CylinderHeadOffset` and so on).
4. The shapes get the sizes and places of the profile (0x141073510). The turn stays. A body that is lower than it is wide gets none, so it keeps the scale 1 in the middle.

Crouching and growing only do step 4 again, and the pieces then hang on the capsule as before: they turn with the character to the side, and lean with it if it leans. The shapes that only projectiles hit (`ProjBB`) keep the meshes that they have in `FPSCharacter`, whatever the model is: real balls, boxes, and a cylinder with eight sides.

**When a body follows its shape** (0x142e8a520, 0x142bc4a10). A shape that gets another mesh gets a new body with the scale of that moment. With the same mesh, nothing happens. After that, a body keeps its last scale until the new one differs by more than 0.0001 on an axis. That is the scale of the mesh, so the factors of `Stylized Shape` count in it. AimPort compares
the bodies of the meshes, not their files.

**The head of a box is a box** with three equal sides, as wide as the head is written, for `MainBB` and `ProjBB` (`CubeHead` and `PCubeHead` with `/Engine/BasicShapes/Cube`, 0x141061940). Until 28 December 2026, AimPort had a ball there.

**What the bodies are [read in the files].** All of them are simple bodies, which is what shots, projectiles, explosions, balls of abilities, zones and objects of a map ask for (C-113). Where the aim assist aims was not read again for this.

| Model | Ball, head | Ends of a cylinder | Body of a cylinder | Box |
|---|---|---|---|---|
| `None` | convex, 129 corners and 254 sides | convex half balls, 134 and 130 corners | 8 sides | box |
| `Ghost`, `Mummy`, `Witch` | the same number, but another body | the same | the same | box |
| `Stylized Shape` | convex with 18 sides, one more for the head | the ball | 8 sides | convex with 18 sides |

The sides of the ball of `None` are 48.4 to 49.6 cm away from its middle if it is 50 cm wide to a side, 48.9 cm on average. So a line that passes a ball close to its edge meets nothing there: of the lines that meet a real ball, 2.3% miss. A body with 18 sides is wider than a ball: up to 23% at its corners.

**`Stylized Shape`** has meshes that are larger than the usual ones, and the program makes them smaller for that name: 0.5236 times for balls, heads and the width of a cylinder, 0.3922 times for its height (0x141060dd0, 0x141060350). Boxes stay as they are (0x141061940). The head of a ball gets the scale of the body then, not its own (0x141060671), so it is
as large as the body.

**How AimPort does it.** `platform/archive` reads the bodies out of the installed game, as in C-110. `core/simulation/src/arena/bodies/meshes.rs` puts them on the pieces of the character. Before anything else, a ball around all of the body tells whether it can be hit at all.
Without the installed game, the shapes are as they were: balls, a box, and a cylinder with eight sides and real balls at its ends. `Scene::unplayed` says so for the four models that look different. For `None` it does not, because nearly every scenario has it.

**Can the bodies be computed?** The bodies with 18 sides and the cylinder with 8 follow a rule of the engine: the nearest sides in fixed directions, 0.1 cm outside of the visible mesh. With that rule, all of their corners are within 0.05 cm of those in the files. The balls and half balls do not. Their corners are neither those of the visible
mesh, nor on rings, nor on a grid. They look like the result of the engine's search for convex bodies, whose settings are not in the files.

**What a shot asks the library of shapes** (`PhysX3Common_x64.dll` of 3.9.16). These rules hold for all parts of a character, also for real balls and for the capsules of a model (C-110):

- **Blocks follow the same rules for lines** as the shapes below (`Ray`, `Body::cut`): a box as a box, and each other full body by its sides. The library moves the line to the mesh of a convex body before anything stretches that, so a side counts as one along the line by the speed there (0x18002f7d0). AimPort compares that speed too, for pillars, models and all blocks whose meshes it has read from the installed game. Shapes that it builds itself count as not stretched. The line that looks for a floor meets the capsules of others by the same exact rule as shots (0x18002f150).
- **A shot without a radius** is a line, and has an exact place for each shape: a ball (0x18002efb0, 0x1800c3e30), something with round ends (0x18002f150, 0x1800c35b0), a box (0x18002e980, 0x1800c2e30) and a convex body (0x18002f7d0). It comes into a convex body at the last side that it reaches, and has to be there before it leaves through another
  one. A side along which it goes only counts if it begins outside of that. A line that begins in a body meets it at once, against its own direction. It has to meet a convex body 0.00001 cm before its end, and can come into a box so much beside its side.
- **A shot with a radius** goes towards the body until both touch (0x18003b350, 0x18004beb0, 0x180045720), with nothing added to its radius. Against something round, it is a line at something thicker (0x18003acd0, 0x18003b170).
- **A ball that begins in a body** leaves it as if the edges of that were round (0x18004e910, 0x18003ffc0): by 0.15 of the shortest half side of a box, and by 0.1 of the shortest half side of the box within a convex body. The way leads away from the nearest place of what is left without these edges. If the middle of the ball is in that, it leads out of the nearest
  side. The files have the box within a body. The cylinder with 8 sides that AimPort uses without them has sharp edges.
- **Which way out of a convex body the library finds** (0x18003ffc0, 0x1800a5d20, 0x1800a7080). It is nearly the shortest one, but not always. The library first looks for the place between up to four corners that is nearest to the ball, and stops as soon as the way can only get 0.0225% shorter. If the ball is in there, it takes the triangles between these
  corners and replaces the nearest one by others that reach to the next corner. It stops at a triangle that the body reaches beyond by at most a tenth of the radius of the ball, or of 0.05 of the shortest half side of the box within the body if that is less. It also stops if no other triangle can be nearer, after 64 corners, or if more than 64 triangles would be needed at once, and then takes
  the triangle that it has looked at last, even if that is within the body. AimPort does the same steps with the same numbers of 32 bits (`arena/bodies/depths.rs`). Not the same: if the files have a table of neighbours for a body, the game finds its farthest corner by going from neighbour to neighbour (0x180028610), and AimPort asks all of them. The result is the same unless two are equally far.

Until 28 December 2026, AimPort looked for the place of a line step by step as well. At the end, the gap was so small that its direction was only rounding, and then the line counted as a miss. So 40% of the lines that meet a box and 10% of those that meet a cylinder were lost. Balls and capsules were right.

**Compared** with these functions of the library itself, which ran in a process of our own. 39,989 random lines at the four kinds of shapes: the library and AimPort always agree on whether a line meets the shape, on the place within 0.001 cm, and on the side within 0.001. 39,982 balls with a radius of 0.5 to 40 cm: one passes the edge of a box here and meets it
there. The places differ by up to 0.02 cm, and that only for something that hardly touches a ball after 4 m, where the numbers of the library with 32 bits end. Of 4,693 balls that begin in a shape, the way out differs by at most 0.00002 cm. Before AimPort did the same steps as the library, 11 of these ways differed by up to 0.33 cm. The convex body was the ball of `None` there. With the balls of `Stylized Shape` (1,510 ways) and `Ghost` (1,123 ways), the way out differs by at most 0.00003 cm and its direction by at most 0.0001. The library had no table of neighbours in these comparisons. No scenario was played with it, and nothing is compared with the running game.

**Open.**

- A player can choose in the settings of the game which model he sees for each shape (0x141068790). Then shots hit the meshes of that one. AimPort plays what the scenario says (docs/app.md).
- If the library finds no side at all, it gives up with a way without a length. AimPort takes the nearest side then. That never happened in the comparison above.

## C-115: Bots that never die

**KovaaKs [read, played]** (0x1411df3c0, 0x141032360). Each place in the list has its own bot, and all of them appear 0.02 s after the start of a run (C-105, C-107). If they cannot die, they stay.

**Aimbeast [read, played]** (`AI_Spawner_Manager`, 1496 to 3257 and 4200 to 4331). The game chooses the next bot from one list, and then waits for a free spawn point of that bot. If that has none, the game tries again and again, and does not choose another one.

**What went wrong.** AimPort let chance choose the bots of places with one bot each. If chance chose a bot twice whose only spawn point was taken, nobody could die to free it, so the bot of the other place was missing for the whole run. Besides, the game waited before each bot for the delay
after which it would come back, although nobody ever comes back. In "Narrow Strafe Test", one of the two bots was missing in most runs, and in "Hell Tracking Static Smoothness", 5 of 7 bots were there after 20 s.

**Conversion.** If there are several bots and none can die, the list has one entry for each place, in the order of the source and in turn (`SpawnInOrderBots?`), and there is no delay. A bot that loses health by itself can die. If a list by chance is at one of the places, chance still chooses, but nobody waits.

**Counts.** 7 installed scenarios have several targets of which none can die. 5 of them have different bots.

**Limits.** The bots appear 0.02 s after each other, or later if no spawn point is far enough from the bots that are there. If only some of the bots can die, nothing changes: one of the others can still take the place of another one.

## C-116: The factor of all points

**Aimbeast [read in the code of the game of 6 December 2026]** (`T_HUD.txt`). The points of each kill and hit are rounded to a whole number before they are added (2363 to 2824 and 14287). At the
end, the sum is multiplied by `PrimaryScoreMultiplier` and `SecondaryScoreMultiplier`, such as the accuracy, and what is not whole after that is cut off
(`FTrunc(FinalScore)`, 9766 to 10464 and 23782).

**KovaaKs** adds the points as they are.

**Conversion.** All points get the same factor if some are not whole. Only how they compare with each other matters, so the factor is the one closest to 1 that makes all of them whole: a multiple of
a power of ten that does so, divided by the greatest common divisor of the points after that. Three examples:

| Points of the original | Factor | Points in Aimbeast |
|---|---|---|
| 0.77 for a hit | 1.299 | 1 |
| 25.4 for a kill | 0.984 | 25 |
| 0.5 for a hit, 0.25 lost for a miss | 4 | 2 and 1 |

If something multiplies the score at the end, the points stay as large as the power of ten makes them, because a small score would lose more by the cut. The points for distance decide the factor
themselves (C-050). If no factor up to 1,000 makes all points whole, they get that one and are rounded, which the report says.

Until 2026-12-29, the factor was always 10, 100 or 1,000, so the highest score of Anti-Centering Easy was 600,600 instead of 6,006. Now it is 7,800.

## C-117: Rooms for a smaller player

**KovaaKs [read in the files].** The player can have any size. In "Doom - @wa11p1per", he is 30 cm high and 20 cm wide, and the rooms are 72 cm high.

**Aimbeast [read]** (C-041). Every player is 170 cm high and 52 cm wide. So the player of Doom had no room at the start, the engine moved the body out of the walls, and it fell out of the map.

**Conversion [chosen, since 2026-12-29]** (`core/convert/src/fitting.rs`). If the player can walk and the new body has no room between the floor and the ceiling where a run begins, everything in the source grows by the same factor before it is converted: `MapScale`, and each setting whose unit has centimetres (`constants/kovaaks/lengths.json`), such as sizes, distances, speeds,
accelerations and pushes, as well as the factors `Gravity`, `GravityScale` and `KnockbackFactor`. All angles and times stay. So targets look as large, move as fast on the screen and need the same time for each way, and a jump gets past the same things.

- The factor is the one with which the player is as high as the new one, together with the head because the capsule holds that too (C-107), or with which the eyes are as high, whichever is larger. In Doom, that is 4.8, from the eyes at 160 instead of 33 cm. It was 5.7 until 31 December 2026, when the head did not count yet.
- A test compares the table with the units in the props, so that no new setting is forgotten.
- A scenario stays as it is if the factor would be above 12, if it gives points for distances (`ScorePerDistance`), or if a character plays a recording of places (`PlaybackOnSpawn` with `AbsolutePosition`), because these would not grow.
- A setting that is not in the file keeps the default of the game, which does not grow. Files that the game has saved have all of them.
- The report says it, and shows the numbers of the larger scenario after that.

## C-118: Scenarios seen from above

**KovaaKs [read in the code and the files].** `ThirdPersonCamera` puts the camera at the end of an arm with the length `TPSArmLength` behind the eyes (C-112). With a recording that turns the view (`PlaybackOptions.OverrideRotation`) and always looks straight down, it hangs above the player, and the mouse does nothing. "Worm The Eater", "Infernal Maze" and "The World's Hardest Scenario" do that. The same recording holds
the trigger. The shots go straight down from the eyes, so they hit whoever is where the player is: food that dies, or an enemy whose damage ends the run (`EndChallengeAfterDamage`). In "Infernal Maze", the enemies also bite with a melee ability, and the player has 1 health and one life.

**Aimbeast [read]** (`AB_C_Trainer`, 1161 to 1190 and 3659 to 3664). The camera behind the player is a setting of the person who plays (`DefaultCameraMode`, `TPCameraOffsetX`, `Y` and `Z` in `Config.cfg`), and a key. A scenario can only forbid it (`DisableThirdPerson?`). The mouse always turns the view, by at most 89.9° down (0x142ee9159). A start that looks down leans the whole body, so that it can hardly walk (0x1429f7220).

**Touching instead of shooting [open].** The player of these scenarios walks into bots instead of shooting at them. Until 30 December 2026 there was a workaround, but its sizes, distances and tolerances were made up, so it is gone (docs/constants.md, "Where a number comes from"). So the player is always where the camera was, as below, and shoots down.

**A bot with a short range [read, measured in the simulation, not built].** If no way leads a ball of a bot to the player with its speed, the game takes it away at once (`AB_Projectile` 8101 to 8413). So a ball that falls strongly has a range along the ground: `R = speed² / (1350 * ProjectileGravityScale)`, or `sqrt(R² - 2 * R * h)` if it aims `h` higher than it starts. It also hits a player who stands still, and never through a wall.
The weapon needs `GameVersion` 1.9 (180 to 272). A twin of each enemy at the height of the player could have it. Two things were wrong with the plan for that, so it is not built:

- *The pause between two shots cannot be the time of the flight.* It is 0.01 s in "Infernal Maze" and "The World's Hardest Scenario" (`TimeBetweenShots`). A ball that flies for 0.01 s at most falls through the floor within one frame of a slow computer. For a range of 232 cm, it hit up to 241 cm at 90 to 1,000 frames per second, but only up to 102 cm at 60 and up to 56 cm at 30.
- *The player of the source does not die where both bodies touch.* In "Infernal Maze" that would be 300 cm, but in 28 played runs the enemy was 185 to 238 cm away, because the explosion of the shot has to hurt it first, and then it bites. In "The World's Hardest Scenario" it would be 55 cm, and in 30 runs it was 38 to 52 cm.

**Bots that can die and move faster** [chosen] (`core/trainers/aimbeast/src/write/overhead.rs`). A touch would also take them away at a wall. So the player is where the camera was:

- The start, the zones, and invisible copies of all walls and floors that the player can touch are as much higher as the arm is long, minus what the eyes of both bodies differ. The copies are as much wider to each side as the old body was wider than the new one.
- What everybody sees and nothing stops at stays visible, as for a player who touches: twins become one wall, and flat things that the player walks through lie on the floor. Shots go straight down here, so neither is in their way. Until 2026-12-30, C-024 left them out, so "The World's Hardest Scenario" had no floor to see.
- **The player looks down from the first frame on, by exactly the angle that the recording of the source has** [read, played], which is 89.9° or 89.89° in the three scenarios, and is turned like its start. The spawn point of the player is in a teleporter above the map and leads down. The game takes the view from it (`SetControlRotation`, `AB_C_Trainer` 66679 and 67914) and leans the body too. The teleporter leads to the real start at once and turns the body upright (`Teleporter` 1150),
  but leaves the view of the player as it is (1242 to 1309, only a character of the class `AB_B_T_C` gets another one). The way out keeps the speed of the player, which is 0. Until 31 December 2026, the player had to move the mouse all the way down first. **Not tried in the game.**
- The weapon is `FULL AUTO` with endless bullets, so "Auto Fire" of Aimbeast works with it and stands for the recording that holds the trigger. That is a setting of the person who plays (`Auto Fire Enabled?`), and no scenario can turn it on (`AB_C_Trainer` 64187 and 79046). The report says so.
- The weapon hits at once. It hits what is right below, which is where the player was.
- A bot ends the run at the first hit (`ON HIT`, `END MATCH`) if a single hit does as much damage as `EndChallengeAfterDamage` allows, or if its bite kills a player who has only one life. The first of these holds for all scenarios, also without such a camera.

**Limits.** Nobody has to look down, and there is no body to see. **Nobody has to shoot either, so the player can cheat** by letting go of the button while crossing an enemy [read]: each shot of the player begins with a held button (32582, 68500, `Override Weapon` 4261) or with "Auto Fire" (79046), and no scenario can bring either about. The report says so, and docs/for-aimbeast-devs.md asks for it. An enemy that bites reaches farther in KovaaKs than its body. A player with a camera behind them who can turn the view, as in "DotTS Auto", looks through their eyes in Aimbeast.

## C-119: Players whom their own shots push

**KovaaKs [read]** (0x14108aca0, 0x141063480). An explosion also hurts and pushes whoever shot: its damage falls evenly from `DamageAtCenter` to `DamageAtEdge` up to `Radius`, by the distance to the middle of the body, times `SelfDamageMultiplier`, `KnockbackFactor` (`KnockbackFactorAir` in the air) and `DamageKnockbackFactor`. The push leads away from the explosion. In both "Frog The Escaper" scenarios, the player cannot walk or jump and only gets around like that.

**Aimbeast [read]** (`AB_Projectile` 4294 to 5770, `AB_C_Trainer` 4219 to 4231 and 12557). Explosions and shots of the player only look for bots, so they never push the player. But with `EnableLeap?`, the jump key lets the player leap in the air (`AB_C_Trainer` 17870 to 18753), with a speed of `LeapDistanceMin` to `LeapDistanceMax` added on the level and one of `Leap Z Force Min` to `Leap Z Force Max` up instead of the own. Without a key
for a direction, the leap goes where the player looks, and with a negative distance away from there.

**Conversion [chosen, since 2026-12-29]** (`core/trainers/aimbeast/src/dash/rockets.rs`). The leap goes away from where the player looks, as strong and as steep as the shot at a level ground that throws the player farthest. `LeapChargeTime` is the time between two shots. A jump is as high as a shot straight down throws, because the leap only works in the air. The keys for walking still do nothing, because the speed is 0.

**Limits.** The leap is always equally strong and steep, and it comes from the jump key, not from the shot. Shots at walls do nothing.

**Open: the click itself [read, not built].** In KovaaKs, only the shot moves the player, so a jump key is wrong. Two ways were read in the code on 2026-12-29:

- **The leap on the button for shooting.** `Leap` is an action of its own (`DefaultInput.ini`, space by default, "Leap / Blink" in the settings of the game), and one button may do several things (`AllowMultipleBindingsPerKey=True` in `DefaultGame.ini`). With it on the left mouse button, each click shoots and leaps. The person who plays has to set that once. The leap only works while the player falls (`AB_C_Trainer` 17920), so
  very weak launch pads on all floors would have to keep them a bit above the ground. The leap does not know what the shot hits, and always throws equally far away from the view.
- **Invisible bots in the floor and the walls.** The weapon of a bot does push the player, away from its muzzle by 100 cm/s for each unit of `GroundKnockback` or `AirKnockback` (`AB_M_BOT` 2065 and 7156). A bot shoots in the moment in which it appears (`InitializeBot` 72750), also when it comes back after a hit (`Reset Initialize` 101931), which takes 0.02 to 0.04 s. So a hit on such a bot throws the player away from it, without any setting.
  But the push goes away from the middle of the bot and not from where the shot hit, and it does not get weaker with the distance. The course of "Frog the Escaper" is 168 m long, and its floors alone have about 1,300 m². With a bot for each square metre, which would still turn the push by up to 40 degrees near the feet, there would be more than 1,300 bots at the same time.

## C-120: Doors that are bots

**KovaaKs [played: each step alone in the simulation].** In "Doom", bots that heal faster than anybody can hurt them stand in three doorways. A rotation brings an invisible bot right beside them: after a button that has to be shot, after two guards, and after the boss. It shoots at the floor, and the explosion (`Radius` 200, `DamageAtCenter` 1001) takes itself and the bots in the doorway away in the same moment. None of them comes back, because each slot
has a limit in `BotMaxLives`. Another such bot throws the player up into a teleporter after the boss, as in C-041.

**Aimbeast [read].** Nothing there can react to a certain bot. A container of the map counts all kills (`KILL COUNT`), and is gone at exactly so many (`DESTROY`, docs/app.md). With `CycleBotProfiles?`, each entry of the list appears once, and an empty list ends the run (C-118).

**Conversion [open].** The bots in the doorways stay bots, and nothing takes them away. Until 30 December 2026 there was a workaround, but its sizes, distances and tolerances were made up, so it is gone (docs/constants.md, "Where a number comes from").

**Zones that take away all health.** A `Hurt` with a `Damage` of at least the health of the player kills them like one with `Kill`, so it becomes a `Kill_Block` too. Until 2026-12-30, the acid in "Doom" did nothing, because its zone has 100,000 damage instead.

## C-121: A player who dives

**KovaaKs [read in the file, played in the simulation].** In "Cave Diving - @wa11p1per", the player flies where the view looks (`IsFlyer`, `FlightObeysPitch`), always at 1,500 cm/s, through a cave of 59 tubes without branches. A recording (`PlaybackOnSpawn`, `OverrideMovement`, `OverrideAbilities`, `LoopUponCompletion`) holds the key for ahead and the melee ability "mouth" all the time, so whoever plays presses no key and only moves the mouse.
The bite reaches a ball of 20 cm right in front of the body (C-010) and kills each of the 17 fish, which come once. Only the time that is left gives points (`ScorePerTime`). A simple diver who steers from fish to fish needs 28.5 s for the 400 m.

**Aimbeast [read]** (`AB_C_Trainer`).
- A player walks. Nothing lets them fly, and a leap or a blink never goes up or down with the view (18416 to 18714, 26056 to 26409). `MaxWalkableAngle` says how steep the ground can be on which a player walks (10698). The walking of the engine keeps the level speed on a slope.
- A recording moves the player where the view looks, and no key does anything meanwhile (`EnablePossession?`, 52355). While something is within 125 cm to the left or right, the step that it plays also leads to the other side, until the next step begins (59988 to 62079, C-094). The first conversion had a single step without an end, so the player went on to the other wall, and from there back, for ever.
- A bot only notices a contact (`ON COLLISION`) whose side leads up by less than 0.5 (`AB_M_BOT` 98702). So a player whose head meets a bot from below touches nobody.

**Conversion [open].** The player walks on the ground, so nobody gets through the cave. Until 30 December 2026 there was a workaround, but its sizes, distances and tolerances were made up, so it is gone (docs/constants.md, "Where a number comes from").

## C-122: The same keys as in the source

**Every conversion is compared [simulated].** The tests read each conversion back and compare the keys with those of the source (`core/tests/common/controls.rs`). That holds for all 2,068 installed scenarios of KovaaKs and all 470 of Aimbeast, but for three workarounds, which are on a list there with the reason that the report shows: the leap in both "Frog The Escaper" (C-119), and the launch pad in "Smooth Your Frog" (C-094).

**Players who can only jump.** In KovaaKs, a player with `MaxSpeed=0` still jumps. `DisablePlayerMovement?` of Aimbeast stops that too (`AB_C_Trainer` 16304 **[read]**), and until 2026-12-30 it was on for everybody who cannot walk. Now it is only on for those who cannot jump either, and `MovSpeed` is 0 for the others. In 64 of 69 such scenarios, a jump gets as high and takes as long as in KovaaKs **[simulated]**, such as 133 cm in "SmoothBot Invincible
Goated". Nobody without gravity ever stands on the ground, so such a player never jumps in either game.

**Limits.** What a writer does instead of something that its game does not have is outside of this, such as a leap instead of the push of an explosion (C-119). It says so in the report. In four "Auto Balanced Strafes", the player still does not jump: the body of KovaaKs is 110 cm high there, so the one of Aimbeast stands in a hole of the floor (C-021) and cannot leave it. In "Geometry Dash Lvl 1", launch pads throw the player in another way.

## C-123: Choices for whoever converts

Where a game has nothing that does the same, there can be several ways out, and none of them is right for everybody.

**Conversion [decided by the owner, 2026-12-30]** (`core/contracts/src/choices.rs`). Each reason that stops a conversion from being the same has its own choice, with one way that is recommended and one other. The report offers only those that a scenario needs. They do not depend on each other: any of them can be changed, and the others stay as they are. Without any change, a conversion is the one that is recommended.

| Key | The reason | Recommended | The other way |
|---|---|---|---|
| `leap` | Own shots never push the player in Aimbeast (C-119) | The left mouse button leaps, once it is bound to the jump too in the settings of Aimbeast | The jump key leaps |
| `pit` | Every player of Aimbeast is 170 cm high, so the eyes would be too high (C-021) | The player stands in a pit in the floor, with the eyes as high as in the source | The floor stays closed, and the eyes are too high |
| `recordings` | Bots of Aimbeast repeat recorded movement (C-089) | They move at random with similar times | They repeat the recording, with a second file |

**Limits.** `leap` changes no file, because no scenario of Aimbeast can bind a key: it only changes what the report says and which button leaps in the app.

## C-124: The size and the speed of all bots together

**KovaaKs [read]** (0x14136b0b0, 0x14136a060, C-107). `TargetSizeBaseMultiplier` is the scale of every bot, and `TimeDilationBaseMultiplier` says how fast its time goes, with its movement, its patterns, its abilities, its weapons and its way back. Both count from the begin of each run,
also without `IsTargetSizeActive` and `IsTimeDilationActive`, which only let them change later. With `IsHeightLocked`, or without that setting if all bodies are cylinders, the height stays. 78 of 1,867 installed scenarios have one of them that is not 1. Their names often say so: "TSK - 360 Turn MASSIVE", "VT Ground Advanced S5 80% Speed",
"Air Voltaic Easy Invincible 4 25% Slower".

**Aimbeast [read].** Nothing like that. `TimeScale` also counts for the player.

**Conversion [chosen, since 2026-12-30]** (`core/trainers/kovaaks/src/file/paces.rs`). Before the scenario is read, all settings in the sections that only belong to bots get the factors, and both settings become 1. With the speed `p`, times become `1 / p` of theirs, speeds and frictions `p`, and accelerations and gravity `p²`.
Widths and heights get the size. The game puts the middle of a body its written height above its place (C-018), so a higher one gets a `SpawnOffset` that is lower by the difference. `constants/kovaaks/paces.json` lists the settings, and a test compares that with the units of the props. So everything after that, all searches and the report too, knows the real sizes and speeds, and the report has a note
about it. Until then, both settings were lost, and the report said that they had no effect.

**Played [simulated].** Both files were played by the rules of KovaaKs for 85 scenarios. The bots appear at the same height, to the centimetre, and are as large and as fast. What is left comes from the draws, which come at other times.

**Limits.** A section that the player uses too stays as it is: a weapon in 3 scenarios. If the player is a character of a bot, as in "inovaTrack", nothing changes, and the report says so. The same is true for `WorldDilation`, which no installed scenario has, and for a size or speed that changes during the run (C-086).
Times that are fixed in the game stay, such as the 0.1 s between two looks at a waypoint.

## C-125: Bots that nobody brings back

**KovaaKs [read, played].** Each slot keeps its bot. Its lives (`BotMaxLives`) go down by one with each death, and at 0 nothing brings it back (0x141065350, 0x1411f1e60). At the start, the slots choose their points one after the other, each one that is still free, and any point only once none is free (0x141068ac0).

**Aimbeast [read, played]** (`AI_Spawner_Manager`). One list for all, and no lives. But two things together do the same:

- *The list.* `SpawnInOrderBots?` begins with the first entry and goes on by one for each bot that has appeared (1634 to 1852, 3156, and 6485 at the begin of a run). The number of an entry is also that of its group (`BotsGroups`, 3296), and a point is only drawn among those of the group (`GetNextSpawnPoint` 164). So with an entry and a group for each slot, each bot gets its own point. A try that brings nobody
  keeps the entry (4188), so nothing gets out of step after a restart, when some tries fail (`Reset Bots Pool`). With `SpawnInOrderID?`, each such try would also use up a point (1010 to 1106), so that is not used.
- *The threshold.* With `Enable Spawn Bots Threshold?`, bots only appear once at most `Spawn Bots Threshold` of them are there (4981 to 5139: `there <= threshold`), and then until all are there (5949). At the begin of a run, nobody is there, so they appear. After that, those that never die always stay. With one less than these as the threshold, nobody comes back.

**What went wrong.** In "Infernal Maze", chance chose a bot and a point for each of 29 bots. So several enemies were at one point, and each dead target came back as any bot, often as an enemy at a point near the player.

**Conversion [played, 2026-12-31]** (`core/trainers/aimbeast/src/spawn/seats.rs`). It applies if all of this is true:

- There are at least two slots, each always has the same bot, none is only for helpers (C-020), and they do not wait for each other (`SpawnGroup`).
- Some slots have one life. In all others, the bot never dies: it is invincible and loses no health by itself, or it survives a hit and the first hit ends the run (C-118) and no zone hurts anybody.
- No bot follows a path, and nothing depends on the view of the player.

Then the list has an entry with its own group for each slot that is left, in the order of the source, and the threshold is one less than the bots that never die, or 0 if all have one life. In that case, the last kill ends the run in both games.

*All at once.* `SpawningSystem` is `INSTANT`: at each step of 0.02 s, about half of the missing bots appear (1244 to 1963). Each of them goes through the same choice of the next entry and of its point as with `NORMAL` (1467 to 3268), so the order stays. 34 bots are there after 6 steps (17, 9, 4, 2, 1 and 1), in 0.12 s, and not after 0.68 s. KovaaKs has all of them after about 0.02 s.

*Points.* No two slots have a point in common, and neither do two kinds of bots, as long as there are enough points (`spawn/shares.rs`). Each slot in turn takes the first point of its bot that is as far from those of the others as the free radius says, or else as far as the bodies are wide. If that leaves somebody without one, as many slots as possible get a point of their own at any distance.
The points that are left are dealt out too, so chance still chooses among them, and the report says that a slot only has a part of them.

*A bot without a point of its own [read, played, 2026-12-31]* (`spawn/twins.rs`). The user wants no two enemies at one point, and agreed to this mark. Two of the conditions below come from no game and only make the rule more careful: that the bot gives no points, and that the map has no zones. In KovaaKs, it appears at a point that is taken. With `DisableCharacterCollision` (+0x841), the game does not ask for room (0x141064600), so it is inside another bot. If both always do the same then, nobody can see or feel one of them, and it is left out. The report says so. That is the case if all of this is true:

- It never dies, gives no points, and another bot of its kind has the point. All points of the kind are single places, and the map has no zones.
- Nothing about its movement is left to chance: it has at most one movement profile. All times of that have the same shortest and longest value: each way, the pauses, the change of the profile and the delay at walls. Each first direction is fixed. It draws no directions, and does not jump, crouch, take a detour or repeat a recording.
- Nothing happens to one of them alone: hits do not push it (`DamageKnockbackFactor` of 0) or make it react, it does not wait for a hit, and it keeps no distance.
- It uses no dash, boost, weapon or push, and AimPort has read all of it but its bite.

In all other cases, the bot stays, with all points of its kind that no other kind has, and the report says that two share one. In "Infernal Maze", 14 fast enemies have 13 points. In 12 runs of 31 s of the original, both that shared a point were 0 cm apart all the time.

**Counts.** 3 of 2,069 installed files, played by the rules of both games, with 6 kills:

| Scenario | Original | Conversion before | Conversion now |
|---|---|---|---|
| Infernal Maze | 14 fast enemies, 6 slow ones, 15 targets, then 9 | 29 bots: 10 to 19 fast enemies and 10 to 19 targets, no slow ones, at 16 to 19 points, and 6 new ones after the kills | 13, 6 and 15, each at a point of its own, then 9 targets |
| Cave Diving | 17, then 11 | 17, then 17 | 17, then 11 |
| Cockroach Simulator | 15, then 9 | 15, then 15 | 15, then 9 |

**Limits.** If there are more points than slots, a slot only draws from its share, not from all points that are free. If somebody dies before all are there, the list begins again and one more bot appears. After a restart, some bots of the last run stay where they are until they get a new place, for 0.4 s at most in 36 restarts, because `Reset Bots Pool` leaves every other one alive. In 35 of 60 runs of the original of "Infernal Maze", two slow enemies share a point as well, because another bot is too close to one that is left. The conversion always has them apart. Slots with more than one life, lists of bots, and bots without a limit that somebody can kill stay as they were.
