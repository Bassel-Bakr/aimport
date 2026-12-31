# Which bot comes next, where and when

Both games let new targets appear after a kill, but they decide it in different ways. A conversion that copies one setting after the other can still go wrong, because
the settings work together. In "cA x-axis flick", for example, two targets could stand on the left and none on the right, which never happens in KovaaKs.

This page says how each game decides (part 1), what we lose today (parts 2 and 3), how we measure it (part 4), what Aimbeast can do to come closer (part 5), and what to
build in which order (part 6). Parts 1, 5 and 6 are written for everybody.

**How sure each rule is:**

| Mark | Meaning |
|---|---|
| **[read]** | read in the code of the game |
| **[played]** | also played in our simulations of the games |
| **[tried]** | tried in the game itself. Nothing on this page is |
| **[not known]** | nobody has read or tried it |

Counted on 2026-12-28 with 2,046 installed scenarios of KovaaKs and 420 of Aimbeast. Our own conversions among those of Aimbeast do not count. Bots that only help others (C-020)
do not count as targets.

## 1. How each game decides

KovaaKs has a **slot** for each bot. Each slot works alone. It has its own list of bots, remembers its own place in that list, and waits its own time. If the target of
the left slot dies, only the left slot does something.

Aimbeast has **one spawner** for all bots. It only sees that a bot is missing, not which one has died. It takes the next bot from one common list, and that one waits, if there is a
wait, before the spawner looks at the next.

| Question | KovaaKs | Aimbeast |
|---|---|---|
| How many bots are there? | one for each slot, unless its lives are over or no point is for it | `BotNumber`, which events can change during a run |
| Which bot comes next? | the slot decides: always the same one, or the next of its own list, in turn, by chance or in rounds | the common list decides: in turn, by chance or in rounds, or an event does |
| Who remembers that? | each slot for itself | the spawner, once for all |
| Where does it come? | at a point that is for its team and its character | at a point with the group number of the bot, or at the next point of all if they come in turn |
| How likely is each point? | by its weight. An area counts as one point | all alike |
| What closes a point? | a body near it, or the view of the player. If all are closed, it takes a closed one | a bot that came or died nearby, for a time or as long as it lives. A closed point is never used |
| When does it come? | each slot waits its own time after its own bot has died | one common wait before each bot, one bot after the other |
| Can bots wait for each other? | yes, those of one `SpawnGroup` | only all together (`Enable Spawn Bots Threshold?`) |
| How does a run begin? | all bots are there after 0.02 s | one after the other, each 0.02 s or with the common wait between them |
| What does a new run do? | all lists begin anew | the lists of the spawner begin anew, but hidden teleporters go on where they were |
| What if lives are over? | the slot stays empty, and the run ends with the last one | there is no such setting, only a limit of kills and events that count kills |

### KovaaKs in detail (3.9.16)

- **Slots [read, played].** Each entry of `AddedBots` gets a controller of its own (0x1411df3c0, 0x141032360). A `.bot` always comes back to its slot. A `.rot` is a list, and its slot remembers the
  place in it (0x14102ad60, 0x141032a70): in turn, by weight, or each bot once in a round (C-080, C-105).
- **The next bot [read, played].** It is chosen as the last one dies (0x14102a1f0, 0x14102ad60).
- **Points [read, played].** A point is for a character if its team fits (0x14111ab10, C-082) and its name is in `PermittedCharacterProfiles`, or that is empty (0x14111aa10).
  So a list of bots with different characters is also a list of places. `SpawnOffsetMin` and `SpawnOffsetMax` of the character move it from there, also by chance.
- **Closed points [read, played].** The game takes one of three classes, the best that is not empty (0x141068ac0): out of the view of the player and free, only free, or any. Free means that the
  point is farther than `BlockedSpawnRadius` and 1.5 times the radius of the new body from the middle of every character. Within a class, `Weight` decides. The body that has died counts too, where it died. But bodies stand by their whole
  height above their point, so a small radius often does not reach them.
- **Room [read, played].** After that, no other body may be in the way (0x14106e520). If one is, the slot looks again with the next timers (0x141064600).
- **The wait [read, played].** `MinRespawnDelay`, or a time up to `MaxRespawnDelay` without `UseMinimumRespawnTime` (0x141065350, 0x141073330, C-102). The bot then has its place, but stays hidden for 0.01 s and
  `RespawnAnimationDuration` more, at least 0.001 s (0x141064600).
