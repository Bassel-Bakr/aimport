# What a run costs

How much work each part of a frame is, how that grows, and how the data lies in memory. What the parts have to do is in [simulation.md](simulation.md), and that does not change when something here gets faster.

Each number says where it comes from: **[counted]** by counters in a run, **[measured]** with a clock, **[read]** from the code, or **[idea]**. Counts are the same on each computer. Times are not, so each one has its date.

Letters: **B** solid blocks of the map, **Z** zones, **N** characters that are there, **T** timers that wait, **k** the few blocks near a body, **c** corners of a body.

## The budget

- A run of 60 s has 14,400 frames of 1/240 s.
- The goal is 100,000 frames per second on one core. That leaves **10 µs for a frame**, or about 40,000 cycles of a processor with 4 GHz.
- A read from the first cache takes about 4 cycles, from the second one about 14, from the third one about 50, and from memory 200 to 400. So 100 reads from memory cost as much as thousands of multiplications. These are usual values and not measured here.

## What each step costs

| Step | How it is done now | Cost | Comment |
|---|---|---|---|
| Find the blocks near an upright line (movement, floor) | grid of columns, one flat list for all columns (`obstacles/columns.rs`) | O(1 + k) | needs a place inside of the grid and a small radius, else O(B) |
| Find what a line meets first (looks, shots) | flat tree of boxes with four parts each, whose boxes are tested together, and a fixed stack (`Grove::first`) | O(log B) if the boxes are apart, O(B) at worst | large walls and floors overlap, so it is often closer to O(B), see the counts below |
| Is a walking bot near a wall? (`zones/clearing.rs`) | a remembered box around all its looks in which there is nothing | 1 comparison of boxes while it stays in it, else one search of the tree | two thirds of all looks in Aimbeast find nothing within the sight of the bot **[counted]**, and its rules do not ask how far away anything beyond that is |
| Is something on a line? | the same tree (`Grove::any_on`) | the same | ends at the first hit |
| A line against a box | the two planes along each axis | O(1) | no division, the inverse is worked out once for each line |
| A line against a block | one plane after the other | O(sides), 6 for a box | up to 2 dot products and 1 division for each side |
| Exact distance between two bodies (`geometry/src/gaps.rs`) | search for the nearest point, at most a fixed number of steps | O(steps · c), 3 to 5 steps | each step goes through all corners of both bodies: 8 for a box, many more for a round block |
| A body against zones (`zones/passing.rs`) | **one zone after the other** | **O(Z) for each body and frame** | no structure yet |
| A body against other bodies | one after the other | O(N) for each body, O(N²) for all | N is mostly below 20 |
| Timers | a heap like that of the engine | O(log T) for each one that is set or ends | all timers are still asked twice in each frame and after each one that ends, which is O(T). Since 31 December 2026, lists in which nothing has changed are only compared, which matters for the hundreds of locks of spawn points |
| Build the grid and the tree | once for each map | O(B log² B) for the tree, since each part is sorted again | also built anew if a block is added |
| Memory in the loop | nothing is allocated | – | a lint and tests check that |

## Counted operations

**[counted]** on 31 December 2026: means for each frame over 30 s, with one seed and a player who does nothing. "K" is the original in KovaaKs, "A" its conversion by 0.2.0-beta.1 in Aimbeast. Bots counts all places for one,
so fewer may be there at a time.

