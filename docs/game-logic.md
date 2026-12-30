# How the games time jumps, pushes and falls

This is what the code of both games does, in our own words, and how AimPort does the same. It was read in `AB_M_BOT` of Aimbeast (the numbers are offsets in its bytecode), in
`Aimbeast-Win64-Shipping.exe`, and in KovaaKs (names such as `FUN_1411d0b30` are addresses of version 3.9.10). Everybody who has the games can decompile them into the folder `decompiled/`, which git
ignores. The rules of the conversion have the same numbers as in [porting-followup.md](porting-followup.md).

Words like **[read]** and **[run]** say how sure a rule is: we read the code, or we ran the function itself with many values and compared the results.

## Timers of Aimbeast

**The engine [read]** (0x143071620, 0x143078ec0).

1. Setting a timer ends the one that has the same function. A time of 0 sets no new one, so such a timer never ends.
2. In each frame, the clock goes on by the time of the frame. A timer ends in the first frame in which the clock is past its end, not when it is equal.
3. A timer that is set again at its end begins at the clock of that frame. So each round is late by up to a frame, half of one on average.
   It also comes once in each frame at most, however short its time is: a timer that is set while those of a frame end waits in a list, and only joins the others after that
   (0x143079612). KovaaKs has the same engine and the same rule (`FUN_1430496d0` puts such a timer into the list as long as the number of the frame at +0x150 is an old one, and
   `FUN_143051140` only sets that number after the last timer of the frame, both in 3.9.16).
4. The clock only moves as the timers of a frame begin to run. Whatever is set in a frame before that, also while something moves, waits in the same list as in point 3, so it counts from the end of its frame too. How the rules of the simulation do all this is in [logic.md](logic.md).
5. `K2_GetTimerRemainingTimeHandle` (0x1430715e0) returns the end minus that clock, rounded to 32 bits. It returns 0 for a timer whose function runs just now, the whole time of one that still waits in the list, and -1 without a timer. `Add Movement Dodge Cooldowns` compares that with its delay.
6. A delay (`Delay`, `RetriggerableDelay`) has no end but a rest, from which each frame takes its time in numbers of 32 bits. It is over when nothing is left (0x1408416d0). `core/logic/src/beats.rs` has both.

**Random times [read].** `RandomFloatInRange(a, b)` is `a + (b - a) * r`, with r from 0 to 1. So a and b may come in any order.

### Events with the trigger `TIMER` [read] (88617 to 88727, 95747, `Get Event Interval`)

1. When the bot appears, the timer gets `EventInterval`, or a random time from it to `EventIntervalMax` with `EventRandomizeInterval?`.
2. At its end, the event does what it says, by the chance `EventChance`.
3. Then the timer gets a new time in any case, whether the event had luck or not, and whether the bot stands or flies.

`JUMP` (25173 to 25449) draws the chance, then looks whether the bot walks on the ground (`IsMovingOnGround`), and then throws it up with `EventPowerMin`, or a random power up to
`EventPowerMax`. In the air, nothing happens, and that try is lost. `JUMP (IN AIR)` (from 25450) does not look for the ground. `Jump In Air` replaces the speed up and keeps the level one. It does nothing if
the ceiling is closer to the top of the target than `MinJumpCeilingClearance` (7856, 7866). A value of 0 needs no room.

So with an interval T, a chance p and a flight F, the bot is thrown up again at the first end after its landing that has luck: at `T * ceil(F / T)`, and with each end without luck T later.

### Own jumps of a movement profile [read] (24776 to 25141, 73289, 85732 to 86070, 105935)

1. The timer gets `JumpTimer`. From `GameVersion` 2.1 of the profile on, it is a random time up to `JumpTimerMax`.
2. At its end, the bot jumps by `JumpChance` with `JumpVelocity`, if the ceiling is far enough away (`MinJumpCeilingClearance`) and it stands, or has jumped before and has a jump left of `JumpMaxCount`.
3. Then the timer gets a new time. From `GameVersion` 2.2 on, that is `InAirJumpTimer` to `InAirJumpTimerMax` after a jump, until the bot lands.
4. From `GameVersion` 2.2 on, a landing sets the timer anew with the time on the ground. Before that, the timer runs on, and tries in the air without a jump left are lost.
5. Each change of the movement profile sets it anew, also if the new profile is the same one. That happens after the swap time of the file, also with `FinishDodgeBeforeSwap?`, where only the direction waits. So the
   tries are counted with the times of the file, not with the longer ones of the ways.