- **Groups [read, played].** Bots of one `SpawnGroup` only come back once all of them are dead (0x141064120, C-062).
- **Lives [read, played].** `BotMaxLives` counts for each slot, and 0 is no limit. The run ends when no bot is left (0x1411f1e60).
- **Start and new run [read, played].** All slots are made anew for each run (0x1411df3c0), and their bots look for places 0.02 s later, in the order of the slots (C-107).

### Aimbeast in detail

All of this is `AI_Spawner_Manager` unless something else is named. The numbers are offsets in its code.

- **The clock [read, played].** `Spawn AI` runs each 0.02 s, and once more right after a bot has gone away (10413). If bots are missing, it lets one appear, or about half of the missing ones with `INSTANT`.
- **The next bot [read, played].** With `CycleBotProfiles?`, any bot of the round that is left. Else in turn with `SpawnInOrderBots?`, or by `BotsWeight` (1496 to 3257). With `Cycle Bot Profiles Only with Events?` and events, only
  events choose. A bot that is chosen stays the next one until it has appeared. Nothing else can come before it.
- **Points [read, played].** `GetNextSpawnPoint` draws one of the open points of the bot's group (`BotsGroups`, `AISpawnPointsGroups`), all alike (0x1411cff50). A point that is there twice is twice as likely. With `SpawnInOrderID?`, all points come in turn, whatever
  their groups are, and a closed one only costs a try.
- **A trap: the last point [read, played].** If a group has no open point, the spawner goes on with the point that it found last, whatever its group is (193 to 222). If that one is open by then, the bot appears there, although it is not for it. So groups
  alone do not tie a bot to its points.
- **What closes a point [read, played].** With `TIME`, a bot closes the point where it appears and those around it, and those around the place where it dies, each for `SpawnOverlapProtectionTime`. With `BOT LIFETIME`, it closes those around the point where it appeared for its whole life and
  that time more (`InitDisableSpawnBotLifetime` of `AI_Spawn`, `Disable Spawn` of `AB_M_BOT`). A time of 0 never opens a point again. Besides, no body may be within 10 cm of the point (`IsAnyBotInRange?`), also not that of the player. `DisableSpawnOverlapProtection?`
  switches all of this off.
- **The wait [read, played].** `CustomSpawnDelay` counts before each bot, for the one that is chosen (3268, 4561 and 7720). It does not count from the death. With `INSTANT`, there is none. `SkipFirstSpawnDelay?` only spares the first bot of a run.
- **Few bots left [read, played].** With `Enable Spawn Bots Threshold?`, nobody comes until so few are left, and then all do (C-062).
- **Events [read, played].** `CYCLE BOTS` makes another bot the next one, `UPDATE BOT AMOUNT` changes `BotNumber`, and `DESTROY BOTS` takes bots away (`Execute Event`). They come at the begin, by a timer, after a number of kills or seconds, at each kill or miss, or at a number of bots. Only the first
  ten can have timers.
- **Teleporters [read, played].** Each remembers by itself which of its ways out comes next (`Teleporter`, `Current Teleport Index`), or draws one by weight. A way may be in the list several times.
- **A new run [read].** `RestartSession` of `T_HUD` only begins the spawner anew (5971). This resets the place in its list and its round, its points and its number of bots, but no teleporter and no last answer of chance. The list of those that wait stays.
  Every other bot lives on and is in it too, and with an odd number of living bots, an empty place stays there, so some tries bring nobody (`Reset Bots Pool` 344 to 757). Loading the scenario again builds the map anew. The app plays both (docs/app.md, "A run that begins again"), and the converter only plays first
  runs.

## 2. What we do today

"Today" is the evening of 28 December 2026, before 0.2.0-beta.1. The files are in `core/trainers`. What has changed since is in the text.

### From KovaaKs to Aimbeast

944 of the 2,046 scenarios have several targets at a time, and 1,102 have one.

**Which bot comes next.** The first two rows need nothing: who comes next is the same in both games.