| Scenario | | Blocks | Bots | Lines | Lines against boxes | Lines against blocks | Moves of a body | Blocks near these | Exact distances | Corners looked at |
|---|---|---|---|---|---|---|---|---|---|---|
| VT Smoothbot Intermediate | K | 95 | 1 | 0 | 102 | 0 | 1.2 | 3 | 0.6 | 22 |
| | A | 636 | 1 | 5.5 | 104 | 6 | 1.0 | 21 | 0.0 | 0 |
| VT Snake Track Advanced | K | 40 | 1 | 0 | 219 | 109 | 2.0 | 24 | 2 | 114 |
| | A | 40 | 1 | 2.7 | 65 | 27 | 2.0 | 50 | 7 | 132 |
| VT Aether Advanced | K | 9 | 1 | 0 | 28 | 0 | 1.0 | 5 | 0 | 0 |
| | A | 199 | 1 | 4.5 | 238 | 20 | 1.0 | 366 | 0 | 0 |
| VT Pasu Intermediate | K | 48 | 12 | 0 | 700 | 46 | 9.2 | 35 | 24 | 626 |
| | A | 48 | 4 | 26 | 546 | 50 | 5.4 | 220 | 8 | 134 |
| VT Raw Control Intermediate | K | 20 | 7 | 0 | 276 | 0 | 13 | 34 | 13 | 567 |
| | A | 20 | 1 | 4.6 | 59 | 9 | 1.0 | 23 | 0 | 0 |
| Smoothbot Click CRIT | K | 28 | 6 | 0 | 395 | 0 | 7.1 | 17 | 4 | 123 |
| | A | 53 | 6 | 18 | 439 | 19 | 6.7 | 59 | 9 | 143 |
| PGTI Voltaic Easy | K | 178 | 1 | 0 | 118 | 0 | 2.1 | 6 | 3 | 92 |
| | A | 978 | 1 | 2.9 | 119 | 4 | 2.0 | 37 | 6 | 113 |
| Close Auto Balanced Strafes | K | 19 | 1 | 0 | 74 | 0 | 3.0 | 27 | 8 | 394 |
| | A | 146 | 1 | 2.3 | 220 | 6 | 4.0 | 263 | 111 | 1,573 |
| Infernal Maze | K | 204 | 35 | 0 | 2,590 | 0 | 36 | 410 | 67 | 1,893 |
| | A | 157 | 29 | 50 | 4,757 | 233 | 29 | 10,197 | 107 | 1,722 |

"Lines" only counts the question what a line meets first. The other lines, which only ask whether something is in the way, have no counter of their own, but their boxes are in the next column.

What this shows:

- **Moving bodies already find their blocks cheaply.** In KovaaKs, 2 to 5 blocks come up for each move in most of these scenarios, and 12 at most. A better search cannot save much there.
- **Lines test many boxes.** VT Smoothbot in KovaaKs has 95 blocks, and its single bot needs 102 tests of boxes in each frame. That is what fewer lines, or four boxes at once, would help.
- **Some columns are far too full.** VT Aether in Aimbeast has 199 blocks, and 366 come up in a frame. Infernal Maze has 10,197 in a frame. A large block belongs to each column that it covers, and everything on top of each other shares one column. Which of both it is here has not been looked at.
- **The corners are the largest number where exact distances are needed**, up to 1,900 in a frame.

## Where the time goes

**[measured]** on 29 December 2026 while converting 30 scenarios with 16 threads. Later changes of the simulation are not in it. A share is how much would be gained at most if that part cost nothing.

| Part | Share of processor time |
|---|---|
| Aimbeast: how far is the next wall | 22% |
| Aimbeast: moving along walls and floor | 16% |
| Aimbeast: where the floor is | 13%, partly in the first one |
| Aimbeast: telling the heap all timers twice in each frame | 11.5% |
| KovaaKs, everything together | 9% |
| Rules of the bots from JSON | 2.4% |

And 47% of the time on the clock, only one of the 16 threads had something to do.

Frames per second on one core, measured the same day:

| Scenario | KovaaKs | Aimbeast |
|---|---|---|
| VT Smoothbot Intermediate | 106,000 | 128,000 |
| VT Snake Track Advanced | 66,000 | 102,000 |
| Smoothbot Click CRIT | 21,000 | 48,000 |
| VT Raw Control | 15,000 | 231,000 |
| VT Pasu Intermediate | 13,000 | 53,000 |

## How the data lies in memory

**[read]**, sizes in bytes **[counted]** by the compiler. A cache line has 64 bytes.

