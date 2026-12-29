# AimPort (beta)

AimPort converts aim training scenarios between KovaaKs and Aimbeast, and tells you what each conversion loses. It runs
only on your computer and needs no internet. It is not made or approved by the developers of either game.

This is a beta. Few conversions have been played in the real games so far, so please try yours before you share it.

## Start

1. Download the program from the newest [release](https://github.com/Bassel-Bakr/aimport/releases). Its name has the version,
   such as `AimPort-0.2.0-beta.1.exe`.
2. Double-click it. Windows warns you the first time, because the program is not signed.
3. The app opens in a window. Closing it stops the program.

The program finds both games by itself, on any drive. If it does not, open a terminal in its folder and name the folder of
Steam:

    .\AimPort-0.2.0-beta.1.exe --steam "E:\Steam"

## Convert a scenario

1. Choose a scenario in the list. The upper picture is the original, the lower one is the conversion.
2. Read the report. It lists what the conversion leaves out or only comes close to.
3. "Play" lets you try either version in the app. "Edit a copy" changes a copy of the scenario.
4. "Install" puts the conversion into the other game, named "Kov2Beast ..." or "Beast2Kov ...". Your original stays as it
   is. If the game is open and does not list it, start it again.

If an older conversion has the same name, the app asks before it replaces it, and keeps the old files in the folder
`aimport-backup` in your user folder. To remove a conversion, delete the files that start with its name from the folders of
the game.

Please convert your own scenarios, or ask the author before you share a conversion.

## What works, and what does not

- KovaaKs to Aimbeast: for 82% of 1,888 scenarios, the report leaves out nothing that affects how they play. Nearly all of
  them have something that is only close.
- Aimbeast to KovaaKs: 90%, but only 42 scenarios were tried. Take this direction as an experiment.
- Bots can move a little differently, most of all fast ones that jump or are pushed by other bots.
- Aimbeast has no setting for some things: another body or speed of the player, a second weapon to choose, damage that falls with
  distance, lives, difficulty that adapts to you, and some rules for points.
- Bent and round parts of maps are built from simple shapes. Text labels are left out.
- The pictures in the app are a simulation, not the games. Bots there do not react to your hits.

The button "Help" in the app has more: a table of all features with their equivalent in the other game, how AimPort is
tested, known issues and plans.

The program never starts the games and never touches your scores.

## Tell us what is wrong

Please send this to whoever gave you the program:

- the name of the scenario, and which game it comes from
- what happens in the original, and what happens in the conversion (a short video helps a lot)
- the report from the app
- the version, which is in the title of the window

## License

AimPort is free to use, change and pass on under the MIT license. "Credits" in its help has it, and the
licenses of what others wrote. It covers AimPort only, not the games and not the scenarios of others.