6. A bot that an event has thrown up has not jumped itself. So it has no jump in the air until it lands, whatever `JumpMaxCount` says.

### The highest speed of a fall [read] (`Check & Limit Terminal Velocity`, in each frame)

With `LimitTerminalVelocity?`, a bot that falls faster than `TerminalVelocity` V gets the speed `FInterpTo(speed, V, frame, TerminalVelocityDrag)`. That is V at once with a drag of 0. With a
drag D, the speed loses the share `D * frame` of what is above V in each frame, at most all of it, while gravity g adds to it. So the bot falls at `V + g / D - g * frame / 2` on average between two frames in the end. AimPort
plays the frames as if they were endlessly short, as everywhere, so it takes `V + g / D`: 2,033.75 cm/s for the usual 2,000 cm/s, drag of 40 and gravity of 1,350 cm/s². At 144 frames per second, the game has 2,029.1 cm/s.
Without the setting, the engine stops a fall at 4,000 cm/s in both games.

## Keys and abilities of KovaaKs

### The jump key [read in `FUN_1411d0b30`, run in `FUN_14120cfc0`, C-023]

1. After each random time from `MinJumpTime` to `MaxJumpTime`, also in the air, the bot decides by `JumpFrequency` whether it holds the key until the next decision. The decision sets its own timer
   anew (`FUN_1411d0b30`, 0x141030280 in 3.9.16), so with times below a frame, the bot decides once in each frame.
2. A key that goes down makes a bot jump that stands, or that has jumps in the air left. A bot that an ability has pushed off the ground has all of its jumps in the air left.
3. A key that is still down at the landing does nothing. It must first be up while the bot stands. With `CanPogoJump`, the bot jumps at each landing instead, as long as it holds the key.
4. Another movement profile lets the key go and decides at once, unless the profiles come in their order.

### Abilities that a bot uses by itself [run] (`FUN_1411da0c0`, `FUN_1411daf70`, C-031)

1. Every `AbilityUseTimer` seconds, the bot tries its abilities, wherever it is.
2. A try only counts while the bot wants to use them. It draws that by `UseAbilityFrequency`, anew after each random time from `UseAbilityFreqMinTime` to `UseAbilityFreqMaxTime`.
3. The ability must be ready: it has a charge, of which one comes back each `ChargeTimer`, and `DelayAfterUse` is over.
4. It must be allowed there: on the ground with `AIUseOnGround`, and in the air with `AIUseInAir`. The health, the distance, the angle and a free line to the target count too, if the ability has limits for them.
   Else the try is lost.
5. After each try that is allowed there, the ability is blocked for `AIReuseTimer`. A lost try blocks nothing. A time of 0 blocks it for good, because the timer never ends.

### What brakes a character [run] (`FUN_141203be0`, C-103)

A character that is faster than `TerminalVelocity` in any direction loses the share `DragCoefficient` of its speed per second, but gets no slower than `TerminalVelocity` that way.

## The same in both games

**Pushes by a timer are exact.** Point 1 to 3 of the events of Aimbeast are point 1, 2 and 4 of the abilities of KovaaKs. So in the neutral scenario, such a push has a *beat*: the bot tries again after each
interval, and a try in the air is lost. In KovaaKs, `AbilityUseTimer` and both times of the wish are the interval, `UseAbilityFrequency` is the chance, and `ChargeTimer` is half of the interval, so the charge is always
back. On the way back, such an ability becomes the same event again. So does each other one that is ready again before the bot lands, because no try finds the bot on the ground earlier.

**What KovaaKs cannot do.** The time between two tries of KovaaKs is always the same, and all abilities of a bot share it. So these get the right mean time between two pushes, but spread in another way, and the
report says so:

- a push with a random interval (`EventRandomizeInterval?`),
- a push with a chance of a bot that also dashes or stops.

**Jumps with the key.** The timer of Aimbeast makes a single try, but the key of KovaaKs stays as it is for a whole interval. So a bot gets the interval with which it jumps as often as in the other game with each
movement profile, flights, lost tries and landings included. The number of jumps is the same, but the times between them spread in another way.

**Falls.** The flights in all of these rules end when the body lands, with the highest speed of its fall. The simulation speeds up to that
speed evenly, and in Aimbeast a drag makes the last part of that gradual. That makes a difference of `g / (2 D²)` in height, which is 0.4 cm with a drag of 40 and the usual gravity.