| The slots have | Scenarios | Today | What is lost | In the report? | What Aimbeast could do |
|---|---|---|---|---|---|
| the same bots and the same places | 784 | one bot, `aimbeast/src/write/bots.rs:190` | nothing | – | – |
| one list by chance for all | 21 | by weight, `kovaaks/src/spawn/read.rs:35` | nothing | – | – |
| a list in turn, the same places | 41 | the lists are woven into one, `kovaaks/src/spawn/read.rs:91` | the order, after a kill out of turn. Which bots are there hardly changes (part 4) | yes | not known for different bots |
| different bots, places of their own | 28 | drawn by chance, `aimbeast/src/spawn/write.rs:56` | which bot is there, and how many of each | yes | tie each bot to its points (part 5) |
| equal bots, places partly shared | 23, of which 22 also have lives that end | drawn by chance | how many there are, and the order | yes | events that count kills (part 5) |
| a list and single bots, places of their own | 13 | drawn by chance | the same | yes | only in part |
| rounds for each slot | 13 | one round for all, `kovaaks/src/spawn/read.rs:73` | whose round it is | yes | not known |
| different bots, the same places | 11 | drawn by chance | how many there are of each | yes | the tie, with hidden teleporters |
| equal bots, places of their own | 6 | drawn by chance | which side comes next | yes | close each side for a life (part 5) |
| lists in turn, places of their own | 2 | woven lists. Since c94c701b hidden teleporters, C-080 | with teleporters: nothing in a run | yes | built |
| lists in turn, places partly shared | 2 | woven lists | the order | yes | not known |

**When it comes.**

| What | Scenarios | Today | What is lost | In the report? | What Aimbeast could do |
|---|---|---|---|---|---|
| Several bots that wait over 0.02 s, each for itself | 195, of which 36 wait over 0.1 s | one common wait, `aimbeast/src/write/bots.rs:342` | two kills shortly after each other, and the start: each bot waits for the one before | yes | `BOT LIFETIME` with its time, if each slot has a point of its own |
| Bots with different waits | 24 with one bot, 15 with several | the most common one | the others | yes | not known |
| `RespawnAnimationDuration` | 113, of which 34 have several bots | since 2026-12-28 part of the wait if there is one bot at a time (C-102) | with several bots, they come back 0.075 to 0.5 s too early | yes | nothing for several bots: a longer common wait adds up for all that are missing |
| Bots that never die | 7 with several | since 2026-12-28 the order of the slots, without a wait (C-115) | nothing | – | – |
| Lives that end, one bot | 100 | a limit of kills, `aimbeast/src/session/write.rs:36` | nothing | yes | – |
| Lives that end in some slots | 25 | lost, `aimbeast/src/session/write.rs:113` | there are too many targets | yes | events that count kills |
| One life in some or all slots, and bots that never die in the others | 3 | since 2026-12-31 a threshold that is never reached, and a point for each slot (C-125) | which of several free points a slot chooses | yes | – |
| Spawn groups | 3 for all bots, 3 for some | a threshold of 0, or lost, `kovaaks/src/spawn/groups.rs:40` | some groups | yes | not known for some of the bots |

**Where it comes.**

| What | Scenarios | Today | What is lost | In the report? | What Aimbeast could do |
|---|---|---|---|---|---|
| Areas or offsets by chance | 207 with areas, 281 with offsets | a grid of points, `aimbeast/src/spawn/crowds.rs:161` | places between the points | yes | more points, up to 5,000 |
| Heights by chance for bots that fall | 38 | one height, `aimbeast/src/spawn/crowds.rs:161` | the heights. In "1w2ts Pasu Horizontal", the targets begin 450 to 1,669 cm high in KovaaKs and always 1,043 cm in Aimbeast | **not clearly**: it only says that there is a grid | not known. `SpawnInAir?` takes the height of the point **[read]** |
| Points with different weights | 2 | points that repeat, `aimbeast/src/spawn/crowds.rs:196` | nearly nothing | yes | – |
| A larger free area around bots | 587 with several | one radius for all, or none if points could run out, `aimbeast/src/spawn/points.rs:41` | the own radius of each bot (29), or all of it | yes | – |
| Points out of the view of the player | 201 | away from the last death instead | where the player looks | yes | nothing knows the view |
| Points only in his view | 113 | any point, or only the visible ones if nobody dies | the same | yes | the same |
| Slots without any point | 17 | left out, `kovaaks/src/read/absent.rs:22` | nothing | yes | – |

