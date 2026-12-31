# What a run has to do

This is the work of both games in one run, written like a task in a programming contest: what comes in, what has to come out, and what happens in which order. It says nothing about how AimPort gets
fast. That is in [performance.md](performance.md). So this page stays the same, however the code changes, and whatever makes the code faster has to do exactly what is written here.

Each step names its place in the games or in our code. The full rules, with how sure each one is, are in [app.md](app.md) for Aimbeast, in C-107 of [porting-followup.md](porting-followup.md) for KovaaKs,
and in [game-functions.md](game-functions.md) for each function. If this page and one of these say something different, look into the code of the game, and correct the one that is wrong.

## The task

Play a scenario of KovaaKs or Aimbeast exactly as its game does, and tell what a player sees.

**Input**

| What | Size in the installed scenarios |
|---|---|
| the files of the scenario: bots, weapons, characters, movement, events, points, time limit | up to some hundred bots in a list, mostly 1 to 50 at a time |
| the map: solid blocks, spawn points, and zones that do something to whoever touches them | from a handful of blocks up to some thousand |
| the wish: seconds to play, a seed, frames per second | `Wish` in `core/contracts/src/scene.rs` |
| what the player does, if somebody plays: keys and mouse, each with its time | `Turn` in `core/contracts/src/scene.rs` |

**Output**, 120 pictures for each second of the game (`Scene`):

| What | How |
|---|---|
| each bot in each picture | which one it is, its place along three axes, its width and its height, or -1 if nobody is there |
| the map | its blocks once, and then each one that changes |
| the player | eyes, camera, and in a played run shots, hits, health, ammunition and points |
| the end | when the run is over, and why |

**Rules for a right answer**

1. **The answer of the game counts, to the last digit.** There is no tolerance. The game reckons most things with numbers of 32 bits and rounds after each step, so the order of the calculations is part of the task.
2. **The same input gives the same output**, on each computer and in the browser. All chance comes from the seed.
3. **Each random number is drawn when the game draws it.** One too many or too few changes everything after it.
4. **The order of the steps counts.** What an earlier step has changed is seen by the later ones in the same frame.
5. **Ties are decided by the game's own order**, which each step below names.
6. **Each frame rate has to work**, from 30 to over 2,000 frames per second. Without a wish, a frame takes 1/240 s.

## Before the first frame

1. Read the files with all oddities of the game: what a missing value means, what a broken line does, which file wins if two have the same name.
2. Build the map: turn each block into a solid body, and each zone into what it does.
3. Work out what each bot is: size, speeds, health, weapon, movement, events.
4. Seed the random numbers.
5. Put the player to a spawn point, set clock and points to 0, and begin the timers that bring in the bots.
6. Tell the first picture.

A run of Aimbeast that is played once more begins with what the game keeps of the last one ([known-gaps.md](known-gaps.md) says what is left out).

## A frame of Aimbeast

`play` in `core/simulation/src/session.rs`. A bot is an `Actor` in `core/simulation/src/zones/actor.rs`, and all of them are in a `Stage`.

```
input:  the state after the last frame, the keys and the mouse of the player in this frame, dt
output: the state after this frame

 1  the player: take the keys and clicks in the order in which they were pressed, and turn the view
 2  the map: blocks that already move go on, and notice nobody
 3  sizes: the time lines of all bots go on
 4  the player: balls that already fly go on, then the body moves
 5  for each bot, in the order of the slots:
 5a     walk, fall or fly for dt: speed, friction, walls, floor, steps
 5b     do what the zones do that it has touched on the way, the first one on the way first
 5c     push the bots that it has run into
 6  the player's own step: weapon, delays
 7  for each bot, in the order of the slots:
 7a     look up, down, to the sides, back and ahead: how far is the next wall?
 7b     jetpack, then the highest speed of a fall
 7c     go on towards the place that its behaviour tree has chosen
 7d     blinks and all other delays that are over, in the order in which they are in the list
 8  the balls that the player has shot, and what hurts the player
 9  the end of the run, if there were enough kills
10  delays of teleporters and of the spawner
11  all timers of the run that are over: the one that ends first comes first,
    and of two with the same end the one that the heap of the engine gives first
        directions, jumps, shots, new bots, events, the end of the run
12  what the timers have switched on begins in this frame
13  every second frame: tell a picture
```

