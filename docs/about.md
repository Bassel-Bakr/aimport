# About AimPort

AimPort converts scenarios between two aim trainers, KovaaKs and Aimbeast, in both directions. It shows the original and
the conversion together in 3D, lets you play both, and lists what the conversion lost. Without the switch "Convert to …" at
the top, it only shows the scenario itself, to watch, play or change it. You can also mark a stretch of a run and export
how a bot moves there as a recording for either game, once or many times with other seeds. While you edit a copy, you can
turn a picture, an SVG file or text into a prop, a path or spawn points, and spread spawn points, waypoints or objects evenly over a circle,
a star or a shape of your own. The tip over a setting shows how it changes the way of a bot. The tab "Score" shows how many points a scenario can
give at most, and helps you to choose the points of a copy. AimPort can also write the description of a copy and suggest
tags for it. The tab "Similar" lists your scenarios that play most like it.

I am not a scenario creator. All I wanted was to play some scenarios in the other aim trainer. The scenarios belong to
the people who made them, so please ask them before you share a conversion. AimPort is not made or approved by the
developers of either game.

AimPort is free and open source under the MIT license. That covers AimPort only, not the games and not the scenarios.

## What to expect

A setting is converted in one of four ways. The page "Features" says which one, for each feature and prop.

- **Same.** Both games have the setting, and it is assumed to do the same in both.
- **Close.** The other game has nothing that does exactly the same, so something similar takes its place. The page says
  what.
- **Searched.** Something similar as well, but no formula gives good settings for it. AimPort then tries many settings,
  works out how the bot moves with each of them, and keeps those that come closest to the original.
- **Left out.** The other game has nothing for it, or AimPort cannot do it yet. The report of each conversion says so.

For 82% of 1,888 KovaaKs scenarios, nothing that affects how they play is left out. For Aimbeast it is 90%, but of only 42
scenarios. Neither number means that a conversion plays the same: almost all of them have something that is only close.

## Why a genetic search

Some movements cannot be calculated. An example is a bot that other bots keep in the air by pushing it: in Aimbeast it
gets a jetpack instead, and many settings of that jetpack act on each other. A genetic search starts with a group of
settings, some from a formula and the others random. It works out how the bot moves with each of them, mixes the best ones,
and repeats that. It takes seconds and often finds a close match. It does not know what feels right, only what it measures,
so a found bot can still feel different. The end of the page "Features" says which movements use it, and which ones use
simpler searches.

## How AI was used

AI wrote nearly all of the code, the tests and the documentation: Claude by Anthropic, and in the first days also DeepSeek
for research.

I decompiled both games to find out exactly how they play a scenario. I needed that for two things: to get a conversion as
close as possible to the original scenario, and to simulate scenarios, so that AimPort can show, play and compare them. AI
read the decompiled code and wrote down the rules that AimPort follows. AimPort itself is written from scratch and has no
code of the games, only numbers that were read from them, such as the sizes of props.

My part was to decide what to build and in which order, to play conversions in the games and say what was wrong, and to
suggest ways around things that the other game cannot do.

## Workarounds and ideas I suggested

| Problem | Suggestion | What came of it |
|---|---|---|
| Aimbeast bots cannot follow a path, as in World Map | push the bot along its way, like a maglev train on its track | at first, invisible launch pads along the path carried the bot, 619 of them in World Map. Now it mostly stands on an invisible block that moves along the path, which keeps the time better |
| Such a track cannot cross itself, or come close to itself | move parts of it a little farther away | up to four layers in depth, for paths that still need launch pads |
| The bot drifts outward in curves of the track | use the genetic search for this too | it tunes how early and how far inward the launch pads push |
| Bots of KovaaKs do not turn on the spot at a waypoint | look at their turn rate | the track follows the curve that the bot really takes |
| Some bots disappeared at the wrong time | remember that creators use negative health as a timer | AimPort reads it as the time that the bot lives |
| Some bots start to move at the first hit | take that first hit into account | bots wait for it, and set off to the right side then |
| Settings of Aimbeast bots switch each other on and off | keep a graph of what depends on what | it showed switches that AimPort had ignored |
| Two runs of a simulation were hard to compare | use fixed seeds | both versions get the same seed, which can be changed on the page |
| Numbers do not show how a conversion feels | show the simulation in 3D, and make it playable | the two pictures on this page |

Playing the conversions showed mistakes that no test had found: a player who became slower in Revolving Tracking, bots
that always went left instead of right, bots of 143 LINEAR CLICK that appeared in the wrong places, and the turns in the
VT AngleStrafe scenarios.

## How it is tested

- More than 700 automatic tests check single rules. Many compare AimPort with values that were recorded from functions of
  the games.
- All installed scenarios are converted before a change is accepted, and every difference to the version before is looked at.
- The original and the conversion are played in a simulation, and their speeds, turns, distances and jumps are compared.
- A small number of conversions were played in the real games. That is the only real test, and most conversions still lack
  it.

The simulation knows the rules that were found in the games. Where such a rule is wrong, the simulation is wrong too.

## Known issues

- Bots that jump fast, or that other bots push, can move differently. One of the bots in VT Popcorn Intermediate S5 still
  keeps a different distance.
- Bots mostly turn just before a wall in Aimbeast, and at the wall in KovaaKs.
- Bent and round parts of maps are built from simple shapes. Text labels are left out.
- On this page, bots do not react to your hits as they do in the games.

## Limitations

- Aimbeast has no setting for some things: another body or speed of the player, damage that falls with distance, lives, and
  some rules for points.
- Aimbeast scenarios with bots that leap or shoot are not converted to KovaaKs yet.
- Aimbeast to KovaaKs was tried with far fewer scenarios than the other direction.

## Plans

1. Fix what players and creators find in conversions that they play.
2. Put the version that runs completely in the browser online, and let it take the place of the program later.
3. Add what is still left out, if it matters to many scenarios.
4. Difficulty that adapts to the player, once Aimbeast has a setting for it.