### From Aimbeast to KovaaKs

213 of the 420 scenarios have several bots at a time, and 207 have one.

| What | Scenarios | Today | What is lost | In the report? | What KovaaKs could do |
|---|---|---|---|---|---|
| One bot for all | 190 with several | one `.bot` in each slot, `kovaaks/src/spawn/write.rs:68` | nothing | – | – |
| By chance | 5 | the same list in each slot | nothing | – | – |
| In turn, several bots at a time | 15 | the list is dealt out to the slots, `kovaaks/src/spawn/write.rs:110` | the order, after a kill out of turn | yes | not known |
| Rounds, several bots at a time | 4 | a round for each slot | one round for all | yes | not known |
| One wait after the other, over 0.02 s | 7 | each slot waits the same time by itself | there are more targets: 2.2 against 6.0 on average in "PRESSURE AIMING - 7 TARGETS" | yes | not known |
| A wait at the start | 13 | lost | the wait | yes | not known |
| Points in turn | 2 | lost, or a path if a single bot hops, `aimbeast/src/path/read.rs:15` | the order | yes, but the reason is wrong (part 3) | a list in turn of copies of the bot, each with a character that only one point allows |
| Points closed for a time after a bot came or died | 154 with several points | a free radius around bodies | that a new bot stays away from the place of the last death | yes | not known |
| Points closed for a life | 40 with several points | the same | the place where a bot appeared, if it moves | yes, if it moves | – |
| Blocked boxes | 14 | the narrowest side as a radius, `aimbeast/src/spawn/read.rs:97` | the shape | yes | not known |
| All bots come once none is left | 3 | a spawn group for all | nothing | – | – |
| Only events choose the next bot | 9, few of which have several bots | each bot that appears is the next one | when the bot changes | yes | not known |
| Events that change the number of bots | 3 | lost | the change | yes | not known |

## 3. Where our own code contradicts itself

Several files decide about the same thing, and some do not know what another one has done.

1. **Places belong to a bot, not to a slot.** `kovaaks/src/map/read.rs:416` joins the places of all slots with the same bot. KovaaKs asks for the team of the slot. No installed scenario has the same bot in two slots with
   different places, apart from the point of the player, so nothing goes wrong today.
2. **The weights for each slot are read, but not written.** `BotKind::places` says which bots a slot can have, and the simulation uses it. `aimbeast/src/write/bots.rs` only looks at it to choose a sentence of the report (244 and 255).
3. **The report says "the number of each bot varies" in cases in which it does not.** `aimbeast/src/write/bots.rs:196` also says so for lists in turn, where the number of each bot is fixed by the list. "In one order" and "varies" then stand beside each other, as in "B180 Voltaic".
4. **The report says that rounds are "not converted yet", although they are.** `constants/aimbeast/scenario.json:105` says so about `CycleBotProfiles?`, while `aimbeast/src/read/list.rs:194` reads it and KovaaKs gets rounds ("WIDE WALL 4 TARGETS VARIED - M").
5. **"No other known game uses the spawn points in their order"** (`aimbeast/src/path/read.rs:15`) is wrong: a list in turn whose bots have places of their own does that in KovaaKs. 122 installed scenarios have one.
6. **The wait and the free radius may come from different bots.** Each takes the most common value for itself (`aimbeast/src/write/bots.rs:205` and `:342`). So a conversion can have the wait of one bot and the radius of another one.
7. **"The same bot comes back" is read, but written as chance.** The neutral scenario has `Order::Fixed` for slots with one bot each, but `aimbeast/src/spawn/write.rs:56` only knows turns and rounds. Everything else is chance.
8. **The wait did not know whether anybody can die**, until C-115. `spawn_delay` wrote it for bots that live forever too.
9. **The free points and the choice of the bot do not know each other.** `aimbeast/src/spawn/points.rs:135` makes sure that a group never runs out of open points, but only for the living bots that the number allows. It does not ask whether chance can choose a second bot for a group with a single point.
10. **Two parts write the same records.** `aimbeast/src/path/hops.rs:81` replaces what `aimbeast/src/spawn/write.rs:56` has written, and since c94c701b, `spawn/sides.rs` does too. Each of them works because it only takes scenarios that the others do not, which nothing checks.
11. **Lives are in the part about the session** (`bot_lives` in `core/contracts/src/scenario.rs:90`), and the bots are not told. So nobody can use them to decide how many bots there should be.