- **All bots move before any of them decides something.** So a bot chooses its next direction by where the others are at the end of the frame, and that direction only counts in the next one.
- **A timer ends in the first frame whose clock is past its end**, not when both are equal. Whatever is set in a frame counts from the end of that frame ([game-logic.md](game-logic.md)).

## A frame of KovaaKs

`Arena::frame` in `core/simulation/src/arena.rs`. The player and the bots are the same class there, a `Being`, and only their controllers differ.

```
input:  the state after the last frame, what the player wants to do, dt
output: the state after this frame

 1  the clocks of the run, of the world and of each character go on by dt
 2  everything that waits for nothing, in the order in which it was made:
        controllers, weapons, abilities, objects that hurt, the flight of projectiles
 3  everything that has waited for something in step 2, in the order in which that was done:
 3a     for each character: gather the others that stop it, then move for dt
 3b     tell those whom it has met
 3c     what it touches: zones and balls of abilities
 3d     its keys count for the next frame, and its own delays and timers go on
 4  recordings go on
 5  what is new in this frame lives for the first time
 6  cameras go to their places
 7  all timers that are over, by the time of their end
 8  the camera of the player looks once more
 9  what the timers have made lives, and what is made by that, until nothing is new
        or the engine gives up after a fixed number of rounds
10  the time of the run goes on, and ends it if nothing is left
11  the difficulty adapts
12  every second frame: tell a picture
```

- **What appears in a frame takes its place at the end of the queue**, also if a slot at its beginning is free.
- **A character sees the others as they are when it is its turn.** Those before it have already moved in this frame, those after it have not.

## Questions to the map

Most steps above ask one of these questions. Here is what each one asks and what the right answer is, in the simplest way that gives it: go through everything, one after the other. No code does it like that,
because it takes too long. But it is the measure for each way that does it faster.

| Question | Who asks | The simple way | Ties |
|---|---|---|---|
| **What does a line meet first?** | looks of bots, shots, the way down to the floor | for each block: where does the line enter it? Keep the shortest way that is not behind the start | the block that the map adds first |
| **How far can a body go?** | each movement | for each block, and for each other body that stops it: move the capsule along the way and find when it touches. Keep the earliest time, and the direction out of the side that it touches | the order of the tree of the physics library, which is part of the game (`Order` in `core/physics/src/obstacles/order.rs`) |
| **What is a body in?** | the begin of a movement, spawns, teleporters | for each block: is the distance to the capsule below 0? How deep, and which way leads out? | the order of the tree of the physics library |
| **What carries a body?** | walking, jumping | for each block below: how high is the highest place on which the capsule rests, among those that are flat enough and low enough for a step? | the block that is right below the middle |
| **Which zones does it touch?** | after each movement | for each zone: does it touch the way from the old place to the new one, and when? Do what they do in the order of these times | the zone with the lower number (`sort` in `core/simulation/src/zones/passing.rs`) |
| **Is there room for it?** | spawns, blinks, sizes, crouching | for each block and each body: do both touch? One is enough for a no | none, the answer is only yes or no |
| **Who is near?** | explosions, bites, abilities, separation of bots | for each other character: is it within the distance? | the order of the list of characters |

A way that skips something is right if what it leaves out could not have changed the answer. That includes ties, the direction out of a side, and which random numbers are drawn afterwards.

## How to check a change

A change that only makes something faster may not change any digit.

| What | How |
|---|---|
| single functions | tests in `tests.rs` beside each module. Those of the tree and of the columns already compare with going through everything |
| functions of the games | recorded answers of the game's own code in `core/tests/recorded`, played again by `core/tests/replay` |
| whole runs | play the same scenarios with the old and the new program, with the same seeds and at several frame rates, and compare all numbers of the scenes |
| conversions | convert all installed scenarios with both, and compare the files byte by byte |

**Limits of this page.** It is a map of the work, and leaves out rare branches. It was written from our code on 31 December 2026, and the order of both frames was not read in the games once more for it. The places
in the games are in the docs named at the top.
