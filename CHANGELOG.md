# Changelog

What changed for players and scenario creators in each version of AimPort. The page shows this text under "What's new".

## 0.1.0-beta.10 – 2026-12-27

### How close

- KovaaKs to Aimbeast: 94%, tested with 1,786 scenarios. Beta 9 gets 92% in the same test. 82% of the scenarios are at least 90% like the original,
  instead of 72%.
- Aimbeast to KovaaKs: 91%, tested with 383 scenarios. Beta 9 gets 88% in the same test. 69% of the scenarios are at least 90% like the original,
  instead of 58%.
- 328 scenarios got better by more than 5 points. 23 got worse by that much, and they are listed at the end.
- 100% is out of reach, because bots move at random. The same original played twice gets 98% for KovaaKs and 97% for Aimbeast.
- Beta 9 has lower numbers here than in its own notes, because the simulation is stricter now. We play parts of the games' own code outside of
  the games, with the same random numbers as our simulation, and compare where the bots go. That found most of the mistakes below.
- These numbers still come from a simulation. We did not play the new conversions in the games, so please tell us when one feels wrong.
- Blinks of Aimbeast bots in the pictures are less exact than the rest. The game only looks every third frame where its bot goes, and we do so in each one.

### Better

- **"Keep distance" in Aimbeast:** a converted bot stops in the distance that it keeps, unless it slides without friction. Until now that was a matter of chance, and many bots walked on,
  up to the player.
- **Bots of KovaaKs** pause, turn around, dash, fly, fall and jump by the rules of the game now, and follow waypoints like in the game, at every
  frame rate from 30 to over 2,000.
- **Bots of Aimbeast** walk, fly, jump, leap and blink by the rules of the game in the pictures, and all of their events happen there.
- Bots of Aimbeast that bounce by events do so in KovaaKs too.
- Flying bots of Aimbeast get the times and the speed in KovaaKs that they really have in their rooms.
- Bots of Aimbeast rest in the distance that they keep in KovaaKs too, and turn around before walls ahead and behind.
- KovaaKs bots that crouch have their own acceleration then, and those with a short respawn time come back at the right moment.

### Fixed

- Domes are round in Aimbeast, and no longer stacks of rings that bots got caught at.
- Flying bots no longer leave the map through round ceilings in the simulation.
- Converted bots turn away from walls at once, so they get caught there less often.
- Bots of Aimbeast no longer stand still when a movement profile gives them no direction, or when none of their directions has a weight.
- KovaaKs bots without a spawn point of their own never appear in the game, so they are left out now. The report says so.
- In the pictures, a scenario with several places drew its bots from one common list, so sometimes nobody or one bot too many appeared.

### Convert again

- From KovaaKs, nearly everything with moving bots: 1,585 of the 1,786 scenarios that we tried convert differently. The largest gains are in
  Close Mid Strafes Dodge Mirror (97% like the original instead of 41%), ben Post-Flick Corrections X (100% instead of 52%), Close LS Dodge (95% instead of
  45%), Hewchy's VAI 90 (100% instead of 57%) and Geometry Dash Lvl 1 (81% instead of 40%).
- From Aimbeast, nearly everything: 382 of 387. The largest gains are in REVENGE - PASUTRACK (98% instead of 50%), REVENGE - BOUNCETRACK (96%
  instead of 58%) and RAINBOW TRACK (95% instead of 61%).
- Keep your old conversion of these, which got worse by 5 to 13 points: VT psalmTS Novice, Intermediate and Advanced, psalmTS Voltaic and its Easy version,
  Pasu Revosect Entry and Int, Smooth Your Vertical Close, Smooth Your Vertical Altered POV v2 and its Easy version, SYV Altered POV Slow,
  Vertical Smoothing 120 Altered, Star Clicking Ultra LG56 AIMGOD and MadBadMan's Edition, Hewchy's VAI 30 and 65, Skisphere, MuscleMemoryBuilder 2,
  tamAngleSmoothness Extra Small & Slow Horizontal, e1se Braking Reflex Flick, REVENGE - DIAGTRACK, VERTICAL RECOIL and VERTICAL SMOOTHNESS TRAINING.

## 0.1.0-beta.9 – 2026-12-26

### How close

- KovaaKs to Aimbeast: 94%, tested with 1,668 scenarios, as in beta 8. 87% of them are at least 90% like the original.
- Aimbeast to KovaaKs: 93%, tested with 294 scenarios, as in beta 8.
- The scenarios with a stopping target got better: TrackStop Easy is 96% like the original instead of 52%, AAAA TrackStop 79% instead of
  36%, and the ranks of Trackstop 95% to 99% instead of 89% to 92%.