## 4. How to measure it

**The check.** A player with perfect aim plays the original and the conversion in the full simulations of both games. He kills by a plan that is the same for both, such as left, right, right, left. Then we compare four things:

1. **Which bot:** how often each kind is there, and whether more of one kind are there than ever in the original
2. **Which side:** whether the new target comes where the last one has died
3. **Which place:** how far it is from the last one, and at which height
4. **When:** how long it takes from a death to the next target, and until all are there at the start

A plan that only alternates finds nothing, because a woven list is right then. So the plan has to hit one side twice at some point. The original also has to be compared with itself with another seed, because chance alone makes two runs differ.

The program for this is not in the repository yet. It belongs into the tests (part 6, step 4).

**Results from KovaaKs to Aimbeast.** 119 scenarios were played for 20 s each, with the plan LRRLRLLRRL and 0.3 s between a death and the next target. In 77 of them, both versions had at least 8 kills, and only these count. The numbers are medians.
"Differs" is the share of targets that are of another kind than in the original, on average over time.

| The slots have | Counted | Differs from the original | The original from itself | What stands out |
|---|---|---|---|---|
| different bots, places of their own | 7 | 14% | 0% | after a kill, the same bot comes back in 100% of the cases in KovaaKs, and in 34% in Aimbeast |
| different bots, the same places | 8 | 18% | 0% | the same: 100% and 40%. In all 8, more of one kind are there than ever in the original |
| equal bots, places of their own | 6 | 15% | 0% | the same: 100% and 43% |
| equal bots, lives that end | 7 | 37% | 0% | 1.0 targets are there on average in KovaaKs, and 1.8 in Aimbeast |
| lists in turn of their own, the same places | 5 | 8% | 9% | not more than chance, but the same bot follows itself in 30% of the cases, and never in KovaaKs |
| one list in turn for all, different bots | 4 | 18% | 3% | |
| one list in turn for all, equal bots | 10 | 21% | 23% | not more than chance |
| one list by chance for all | 8 | 22% | 20% | not more than chance |
| rounds | 7 | 13% | 15% | not more than chance |

The other 15 of the 77 are in rows with too few scenarios to say something. "cA x-axis flick" and "cA y-axis flick" are among them, played as they were before c94c701b.

**A bot that is missing for the whole run**, until C-115. If no bot can die, the chosen one waits for a free point forever, and nobody else can come. In "Narrow Strafe Test", only one of two bots appeared in 6 of 8 runs of the conversion, and in "Revolving Tracking 180 Super Easy" in 5 of 8. In "Hell Tracking Static
Smoothness", 5 of 7 bots were there after 20 s, because each one waits for the one before. In KovaaKs, all 7 are there after 0.2 s.

**The time of appearing.** In "VT EddieTS Advanced S5", a target is back 0.099 s after a death in KovaaKs and after 0.012 s in Aimbeast, because `RespawnAnimationDuration` is 0.075 s.

**Results from Aimbeast to KovaaKs.** 111 scenarios were played in the same way, and in 96 of them, both versions had at least 5 kills. For bots by chance and in turn, the conversion differs from the original by no more than the original from itself. For rounds it is a bit more (22 and 15%, 3 scenarios).
Some of the 7 scenarios with one wait after the other differ clearly, because all missing bots come back at once in KovaaKs: "PRESSURE AIMING - 7 TARGETS" has 2.2 targets on average in Aimbeast and 6.0 in KovaaKs, and "AIMBOOSTER" 2.4 and 4.3. In "143 LINEAR CLICK", where events choose the bots, it is 1.6 and 2.0.

## 5. What Aimbeast can do

From the simplest way to the one that needs most. All of them were built by hand or in the converter and played in our simulation, and **none was tried in the game**.

| The slots need | Way | Scenarios | What it does to the wait |
|---|---|---|---|
| nothing: bots never die | the order of the slots | 7 | there is none |
| nothing: each bot either never dies or has one life | the order of the slots and a threshold, built since 2026-12-31 (C-125) | 3 | there is none |
| a side for each bot, all bots alike | close each side for a life | 4 | each side waits by itself, one fixed time |
| fewer bots after some kills | events that count kills | 25 | as before |
| one kind of bot for each slot | tie each bot to its points, built since 2026-12-29 | 20 | each slot waits by itself, plus up to one round of the event |
| a list of places for each slot | hidden teleporters | 2 | one common wait, at least 0.15 s |
| a list of different bots for each slot | no way known | 58 | – |

