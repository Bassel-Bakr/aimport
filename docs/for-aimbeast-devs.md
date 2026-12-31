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
for all, and waits for one bot after the other. So targets come back on the wrong side or too late. AimPort works around that with
hidden teleporters, but only for simple targets, or for up to 4 kinds of bots and a player who cannot walk.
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
choose a second weapon. Every Aimbeast player is 170 cm high, cannot fly, is equally fast in each direction and has one weapon. Even the leap and the blink never go up or down with the view (`AB_C_Trainer` 18416 to 18714 and 26056 to 26409), so a diver as in "Cave Diving" has no counterpart.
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

**14. Range of weapons (123).** KovaaKs weapons can have a longest range, do less damage far away and shoot through bots. Bots need a range for their weapons too: with one, an enemy could hurt whoever comes close, as with the bites of KovaaKs (13 scenarios).
*Proposal:* a range, a distance where the damage starts to fall, the damage at the end, and a switch to pierce bots.

**15. Bouncing off walls (122).** With `BounceOffWalls`, a KovaaKs bot in the air keeps its whole speed at a wall and goes back like a
ball. In Aimbeast, the wall stops it.
*Proposal:* the same switch, with the share of the speed that is kept.
*Examples:* VT Penta Bounce Advanced S5, Quaker Bot Long Strafes.

**16. Moving the player at a moment of the run (2 scenarios, but it stops the whole run).** Some KovaaKs scenarios lead through several rooms: after each boss, a
bot throws the player into the next teleporter. No event of Aimbeast can move the player.
*Proposal:* an event effect that teleports the player to a spawn point, or one that throws the player.
*Example:* TRACKING RITE OF AIMER.

**17. Recordings of the player with all keys (6 scenarios).** A `.tds` only has directions, plays parts of them in a random order, and jumps by chance (`JumpChance`, asked
every 0.2 seconds).
*Proposal:* jumping and crouching in the recording, and a switch to play it from its start and in order.
*Example:* Bouncy Castle [EASY], where the recorded player jumps all the time.

**18. View, camera and trigger of the player at the start (3 scenarios seen from above).** In KovaaKs, the camera can hang above the player and look straight down, and a recording holds the trigger, so the player only walks. In Aimbeast, a spawn point that looks down also tilts the body,
which then hardly walks, so AimPort leads the player through a hidden teleporter that turns only the body upright. The camera behind the player and `Auto Fire Enabled?` are settings of the person who plays, so no scenario can ask for them.
**That makes these scenarios easy to cheat:** the shots stand for touching. In KovaaKs the recording shoots all the time, so whoever crosses a bad bot has lost. In Aimbeast, each shot needs a held button or "Auto Fire" (`AB_C_Trainer` 32582, 68500 and 79046, `Override Weapon` 4261), so the player can just stop shooting while crossing one.
*Proposal:* a pitch for the spawn point of the player that turns only the view, optional settings of a scenario for the camera (distance, height and angle), and one that makes the weapon shoot all the time, which the player cannot turn off. Best of all would be an event for a bot that touches the player, wherever the camera is.
*Examples:* Infernal Maze, Worm The Eater, The World's Hardest Scenario.

Cylinders with flat sides (568), crouching (489) and jumps (111) have many notes too, but Aimbeast has something close for them.

## What AimPort does instead

These workarounds are in the converted files. Somebody who opens one in the editor will see them, and a change of the rules behind them would break the scenarios.

