# What KovaaKs scenarios still lose in Aimbeast

AimPort is a free program with public source code that converts scenarios between KovaaKs and Aimbeast. It is not made or approved by the
developers of either game. Each conversion comes with a report of what was lost. This list sums up those reports: what KovaaKs
scenarios need that Aimbeast has no setting for, and some behaviour that looks like a mistake.

**The numbers.** A number in brackets says how many of 1,887 installed KovaaKs workshop scenarios have a note about the subject in
their report (December 2026). It does not say how much a player notices, and a scenario can count in several entries. Numbers in the
text are separate counts, partly from slightly different sets.

**How sure this is.** We worked out the rules of both games to simulate scenarios. Only what is marked "seen in the game" was
checked in Aimbeast itself, so please test the rest first.

## Would help the most

**1. Turning around at walls (1,063).** Many KovaaKs bots turn around when they touch a wall or get slow, after a short reaction time.
Aimbeast bots mostly turn just before a wall, so they turn at another place and moment. An `ON COLLISION` event can turn them too, but
without a reaction time.
*Proposal:* turning on contact as a choice, with a shortest and a longest reaction time.
*Examples:* TSK - Always Left, Smooth Thin Strafe Always Left.

**2. Keeping a distance (998).** A KovaaKs bot moves ahead and back by its own times, and only turns early when it is too near or too
far. An Aimbeast bot that has once left its distance goes from one end to the other, whatever its times are.
*Proposal:* a setting beside `KeepDistanceFromPlayer?` with the values `END TO END`, as now, and `OWN TIMES`.
*Examples:* VT Poptrack Intermediate S5, Leapstrafes Control Medium.

**3. A list and a delay for each place (902, all notes about where and when bots appear).** In KovaaKs, a dead target on the left is
followed by the next one of the left list, and each bot has its own delay. Aimbeast has one list, one order and one `CustomSpawnDelay`
for all, and waits for one bot after the other. So targets come back on the wrong side or too late. AimPort works around the list with
hidden teleporters, but only for simple targets.
*Proposal:* for each spawn group, its own list with an order, number of bots, delay and `Spawn Bots Threshold`.
*Examples:* cA x-axis flick (lists), shimcluster (groups that come back together).

**4. Spawning in or out of view (part of the 902).** KovaaKs can prefer spawn points outside of the player's view, or only inside it.
No spawn rule of Aimbeast knows the view. AimPort blocks the points around the last dead bot instead, which works in 96 scenarios. 118
have too few points for it.
*Proposal:* a setting with the values `ANYWHERE`, `OUT OF VIEW` and `IN VIEW`, with an angle and a distance.
*Examples:* VT 1w2ts Advanced S5, SmoothBot Invincible Goated (only in view).

**5. What a block stops (698, with round shapes).** KovaaKs has invisible walls, walls that only stop shots, and visible blocks that
stop nothing (194 scenarios). In Aimbeast, visible blocks stop everything, invisible ones let shots pass, and only boxes can be invisible.
*Proposal:* three switches for blocks of every shape: visible, stops players and bots, stops shots.
*Examples:* Frog Simulator, Fisher Simulator.

**6. First direction of a bot (447).** A KovaaKs bot can have a fixed direction for its first life only. In Aimbeast, the weights count
for every life, so AimPort leaves the first one to chance too.
*Proposal:* a first direction, for the first life or for each one.

**7. Body and movement of the player (413).** KovaaKs players can have any size and eye height, fly, be slower to the side or back, and
choose a second weapon. Every Aimbeast player is 170 cm high, cannot fly, is equally fast in each direction and has one weapon.
*Proposal:* height, width and eye height in the character, factors for the speed to the side and back, and flight.
*Examples:* the Anti-Centering scenarios (a body of 64 cm), Sliding Sphere apex (a room of 150 cm).

**8. Points (347, for rules without a setting).** In KovaaKs, the player can lose points for damage. Aimbeast scenarios have no such rule.
Not counted in the 347: Aimbeast rounds the points of each hit, kill and miss to a whole number, so 0.2 for a hit gives nothing. AimPort
then multiplies all points by one number, so scores cannot be compared with KovaaKs without a calculation.
*Proposal:* a fixed factor for the final score, such as 0.1, and points lost for damage to the player.
*Examples:* D2 SMG Static Pressure Tracking, Close Fast Colosseum Robots (both for damage).

**9. Braking in the air (338) and above the top speed (337).** KovaaKs has friction for floating bots, and brakes bots that are too fast
in any direction. Aimbeast only limits falls (`LimitTerminalVelocity?`).
*Proposal:* friction in the air, and a top speed for all directions with a strength for the braking.
*Examples:* VT Raw Control Novice S5, VT Air Novice (both for the top speed).

**10. Reactions to hits (305).** A KovaaKs bot can react after some damage, with a delay and a cooldown, and change its movement profile.
In Aimbeast, `ON HIT` has a chance, happens at once and cannot change the profile.
*Proposal:* a delay, a cooldown and a needed damage for `ON HIT`, and an effect for the next movement profile.
*Examples:* the Trackstop scenarios (delays).

**11. Bots that push bots (211 with other jetpacks, 123 with lost pushes).** Invisible bots keep many KovaaKs targets in the air or away
from walls. Aimbeast bots cannot push each other, so AimPort searches for a jetpack or a wall range that looks similar.
*Proposal:* a zone that adds a push for as long as a bot is inside.
*Examples:* VT Pasu Novice S5, the VT Raw Control scenarios.