### Bots that never die: the order of the slots

Each bot only appears once. So the list has one entry for each slot, in turn, and no wait. **[played]**: in all 5 scenarios of this kind with different bots, all bots of the original were there in each of 8 runs, after 0.05 to 1.9 s instead of never or after more than 20 s. The other 2 have equal bots and only lose the wait at the start.

### Bots that never die or have one life: a threshold that is never reached

As above, the list has one entry for each slot, in turn. Each also has a group of points of its own. Bots only appear once at most `Spawn Bots Threshold` are left, and that is one less than those that never die. So all come at the start and after a restart, and nobody comes back. No teleporter and no event is needed. C-125 says when it applies.

- **[played]** with all 3 scenarios, 4 seeds and 3 restarts each: every bot was at its own spot of the original, and nobody came back.

### Equal bots, each on its side: close each side for a life

With `BOT LIFETIME`, a bot closes all points of its side as long as it lives. So after a kill, only the side of the dead bot has open points, and the next bot has to go there. `SpawnOverlapProtectionTime` is the wait. It counts from the death and for each side alone.

- **[played]** with "1w2ts Pasu Horizontal": each new target came on the side of the last death, 0.11 to 0.13 s after it with a time of 0.1 s, also when both died within 0.13 s.
- **Limits:** as many sides as bots, sides so far apart that one radius separates them, and one fixed wait for all. A time by chance is lost. Points are closed around the place where a bot appeared, not where it is.
- 2 more scenarios have several slots on each side and need teleporters as well.

### Slots that end: events that count kills

In the "ClickTrack" scenarios, some slots have one life, and one has a list without end. So 3 targets are there at first, and then mostly one. Aimbeast gets one list with the single bots first, and `UPDATE BOT AMOUNT` changes the number of bots after each of the first four kills, to 2, 1, 2 and 1.

- **[played]** with "ClickTrack 3t" and two plans: exactly one target is there for 97 and 98% of the time (KovaaKs 91 and 87%, today 44 and 45%), and the first ten targets of the list come in the same order as in KovaaKs. In the rest of the time, KovaaKs mostly has none, for a moment after each kill.
- **Limits [read]:** the events do not know which bot has died. If the target of the list is hit before the single ones, the number is off until these are gone. The list has to be as long as a run, because it would begin with the single bots again.

### One kind of bot for each slot: tie a bot to its points

Each slot gets a group of points of its own, which its bot closes for its life, as above. But the spawner might have chosen a bot that is still alive, and then nothing else can come. So the timer of an event makes the next bot of the list the chosen one, 40 times per second (`CYCLE BOTS`, `FORWARD`, with
`Enable Events?` and `Cycle Bot Profiles Only with Events?`). It goes through the list until it comes to the bot whose points are open.

The trap of the last point (part 1) needs one more thing. Between any two bots, the list has a **stop**: an entry whose only point is where the player stands. That point is never closed and always taken, so no bot appears there. But it is now the last point that the spawner has found, and not that of another slot.

An example with two slots: the list is left, stop, right, stop. The left target dies, and its points open after the wait. The event goes on through the list. At "right", the points are closed, and the spawner goes back to the stop. At "left", the points are open, and the left target appears.

| "1w2ts Pasu Horizontal", 58 s, three plans | Two targets on one side | Mean wait | Longest wait |
|---|---|---|---|
| KovaaKs | never | 0.130 s | 0.130 s |
| Conversion today | 30 to 41% of the time | 0.111 s | 0.129 s |
| Tied | never | 0.158 to 0.169 s | 0.223 s |