- 100% is out of reach, because bots move at random. The same original played twice gets 97% for KovaaKs and 96% for Aimbeast.
- These numbers come from the simulation of AimPort and not from the games. If we misread how a game works, they cannot show it, which is what
  happened with TrackStop Easy. So please tell us when a conversion feels wrong.

### New

- Bots of KovaaKs that replay a recording from the moment they appear, as in AAAA TrackStop, do so after the conversion too. Aimbeast plays
  the parts of the recording in a random order, and without its jumps. In the browser, open the `.bin` file together with the `.sce`.
- "Spawns and shapes" can place any object of the map on a shape, and not only spawn points and waypoints: blocks, scenery, launch
  pads, imported shapes and more. "Copies in a shape" at a chosen object puts copies of it in a circle.
- A picture that you import has a frame. Zoom with the mouse wheel, drag the picture to its place, and choose the width and the
  height. If it replaces a wall, the wall is the frame.
- A button beside the search reads your folders again, so new scenarios show up without a restart.

### Better

- Spawn volumes are boxes in the pictures now, as large and as turned as they are.
- What you select while you edit a copy stands out: its card in the panel has the same light blue as its box in the picture.
- The report names what is left out, such as looks and sounds, instead of "The whole scenario".

### Fixed

- KovaaKs bots that pause between their strafes, and turn around when they are slow or touch a wall, now stop and strafe like in the
  game. In TrackStop Easy, the target stood still nearly all the time.
- A player who starts near the top of a dome no longer stands inside of its lid, as in REVENGE - LinearClick.

### Convert again

- From KovaaKs, everything with bots that pause, that turn around when they are slow or touch a wall, or with a player near the top of a
  dome. About 470 of the 1,928 scenarios that we tried change, most of all those with "TrackStop" in their name.
- From Aimbeast, nothing.

## 0.1.0-beta.8 – 2026-12-26

### New

- The icon of GitHub at the top of the page leads to the code of AimPort. New versions, and a place to report problems, are there too.

### Better

- The program is a single file now, `AimPort.exe`. You no longer unpack anything. The licenses that were beside it are in the
  help, at the end of "Credits".
- The buttons in "Import a shape" start at the same height on both sides, without the needless words "It becomes".

### Fixed

- The links on the page "Credits" did nothing in the window of the program. They open in your browser now.

### Convert again

- Nothing. Scenarios convert as in beta 7.

## 0.1.0-beta.7 – 2026-12-26

### How close

- KovaaKs to Aimbeast: 94%, tested with 1,665 scenarios. It was 90% in beta 5. 87% of the scenarios are at least 90% like the
  original, instead of 66%.
- Aimbeast to KovaaKs: 93%, tested with 294 scenarios. It was 92% in beta 5.
- 100% is out of reach, because bots move at random. The same original played twice gets 97% for KovaaKs and 96% for Aimbeast.
- KovaaKs to Aimbeast in detail: number of targets 100%, size 97%, distance 97%, speed 95%, the area that they move in 93%, and changes
  of direction 90% (1,165 scenarios).
- How far targets go up and down: 93% instead of 80% (1,372 scenarios). How fast they do that: 88% instead of 79% (917 scenarios).
- Scenarios with a jetpack or endless jumps: 89% instead of 69% for the heights, and 86% instead of 70% for the speed up and down (167
  scenarios).
- Aimbeast to KovaaKs in detail: number of targets 100%, size 94%, distance 95%, speed 92%, area 91%, changes of direction 90% (243
  scenarios), heights 95% (191 scenarios) and speed up and down 89% (116 scenarios).
- These numbers come from the simulation of AimPort and not from the games. It played each scenario four times for 40 seconds, with a player
  who does not move. How a conversion feels can still differ, so please tell us when one feels wrong.

### New

- Help has a page called "Credits". It shows who contributed to AimPort and what they did, how you can help, and the software in it.
- The panels for editing a copy fold, move and close. Drag the handle in front of a heading to put a panel somewhere else, or to the
  right side, and drag the edge of a side to make it wider. The app remembers it.
- Undo has a "Redo" beside it, and the mouse wheel changes a number while you point at it.
- Stay on a setting of a bot for a moment, and a small animation shows how the bot moves with the value of now and with another one.
- "Spawns and shapes" puts spawn points or waypoints on a line, a circle, a polygon, a star, a wave, a spiral or a shape that you draw.
  The points keep the same distance to each other, and you move and resize the whole shape as one thing.