| KovaaKs scenarios | What the converted file has | What still differs |
|---|---|---|
| Each place has a bot of its own | A hidden teleporter for each place, high above the map. `SpawnOverlapProtectionDurationType` is `BOT LIFETIME`, so the spawn point in it is closed as long as its bot lives. An event goes on through the list every 0.025 seconds (`CYCLE BOTS`), and `UPDATE BOT AMOUNT` asks for one bot more than there are | Bots come back about 0.09 seconds later. All share one delay. At 60 frames per second, a bot that runs at the player starts 0.15 seconds late |
| Each bot has one life or never dies | One entry of `Bots` and one group with its own spawn point for each bot, `SpawnInOrderBots?`, and a `Spawn Bots Threshold` of one less than the bots that never die, so that nobody comes back | The bots appear within 0.12 seconds instead of at once. A real number of lives for each bot would also work for bots that die twice |
| Each place has a list of targets in order | Hidden teleporters whose exits come in order | A restart goes on where the last run ended |
| A bot throws the player into a teleporter after a boss | An invisible container below the player that is gone at a number of kills (`KILL COUNT`, `DESTROY`), above a teleporter | The player falls at once instead of after 0.1 to 0.3 seconds. Each container only counts one number of kills |
| A recorded player jumps | `JumpChance` from how long the player stands before each jump, and the mean height of all jumps. A player who only jumps in place gets a launch pad below the feet with a random speed instead | The jumps come at other moments and are all equally high, but for those in place |
| Walls throw a recorded player back (`BounceOffWalls`) | Invisible launch pads before each wall, one every 180 cm, with random angles | The direction after a wall is by chance, and the pads throw bots too |
| Bots push the player around | Launch pads at the walls of the room, with random parts of their speed, or random angles for a jump pad | The player goes along other ways than in KovaaKs |
| The camera hangs above the player, who hits moving bots ("Worm The Eater") | The player floats up there between invisible copies of the walls. The spawn point is in a teleporter above the map and leads straight down, which tilts the view and the body. The teleporter leads to the real start at once and turns only the body upright again (`Teleporter` 1150 to 1309), so the player begins with the view down | Nobody has to keep looking down or to shoot. The wish about the start of the player would solve this |
| The player gets around by the push of their own explosions | A leap backwards (`EnableLeap?` with a negative `LeapDistanceMin`) and a jump | The leap is always as strong and as steep, and comes from the jump key. Explosions that also push the player would solve this |
| Doors open after a button, after two guards and after a boss ("Doom") | Nothing any more. The workaround needed sizes and distances that no game has | Not converted |
| The player dives through a cave: they fly where they look, and only move the mouse ("Cave Diving") | Nothing any more. The workaround needed sizes and distances that no game has | Not converted |
| The player is smaller than 170 cm, in rooms made for that | Everything in the scenario is larger by the same factor | None that a player notices |
| A bot runs at the player as soon as its place is free | A launch pad 1 cm before its spawn point, for the time that the event needs to find the place | Up to 0.07 seconds later than in KovaaKs at the start of a run |
| The player walks into bots instead of shooting at them: some give points, others end the run ("Infernal Maze", "The World's Hardest Scenario") | Nothing any more. The workaround needed sizes and distances that no game has | Not converted |
| Walls throw the player back in the air without a loss of speed, as in the "Anti-Centering" scenarios (`BounceOffWalls` in KovaaKs) | Nothing any more. The workaround needed sizes and distances that no game has | The player loses speed at each wall |
| The only life of the player ends in a zone | An `End_Game_Block` instead of a `Kill_Block`. If a teleporter leads somebody into it, its upper side goes through the middle of the body there | Everybody sees the block |
| Flying bots with one speed for all directions | `FlyNormalizeMovementSpeed` with `FlyPauseSwap` for the time in which the bot holds neither the key for up nor that for down, or both | 1.9 % off to the sides and 13.7 % up and down on average in 14 played scenarios. Up and down come in turns, not by chance |
| Invisible bots push targets up, down or to a side | A jetpack, or a range in which the bot looks for walls, both found by playing both games | Heights and speeds are only alike on average |
| `BounceOffWalls` | Wall ranges, more control in the air, an event that turns the bot at a touch, and stronger jumps | Walls take the speed away that KovaaKs gives back |
| Paths along waypoints | An invisible container that moves along the way and carries the bot, or invisible launch pads at the bends | A bot that somebody can kill has to wait for the container |
| Targets that go to and fro along a slope, such as all "VAI" scenarios | An invisible container that glides from end to end and carries the bot | Only works for bots that nobody can kill |
| Targets that somebody can kill and that go along a slope | `ON DIRECTION CHANGED (L/R)` with `FLY UP/DOWN` and a power of 0, which makes the flight take its other direction | The sides move up to 3 frames later than the flight. A bot whose direction can lead up would need none of this |
| `ON DIRECTION CHANGED (U/D)`, `(F/B)`, `ON HIT` and `ON DESTROY` go on calling the next bot in the same place, whose event with that number may do something else (`Unbind All Events Bindings` leaves them out) | That event gets the last number, and numbers without an event get a chance of 0 | A bot with five events can still be called by the wrong one |
| Volumes in which bots appear | A grid of up to 1,936 spawn points | Bots only appear at these points |
| Maps below height 0 | The whole map is lifted | Nothing that a player notices |