- **Right place [played]:** no bot came at a wrong place in 24 runs of 58 s at 30, 60, 240 and 500 frames per second, with a step of 0.025 and of 0.04 s. It also held with 2, 3 and 4 slots of "LineClick", for all of 1,752 new bots.
- **The wait** gets up to one round of the list longer, which is two steps for each slot. With 0.025 s for a step, that is 0.1 s for 2 slots and 0.2 s for 4. At 30 frames per second, 2 slots took up to 0.26 s in all. A shorter `SpawnOverlapProtectionTime` makes up for the mean, but not for the spread.
- **What the player notices [read]:** nothing. The event only changes three values of the spawner (`Execute Event` 2966 to 4926). It plays no sound and gives no points. It prints its name with `PrintString`, but in the released program that function is empty (0x1407ea010), so no text appears.
- **The score [played]:** it does not change. With the event for misses beside it, the score was 10 points for each hit minus 5 for each miss, as in today's conversion, also with a player who misses on purpose.
- **Other events [read, played]:** it takes one of the ten events that can have a timer. Our conversions use one other event at most, for misses. A scenario that already uses `CYCLE BOTS` cannot have the tie.
- **Limits:** the stop needs a player who stays in place. For the others, something else must always stand at that point, which was not tried. With several slots on one side, or places that slots share, each slot needs an entry of its own with a teleporter. **The two together were not played yet.** This concerns 26 of the 28 more scenarios, and the other 2 have equal
  bots. In 11 of the 28, the player can move. If a slot has a list of different bots, the tie keeps the side, but the moment decides which one comes.
- **A new run [read]** begins at the start of the list, because no teleporter is involved.
- Whoever opens the scenario in the editor of Aimbeast sees a list with entries that make no sense at first. The notes of the conversion should explain it.

**What the converter does** (`core/trainers/aimbeast/src/spawn/slots.rs`, since 2026-12-29). It takes the tie together with a hidden teleporter for each slot, so it does not matter how close the points of different bots are:

1. Each slot has one point in a teleporter of its own, high above the map, which draws one of up to 48 points of its bot. So no radius has to separate anything: with `BOT LIFETIME` and a radius of 0, a bot only closes its own hidden point.
2. The list has the bot of each kind and a stop after each. Each kind has as many hidden points as slots.
3. **One bot more than there are slots.** The spawner only looks for points while a bot is missing. Without that, the last point that it has found would still be that of the bot that has just died, and the next kind in the list could get it: 15 of 35 new bots of "1w1ts flick pressure" were of the wrong kind.
   With it, the spawner never stops looking, and the last point is a stop again 0.045 s after each new bot. That is the shortest wait of a slot. The extra bot has no free point, so it never appears.
4. **A run begins without bots** (`BotNumber` 0), and a second event with a timer lets them in after 0.12 s (`UPDATE BOT AMOUNT`). A teleporter that a bot has used right before a restart is still closed then (C-080). A `CustomSpawnDelay` would do the same, but it counts before each bot, so there were never enough of them if somebody shot 5 in a second.
5. **Where the teleporter is.** Until it chooses its first way after 0.15 s, a bot walks to where it appeared, seen from above. So the teleporter of a bot that only runs at the player is above the player: "1w1ts flick pressure" has a runner that needs 0.57 s for the first 8 m in KovaaKs, 0.73 to 0.77 s without the tie, and 0.57 s with it at 120, 240 and 960
   frames per second (0.73 s at 60). That of any other bot is above the middle of its points.
6. **Which points each slot has.** The slots take turns to choose from the points of their kinds, and no point may be closer to one of another slot than `BlockedSpawnRadius` and the bodies allow in KovaaKs. If one slot gets none like that, KovaaKs cannot keep the radius either and takes any point, so only the bodies must not touch. When all
   slots of a kind drew from the same points, 11 % of the new targets of "rx Multiclick Small Pokeball" appeared inside another one. Now none do in the 16 scenarios with a tie.

7. **Runners set off faster** (since 2026-12-29). A bot comes back up to one round of the list later than in KovaaKs, which a player only notices in one that runs at them: "1w1ts flick pressure" needs 0.9 s for its way. So a launch pad 1 cm before its point gives it the speed that it would have by then, `a · t` with its acceleration and the mean delay `t`. Its body may not start in a wall for that, so
   the pad goes by the place to which the engine moves it. The kinds that run come first in the list, and each has its stop before it and not after it, so the first one of a run is there 0.09 s earlier.

Measured by shooting in 16 scenarios at 60, 240 and 960 frames per second, with two orders of kills: there was never one bot too many of a kind. A bot comes back about 0.09 s later than in KovaaKs. Nobody has tried it in the game itself yet.