- Turn a photo into a prop with soft shades instead of a few flat colours. You choose the number of vertices, and a search spends most
  of them where the picture has details. "Enhance" lets it go on for as long as you like. This is for KovaaKs.
- Or make a picture out of text labels, with up to 10,000 of them. Many labels lower the frame rate of KovaaKs a lot, and the page
  tells you so.
- "Update this map" brings a KovaaKs map from the old format of Reflex into the one of now, so that props and paths work there too.
  The copy asks before it does that, and the original stays as it is.
- Conversions keep a player whom a recording moves ("Possession" in Aimbeast), in both directions.
- Points that you lose for each reload are converted, in both directions.
- Aimbeast bots get the random heights of the jumps of KovaaKs.

### Better

- Targets fall as fast as in the original, and jump as high. The games count gravity differently: the same number is 1.69 times as strong
  in Aimbeast. Until now, jumps from KovaaKs only got to 59% of their height, and took 59% of their time.
- Bots with a jetpack jump off the ground, and use the jetpack only as often as its fuel lasts.
- Pressure scenarios take your points for each target that you don't shoot in time, also at a low frame rate. Three more scenarios
  have these points at all, such as REVENGE - 2Click Pressure and PulseShot Valorant Adapt.
- Players and bots from KovaaKs stop as fast as there. KovaaKs has a setting `BrakingFrictionFactor`, but never uses it. We copied it to
  Aimbeast, where it counts, which was wrong in 449 scenarios.
- The report tells you when an invisible helper of KovaaKs became a setting of the bot, such as the look for walls, instead of
  calling it left out.
- The detail of an imported shape is a number of vertices now instead of percent.
- Copies can have up to 64 MB of changes.

### Fixed

- Blinks keep their length when you save a converted bot in the editor of Aimbeast. The editor showed a longest time of 0 there,
  so that each blink took a random time after saving. This was wrong in 93 of the KovaaKs scenarios that we converted.
- Bots of a spawn volume no longer appear outside of the map. KovaaKs measures a volume from its corner, and not from its middle.
- A bot that stands still can follow a path that you give it.

### Convert again

- From KovaaKs, everything in which targets or players fall, jump, use a jetpack or stop. That is nearly every scenario.
- From Aimbeast, everything in which something falls or jumps: 239 of the 300 scenarios that we tried change.

## 0.1.0-beta.6 – 2026-12-25

### New

- The program opens in a window of its own instead of a page in your browser. It is called `AimPort.exe` now, has an icon, and
  has no black console window any more. Choices such as the theme and unsaved copies from the browser are not taken over, so
  save your copies first.

## 0.1.0-beta.5 – 2026-12-25

### Better

- Converting takes about a quarter less time.
- A few rare settings now work as in the games. KovaaKs scenarios keep spawn points with a negative size, and a weapon with a
  negative largest spread while you move spreads as if you stand. Aimbeast bots with a life time of 0 are gone at once, and
  a push treats bots that appear below their spawn point as in the air.
- The report tells you when an Aimbeast bot keeps its movement for longer because one of its movement profiles has no
  weight, and when a bot loses more and more health after a hit.

### Fixed

- The rows in the list of the help no longer spread over the height of the window.

### Convert again

- Nothing. We compared more than 2,000 scenarios, and all of them convert exactly as in the last version.

## 0.1.0-beta.4 – 2026-12-25

### New

- Converting is a mode now. Without the switch "Convert to …" at the top, the page shows only the scenario itself in one
  large picture, to watch, play or edit it. It opens sooner then, because nothing is converted.
- Export how a bot moves: press the brackets below the pictures, choose a stretch of the time, and press "Export". You get a
  recording of the keys that the bot presses, for KovaaKs or Aimbeast, or one of its exact places for KovaaKs. You can save
  many at once, each from a run with another seed.
- Or export it as a path: a copy of the scenario opens whose bot follows that stretch again and again, there and straight
  back or the same way back. The page tells you if the bot cannot follow it closely. This is for KovaaKs scenarios so far,
  except those with maps in the old format of Reflex. In Aimbeast, the bot follows the same path if it is alone or if its
  path has enough room.
- Import a shape: edit a copy and turn a picture, an SVG file or text into a prop with colours, a path for a bot or spawn
  points. If the player never moves, the prop only gets the faces that somebody can see, which keeps the map small. You can give
  each colour another one, and let a bot fly along the edge of the prop, for example around the letters of a word. Nothing is
  uploaded. Props are for KovaaKs scenarios, except those with maps in the old format of Reflex. Paths and spawn points work
  for both games. Spawn points take the place of the old ones if you do not switch that off.
