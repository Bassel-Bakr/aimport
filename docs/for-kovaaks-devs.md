# What Aimbeast scenarios still lose in KovaaKs

AimPort is a free program with public source code that converts scenarios between KovaaKs and Aimbeast. It is not made or approved by the
developers of either game. Each conversion comes with a report of what was lost. This list sums up what we know about the way to
KovaaKs: what Aimbeast scenarios have that KovaaKs has no setting for, and some behaviour that looks like a mistake.

**The numbers.** They come from installed Aimbeast scenarios, mostly from the Steam Workshop. The collection grew from 300 to 461 scenarios
while we counted in December 2026, so a number names its total where our notes have it. It says how many use a setting or lose something, not how much a
player notices. On 24 December, the reports of 228 of 300 scenarios (76%) left out nothing that affects how they play.

**How sure this is.** We worked out the rules of both games to simulate scenarios. Nothing in this list was checked in KovaaKs itself, so please
test it first.

## Would help the most

**1. Friction while stopping (239 scenarios).** Aimbeast has a friction of its own for characters that stop. KovaaKs has `BrakingFrictionFactor`
for that, but it seems to do nothing: every character stops with its whole `Friction`. That concerns your own scenarios too. In 449 of 1,692
KovaaKs scenarios, a target or the player would stop in another time if the factor worked.
*Proposal:* let the factor count, but only in new files, because creators have tuned the old ones without it.

**2. Directions by chance (114 scenarios to the sides, 70 ahead and back).** An Aimbeast bot can draw each new direction by weights, so it may take the same one
twice, or rest. In KovaaKs, left and right always alternate, and so do ahead and back. There is no pause between ahead and back, and
both directions of a pair share one range of times, apart from a factor.
*Proposal:* a weight, a shortest and a longest time for each direction, a chance to repeat or to rest, and a pause between ahead and back.
*Example:* SHARINGAN AWAKENING.

**3. Turning before a wall (77 of 419 scenarios for walls ahead and behind).** Aimbeast bots look for walls within a range on all sides, and flying ones also for the floor and the
ceiling. KovaaKs bots only turn once they touch a wall or get slow, and only between left and right. At a wall ahead or behind, they press against it until their
time is over.
*Proposal:* a range for each direction in the dodge profile, at which the bot turns around.
*Examples:* REACTIVE STRAFER 3, DeceptiveTrack Main (floor and ceiling).

**4. Points for headshots (48 of 300 scenarios have bots with a head and other points for it).** KovaaKs has one `ScorePerHit`. Headshots only
give other points through `ScorePerDamage`, so that only works if the damage fits.
*Proposal:* `ScorePerHeadshot` beside `ScorePerHit`.

**5. From one end of the distance to the other (45 scenarios keep a distance).** An Aimbeast bot that has once left its distance goes from one end to the
other. A KovaaKs bot turns by its own times in between, so it turns too early or waits at an end.
*Proposal:* a switch beside `MinTargetDistance` and `MaxTargetDistance` that only lets the ends turn the bot.
*Example:* JUMPTRACK V2 INT.

**6. Strafes that outlast a dodge profile (49 of 607 bots).** With `FinishDodgeBeforeSwap?`, an Aimbeast bot ends its strafe although its profile has changed. In
KovaaKs, the time of the strafe begins anew at each change. 28 of these bots change every 0.1 seconds, so AimPort has to shorten the times of their strafes.
*Proposal:* a switch to finish the strafe first.
*Example:* JUMPTRACK INT.

**7. Reactions of bots (36 of 300 scenarios had lost some, not all because of KovaaKs).** Aimbeast bots can stop, change their speed or turn when they are hit, change direction, or
have blinked. In KovaaKs, only a timer or damage can start an ability of a bot, and no dodge profile has a speed of its own.
*Proposal:* abilities that start after another ability or at a change of direction, and a factor for the speed in the dodge profile.
*Examples:* GROUND DEMONIC (stops), AIR BOT SMOOTH RNKD (changes its speed).

## Smaller things