**12. Lives and ends of a run (177).** KovaaKs can limit the lives of each bot, and end a run after an amount of damage. Aimbeast only
has `KillLimit` for that.
*Proposal:* a number of lives for each entry of `Bots`, and a damage limit.

**13. Flight and distance for each movement profile (130).** All movement profiles of an Aimbeast bot share these settings.
*Proposal:* let a profile override them, as it can override its swap time.

**14. Range of weapons (123).** KovaaKs weapons can have a longest range, do less damage far away and shoot through bots.
*Proposal:* a range, a distance where the damage starts to fall, the damage at the end, and a switch to pierce bots.

**15. Bouncing off walls (122).** With `BounceOffWalls`, a KovaaKs bot in the air keeps its whole speed at a wall and goes back like a
ball. In Aimbeast, the wall stops it.
*Proposal:* the same switch, with the share of the speed that is kept.
*Examples:* VT Penta Bounce Advanced S5, Quaker Bot Long Strafes.

Cylinders with flat sides (568), crouching (489) and jumps (111) have many notes too, but Aimbeast has something close for them.

## Smaller things

| KovaaKs scenarios | Aimbeast today | Proposal | Examples | Number |
|---|---|---|---|---|
| Different dashes for one bot, and dashes at hits with a delay | One kind of blink, and `BlinkOnHit?` blinks at once | Several blinks, and a delay and a cooldown at hits | MSS Insanity Raspberry | 82, and 10 at hits |
| Bots that are slower to the side or back | One `MovementSpeed` | A factor for each | REVENGE - 2Click Pressure | 72 |
| Points for distance and for finished strafes | `DISTANCE TRAVELED` gives 20 points for each second at full speed, whatever that speed is. Strafes pay while they last | Points for each metre, and at the end of a strafe | | 27 and 23 |
| Targets that fly at the player | Bots walk level, so the target grows in its place | A flight to the player, and an event on arrival | PulseShot, shimPressure | 28 |
| Paths along waypoints | None. AimPort uses launch pads, or bots that appear again and again along the way | Waypoints with a loop and a pause | World Map, TSK Box Tracking | 11 to and fro, 8 round, 4 lost |
| Bots that follow the player's strafes, or react when they see the player | Only recordings know the player's keys, and they end when the player stands still | A profile that follows or opposes, and a trigger for the first sight | OW Mirror, Ground Plaza Easy | 21, and 5 for the sight |
| Jetpacks with fuel | They never run out, so some targets fly too high | Fuel in seconds, and how it comes back | WALLHACK - Rinsphere | 21 |
| No misses right after a kill, for automatic weapons | Every miss counts | A short time after a kill | | 21 |
| Bots that shoot at other bots | They only shoot at the player | A choice of the target | 1w1t Race | 16 |
| Short sprints | `SPEED UP/DOWN` has no end | A duration | LDDH | 14 |
| Zones that take some health, teleporters with a delay | `Kill_Block` always kills, and teleporters work at once | Damage and an interval, and a delay | | 11 |
| Sizes and speeds that adapt to the player | Nothing like it | A size and a speed that follow accuracy or kills | Avasive DomiSphere Slow Adapt | 8 |

## Possible mistakes in the game

Some of this may be on purpose. "Not tried" means that it follows from the rules that we worked out.

| What happens | What we would expect | How sure |
|---|---|---|
| Shots stop at height 0, as if there were an invisible floor. AimPort lifts 1,775 of 1,889 maps because of that | Only blocks stop shots | Seen in the game (VT Controlsphere Intermediate S5) |
| After a restart, a bot whose last life ended close to a wall can begin in the wrong direction. AimPort works around it in 24 scenarios | A restart forgets the last run | Wrong start seen in the game (Hewchy's VAI 45), cause not tried |
| After a restart, a teleporter with several exits in order goes on with the next one. So a scenario whose targets follow a fixed order begins at another place of that order in each run, and runs cannot be compared | It begins with the first exit, as after loading the scenario | Seen in the game (cA x-axis flick, converted) |
| With `DO NOT SPAWN`, a bot without `SpawnInAir?` never appears above any ground, because the game looks for room while the bot is halfway in the ground | It looks where the bot will stand | Not tried |
| The frame rate changes how bots keep a distance. One that keeps 5 to 10 m was beyond 9.9 m for half of the time at 60 frames per second, and beyond about 8 m from 120 on | The same at each frame rate | Simulated |
| A bot with a 0 in `BotsWeight` takes the chance of the next one in the list. A container with a `HideWeight` of 0 always hides | 0 means never | Not tried |
| `SpawnInOrderID?` ignores the spawn groups. Without a free point in its group, a bot can appear at one of another group | Bots stay in their group | Not tried |
| When another kind of bot takes a dead one's place, the old `ON HIT` and `ON DESTROY` triggers still start the new bot's event with the same number | Only the new bot's triggers count | Not tried |
| `FULL AUTO` weapons shoot one bullet, whatever `BulletsPerShot` says | They use the setting | Not tried |
| Projectiles vanish at walls without their explosion | They explode there | Not tried |
| If a bot slows the player down and dies before that is over, the player stays slow, also in the next life | The slowdown ends | Not tried |
| After a death, the player looks along another random spawn point than the one where they appear | One point for both | Not tried |
| `MapScale` and the event effect `SWITCH CHARACTER` seem to do nothing | An effect, or no such setting | Not tried, and we may have missed it |
| An `ON DESTROY` event that always does `DESTROY` or `END MATCH` starts itself again, and the game may close | It happens once | Inferred |