- Aimbeast has no paths, so there the bot follows the shape along invisible launch pads, or hops from one spawn point to the
  next, 25 times a second. A bot that is alone can follow any shape. With several bots at once, it often does not work, and the
  page says why.
- Change imported shapes later: "Edit shape" opens the picture or the text again with all settings, also after you saved the
  copy and opened it again. The list "Shapes" shows all custom meshes of a map, also those of other tools.
- "Bring here" moves a shape, with its path and its spawn points, to where the picture looks.
- The new tab "Score" shows the highest possible score of a scenario, what limits it, and how many points runs with fewer kills
  or misses give. With a conversion, you see both versions. Points for moving, direct hits and a few other things are left
  out, and the tab says so where that matters.
- Scoring helper: while you edit a copy, the same tab changes the points for a kill, a hit and a miss, and shows whether
  they favour a fast or a careful player. One click makes both equal. In Aimbeast, it cannot change what a miss costs yet.
- The new tab "Similar" finds the scenarios that play most like the open one, among all that you have of both games. It compares the
  size of the targets, how many there are, how far apart and how far away they are, how they move, and how long they last. You
  choose which of these count. Press the button at a line to see that scenario in the lower picture, also while you
  edit a copy. The version for the browser does not have this tab, because it cannot see your other scenarios.
- Description and tags: a copy has a card for what the scenario says about itself: its description, the type of aim, the
  difficulty and the tags for the search. "Write it from the scenario" writes a few plain sentences about the targets, the time
  and the points, and "Suggest tags" shows what scenarios like it have. Aimbeast has no description or tags in its files, so there
  you copy the text for the page in the workshop.
- Replace a wall with a shape: choose the wall and press "Replace with a shape". The wall still stops bots and shots, but
  nobody sees it.

### Better

- Each scenario in the list has buttons to edit a copy or to play it, without opening it first. The list is wider for that, and a
  small globe at the icon of the game marks scenarios from the workshop.
- Many KovaaKs bots go the wrong way for a moment at the start of each life and then turn around, because they are still slow.
  Now they do that in Aimbeast too, instead of starting in their later direction. About 1 in 5 scenarios has such bots.
- When you edit a copy, the mark of your own start no longer fills the whole picture with green if your eyes are right there.
- An Aimbeast bot that hops along spawn points follows them up and down in KovaaKs too. It stayed at one height before.
- Bots that follow a path on launch pads in Aimbeast miss one less often. The scenarios of the workshop that we tried
  convert as before, so this is mostly for paths that you make yourself.

### Convert again

- Smooth Thin Strafe Always Left and Always Right, Centering I Easy, and others whose bots turn around right after they
  appear.

## 0.1.0-beta.3 – 2026-12-24

### New

- The pictures move with a player whom the scenario moves, as in the Anti-Centering scenarios. From above, a green ball
  shows where the player is.
- Some Aimbeast bots repeat recorded movement, and strafe at random in KovaaKs. The new switch "Use recordings" above the report
  has them repeat it there too. Then they don't turn around at walls, so it is not closer in every scenario: compare the
  pictures. The conversion has a second file with the ending .bin, which belongs next to the scenario.
- The page opens the .bin of a KovaaKs scenario too. With it, bots that stop between their strafes also stop in Aimbeast.

### Better

- Bots that follow a path need far fewer launch pads in Aimbeast, and cut fewer corners: 31 pads instead of 198 in ZigZag
  Tracking. Where a part of the path has to lie nearer or farther away, the target still moves as fast in your view.
- The help explains 716 settings of both games instead of 254, with new groups for the aim profiles and abilities of KovaaKs
  and the maps of Aimbeast. So the report can also say what many more settings do.
- The texts of the help use the whole width of the page.

### Fixed

- Aimbeast bots stayed too far away in many conversions of KovaaKs scenarios that keep a distance to the player. Bots that only
  strafe now use all of their distance, and bots in front of a wall no longer stay at it. 93 of 971 scenarios are clearly closer
  to the original.
- Bots that often jump and can hardly steer in the air drifted away from their distance in Aimbeast. Now they are closer to the
  original, such as those of VT Popcorn, VT Poptrack and VT Raw Control.
- Bots that switch between several distances to the player now keep the mean of those that overlap in Aimbeast, instead of only
  the one that they use most. 20 scenarios are closer, such as Smoothair Voltaic and Close FS Easy Dodge.
- Mirrored walls, platforms and invisible blocks of Aimbeast maps were missing in KovaaKs, in 13 of 300 scenarios. When you
  changed one of them in the builder, it jumped away.