| Aimbeast scenarios | KovaaKs today | Proposal | Examples | Number |
|---|---|---|---|---|
| Bots whose speed to the sides falls while they go up or down | Only `FlightObeysPitch` does that, and then the bot also climbs and sinks along its view, and is equally fast up, down and to the sides | One speed for all directions as a switch of its own | DIAG | 14 bots |
| Blocks that move, hide or vanish during a run, by a timer or at a number of kills | Nothing in a map changes during a run | Blocks with an event | BIRDSWITCH | 4 |
| Teleporters with several exits, in order or by chance | One `Target` for each | A list of targets | | not counted |
| Flying bots that turn around at a floor or a ceiling | They stay there as long as they hold the key | A switch to turn around, as for left and right | | not counted |
| Recorded movement that plays parts in a random order, and still keeps a distance and turns at walls | A recording always plays from its first step, and ignores distance and walls | A start by chance, and switches for distance and walls | CLOSE LONG STRAFES - S 15S, POSSESSION DUELS (moves the player) | 6 for bots, 5 for the player |
| The score times critical hits, damage, or kills per death, and points for a kill divided by the lifetime of the bot | Factors for accuracy and the efficiency of kills and damage only | A choice of more factors, and points that fall with the lifetime | | 5, with other things |
| One round of bots for all places, in which each bot comes once | Each place goes through its own rotation | A rotation that several places share | | 4 |
| Runs that end after some misses | No such limit. Creators use explosions that kill the player, as in 9 NeverMiss scenarios for KovaaKs | A number of misses that ends the run | SIXSHOT NEVERMISS | 3 |
| Targets that take time away if nobody shoots them | `TimeRefilledByKill` only adds time | Time lost when a target goes away by itself | PRESSURE BALANCE | 2 |
| Launch pads with a random speed, or that throw down | Jump pads always throw to the same height, and only up | A shortest and a longest speed, and a direction | | 2 maps have launch pads |
| No spawn points in a box around the last target, so that the next one is on the other side | Only a radius (`BlockedSpawnRadius`) | A box with three sides | 143 LINEAR CLICK | not counted |
| Dashes in directions drawn by weights, with random lengths | A fixed direction or that of the movement, and one length | Weights, and a shortest and a longest length | | not counted |
| Bodies that are boxes with their own length and width | One size for both | A second size | | not counted |
| A steepest slope that somebody can walk up | Always about 44.8 degrees | A setting for the angle | | not counted |

## What AimPort does instead

These workarounds are in the converted files, so a change of the rules behind them would break the scenarios.

| Aimbeast scenarios | What the converted file has | What still differs |
|---|---|---|
| Spawn points that stay closed as long as their bot lives, with a timer that goes on through the list | One slot in `AddedBots` for each point, with the pause as `MinRespawnDelay` and `MaxRespawnDelay` | Not tried in the game |
| Bots that keep a distance from one end to the other | Times ahead and back, found by playing both games, with which the bot is as often at each distance | It turns at other moments |
| Bots that turn around before a wall | They turn at the wall | They press against walls ahead and behind |
| Movement that plays parts of a recording in a random order | Random strafes with similar times, or a recording if somebody ticks "Let bots repeat the recording". For the player, always one long recording | A recording is the same in each run |
| Runs that end after some misses | A weapon with very fast projectiles that explode at walls and kill the player | Only a miss that hits a wall counts |
| Bots whose speed to the sides falls while they fly up or down | The mean of their speeds to the sides | The speed no longer changes during the flight |
| Friction while stopping | The whole `Friction` | Players and bots stop a little later |
| Other points for headshots | `ScorePerDamage`, if the damage fits | Otherwise, headshots count like hits on the body |
| Teleporters with several exits | The first exit | The others are never used |

## Possible mistakes in the game

Some of this may be on purpose, and some scenarios may rely on it. "Not tried" means that it follows from the rules that we worked out. "Simulated" means that we also played it
outside of the game. Weapon profiles are from a sample of 2,740.