| What | Size | Layout | Comment |
|---|---|---|---|
| Box of a block (`Room`) | 48 | in a list of its own | 6 numbers of 64 bits, fits into one line |
| Branch of the tree (`Branch`) | 256 | in a list, each before its parts: first the lower ends of all four boxes along each axis, then the upper ones | four lines that are read one after the other, for four boxes. Until 31 December 2026, it was 80 for one box |
| Block (`Body`) | 472 | in a list | **more than 7 lines**. Corners, sides, edges and groups are lists of their own, each somewhere else in memory. So the first look at a block costs several reads that may miss the cache |
| Columns | 8 for each entry | one list of starts, one of numbers | next to each other, as in a sort by counting |
| Characters | – | one large value for each | all that belongs to a character is together, so a loop over one property of all of them jumps far. With N below 20, that matters little |

## What was built

Each step gave the same fingerprint for 1,200 runs of 400 scenarios and the same converted files. Shares are of the processor time against 0.2.0-beta.2, **[measured]** on 31 December 2026 beside other programs, so they are rough.

| Step | Playing Aimbeast | Converting 8 scenarios |
|---|---|---|
| Lists of timers are only told if something in them has changed, a remembered box without walls, no list of 512 places that is made empty for each movement | -27% | -17% |
| Runs with the same map one after the other share its walls (`core/simulation/src/rooms.rs`), if no block of it moves | -10% more | -6% more |
| A tree with four parts for each branch (BVH4), whose boxes lie side by side in memory and are tested together. A single block is a part of its own, without a second test | 0 to -2% more | -3 to -5% more, in two races of six rounds |

What did not help:

- **Ending a look for walls where the sight of the bot ends.** It is still there, because the remembered box needs it.

**Memory [measured].** 4% of the time for converting goes into reserving and freeing memory, and 98% of that is outside of the loop over the frames, where each run is prepared.

## Ideas, in the order in which they should be tried

Nothing here is built. Each one needs a count or a measurement first, and has to pass the checks of [simulation.md](simulation.md).

1. **Skip questions** for flying bots and for the floor, as walking bots do it now. A flying bot uses the height of a ceiling in the next frame, when it is already somewhere else, so its box has to be larger by what it can move until then.
2. **Do not ask timers that cannot have changed**, instead of comparing them.
3. **Smaller columns for Aimbeast**, or the height as a third part of the grid, so that blocks far above or below do not come up.
4. **Exact distances for several blocks at once** with SIMD, or a direct formula for an upright capsule and a straight box, if that gives the same digits.
5. **Share the walls of maps with moving blocks, too:** the still ones never change, so only the moving ones have to be made anew for each run.
6. **A structure for zones**, like that for blocks, in maps with many of them. A zone on the way has to be found with the same time and in the same order.
7. **Hot and cold data apart:** the box, the sides and the kind of a block in one small value, the rest elsewhere.
8. **Snapshots of a run:** the whole state every few seconds, so that somebody can go back to a moment and play on from there, also with another setting. The same state with the same random numbers always goes on in the same way. That is for the app and for finding
   mistakes. Candidates of a conversion differ from the first second on, so it saves little there.
9. **Fewer runs in a conversion:** stop a candidate as soon as it is clearly worse than the best one.

Not planned:

- **A field of distances (SDF) as the answer.** It rounds edges and corners off, and rule 1 of [simulation.md](simulation.md) asks for the exact number. As a safe "nothing is near", idea 1 does the same with one number.
- **The graphics card.** A frame needs the one before it, and one run has few bots. Rounding differs between cards.

## How to measure, and how to keep this up to date

Whoever changes one of the parts above changes its row, too. Two copies of the code never share a build folder, because cargo then takes finished parts of one for the other: the first race of the BVH4 compared the old tree with itself. For new counts, put counters into a copy of the code, never into the project itself, and play the scenarios of the table with seed 1 for 30 s.