- KovaaKs bots from Aimbeast turned around too early on their way to the player and back. AimPort now searches for the
  distances and times with which they move most like the original.
- Floating bots kept their whole speed in every direction in the pictures and when you play. Now they are slower to the sides and
  back if the scenario says so, and move at the right angle.
- Headshots keep their own points in KovaaKs if these fit their damage. Before, they always counted as body hits, and the report
  said so even for bots without a head.
- Human bots of Aimbeast were almost twice as wide in KovaaKs as they look, and had no head. Now they look about as large, and
  their head can be hit.
- Anti-Centering: in the conversion, the player got stuck at the start. Now launch pads throw the player back and forth, about
  as fast as in the original, so the target crosses your view as fast too.
- In the pictures and when you play, a player who floats inside a block stays there. Before, the walls pushed the player up to
  13 m aside in 25 scenarios, such as VT Floating Heads S5 and VT DriftTS S5, and the bots moved around the wrong place.
- In the pictures and when you play, a bot that appears just inside a floor no longer jumps to its edge at the start, as in
  the TSK VSTP scenarios.
- ZigZag Tracking, TSK 8 Tracking, TSK WHAT THE Tracking and three TSK Box Tracking scenarios: the target ran into a wall and
  left its path.
- A right click on the pictures no longer opens a menu, and the camera no longer keeps moving after one.
- The page has an icon in the tab of the browser.

### Convert again

- Anti-Centering, Anti-Centering Easy, Anti-Centering Trippy, RX ANTICENTERING LVL 1 and VT AntiCentering Valorant.
- KovaaKs scenarios whose bots keep a distance: above all Air Voltaic, Air Angelic 4 Voltaic, VT Air, Leapstrafes Control,
  Leapcorn Pure, Fisher Simulator, VT Popcorn, VT Poptrack Intermediate and VT Raw Control.
- Aimbeast scenarios whose bots keep a distance, such as SMOOTH THIN TRACK, CS CATCHING HEADS and DODGY - L - WCL.
- ZigZag Tracking, World Map and all TSK scenarios with a path.
- PASU TRACK EVO (SMOOTH) - RANKED, PASU TRACK EVO (RCT) - 0.6X, SUMO AIR TS 180 V2 (EZ) - RANKED and RTH HARD 15S: with
  "Use recordings", if you want the recorded movement.
- All Aimbeast scenarios with human bots, and those with other points for headshots, such as CLOSE HUMAN DODGE - TRACKING,
  HUMAN FLICK - 600MS and POSSESSION DUELS.
- CLOSE LONG STRAFES - S 15S and GROUND PLAZA: the bots only move ahead or back to keep their distance.
- The Plaza Palace Easy scenarios: the bots stop between their strafes.
- RAINBOW TRACK, AVOID SWITCH EZ - WCL, GRIDSHOT 5X5, MICRO STAR EASY, LEINADSPHERE EZ and WIDOWS MR.GL: no walls or platforms
  are missing.

## 0.1.0-beta.2 – 2026-12-24

### New

- The scenarios, the pictures and the report are side by side, so you no longer scroll from one to the other. In a narrow
  window, the report is below the pictures.
- The report is grouped by what is left out, close, the same or without effect. The numbers of both versions are bars.
- The page also has light colours, and remembers your choice.
- The name of a setting shows what the game calls it and what it does. The help has a page with 254 settings of both games.
- Rockets and other projectiles fly when you play, and their explosions hit every bot nearby.
- Bots with a gun shoot at you when you play a KovaaKs scenario. Their hits push you and take health away.
- The help lists what each version changed.

### Better

- Bots that block each other no longer run through each other in the pictures.
- Bots and players slide down slopes that are too steep to walk on, as in the games.
- The distance between a bot and the player also counts the height, as both games do.
- Jetpacks of Aimbeast bots take their time to reach their full force.

### Fixed

- Targets that change their size in Aimbeast (`EnableSizeShifting?`) also do that in the pictures and when you play.
- Bots are as low as in the game while they crouch, and as hard to hit.

### Convert again

- About 70 scenarios convert a little differently now, such as Popcorn, Air Angelic, Curvesphere and VT ArcStrafe Advanced,
  because distances and slopes are closer to the games.

## 0.1.0-beta.1 – 2026-12-23

### New

- The first version. It converts scenarios in both directions, and reports what each conversion leaves out or only comes
  close to.
- It shows the original and the conversion together in 3D, and lets you play both.
- You can change a copy of a scenario, and convert that too.
- It runs as a program for Windows, and in the browser.