| What happens | What we would expect | How sure |
|---|---|---|
| **Speeds that change during a run are compared with exactly 0.** Such a number can come to rest at 0.0001, and then the check fails without a sign. The program of the game takes the length of the speed of a character and asks whether it is exactly 0 (0x141062590). Other places have a tolerance (0.0001 for healing, 0.00000001 for damage). Settings that never change, such as `Gravity`, are fine that way | The same small tolerance for whatever is measured or added up | Read in the code of 3.9.16. Not seen to go wrong so far |
| `BlockedMovementPercent` also takes bots for blocked that stand still in a pause or have just appeared. Pauses above 0.35 seconds can begin again and again, so the target of TrackStop Easy sometimes stops for several seconds. Smooth Thin Strafe Always Left relies on the turn at the spawn | Only something in the way counts | Simulated |
| `EverySpawn` for the first direction of a bot also counts at each change of the dodge profile. `SwapDodgeProfile` never brings the first direction back, and the first life begins to the right and ahead, whatever is set | Each value does what its name says | Simulated |
| `CooldownTime` of a dodge profile leaves that one out of the draw, but can then take another one than was drawn, even one with a cooldown. Bouncesphere Smoothness repeats its first profile because of that | The drawn profile comes | Simulated |
| If a list of dodge profiles in order has the same name twice, the bot jumps back to the first of them | The list goes on | Not tried |
| A time of 0 means never again. With 0, `DamageReactionCooldown` and `AimPunchCooldown` let something happen once, and `AIReuseTimer` lets a bot try an ability once in a run. Without any delay, `AIDamageReaction` does nothing | No wait at all | Simulated for the abilities, the others not tried |
| `FirstShotRecoilMult` counts for every shot of a weapon without bursts, also while the trigger is held. 35 weapon profiles have 0 or 0.5 there | Only the first shot after a pause | Not tried |
| `TimeBetweenBursts` is the time between the shots of one burst | The time between two bursts | Not tried. No weapon profile of the sample has bursts |
| `ZoomBlockedInAir` keeps the sights down on the ground. They only go up in the air, if the key was pressed on the ground | The other way round | Not tried. No weapon profile of the sample uses it |
| `ProjectileAcceleration`, `AccelIncludeVertical` and `MinimumDecelVelocity` do nothing | Projectiles get faster or slower | Not tried. No weapon profile of the sample has an acceleration |
| `HomingProjectileAcceleration` never lets a projectile follow anybody. 52 weapon profiles set it | Projectiles that follow a target | Not tried |
| `BounceOffWorld` and `ExplodesOnContactWithWorld` do nothing. Only `BounceCount` and `Explosive` decide. 55 weapon profiles switch both on | The switches count, or are gone | Not tried |
| `AIDamageReactionCooldown`, and `CooldownType`, `CooldownTimer` and `MaxCharges` of a weapon seem to do nothing | An effect, or no such setting | Not tried, and we may have missed it |
| `LOSReactCooldownTime` ends together with the reaction, so a bot can react again at once | The time counts after the reaction | Not tried |
| `PSRManualNegation` counts for the usual recoil, but not for the pattern to which it belongs | It counts for the pattern | Not tried |
| In the first frame of its life, a bot walks even in the air. So a target without `Gravity` and `AirControl` keeps `Acceleration` times the length of that frame as its speed for its whole life. Those of "Floating Heads Timing 400% no mag" fly at 1,200 cm/s below 83 frames per second and at 417 with 240 | The same at each frame rate | Read in the code |
| A `DragCoefficient` of 100 (16 bots) turns a character around below 100 frames per second | The same at each frame rate | Simulated |
| Round targets are hit by a shape with flat sides that is a little smaller. 2.3% of the shots that would hit a real ball of that size miss at its edge | Targets are hit where they are round | Not tried |
| Some things depend on what was played before. A player without a spawn point stands where the last scenario left them. The wait of a jetpack and the jumps that are left in the air go on in the next run | Each run begins alike | Not tried |
| `EndChallengeAfterDamage` counts the damage that any character takes, in all of its lives and from zones too. So a bot that falls into a deadly zone can end the run of the player. "1w1ts flick pressure" uses that on purpose (6 of 1,606 scenarios have the setting) | The damage of the player, or a second setting for that of bots | Read in the code (0x14106bbf0) |
| With `JumpFrequency` and `CrouchInAirFrequency`, a flying bot draws both keys on their own. If it holds both, they cancel each other out and it stays at its height. A bot with 0.5 for both only flies up or down for half of the time (23 of 1,606 scenarios) | One draw between up, down and rest | Simulated |
| Incomplete files have results that change by chance: `UsePerBulletSpread` with fewer places than bullets, and a rotation that names a missing bot | A message, or a fixed replacement | Not tried |