## Smaller things

| KovaaKs scenarios | Aimbeast today | Proposal | Examples | Number |
|---|---|---|---|---|
| Different dashes for one bot, and dashes at hits with a delay | One kind of blink, and `BlinkOnHit?` blinks at once | Several blinks, and a delay and a cooldown at hits | MSS Insanity Raspberry | 82, and 10 at hits |
| Bots that are slower to the side or back | One `MovementSpeed` | A factor for each | REVENGE - 2Click Pressure | 72 |
| Points for distance and for finished strafes | `DISTANCE TRAVELED` gives 20 points for each second at full speed, whatever that speed is. Strafes pay while they last | Points for each metre, and at the end of a strafe | | 27 and 23 |
| Targets that fly at the player | Bots walk level, so an invisible launch pad at each spawn point throws the target. If targets turn back or differ, they grow in their place | A flight to the player, and an event on arrival | PulseShot, shimPressure | 28 |
| Paths along waypoints | None. AimPort lets the bot stand on an invisible container that moves along the way, or uses launch pads, or bots that appear again and again | Waypoints with a loop and a pause | World Map, TSK Box Tracking | 11 to and fro, 8 round, 4 lost |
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
| **Numbers that change during a run are compared with exactly 0 or exactly 1** (`EqualEqual_FloatFloat`). Such a number can come to rest at 0.0001, and then the check fails without a sign. `Play Footsteps` and the sway of the weapon (`TL_Walk`) need an upward speed of exactly 0, and `TL_Breathing` a whole speed of exactly 0. `IsMovingForward`, `IsMovingRight` and the others need a key that is exactly 1, so half a stick to the side would not count as a strafe for `Current Movement`, by which some bots choose their times (`UpdateMovementTDS`). Settings that never change are fine that way | A small tolerance for whatever is measured or added up (`NearlyEqual_FloatFloat`, as you already do for `HeightFromGround`), and `> 0` for keys | Read in the code (`AB_C_Trainer` 12862, 45966, 59341, `Play Footsteps` 356). Not seen to go wrong so far |
| Shots stop at height 0, as if there were an invisible floor. AimPort lifts 1,775 of 1,889 maps because of that | Only blocks stop shots | Seen in the game (VT Controlsphere Intermediate S5) |
| After a restart, a bot whose last life ended close to a wall can begin in the wrong direction. AimPort works around it in 24 scenarios | A restart forgets the last run | Wrong start seen in the game (Hewchy's VAI 45), cause not tried |
| After a restart, a teleporter with several exits in order goes on with the next one. So a scenario whose targets follow a fixed order begins at another place of that order in each run, and runs cannot be compared | It begins with the first exit, as after loading the scenario | Seen in the game (cA x-axis flick, converted) |
| With `DO NOT SPAWN`, a bot without `SpawnInAir?` never appears above any ground, because the game looks for room while the bot is halfway in the ground | It looks where the bot will stand | Not tried |
| **Bots turn around to the side some frames later than up or down.** The direction to the side only gets to the movement by a timer of three frames (`UpdateNextMovementPosition`, `Delta * 3.0`), which rings in every fourth one, but `FlyNextMovementUD` counts at once. So a bot that goes to and fro along a slope makes a curve at each end, 15 to 45 cm wide at 240 frames per second, and its line wanders. | Both directions change in the same frame, or `SWITCH DIRECTION (L/R)` sets `NextMovementPosition` at once | Read in the code of `AB_M_BOT` and simulated |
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
| `FLY UP/DOWN` never ends on its way down if `FlySpeedScaledAccelerationDeceleration` is on. The game only counts the way down while `FlyCurrentAcceleration` is below 0 (`AB_M_BOT` 78812), and with that setting it never is (`Update Fly V2 Acceleration` 874) | It ends after its distance, as on the way up | Read in the code and simulated. We switch the setting off for such bots, with rates that come out the same |
| A change of the movement profile (`SwapMovementProfiles?`) does nothing to a flight up and down, which has a clock of its own | The flight begins anew with the profile, or has times for each profile | Read in the code. An event `ON SPAWN` with `FLY UP/DOWN` leads bots over a shorter first way, and `ON DIRECTION CHANGED (U/D)` with `SWITCH DIRECTION (L/R)` keeps both parts of a slope together |
| A bot that flies up and down leaves its body at its spawn point, and only its target flies. So its point, and all others within the radius of the body and 10 cm, stay closed until it is shot (`IsAnyBotInRange?` in `AI_Spawn`) | The body flies along, or the target counts for that | Read in the code and simulated ("Fireworks Flick" had 2.3 instead of 3 targets on average before we switched the spawn protection off) |
| If no spawn point of the next bot is free, the spawner goes on with the last point that it found, whatever its group is. So a bot can appear at a point that is for another one (`AI_Spawner_Manager`) | It waits for a point of its group | Simulated (15 of 35 new bots of "1w1ts flick pressure" were of the wrong kind before the workaround) |
| `Kill_Block` and `End_Game_Block` do nothing to a player whose character file has a `GameVersion` below 1.9 (`AB_C_Trainer`, the response of the capsule to channel 7) | They work with any file, or the editor says so | Read in the code |
| With `OnPlayerDeath` `END SESSION`, a `Kill_Block` does not end the run. The player begins the next life | The run ends | Read in the code |
| A `Kill_Block`, an `End_Game_Block` and a teleporter only notice who touches one of their sides. Whoever is teleported into the middle of one is only noticed on the way out | They notice everybody who is inside | Read in the code |
| For the first 0.15 seconds, a bot walks to where it appeared, even if a teleporter has moved it since | It stands still, or begins with its first direction | Simulated |
| With `EnableBotMovement?` off, a bot still walks back to where it was a few frames ago. So one that a launch pad or a hit pushes brakes in the air, unless its `MovementAcceleration` is 0 | It has no force of its own | Read in the code |
| With `FlyIgnoreWallDetection`, a flying bot waits at a floor or a ceiling, but keeps its speed there and has to brake it when its time is over. So it leaves later, and the slower its brakes are, the later | The surface takes its speed away | Simulated |
| In a pause between up and down (`FlyPauseSwap`), nothing keeps a flying bot below a sloped ceiling or above a sloped floor, so it can get through | The look for walls also counts in a pause | Simulated |
| A bot with `KeepDistanceFromPlayer?` cannot walk back to its distance and then stop. With `ForcedFB?` it goes on to the other end, because `TooCloseToBack?` and `TooCloseToPlayer?` stay on once it is back in range (`AB_M_BOT` 67666 to 67826 skips 68158 and 68481). Without it, each look outside turns a way ahead into a rest (71261, 71309), so it only pushes for a part of the time, and how much depends on the frame rate: its time and the delay of 0.05 s (6865) end together | Both flags go off as soon as the bot is in range, or it holds its direction until then, and a new value of the setting lets it rest inside | Read in the code. All settings of a movement profile were gone through. Bots of KovaaKs without a movement ahead and back of their own do this |
| `EnableBotCollisions?` does nothing with a single kind of bot. The game asks the switch in `LoadBotModel` (10292) before `Load Bot Config` reads it from the file (997), so it counts one file late | It counts from the first life on | Read in the code |
| A bot that appears pulls its trigger while it still counts as gone. So its first shot never comes, and a burst has one shot less (`AB_M_BOT` 62, 326, 72750) | The first shot counts, or the timer begins without one | Read in the code |
| With `CycleBotProfiles?` and more weights than bots, no other round begins after the first one, `END SESSION` never comes, and all later bots are invisible and without a file (`AI_Spawner_Manager` 2027 to 2702) | Only the bots count | Read in the code |
| Starting a run anew takes only every other bot away, because the list gets shorter while the game goes through it, and leaves an empty place in the list of those that wait (`Reset Bots Pool` 344 to 757). The bots that stay keep their timers, so an `END MATCH` of one can end the next run almost at once. In our simulation, that happens after 0.02 s in PIANO TILES and after 0.1 s in PRESSURE AIMING - 2 TARGETS HARD | All bots go away | Read in the code |
| A step without a direction in a recording of the player does not stop them. They walk away from the middle of the map, because the game takes their place for a direction | The player stands still | Read in the code |