It is used for 2 to 4 kinds of bots with fixed slots that can die, for a player who cannot walk and whom nothing moves. If a zone throws the player about, the stop is free at times, and the extra bot appears there ("Frog Simulator"). Bots with paths, waves, lives that end or places in zones are left out too.
The reader knows this from the rules of the game: with `BOT LIFETIME`, a timer that goes on through the list and at least as many bots as points, each open point always has the same bot. So whoever converts such a scenario back gets the slots, their pauses and their places again.

### A list for each slot: hidden teleporters

Built in c94c701b and described in C-080. Each slot has an entry far above the map, and its teleporter goes through the places of the list. So the memory of a slot is in the map and not in the spawner.

- **[played]**: 2,739 new targets in "cA x-axis flick" and "cA y-axis flick" all came at the right place, by the notes of that change.
- **Limits:** the targets have to be round, still and equal but for their size. A new run goes on in the list where the last one has ended, until the scenario is loaded again. The wait is still the common one, of at least 0.15 s. `SpawnOverlapProtectionTime` could give each slot a wait of its own, as above. That was not played with teleporters yet.

### What is left without a way

- **A list of different bots for each slot** (58): 41 with the same places, where the woven list differed from the original by no more than chance in the 5 that count in part 4, 13 with a list beside single bots, 2 with places partly shared, and the sizes in the 2 with teleporters, where a distance stands for the size. The spawner has one list, and nothing in it knows which bot has died. The woven list stays the best way that we know.
- **Rounds for each slot** (13). In our runs, this did not differ more than chance.
- **Waits by chance or different waits for each bot** together with a wait for each slot.
- **The view of the player.** Nothing in the spawner of Aimbeast knows it.

## 6. Proposal

**One place for all of it.** Today, the neutral scenario says who comes next in `Bots`, where in `SpawnGroup`, when in each `Bot`, how often in `Scenario`, and what closes a point in `Bot` and `Player`. A writer has to put that together again, and each part does so for itself. Instead, there should be one description, **the spawning of a
scenario**, which says for each slot:

| Part | What it says |
|---|---|
| Who | the list of the slot, and how it goes on: always the same, in turn, by chance or in rounds |
| Where | the places of each entry of the list, with their weights |
| When | the wait after a death with the time of appearing, and at the start |
| With whom | the slots that wait for each other |
| How long | the lives |
| What closes a place | bodies and their distance, a death for a time, a life, the view of the player |

It also says **whose memory the list is**: that of each slot, as in KovaaKs, or one for all, as in Aimbeast. That is the main difference between the games, and nothing says it today. A reader only fills this in. A writer looks at the whole, chooses the simplest way of part 5 that is
enough, and one place writes all records of the spawner. The report then has one sentence about what is left: which bot, which side, which place or when. The simulations play from the same description.

**The check stays with it.** The player with a plan becomes a test. For each way, some scenarios are played in both games, and the four results have to be within the difference of the original from itself. Every change to spawning then shows what it does.

**Order of work.** The first two are mistakes and need no new design. The times are estimates from steps of the same size today, for one agent, with tests and docs.

| Step | What | Scenarios that gain | Time |
|---|---|---|---|
| 1 | The time of appearing in the wait (`RespawnAnimationDuration` and 0.01 s) | 79 with one bot at a time | done (C-102) |
| 2 | Bots that never die: the order of the slots, without a wait. No bot is missing any more | 7 | done (C-115) |
| 3 | The wrong sentences in the reports (part 3, 3 to 5) | – | 15 min |
| 4 | The check as a test, with a few scenarios for each row of part 2 | all | 40 min |
| 5 | The spawning of a scenario in one place, with the same output as before | none yet, but 6 to 9 need it | 2 h |
| 6 | Events that count kills for slots that end | 25 | 40 min |
| 7 | The tie, for slots with sides of their own | 8 | 1 h |
| 8 | The tie or closed sides together with hidden teleporters, after a try by hand | up to 28 | 1.5 h |
| 9 | Closed sides for equal bots | 4 | 30 min |
| 10 | Heights by chance for bots that fall. First read whether `SpawnInAir?` can do it | 38 | 1 h |

**Before step 6, somebody should look at it in the game itself.** Load a conversion with the tie and one with events that count kills, and see whether the right targets come. Until then, all of this rests on the code and on our simulations.
